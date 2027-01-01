use super::*;
use axum::{body::Body, http::Request};
use http_body_util::BodyExt;
use tower::ServiceExt;

/// The pool never connects, so these tests need no database.
fn app() -> axum::Router {
    crate::api::router(
        sqlx_postgres::PgPoolOptions::new()
            .acquire_timeout(std::time::Duration::from_millis(50))
            .connect_lazy("postgresql://reader@127.0.0.1:1/none")
            .unwrap(),
    )
}

async fn send(method: &str, headers: &[(&str, &str)], body: String) -> (StatusCode, Value) {
    let mut request = Request::builder().method(method).uri(PATH);
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let response = app()
        .oneshot(request.body(Body::from(body)).unwrap())
        .await
        .unwrap();
    let status = response.status();
    assert_eq!(response.headers()["cache-control"], "private, no-store");
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let value = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap()
    };
    (status, value)
}

async fn legacy(message: Value) -> (StatusCode, Value) {
    send(
        "POST",
        &[("mcp-protocol-version", "2025-06-18")],
        message.to_string(),
    )
    .await
}

fn current(method: &str, mut params: Value) -> String {
    params["_meta"] = json!({META_VERSION:VERSION,META_CAPABILITIES:{}});
    json!({"jsonrpc":"2.0","id":"a","method":method,"params":params}).to_string()
}

