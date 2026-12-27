mod support;
use axum::{body::Body, http::Request, Router};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tellurium_backend::migrations;
use tellurium_backend::{api, db, ingestion, seed};
use tower::ServiceExt;
static COOKIE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
async fn request(app: &Router, method: &str, path: &str, body: Value) -> (u16, Value) {
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method(method)
                .uri(format!("/api/v1{path}"))
                .header("content-type", "application/json")
                .header("X-Tellurium-Client", "1")
                .header("cookie", COOKIE.get().cloned().unwrap_or_default())
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status().as_u16();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}
#[tokio::test]
async fn postgres_timetable_and_http_contract() {
    let isolated = support::Database::new().await;
    let pool = isolated.pool.clone();
    let app = api::router(pool.clone());
    let registration = app.clone().oneshot(Request::builder().method("POST").uri("/api/v1/auth/register").header("content-type","application/json").header("X-Tellurium-Client","1").body(Body::from(json!({"email":"timetable@example.invalid","password":"fictional-test-passphrase","display_name":"Timetable","locale":"en","theme":"system"}).to_string())).unwrap()).await.unwrap();
    assert_eq!(registration.status(), 201);
    COOKIE
        .set(
            registration.headers()["set-cookie"]
                .to_str()
                .unwrap()
                .split(';')
                .next()
                .unwrap()
                .to_string(),
        )
        .unwrap();
    let user: Value =
        serde_json::from_slice(&registration.into_body().collect().await.unwrap().to_bytes())
            .unwrap();
    assert_eq!(request(&app, "GET", "/health", Value::Null).await.0, 200);
    assert_eq!(
        request(&app, "GET", "/stories/missing", Value::Null)
            .await
            .0,
        404
    );
    ingestion::ingest(&pool, seed::bulletin("initial").unwrap())
        .await
        .unwrap();
    let first = request(&app, "GET", "/stories/route-24", Value::Null)
        .await
        .1;
    assert_eq!(first["revision"], 1);
    assert_eq!(first["event_at"], "2026-03-17T08:15:00Z");
    assert_eq!(first["unread_count"], 0);
    assert!(first["read_revision"].is_null());
    db::read(
        &pool,
        "route-24",
        1,
        time::macros::datetime!(2026-03-16 07:00 UTC),
    )
    .await
    .unwrap();
    db::read_for(
        &pool,
        user["id"].as_str().unwrap(),
        "route-24",
        1,
        time::macros::datetime!(2026-03-16 07:00 UTC),
    )
    .await
    .unwrap();
    ingestion::ingest(&pool, seed::bulletin("duplicate").unwrap())
        .await
        .unwrap();
    let duplicate = request(&app, "GET", "/stories/route-24", Value::Null)
        .await
        .1;
    assert_eq!(duplicate["source_count"], 2);
    assert_eq!(duplicate["timeline"].as_array().unwrap().len(), 1);
    assert_eq!(duplicate["unread_count"], 0);
    let (a, b) = tokio::join!(
        ingestion::ingest(&pool, seed::bulletin("change").unwrap()),
        ingestion::ingest(&pool, seed::bulletin("change").unwrap())
    );
    a.unwrap();
    b.unwrap();
    for case in ["initial", "duplicate", "change"] {
        ingestion::ingest(&pool, seed::bulletin(case).unwrap())
            .await
            .unwrap();
    }
    let changed = request(&app, "GET", "/stories/route-24", Value::Null)
        .await
        .1;
    assert_eq!(changed["revision"], 2);
    assert_eq!(changed["event_at"], "2026-03-17T08:35:00Z");
    assert_eq!(changed["unread_count"], 1);
    assert_eq!(changed["timeline"][0]["previous_value"], "08:15");
    assert_eq!(changed["timeline"][0]["new_value"], "08:35");
    assert_eq!(changed["sources"].as_array().unwrap().len(), 3);
    for source in changed["sources"].as_array().unwrap() {
        let path = source["url"]
            .as_str()
            .unwrap()
            .strip_prefix("/api/v1")
            .unwrap();
        assert_eq!(request(&app, "GET", path, Value::Null).await.0, 200);
    }
    assert_eq!(
        request(&app, "PUT", "/stories/route-24/read", json!({"revision":3}))
            .await
            .0,
        400
    );
    assert_eq!(
        request(&app, "PUT", "/stories/route-24/read", json!({"revision":0}))
            .await
            .0,
        400
    );
    assert_eq!(
        request(&app, "PUT", "/stories/missing/read", json!({"revision":1}))
            .await
            .0,
        404
    );
    assert_eq!(
        request(&app, "PUT", "/stories/route-24/read", json!({"revision":1}))
            .await
            .0,
        204
    );
    assert_eq!(
        request(&app, "GET", "/stories/route-24", Value::Null)
            .await
            .1["unread_count"],
        1
    );
    for input in [
        json!({"context":"private","consent":false}),
        json!({"context":"x".repeat(2001),"consent":true}),
        json!({}),
    ] {
        assert_eq!(
            request(&app, "POST", "/stories/route-24/analysis", input)
                .await
                .0,
            400
        );
    }
    let commuter = request(
        &app,
        "POST",
        "/stories/route-24/analysis",
        json!({"context":"I need to arrive by 09:00","consent":true}),
    )
    .await;
    let cyclist = request(
        &app,
        "POST",
        "/stories/route-24/analysis",
        json!({"context":"I cycle","consent":true}),
    )
    .await;
    assert_eq!(commuter.0, 200);
    assert!(!commuter.1["text"]
        .as_str()
        .unwrap()
        .contains("I need to arrive by 09:00"));
    assert!(!cyclist.1["text"].as_str().unwrap().contains("I cycle"));
    assert!(commuter.1["text"].as_str().unwrap().contains("20 minutes"));
    assert!(cyclist.1["text"]
        .as_str()
        .unwrap()
        .contains("no direct effect"));
    assert_ne!(commuter.1["text"], cyclist.1["text"]);
    assert_eq!(commuter.1["evidence_ids"], cyclist.1["evidence_ids"]);
    assert_eq!(
        request(
            &app,
            "POST",
            "/stories/route-24/analysis",
            json!({"consent":false})
        )
        .await
        .1["used_context"],
        false
    );
    let mut snapshot = request(&app, "GET", "/stories/route-24", Value::Null)
        .await
        .1;
    // Repeating revision 1 refreshes history, while all reporting stays unchanged.
    assert!(snapshot["read_at"].as_str().unwrap() > changed["read_at"].as_str().unwrap());
    snapshot["read_at"] = changed["read_at"].clone();
    assert_eq!(snapshot, changed);
    assert_eq!(
        request(&app, "POST", "/fixture/change", Value::Null)
            .await
            .0,
        404
    );
    assert_eq!(
        request(&app, "PUT", "/stories/route-24/read", json!({"revision":2}))
            .await
            .0,
        204
    );
    assert_eq!(
        request(&app, "PUT", "/stories/route-24/read", json!({"revision":1}))
            .await
            .0,
        204
    );
    let read = request(&app, "GET", "/stories/route-24", Value::Null)
        .await
        .1;
    assert_eq!(read["read_revision"], 2);
    assert_eq!(read["unread_count"], 0);
    assert_eq!(read["timeline"], changed["timeline"]);
    let feed = request(&app, "GET", "/stories", Value::Null).await.1;
    assert_eq!(feed["stories"].as_array().unwrap().len(), 1);
    pool.close().await;
    let unavailable = request(&app, "GET", "/health", Value::Null).await;
    assert_eq!(unavailable.0, 503);
    assert_eq!(
        unavailable.1,
        json!({"code":"unavailable","message":"Service temporarily unavailable"})
    );
    isolated.close().await;
}

