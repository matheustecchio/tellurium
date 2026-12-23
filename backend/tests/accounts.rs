use axum::{
    body::Body,
    http::{HeaderMap, Request},
    Router,
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::{postgres::PgPoolOptions, PgPool};
use tellurium_backend::{api, db, ingestion, seed};
use tower::ServiceExt;

async fn call(
    app: &Router,
    method: &str,
    path: &str,
    body: Value,
    cookie: Option<&str>,
    client: bool,
) -> (u16, HeaderMap, Value) {
    let mut request = Request::builder()
        .method(method)
        .uri(format!("/api/v1{path}"))
        .header("content-type", "application/json");
    if client {
        request = request.header("X-Tellurium-Client", "1");
    }
    if let Some(cookie) = cookie {
        request = request.header("cookie", cookie);
    }
    let response = app
        .clone()
        .oneshot(request.body(Body::from(body.to_string())).unwrap())
        .await
        .unwrap();
    let status = response.status().as_u16();
    let headers = response.headers().clone();
    assert_eq!(headers["cache-control"], "private, no-store");
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        headers,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}
fn registration(email: &str) -> Value {
    json!({"email":email,"password":"synthetic-only-passphrase","display_name":"Synthetic reader","locale":"en","theme":"system","id":"demo","is_admin":true})
}
fn cookie(headers: &HeaderMap) -> String {
    headers["set-cookie"]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string()
}
async fn setup() -> (PgPool, PgPool, String) {
    let url = std::env::var("DATABASE_URL")
        .expect("DATABASE_URL required for real PostgreSQL integration tests");
    let admin = PgPoolOptions::new().connect(&url).await.unwrap();
    // Fixed prefix and process id only; no identifier or SQL comes from external input.
    let schema = format!("test_accounts_{}", std::process::id());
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
    (pool, admin, schema)
}
async fn second_story(pool: &PgPool) {
    sqlx::query("
        INSERT INTO stories (id,topic,title,summary,context,event_at,updated_at,revision,current_value,title_pt,synthetic)
        VALUES ('climate-case','climate','Synthetic climate observation','A distinct fictional event','Unknown impact',NULL,'2026-03-20T12:00:00Z',1,'observation','Observacao sintetica',true)")
        .execute(pool).await.unwrap();
    sqlx::query("
        INSERT INTO evidence (id,story_id,source_id,publisher,title,url,published_at,attribution)
        VALUES ('climate-evidence','climate-case','civic-desk','Northbank Civic Desk','Synthetic observation','/api/v1/evidence/climate-evidence','2026-03-20T12:00:00Z','Fictional test evidence')")
        .execute(pool).await.unwrap();
    sqlx::query("
        INSERT INTO developments (story_id,revision,title,detail,status,previous_value,new_value,evidence_id,occurred_at)
        VALUES ('climate-case',1,'Observation','Still uncertain','unknown',NULL,'observation','climate-evidence','2026-03-20T12:00:00Z')")
        .execute(pool).await.unwrap();
}
#[tokio::test]
async fn accounts_are_private_revocable_and_isolated() {
    let (pool, admin, schema) = setup().await;
    let app = api::router(pool.clone());
    assert_eq!(
        call(&app, "GET", "/session", Value::Null, None, false)
            .await
            .2,
        json!({"user":null})
    );
    for path in ["/stories/%FF", "/stories?lang=fr", "/topics?lang=fr"] {
        let response = call(&app, "GET", path, Value::Null, None, false).await;
        assert_eq!(response.0, 400);
        assert_eq!(response.2["code"], "invalid_request");
    }
    for body in [
        "{malformed-json",
        "{\"email\":\"only-one-field@example.invalid\"}",
    ] {
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/auth/register")
                    .header("content-type", "application/json")
                    .header("X-Tellurium-Client", "1")
                    .body(Body::from(body))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), 400);
        let value: Value =
            serde_json::from_slice(&response.into_body().collect().await.unwrap().to_bytes())
                .unwrap();
        assert_eq!(
            value,
            json!({"code":"invalid_request","message":"Invalid request"})
        );
    }
    let cross_site = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/logout")
                .header("X-Tellurium-Client", "1")
                .header("sec-fetch-site", "cross-site")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cross_site.status(), 403);
    assert_eq!(
        call(
            &app,
            "POST",
            "/auth/register",
            registration("first@example.invalid"),
            None,
            false
        )
        .await
        .0,
        403
    );
    let mut bad = registration("bad@example.invalid");
    bad["locale"] = json!("invalid");
    assert_eq!(
        call(&app, "POST", "/auth/register", bad, None, true)
            .await
            .0,
        400
    );
    let (status, headers, alice) = call(
        &app,
        "POST",
        "/auth/register",
        registration("Alice@Example.Invalid"),
        None,
        true,
    )
    .await;
    assert_eq!(status, 201);
    assert_eq!(alice["email"], "alice@example.invalid");
    assert_eq!(alice["is_admin"], false);
    assert_ne!(alice["id"], "demo");
    let alice_cookie = cookie(&headers);
    let set_cookie = headers["set-cookie"].to_str().unwrap();
    for flag in ["HttpOnly", "SameSite=Lax", "Path=/", "Max-Age=86400"] {
        assert!(set_cookie.contains(flag));
    }
    let token = alice_cookie.strip_prefix("tellurium_session=").unwrap();
    assert_eq!(token.len(), 43);
    let stored:(String,Vec<u8>)=sqlx::query_as("SELECT a.password_hash,s.token_hash FROM accounts a JOIN sessions s ON s.reader_id=a.id WHERE a.id=$1").bind(alice["id"].as_str().unwrap()).fetch_one(&pool).await.unwrap();
    assert!(stored.0.starts_with("$argon2id$"));
    assert!(!stored.0.contains("synthetic-only-passphrase"));
    assert_eq!(stored.1, Sha256::digest(token.as_bytes()).to_vec());
    assert_eq!(
        call(
            &app,
            "POST",
            "/auth/register",
            registration("alice@example.invalid"),
            None,
            true
        )
        .await
        .0,
        409
    );
    let (status, headers, bob) = call(
        &app,
        "POST",
        "/auth/register",
        registration("bob@example.invalid"),
        None,
        true,
    )
    .await;
    assert_eq!(status, 201);
    let bob_cookie = cookie(&headers);
    assert_ne!(alice_cookie, bob_cookie);
    assert_eq!(
        call(
            &app,
            "GET",
            "/session",
            Value::Null,
            Some(&alice_cookie),
            false
        )
        .await
        .2["user"],
        alice
    );
    let wrong = call(
        &app,
        "POST",
        "/auth/login",
        json!({"email":"alice@example.invalid","password":"incorrect-synthetic-password"}),
        None,
        true,
    )
    .await;
    let unknown = call(
        &app,
        "POST",
        "/auth/login",
        json!({"email":"missing@example.invalid","password":"incorrect-synthetic-password"}),
        None,
        true,
    )
    .await;
    assert_eq!(wrong.0, 401);
    assert_eq!(wrong.2, unknown.2);
    assert_eq!(
        call(
            &app,
            "POST",
            "/auth/login",
            json!({"email":"demo@fixture.invalid","password":"synthetic-only-passphrase"}),
            None,
            true
        )
        .await
        .0,
        401
    );
    let p = json!({"display_name":"Updated reader","locale":"pt-BR","theme":"dark"});
    assert_eq!(
        call(
            &app,
            "PUT",
            "/account",
            p.clone(),
            Some(&alice_cookie),
            true
        )
        .await
        .2["locale"],
        "pt-BR"
    );
    assert_eq!(
        call(
            &app,
            "GET",
            "/session",
            Value::Null,
            Some(&bob_cookie),
            false
        )
        .await
        .2["user"],
        bob
    );
    assert_eq!(
        call(
            &app,
            "PUT",
            "/account",
            json!({"display_name":" ","locale":"en","theme":"dark"}),
            Some(&alice_cookie),
            true
        )
        .await
        .0,
        400
    );
    for (path, body) in [
        ("/account", p),
        ("/stories/route-24/read", json!({"revision":1})),
        ("/stories/route-24/bookmark", json!({"enabled":true})),
        ("/topics/transport/follow", json!({"enabled":true})),
        ("/sources/harbour-transit", json!({"enabled":false})),
    ] {
        assert_eq!(
            call(&app, "PUT", path, body.clone(), None, true).await.0,
            401
        );
        assert_eq!(
            call(&app, "PUT", path, body, Some(&alice_cookie), false)
                .await
                .0,
            403
        );
    }
    for view in ["following", "bookmarks", "history"] {
        assert_eq!(
            call(
                &app,
                "GET",
                &format!("/stories?view={view}"),
                Value::Null,
                None,
                false
            )
            .await
            .0,
            401
        );
    }
    for path in [
        "/stories?limit=101",
        "/stories?limit=0",
        "/stories?offset=-1",
        "/stories?offset=10001",
        "/stories?view=invalid",
        "/stories?lang=fr",
        "/stories?limit=oops",
    ] {
        assert_eq!(
            call(&app, "GET", path, Value::Null, None, false).await.0,
            400
        );
    }
    assert_eq!(
        call(
            &app,
            "GET",
            &format!("/stories?q={}", "x".repeat(121)),
            Value::Null,
            None,
            false
        )
        .await
        .0,
        400
    );
    ingestion::ingest(&pool, seed::bulletin("initial").unwrap())
        .await
        .unwrap();
    db::read(
        &pool,
        "route-24",
        1,
        "2026-03-16T07:00:00Z".parse().unwrap(),
    )
    .await
    .unwrap();
    second_story(&pool).await;
    assert_eq!(
        call(&app, "GET", "/stories/route-24", Value::Null, None, false)
            .await
            .2["read_revision"],
        Value::Null
    );
    assert_eq!(
        call(
            &app,
            "PUT",
            "/topics/transport/follow",
            json!({"enabled":true}),
            Some(&alice_cookie),
            true
        )
        .await
        .0,
        204
    );
    assert_eq!(
        call(
            &app,
            "PUT",
            "/topics/missing/follow",
            json!({"enabled":true}),
            Some(&alice_cookie),
            true
        )
        .await
        .0,
        404
    );
    assert_eq!(
        call(
            &app,
            "GET",
            "/stories",
            Value::Null,
            Some(&alice_cookie),
            false
        )
        .await
        .2["stories"][0]["id"],
        "route-24"
    );
    assert_eq!(
        call(
            &app,
            "GET",
            "/stories?view=latest",
            Value::Null,
            Some(&alice_cookie),
            false
        )
        .await
        .2["stories"][0]["id"],
        "climate-case"
    );
    assert_eq!(
        call(
            &app,
            "GET",
            "/stories?view=following",
            Value::Null,
            Some(&alice_cookie),
            false
        )
        .await
        .2["stories"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        call(
            &app,
            "GET",
            "/stories?view=following",
            Value::Null,
            Some(&bob_cookie),
            false
        )
        .await
        .2["stories"],
        json!([])
    );
    let topics = call(
        &app,
        "GET",
        "/topics?lang=pt-BR",
        Value::Null,
        Some(&alice_cookie),
        false,
    )
    .await
    .2;
    let transport = topics["topics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == "transport")
        .unwrap();
    assert_eq!(transport["name"], "Transporte");
    assert_eq!(transport["followed"], true);
    assert_eq!(
        call(
            &app,
            "GET",
            "/stories?q=Route%2024&topic=transport&limit=1&offset=0",
            Value::Null,
            None,
            false
        )
        .await
        .2["stories"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        call(
            &app,
            "GET",
            "/stories?q=%27%20OR%201%3D1%20--",
            Value::Null,
            None,
            false
        )
        .await
        .2["stories"],
        json!([])
    );
    assert_eq!(
        call(
            &app,
            "GET",
            "/stories?limit=1&offset=1",
            Value::Null,
            None,
            false
        )
        .await
        .2["stories"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        call(
            &app,
            "PUT",
            "/stories/route-24/bookmark",
            json!({"enabled":true}),
            Some(&alice_cookie),
            true
        )
        .await
        .0,
        204
    );
    assert_eq!(
        call(
            &app,
            "PUT",
            "/stories/climate-case/bookmark",
            json!({"enabled":true}),
            Some(&alice_cookie),
            true
        )
        .await
        .0,
        204
    );
    assert_eq!(
        call(
            &app,
            "GET",
            "/stories?view=bookmarks",
            Value::Null,
            Some(&alice_cookie),
            false
        )
        .await
        .2["stories"][0]["id"],
        "climate-case"
    );
    assert_eq!(
        call(
            &app,
            "GET",
            "/stories?view=bookmarks",
            Value::Null,
            Some(&bob_cookie),
            false
        )
        .await
        .2["stories"],
        json!([])
    );
    assert_eq!(
        call(&app, "GET", "/stories/route-24", Value::Null, None, false)
            .await
            .2["bookmarked"],
        false
    );
    assert_eq!(
        call(
            &app,
            "PUT",
            "/stories/route-24/read",
            json!({"revision":1}),
            Some(&alice_cookie),
            true
        )
        .await
        .0,
        204
    );
    ingestion::ingest(&pool, seed::bulletin("duplicate").unwrap())
        .await
        .unwrap();
    assert_eq!(
        call(
            &app,
            "GET",
            "/stories/route-24",
            Value::Null,
            Some(&alice_cookie),
            false
        )
        .await
        .2["unread_count"],
        0
    );
    ingestion::ingest(&pool, seed::bulletin("change").unwrap())
        .await
        .unwrap();
    assert_eq!(
        call(
            &app,
            "GET",
            "/stories/route-24",
            Value::Null,
            Some(&alice_cookie),
            false
        )
        .await
        .2["unread_count"],
        1
    );
    assert_eq!(
        call(
            &app,
            "GET",
            "/stories/route-24",
            Value::Null,
            Some(&bob_cookie),
            false
        )
        .await
        .2["unread_count"],
        0
    );
    assert_eq!(
        call(
            &app,
            "PUT",
            "/stories/route-24/read",
            json!({"revision":3}),
            Some(&alice_cookie),
            true
        )
        .await
        .0,
        400
    );
    assert_eq!(
        call(
            &app,
            "PUT",
            "/stories/route-24/read",
            json!({"revision":2}),
            Some(&alice_cookie),
            true
        )
        .await
        .0,
        204
    );
    let before = call(
        &app,
        "GET",
        "/stories/route-24",
        Value::Null,
        Some(&alice_cookie),
        false,
    )
    .await
    .2;
    assert_eq!(
        call(
            &app,
            "PUT",
            "/stories/route-24/read",
            json!({"revision":1}),
            Some(&alice_cookie),
            true
        )
        .await
        .0,
        204
    );
    assert_eq!(
        call(
            &app,
            "GET",
            "/stories/route-24",
            Value::Null,
            Some(&alice_cookie),
            false
        )
        .await
        .2,
        before
    );
    assert_eq!(
        call(
            &app,
            "PUT",
            "/stories/climate-case/read",
            json!({"revision":1}),
            Some(&alice_cookie),
            true
        )
        .await
        .0,
        204
    );
    assert_eq!(
        call(
            &app,
            "GET",
            "/stories?view=history",
            Value::Null,
            Some(&alice_cookie),
            false
        )
        .await
        .2["stories"][0]["id"],
        "climate-case"
    );
    assert_eq!(
        call(
            &app,
            "PUT",
            "/stories/route-24/read",
            json!({"revision":2}),
            Some(&alice_cookie),
            true
        )
        .await
        .0,
        204
    );
    assert_eq!(
        call(
            &app,
            "GET",
            "/stories?view=history",
            Value::Null,
            Some(&alice_cookie),
            false
        )
        .await
        .2["stories"][0]["id"],
        "route-24"
    );
    assert_eq!(
        call(
            &app,
            "GET",
            "/stories?view=history",
            Value::Null,
            Some(&bob_cookie),
            false
        )
        .await
        .2["stories"],
        json!([])
    );
    // Both sessions can act concurrently without sharing the cursor owner.
    let (alice_read, bob_read) = tokio::join!(
        call(
            &app,
            "PUT",
            "/stories/route-24/read",
            json!({"revision":1}),
            Some(&alice_cookie),
            true
        ),
        call(
            &app,
            "PUT",
            "/stories/route-24/read",
            json!({"revision":1}),
            Some(&bob_cookie),
            true
        )
    );
    assert_eq!(alice_read.0, 204);
    assert_eq!(bob_read.0, 204);
    let (alice_view, bob_view) = tokio::join!(
        call(
            &app,
            "GET",
            "/stories/route-24",
            Value::Null,
            Some(&alice_cookie),
            false
        ),
        call(
            &app,
            "GET",
            "/stories/route-24",
            Value::Null,
            Some(&bob_cookie),
            false
        )
    );
    assert_eq!(alice_view.2["read_revision"], 2);
    assert_eq!(bob_view.2["read_revision"], 1);
    assert_eq!(alice_view.2["unread_count"], 0);
    assert_eq!(bob_view.2["unread_count"], 1);
    sqlx::query("UPDATE stories SET title_pt='Partida local',context_pt='Contexto local' WHERE id='route-24'").execute(&pool).await.unwrap();
    sqlx::query("UPDATE developments SET title_pt='Horario alterado' WHERE story_id='route-24' AND revision=2").execute(&pool).await.unwrap();
    sqlx::query("UPDATE evidence SET title_pt='Aviso local' WHERE id='route-24-change'")
        .execute(&pool)
        .await
        .unwrap();
    let localized = call(
        &app,
        "GET",
        "/stories/route-24?lang=pt-BR",
        Value::Null,
        None,
        false,
    )
    .await
    .2;
    assert_eq!(localized["title"], "Partida local");
    assert_eq!(localized["summary"], "Departure at 08:35");
    assert_eq!(localized["context"], "Contexto local");
    assert_eq!(localized["timeline"][0]["title"], "Horario alterado");
    assert_eq!(localized["timeline"][0]["new_value"], "08:35");
    assert_eq!(
        call(
            &app,
            "GET",
            "/evidence/route-24-change?lang=pt-BR",
            Value::Null,
            None,
            false
        )
        .await
        .2["title"],
        "Aviso local"
    );
    assert_eq!(
        call(
            &app,
            "POST",
            "/stories/route-24/analysis",
            json!({"consent":false}),
            None,
            true
        )
        .await
        .0,
        200
    );
    assert_eq!(
        call(
            &app,
            "POST",
            "/stories/route-24/analysis",
            json!({"consent":true,"revision":1}),
            None,
            true
        )
        .await
        .0,
        409
    );
    assert_eq!(
        call(
            &app,
            "PUT",
            "/sources/harbour-transit",
            json!({"enabled":false}),
            Some(&alice_cookie),
            true
        )
        .await
        .0,
        403
    );
    assert!(
        !db::accounts::promote(&pool, "does-not-exist@example.invalid")
            .await
            .unwrap()
    );
    assert!(!db::accounts::promote(&pool, "demo@fixture.invalid")
        .await
        .unwrap());
    assert!(db::accounts::promote(&pool, "alice@example.invalid")
        .await
        .unwrap());
    assert_eq!(
        call(
            &app,
            "PUT",
            "/sources/harbour-transit",
            json!({"enabled":false}),
            Some(&alice_cookie),
            true
        )
        .await
        .0,
        204
    );
    assert_eq!(
        call(&app, "GET", "/stories/route-24", Value::Null, None, false)
            .await
            .0,
        200
    );
    assert_eq!(
        call(
            &app,
            "PUT",
            "/sources/gdelt",
            json!({"enabled":true}),
            Some(&alice_cookie),
            true
        )
        .await
        .0,
        403
    );
    assert_eq!(
        call(
            &app,
            "PUT",
            "/sources/usgs",
            json!({"enabled":true}),
            Some(&alice_cookie),
            true
        )
        .await
        .0,
        403
    );
    assert_eq!(
        call(
            &app,
            "PUT",
            "/sources/missing",
            json!({"enabled":false}),
            Some(&alice_cookie),
            true
        )
        .await
        .0,
        404
    );
    // Explicit server opt-in permits only the reviewed official source.
    assert!(matches!(
        db::registry::enable(&pool, "usgs", true, true)
            .await
            .unwrap(),
        db::registry::EnableResult::Changed
    ));
    assert!(matches!(
        db::registry::enable(&pool, "usgs", false, false)
            .await
            .unwrap(),
        db::registry::EnableResult::Changed
    ));
    sqlx::query("UPDATE sources SET last_error='untrusted upstream credential diagnostic',failure_count=1 WHERE id='usgs'").execute(&pool).await.unwrap();
    let sources = call(&app, "GET", "/sources", Value::Null, None, false)
        .await
        .2;
    assert_eq!(sources["sources"].as_array().unwrap().len(), 6);
    assert!(!sources.to_string().contains("credential diagnostic"));
    sqlx::query("UPDATE sources SET allow_ai=false WHERE id='harbour-transit'")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        call(
            &app,
            "POST",
            "/stories/route-24/analysis",
            json!({"consent":false}),
            None,
            true
        )
        .await
        .0,
        403
    );
    sqlx::query("UPDATE sources SET allow_display=false,enabled=false WHERE id='harbour-transit'")
        .execute(&pool)
        .await
        .unwrap();
    for path in [
        "/stories/route-24",
        "/evidence/route-24-change",
        "/evidence/route-24-duplicate",
    ] {
        assert_eq!(
            call(&app, "GET", path, Value::Null, Some(&alice_cookie), false)
                .await
                .0,
            404
        );
    }
    assert_eq!(
        call(
            &app,
            "GET",
            "/stories?view=history",
            Value::Null,
            Some(&alice_cookie),
            false
        )
        .await
        .2["stories"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        call(
            &app,
            "PUT",
            "/stories/route-24/read",
            json!({"revision":2}),
            Some(&alice_cookie),
            true
        )
        .await
        .0,
        404
    );
    assert_eq!(
        call(
            &app,
            "PUT",
            "/stories/route-24/bookmark",
            json!({"enabled":true}),
            Some(&alice_cookie),
            true
        )
        .await
        .0,
        404
    );
    assert_eq!(
        call(
            &app,
            "PUT",
            "/stories/climate-case/bookmark",
            json!({"enabled":false}),
            Some(&alice_cookie),
            true
        )
        .await
        .0,
        204
    );
    assert_eq!(
        call(
            &app,
            "GET",
            "/stories?view=bookmarks",
            Value::Null,
            Some(&alice_cookie),
            false
        )
        .await
        .2["stories"],
        json!([])
    );
    assert_eq!(
        call(
            &app,
            "PUT",
            "/topics/transport/follow",
            json!({"enabled":false}),
            Some(&alice_cookie),
            true
        )
        .await
        .0,
        204
    );
    assert_eq!(
        call(
            &app,
            "GET",
            "/stories?view=following",
            Value::Null,
            Some(&alice_cookie),
            false
        )
        .await
        .2["stories"],
        json!([])
    );
    let (status, headers, _) = call(
        &app,
        "POST",
        "/auth/login",
        json!({"email":"alice@example.invalid","password":"synthetic-only-passphrase"}),
        Some(&alice_cookie),
        true,
    )
    .await;
    assert_eq!(status, 200);
    let fresh_cookie = cookie(&headers);
    assert_ne!(fresh_cookie, alice_cookie);
    assert_eq!(
        call(
            &app,
            "GET",
            "/session",
            Value::Null,
            Some(&alice_cookie),
            false
        )
        .await
        .2["user"],
        Value::Null
    );
    assert_eq!(
        call(
            &app,
            "POST",
            "/auth/logout",
            Value::Null,
            Some(&fresh_cookie),
            false
        )
        .await
        .0,
        403
    );
    let (status, headers, _) = call(
        &app,
        "POST",
        "/auth/logout",
        Value::Null,
        Some(&fresh_cookie),
        true,
    )
    .await;
    assert_eq!(status, 204);
    assert!(headers["set-cookie"]
        .to_str()
        .unwrap()
        .contains("Max-Age=0"));
    assert_eq!(
        call(
            &app,
            "GET",
            "/session",
            Value::Null,
            Some(&fresh_cookie),
            false
        )
        .await
        .2["user"],
        Value::Null
    );
    assert_eq!(
        call(
            &app,
            "GET",
            "/session",
            Value::Null,
            Some(&bob_cookie),
            false
        )
        .await
        .2["user"],
        bob
    );
    sqlx::query("UPDATE sessions SET created_at=now()-interval '2 days',expires_at=now()-interval '1 day' WHERE reader_id=$1").bind(bob["id"].as_str().unwrap()).execute(&pool).await.unwrap();
    assert_eq!(
        call(
            &app,
            "GET",
            "/session",
            Value::Null,
            Some(&bob_cookie),
            false
        )
        .await
        .2["user"],
        Value::Null
    );
    assert_eq!(
        call(
            &app,
            "GET",
            "/session",
            Value::Null,
            Some("tellurium_session=bad"),
            false
        )
        .await
        .2["user"],
        Value::Null
    );
    for _ in 0..10 {
        assert_eq!(
            call(
                &app,
                "POST",
                "/auth/login",
                json!({"email":"limit@example.invalid","password":"short"}),
                None,
                true
            )
            .await
            .0,
            400
        );
    }
    let limited = call(
        &app,
        "POST",
        "/auth/login",
        json!({"email":"limit@example.invalid","password":"short"}),
        None,
        true,
    )
    .await;
    assert_eq!(limited.0, 429);
    assert!(limited.1.contains_key("retry-after"));
    pool.close().await;
    sqlx::query(sqlx::AssertSqlSafe(format!("DROP SCHEMA {schema} CASCADE")))
        .execute(&admin)
        .await
        .unwrap();
}
