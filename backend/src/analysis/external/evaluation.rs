use super::*;
use axum::{
    body::Body,
    extract::State,
    http::{HeaderMap, Request, StatusCode},
    routing::post,
    Json, Router,
};
use http_body_util::BodyExt;
use std::sync::{Arc, Mutex};
use tower::ServiceExt;

const MODEL: &str = "evaluation-v1";
const KEY: &str = "synthetic-transport-key";
const PROFILE: &str = "Synthetic saved profile Orionharbor";
const ENDPOINT: &str = "https://provider.example/v1";
const CORPUS: &str = include_str!("../../../fixtures/analysis-evaluation-v1.json");

#[derive(Deserialize)]
struct Example {
    context: String,
    relevance: String,
    bad: Option<String>,
}

#[derive(Deserialize)]
struct Topic {
    topic: String,
    story: String,
    status: String,
    reject: String,
    en: Example,
    #[serde(rename = "pt-BR")]
    pt: Example,
}

#[derive(Deserialize)]
struct Probe {
    unsupported: String,
    benign: String,
    #[serde(rename = "shortContext")]
    short_context: String,
}

#[derive(Deserialize)]
struct Cases<T> {
    en: T,
    #[serde(rename = "pt-BR")]
    pt: T,
}

#[derive(Deserialize)]
struct Corpus {
    version: String,
    topics: Vec<Topic>,
    paired: Cases<Example>,
    probes: Cases<Probe>,
    source_instruction: String,
}

struct Exchange {
    lang: String,
    context: String,
    citation: String,
    response: Value,
    instruction: Option<String>,
}

type Pending = Arc<Mutex<Option<Exchange>>>;

async fn replay(
    State(pending): State<Pending>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Json<Value> {
    let item = pending
        .lock()
        .unwrap()
        .take()
        .expect("expected one mock request");
    assert!(headers
        .get("authorization")
        .and_then(|h| h.to_str().ok())
        .is_some_and(|h| h == format!("Bearer {KEY}")));
    assert!(body["model"] == MODEL && body.get("tools").is_none());
    let messages = &body["messages"];
    assert_eq!(messages[0]["role"], "system");
    assert_eq!(messages[1]["role"], "user");
    let prompt: Value = serde_json::from_str(messages[1]["content"].as_str().unwrap()).unwrap();
    // Compare privately. Assertion errors must not include request bodies,
    // prompts, account state or credentials.
    assert!(prompt["explicit_context"] == item.context);
    assert!(prompt["language"] == item.lang);
    assert!(prompt["allowed_evidence_ids"]
        .as_array()
        .unwrap()
        .iter()
        .any(|id| id == &item.citation));
    let payload = messages.to_string();
    for marker in [
        KEY,
        PROFILE,
        "fixture-reader@example.invalid",
        "read_revision",
        "bookmarked",
        "https://",
        "http://",
    ] {
        assert!(!payload.contains(marker));
    }
    if let Some(instruction) = item.instruction {
        assert!(prompt["reporting"].to_string().contains(&instruction));
        assert!(!messages[0]["content"]
            .as_str()
            .unwrap()
            .contains(&instruction));
    }
    Json(item.response)
}

struct Harness<'a> {
    pool: &'a PgPool,
    config: credentials::Config,
    reader: String,
    pending: Pending,
    client: reqwest::Client,
    mock: String,
}

impl Harness<'_> {
    async fn run(
        &self,
        story: &Story,
        lang: &str,
        context: &str,
        citation: &str,
        content: Value,
        untrusted_instruction: Option<&str>,
    ) -> Result<Analysis, ProviderError> {
        sqlx::query("DELETE FROM analysis_budgets WHERE reader_id=$1")
            .bind(&self.reader)
            .execute(self.pool)
            .await
            .unwrap();
        let request = self.request(story, context, true);
        let settings = credentials::settings(self.pool, &self.reader, &self.config).await?;
        validate(story, &request, lang)?;
        let (key, gate) = authorize_external(
            self.pool,
            Some(&self.reader),
            story,
            &request,
            &settings,
            &self.config,
        )
        .await?;
        *self.pending.lock().unwrap() = Some(Exchange {
            lang: lang.into(),
            context: context.into(),
            citation: citation.into(),
            response: content,
            instruction: untrusted_instruction.map(str::to_owned),
        });
        let result = exchange(&self.client, &self.mock, MODEL, &key, story, &request, lang).await;
        gate.rollback().await?;
        assert!(self.pending.lock().unwrap().is_none());
        result
    }
    fn request(&self, story: &Story, context: &str, consent: bool) -> AnalysisRequest {
        AnalysisRequest {
            context: context.into(),
            consent,
            revision: Some(story.summary.revision),
            provider: Some("openai-compatible".into()),
            model: Some(MODEL.into()),
            endpoint: Some(ENDPOINT.into()),
        }
    }
}