/// Upgrade real version-one rows. The confirmation has no development, so its
/// localized observation must come from the fixture-specific evidence backfill.
#[tokio::test]
async fn upgrade_keeps_legacy_cursor_and_nonmaterial_evidence() {
    let isolated = support::Database::empty().await;
    let pool = &isolated.pool;
    let steps = migrations::migrator();
    seed_first_milestone(pool).await;
    steps.run(pool).await.unwrap();
    steps.run(pool).await.unwrap();
    let snapshot = db::story_for(pool, Some("demo"), "route-24", "pt-BR")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        snapshot.summary.read_at,
        Some(time::macros::datetime!(2026-03-16 07:00 UTC))
    );
    assert_eq!(snapshot.summary.read_revision, Some(1));
    assert_eq!(snapshot.summary.unread_count, 0);
    assert_eq!(snapshot.timeline.len(), 1);
    assert_eq!(snapshot.sources.len(), 2);
    assert!(snapshot.sources.iter().all(|e| e
        .observation
        .as_deref()
        .is_some_and(|s| s.contains("às 08:15"))));
    assert!(snapshot.sources.iter().all(|source| {
        source.reported_event_at.is_none() && source.event_timing == "unrecorded"
    }));
    for case in ["duplicate", "change", "change"] {
        ingestion::ingest(pool, seed::bulletin(case).unwrap())
            .await
            .unwrap();
    }
    let upgraded = db::story_for(pool, Some("demo"), "route-24", "pt-BR")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(upgraded.summary.unread_count, 1);
    assert_eq!(upgraded.sources.len(), 3);
    assert_eq!(
        upgraded.timeline[0].previous_value.as_deref(),
        Some("08:15")
    );
    assert_eq!(upgraded.timeline[0].new_value, "08:35");
    let guest = db::story_for(pool, None, "route-24", "en")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(guest.summary.read_revision, None);
    isolated.close().await;
}

