use axum::{body::Body, http::Request, Router};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use sqlx::postgres::PgPoolOptions;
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
    let url = std::env::var("DATABASE_URL")
        .expect("DATABASE_URL required: PostgreSQL integration tests must run");
    let admin = PgPoolOptions::new().connect(&url).await.unwrap();
    // Schema names contain only a fixed prefix and the numeric process ID, never user input.
    let schema = format!("test_m1_{}", std::process::id());
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA {schema}")))
        .execute(&admin)
        .await
        .unwrap();
    let search = format!("SET search_path TO {schema}");
    let pool = PgPoolOptions::new()
        .max_connections(6)
        .after_connect(move |conn, _| {
            let search = search.clone();
            Box::pin(async move {
                sqlx::query(sqlx::AssertSqlSafe(search))
                    .execute(conn)
                    .await?;
                Ok(())
            })
        })
        .connect(&url)
        .await
        .unwrap();
    sqlx::migrate!().run(&pool).await.unwrap();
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
        "2026-03-16T07:00:00Z".parse().unwrap(),
    )
    .await
    .unwrap();
    db::read_for(
        &pool,
        user["id"].as_str().unwrap(),
        "route-24",
        1,
        "2026-03-16T07:00:00Z".parse().unwrap(),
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
    sqlx::query(sqlx::AssertSqlSafe(format!("DROP SCHEMA {schema} CASCADE")))
        .execute(&admin)
        .await
        .unwrap();
}