#[tokio::test]
async fn current_clients_discover_and_list_tools_without_a_handshake() {
    let headers = |method| [("mcp-protocol-version", VERSION), ("mcp-method", method)];
    let (status, value) = send(
        "POST",
        &headers("server/discover"),
        current("server/discover", json!({})),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(value["id"], "a");
    assert_eq!(
        value["result"]["supportedVersions"],
        json!(SUPPORTED_VERSIONS)
    );
    assert_eq!(value["result"]["resultType"], "complete");
    assert_eq!(
        value["result"]["_meta"]["io.modelcontextprotocol/serverInfo"]["name"],
        "tellurium"
    );
    let (_, value) = send(
        "POST",
        &headers("tools/list"),
        current("tools/list", json!({})),
    )
    .await;
    assert_eq!(value["result"]["cacheScope"], "public");
    let tools = value["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 2);
    for tool in tools {
        assert_eq!(tool["annotations"]["readOnlyHint"], true);
        assert_eq!(tool["inputSchema"]["additionalProperties"], false);
    }
    let (status, value) = send(
        "POST",
        &headers("resources/list"),
        current("resources/list", json!({})),
    )
    .await;
    assert_eq!(
        (status.as_u16(), &value["error"]["code"]),
        (404, &json!(-32601))
    );
}

#[tokio::test]
async fn current_requests_reject_missing_metadata_mismatches_and_other_versions() {
    let call = current(
        "tools/call",
        json!({"name":"get_story","arguments":{"number":1}}),
    );
    let version = ("mcp-protocol-version", VERSION);
    let method = ("mcp-method", "tools/call");
    let old = call.replace(VERSION, "1900-01-01");
    let plain = json!({"jsonrpc":"2.0","id":1,"method":"tools/list"}).to_string();
    for (headers, body, code) in [
        (vec![version], plain, -32602),
        (
            vec![method, ("mcp-name", "get_story")],
            call.clone(),
            -32020,
        ),
        (
            vec![version, ("mcp-name", "get_story")],
            call.clone(),
            -32020,
        ),
        (vec![version, method], call.clone(), -32020),
        (
            vec![version, method, ("mcp-name", "list_stories")],
            call.clone(),
            -32020,
        ),
        (
            vec![
                ("mcp-protocol-version", "1900-01-01"),
                method,
                ("mcp-name", "get_story"),
            ],
            old,
            -32022,
        ),
    ] {
        let (status, value) = send("POST", &headers, body).await;
        assert_eq!(status, 400);
        assert_eq!(value["error"]["code"], code);
        if code == -32022 {
            assert_eq!(
                value["error"]["data"]["supported"],
                json!(SUPPORTED_VERSIONS)
            );
        }
    }
}

#[tokio::test]
async fn earlier_clients_negotiate_a_handshake_version() {
    for (requested, answered) in [
        ("2025-06-18", "2025-06-18"),
        ("2025-11-25", "2025-11-25"),
        ("2024-11-05", "2025-11-25"),
    ] {
        let (status, value) = send(
            "POST",
            &[],
            json!({"jsonrpc":"2.0","id":0,"method":"initialize",
                "params":{"protocolVersion":requested,"capabilities":{}}})
            .to_string(),
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(value["result"]["protocolVersion"], answered);
        assert!(value["result"].get("resultType").is_none());
    }
    let (status, value) =
        legacy(json!({"jsonrpc":"2.0","method":"notifications/initialized"})).await;
    assert_eq!((status.as_u16(), value), (202, Value::Null));
    let (_, value) = legacy(json!({"jsonrpc":"2.0","id":2,"method":"ping"})).await;
    assert_eq!(value["result"], json!({}));
    let (_, value) = legacy(json!({"jsonrpc":"2.0","id":3,"method":"tools/list"})).await;
    assert_eq!(value["result"]["tools"][0]["name"], "get_story");
    let (status, _) = send(
        "POST",
        &[("mcp-protocol-version", "2020-01-01")],
        json!({"jsonrpc":"2.0","id":3,"method":"tools/list"}).to_string(),
    )
    .await;
    assert_eq!(status, 400);
    let (status, value) = send(
        "POST",
        &[],
        json!({"jsonrpc":"2.0","id":3,"method":"tools/list"}).to_string(),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(value["error"]["code"], -32020);
}

#[tokio::test]
async fn malformed_messages_and_web_pages_are_rejected() {
    for (body, code) in [
        ("{", -32700),
        ("[]", -32600),
        (r#"{"jsonrpc":"2.0","id":null,"method":"ping"}"#, -32600),
        (r#"{"id":1,"method":"ping"}"#, -32600),
        (
            r#"{"jsonrpc":"2.0","id":1,"method":"ping","params":[]}"#,
            -32600,
        ),
    ] {
        let (status, value) = send("POST", &[], body.into()).await;
        assert_eq!(status, 400);
        assert_eq!(value["error"]["code"], code, "{body}");
    }
    let ping = json!({"jsonrpc":"2.0","id":1,"method":"ping"}).to_string();
    for origin in ["https://example.com", "http://127.0.0.1:4173", "null"] {
        let (status, value) = send("POST", &[("origin", origin)], ping.clone()).await;
        assert_eq!(status, 403);
        assert_eq!(value["code"], "origin_not_allowed");
    }
    for method in ["GET", "DELETE", "PUT"] {
        assert_eq!(send(method, &[], ping.clone()).await.0, 405);
    }
    assert_eq!(send("POST", &[], "x".repeat(17 * 1024)).await.0, 413);
}

#[tokio::test]
async fn tool_arguments_are_checked_before_any_query() {
    let call = |name: &str, arguments: Value| {
        legacy(json!({"jsonrpc":"2.0","id":1,"method":"tools/call",
            "params":{"name":name,"arguments":arguments}}))
    };
    let (_, value) = call("delete_story", json!({})).await;
    assert_eq!(value["error"]["code"], -32602);
    for (name, arguments) in [
        ("get_story", json!({})),
        ("get_story", json!({"number":0})),
        ("get_story", json!({"number":"1"})),
        ("get_story", json!({"number":1.5})),
        ("get_story", json!({"number":1,"language":"fr"})),
        ("get_story", json!({"number":1,"reader":"demo"})),
        ("list_stories", json!({"topic":"other"})),
        ("list_stories", json!({"query":"x".repeat(121)})),
    ] {
        let (status, value) = call(name, arguments).await;
        assert_eq!(status, 200);
        assert_eq!(value["result"]["isError"], true);
        let text = value["result"]["content"][0]["text"].as_str().unwrap();
        assert!(!text.contains("unavailable"), "{text}");
    }
    // A database failure stays generic.
    let (_, value) = call("get_story", json!({"number":1})).await;
    assert_eq!(value["result"]["isError"], true);
    assert_eq!(
        value["result"]["content"][0]["text"],
        "Tellurium is temporarily unavailable. Try again later."
    );
}

#[test]
fn a_story_is_rendered_with_its_article_unknowns_and_credits() {
    let mut story: crate::dto::Story = serde_json::from_value(json!({
        "id":"rate","number":7,"topic":"economy","title":"Rate holds","summary":"The rate held.",
        "updated_at":"2026-12-02T11:00:00Z","event_at":"2026-12-01T10:15:00Z","revision":2,"unread_count":0,
        "source_count":1,"read_revision":null,"bookmarked":false,"read_at":null,"synthetic":false,
        "ai_allowed":false,"latest_status":"confirmed","context":"Seasonally adjusted.",
        "article":{"points":["It held."],"unknowns":["The cause."],
            "sections":[{"heading":"Same rate","paragraphs":["No change."],"sources":["own"]}],
            "table":{"columns":["Now"],"rows":[["A | B","4.7%"]],"source":"own"}},
        "timeline":[{"revision":2,"title":"November","detail":"Fewer people.","status":"confirmed",
            "previous_value":"142,600","new_value":"140,000","evidence_id":"own",
            "occurred_at":"2026-12-02T11:00:00Z"}],
        "sources":[{"id":"own","publisher":"Statistics Office","title":"Monthly rate",
            "url":"https://example.com/rate","published_at":"2026-12-02T11:00:00Z",
            "attribution":"Statistics Office","license_url":"https://example.com/licence","observation":null}]
    }))
    .unwrap();
    let text = render::story(&story);
    for part in [
        "# Story #7: Rate holds",
        "Type: real reporting · Topic: economy · Updated: 2026-12-02T11:00:00Z · Status: confirmed",
        "Event time: 2026-12-01T10:15:00Z",
        "## Key points\n- It held.",
        "## Same rate\nNo change.\nSource: Statistics Office",
        "|  | Now |\n| --- | --- |\n| A \\| B | 4.7% |\nSource: Statistics Office",
        "## Context\nSeasonally adjusted.\n\n## Still unknown\n- The cause.",
        "- 2026-12-02T11:00:00Z · confirmed · November. Fewer people. (142,600 → 140,000) [Statistics Office]",
        "\"Monthly rate\", 2026-12-02T11:00:00Z",
        "https://example.com/rate · Statistics Office · Licence: https://example.com/licence",
    ] {
        assert!(text.contains(part), "missing {part:?} in\n{text}");
    }
    assert!(text.ends_with("mention what is still unknown."));
    assert_eq!(
        render::list(std::slice::from_ref(&story.summary)),
        "#7 · Rate holds · economy · 2026-12-02T11:00:00Z · real reporting"
    );
    story.summary.synthetic = true;
    story.summary.date_only = true;
    story.summary.event_at = Some(time::macros::datetime!(2026-12-01 00:00 UTC));
    story.article = None;
    story.sources[0].date_only = true;
    story.sources[0].reported_event_at = story.summary.event_at;
    story.sources[0].event_timing = "date-only".into();
    story.sources[0].url = "/api/v1/evidence/own".into();
    let text = render::story(&story);
    assert!(text.contains("FICTIONAL demonstration story, not real news"));
    assert!(!text.contains("Still unknown") && !text.contains("/api/v1/"));
    assert!(text.contains("Event date: 2026-12-01\n"));
    assert!(text.contains("Reported event: 2026-12-01 (date-only)"));
    assert!(text.contains("2026-12-02 · confirmed"));
    assert!(!text.contains("T00:00:00Z") && !text.contains("T11:00:00Z"));
    assert_eq!(render::list(&[]), "No stories found.");
}