async fn seed_first_milestone(pool: &sqlx::PgPool) {
    let steps = migrations::migrator();
    steps.run_to(1, pool).await.unwrap();
    sqlx::raw_sql(
        "INSERT INTO stories(id,topic,title,summary,context,event_at,updated_at,revision,current_value)
         VALUES ('route-24','transport','Route 24','Departure at 08:15','Harbour service',
                 '2026-03-17 08:15Z','2026-03-16 06:30Z',1,'08:15');
         INSERT INTO evidence(id,story_id,source_id,publisher,title,url,published_at,attribution)
         VALUES ('route-24-initial','route-24','harbour-transit','Harbour Transit','Initial',
                 '/api/v1/evidence/route-24-initial','2026-03-16 06:30Z','Fictional'),
                ('route-24-duplicate','route-24','northbank-bulletin','Northbank Bulletin','Confirmation',
                 '/api/v1/evidence/route-24-duplicate','2026-03-16 18:30Z','Fictional');
         INSERT INTO developments(story_id,revision,title,detail,status,new_value,evidence_id,occurred_at)
         VALUES ('route-24',1,'Departure','Departure at 08:15','confirmed','08:15',
                 'route-24-initial','2026-03-16 06:30Z');
         INSERT INTO reads(reader_id,story_id,revision,read_at)
         VALUES ('demo','route-24',1,'2026-03-16 07:00Z');",
    ).execute(pool).await.unwrap();
}

#[tokio::test]
#[ignore = "only run via tests/recovery.mjs in its disposable cluster"]
async fn prepare_backup_snapshot() {
    let value = std::env::var("DATABASE_URL").unwrap();
    let url = reqwest::Url::parse(&value).unwrap();
    assert!(
        url.host_str() == Some("127.0.0.1")
            && url.port() == Some(55440)
            && url.path() == "/m1_rehearsal"
            && url.query().is_none()
    );
    let pool = sqlx::PgPool::connect(&value).await.unwrap();
    let empty: bool =
        sqlx::query_scalar("SELECT NOT EXISTS(SELECT FROM pg_tables WHERE schemaname='public')")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(empty);
    seed_first_milestone(&pool).await;
    pool.close().await;
}
