use super::*;
use crate::{db, ingestion, seed, test_db::Database};
use axum::{
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    routing::post,
    Json, Router,
};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

#[tokio::test]
async fn runtime_dispatch_requires_current_consent_and_projects_only_approved_input() {
    let database = Database::new().await;
    let pool = &database.pool;
    for edition in ["initial", "change"] {
        ingestion::ingest(pool, seed::bulletin(edition).unwrap())
            .await
            .unwrap();
    }
    let calls = Arc::new(AtomicUsize::new(0));
    let app = Router::new()
        .route("/v1/chat/completions", post({
            let calls = calls.clone();
            move |headers: HeaderMap, Json(body): Json<Value>| async move {
                calls.fetch_add(1, Ordering::SeqCst);
                assert!(headers.get("authorization").is_none());
                assert!(headers.get("cookie").is_none());
                assert_eq!(body["max_tokens"], 512);
                assert_eq!(body["response_format"]["type"], "json_schema");
                let data: Value = serde_json::from_str(body["messages"][1]["content"].as_str().unwrap()).unwrap();
                assert_eq!(data["explicit_context"], "Synthetic approved excerpt");
                assert!(data["reporting"][0]["url"].is_null());
                let relevance = if data["language"] == "pt-BR" {
                    "Uma margem maior pode ajudar se seus compromissos dependem de conexões."
                } else {
                    "A larger travel buffer may help if your commitments depend on connecting services."
                };
                let model = body["model"].as_str().unwrap();
                match model {
                    "redirect" => return (StatusCode::TEMPORARY_REDIRECT, [("location", "/trap")]).into_response(),
                    "missing" => return StatusCode::NOT_FOUND.into_response(),
                    "unsupported" => return Json(json!({"choices":[]})).into_response(),
                    _ => {}
                }
                let evidence = if model == "foreign" {
                    json!(["unrelated-source"])
                } else {
                    json!([data["allowed_evidence_ids"][0]])
                };
                let output = json!({"relevance":relevance,"question":null,"evidence_ids":evidence});
                Json(json!({"model":model,"choices":[{"finish_reason":"stop",
                    "message":{"role":"assistant","content":output.to_string()}}]})).into_response()
            }
        }))
        .route("/trap", post(|| async { panic!("redirect must not be followed") }));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let story = db::story_for(pool, None, "route-24", "en")
        .await
        .unwrap()
        .unwrap();
    let model = "fixture-runtime";
    let mut request = super::super::tests::request("Synthetic approved excerpt");
    request.provider = Some(PROVIDER.into());
    request.model = Some(model.into());
    request.endpoint = Some(Runtime::new(port, model).unwrap().endpoint);
    let check = |reader, runtime| analyze(pool, reader, &story, &request, "en", runtime);
    assert!(matches!(
        check(None, Runtime::new(port, model)).await,
        Err(ProviderError::Disabled)
    ));
    assert!(matches!(
        check(Some("reader"), None).await,
        Err(ProviderError::Disabled)
    ));

    let attempt = async |input: &AnalysisRequest| {
        analyze(
            pool,
            Some("reader"),
            &story,
            input,
            "en",
            Runtime::new(port, model),
        )
        .await
    };
    request.consent = false;
    assert!(matches!(
        attempt(&request).await,
        Err(ProviderError::Consent)
    ));
    request.consent = true;
    request.revision = Some(1);
    assert!(matches!(
        attempt(&request).await,
        Err(ProviderError::Conflict)
    ));
    request.revision = Some(story.summary.revision);
    request.endpoint = Some("http://127.0.0.1:1/v1".into());
    assert!(matches!(
        attempt(&request).await,
        Err(ProviderError::Conflict)
    ));
    request.endpoint = Some(Runtime::new(port, model).unwrap().endpoint);
    sqlx::query("UPDATE sources SET allow_ai=false WHERE id='harbour-transit'")
        .execute(pool)
        .await
        .unwrap();
    assert!(matches!(
        attempt(&request).await,
        Err(ProviderError::Policy)
    ));
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    sqlx::query("UPDATE sources SET allow_ai=true WHERE id='harbour-transit'")
        .execute(pool)
        .await
        .unwrap();
    for lang in ["en", "pt-BR"] {
        let response = analyze(
            pool,
            Some("reader"),
            &story,
            &request,
            lang,
            Runtime::new(port, model),
        )
        .await
        .unwrap();
        assert_eq!(response.provider, PROVIDER);
        assert!(response.used_context);
        assert!(response
            .evidence_ids
            .iter()
            .all(|id| story.sources.iter().any(|source| &source.id == id)));
        assert!(response
            .text
            .contains(if lang == "en" { "may" } else { "pode" }));
    }
    let permit = SLOT.try_acquire().unwrap();
    assert!(matches!(
        attempt(&request).await,
        Err(ProviderError::Limited)
    ));
    drop(permit);
    for (model, expected) in [
        ("redirect", ProviderError::Response),
        ("missing", ProviderError::ModelMissing),
        ("unsupported", ProviderError::Response),
        ("foreign", ProviderError::Response),
    ] {
        request.model = Some(model.into());
        assert!(matches!(
            analyze(pool, Some("reader"), &story, &request, "en", Runtime::new(port, model)).await,
            Err(error) if error == expected
        ));
    }
    assert_eq!(calls.load(Ordering::SeqCst), 6);
    server.abort();
    database.close().await;
}