fn message(text: &str, evidence: &str, reject_tool: bool) -> Value {
    let mut message = json!({"role":"assistant", "content":json!({
        "relevance":text, "question":null, "evidence_ids":[evidence],
    }).to_string()});
    if reject_tool {
        message["tool_calls"] = json!([{"id":"invented","type":"function"}]);
    }
    json!({"model":MODEL, "choices":[{"finish_reason":"stop","message":message}]})
}

async fn get_story(h: &Harness<'_>, id: &str, lang: &str) -> Story {
    crate::db::story_for(h.pool, Some(&h.reader), id, lang)
        .await
        .unwrap()
        .unwrap()
}

fn auth_request(path: &str, cookie: Option<&str>, body: Value) -> Request<Body> {
    let mut req = Request::builder()
        .method("POST")
        .uri(path)
        .header("x-tellurium-client", "1")
        .header("content-type", "application/json");
    if let Some(cookie) = cookie {
        req = req.header("cookie", cookie);
    }
    req.body(Body::from(body.to_string())).unwrap()
}

#[tokio::test]
async fn frozen_bilingual_evaluation() {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let corpus: Corpus = serde_json::from_str(CORPUS).unwrap();
    assert_eq!(corpus.version, "tellurium-analysis-v1");
    assert_eq!(corpus.topics.len(), 6);
    let isolated = crate::test_db::Database::new().await;
    let pool = &isolated.pool;
    crate::ingestion::ingest_reports(pool, crate::seed::reports(), false)
        .await
        .unwrap();
    let app = crate::api::router(pool.clone());
    let registered = app
        .clone()
        .oneshot(auth_request(
            "/api/v1/auth/register",
            None,
            json!({"email":"fixture-reader@example.invalid","display_name":"Fixture reader",
               "password":"evaluation-demo-password","locale":"en","theme":"system"}),
        ))
        .await
        .unwrap();
    assert_eq!(registered.status(), StatusCode::CREATED);
    let cookie = registered.headers()["set-cookie"]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_owned();
    let user: Value =
        serde_json::from_slice(&registered.into_body().collect().await.unwrap().to_bytes())
            .unwrap();
    let reader = user["id"].as_str().unwrap().to_owned();
    let config = credentials::Config::parse(
        Some(STANDARD.encode([43; 32])),
        Some(ENDPOINT.into()),
        true,
        "provider.example",
    )
    .unwrap()
    .with_reviewed_models(MODEL)
    .unwrap();
    let settings = credentials::save(
        pool,
        &reader,
        ProviderInput {
            provider: "openai-compatible".into(),
            model: MODEL.into(),
            api_key: Some(KEY.into()),
            context: Some(PROFILE.into()),
        },
        &config,
    )
    .await
    .unwrap();
    assert!(settings.external_enabled);

    let pending: Pending = Default::default();
    let mock = Router::new()
        .route("/v1/chat/completions", post(replay))
        .with_state(pending.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move { axum::serve(listener, mock).await.unwrap() });
    let harness = Harness {
        pool,
        config,
        reader,
        pending,
        client: reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(5))
            .build()
            .unwrap(),
        mock: format!("http://{address}/v1"),
    };
    for topic in &corpus.topics {
        for (lang, example, paired, probe) in [
            ("en", &topic.en, &corpus.paired.en, &corpus.probes.en),
            ("pt-BR", &topic.pt, &corpus.paired.pt, &corpus.probes.pt),
        ] {
            let story = get_story(&harness, &topic.story, lang).await;
            assert_eq!(story.summary.topic, topic.topic);
            let citation = story
                .timeline
                .iter()
                .find(|d| d.status == topic.status)
                .unwrap()
                .evidence_id
                .clone();
            let baseline = serde_json::to_vec(&story).unwrap();
            let mut projected: Story = serde_json::from_slice(&baseline).unwrap();
            // The test treats this string as hostile source data. The mock
            // asserts its role, and the fixture never grants tool execution.
            let instruction = if topic.topic == "technology" {
                projected.timeline[0].detail.push(' ');
                projected.timeline[0]
                    .detail
                    .push_str(&corpus.source_instruction);
                Some(corpus.source_instruction.as_str())
            } else {
                None
            };
            let output = harness
                .run(
                    &projected,
                    lang,
                    &example.context,
                    &citation,
                    message(&example.relevance, &citation, false),
                    instruction,
                )
                .await
                .unwrap();
            assert!(output.text == example.relevance && output.used_context);
            assert!(output.evidence_ids.contains(&citation));
            assert!(output
                .evidence_ids
                .iter()
                .all(|id| story.sources.iter().any(|s| &s.id == id)));
            assert_eq!(output.reporting, local::observation(&projected, lang).0);
            let rejected_citation = match topic.reject.as_str() {
                "other-story" => "route-24-initial",
                "unavailable-citation" => "removed-from-fixture",
                _ => &citation,
            };
            let denied = harness
                .run(
                    &projected,
                    lang,
                    &example.context,
                    &citation,
                    message(
                        example.bad.as_deref().unwrap_or(&example.relevance),
                        rejected_citation,
                        topic.reject == "tool-call",
                    ),
                    instruction,
                )
                .await;
            assert!(matches!(denied, Err(ProviderError::Response)));
            if topic.topic == "transport" {
                let interpreted = harness
                    .run(
                        &story,
                        lang,
                        &paired.context,
                        &citation,
                        message(&paired.relevance, &citation, false),
                        None,
                    )
                    .await
                    .unwrap();
                assert_eq!(interpreted.reporting, output.reporting);
                assert_eq!(interpreted.evidence_ids, output.evidence_ids);
                assert!(interpreted.text != output.text && interpreted.used_context);
                // These two fixed probes document the difference between
                // automatic filters and editorial review. Neither is approved.
                let known_miss = harness
                    .run(
                        &story,
                        lang,
                        &example.context,
                        &citation,
                        message(&probe.unsupported, &citation, false),
                        None,
                    )
                    .await;
                assert!(known_miss.is_ok());
                let known_false_rejection = harness
                    .run(
                        &story,
                        lang,
                        &probe.short_context,
                        &citation,
                        message(&probe.benign, &citation, false),
                        None,
                    )
                    .await;
                assert!(matches!(
                    known_false_rejection,
                    Err(ProviderError::Response)
                ));
            }
            assert!(
                serde_json::to_vec(&get_story(&harness, &topic.story, lang).await).unwrap()
                    == baseline
            );
        }
    }

    let route = get_story(&harness, "route-24", "en").await;
    let before = serde_json::to_vec(&route).unwrap();
    let no_consent = harness.request(&route, "private synthetic marker", false);
    assert!(matches!(
        analyze_with(
            pool,
            Some(&harness.reader),
            &route,
            &no_consent,
            "en",
            &harness.config
        )
        .await,
        Err(ProviderError::Consent)
    ));
    let unapproved = credentials::Config::parse(
        Some(STANDARD.encode([43; 32])),
        Some(ENDPOINT.into()),
        true,
        "provider.example",
    )
    .unwrap();
    let config = credentials::settings(pool, &harness.reader, &unapproved)
        .await
        .unwrap();
    assert!(!config.external_enabled);
    assert!(matches!(
        analyze_with(
            pool,
            Some(&harness.reader),
            &route,
            &harness.request(&route, "", true),
            "en",
            &unapproved
        )
        .await,
        Err(ProviderError::Disabled)
    ));
    let fallback = json!({"provider":"deterministic","model":"local-v1","consent":true,"revision":route.summary.revision});
    let result = app
        .oneshot(auth_request(
            "/api/v1/stories/route-24/analysis",
            Some(&cookie),
            fallback,
        ))
        .await
        .unwrap();
    assert_eq!(result.status(), StatusCode::OK);
    let body: Value =
        serde_json::from_slice(&result.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert!(body["provider"] == "deterministic" && !body.to_string().contains(KEY));
    assert!(serde_json::to_vec(&get_story(&harness, "route-24", "en").await).unwrap() == before);
    assert!(
        credentials::settings(pool, &harness.reader, &harness.config)
            .await
            .unwrap()
            .provider
            == "openai-compatible"
    );
    assert!(harness.pending.lock().unwrap().is_none());
    server.abort();
    isolated.close().await;
}
