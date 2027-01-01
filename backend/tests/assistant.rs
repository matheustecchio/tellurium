//! Public story numbers, structured articles and the read-only assistant endpoint.
mod support;
use axum::{body::Body, http::Request, Router};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tellurium_backend::{
    api, db,
    ingestion::{self, Report},
    migrations, seed,
};
use tower::ServiceExt;

async fn ask(app: &Router, name: &str, arguments: Value) -> (bool, String) {
    let message = json!({"jsonrpc":"2.0","id":1,"method":"tools/call",
        "params":{"name":name,"arguments":arguments}});
    // An assistant sends no application header. A stray cookie changes nothing.
    let response = app
        .clone()
        .oneshot(
            Request::post("/api/v1/mcp")
                .header("content-type", "application/json")
                .header("cookie", "tellurium_session=unused")
                .body(Body::from(message.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let value: Value = serde_json::from_slice(&body).unwrap();
    (
        value["result"]["isError"].as_bool().unwrap(),
        value["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .to_owned(),
    )
}

fn market() -> Vec<Report> {
    seed::reports()
        .into_iter()
        .filter(|report| report.story == "market-repair")
        .collect()
}

#[tokio::test]
async fn an_upgrade_numbers_existing_stories_and_never_reuses_a_number() {
    let database = support::Database::empty().await;
    let pool = &database.pool;
    let steps = migrations::migrator();
    steps.run_to(18, pool).await.unwrap();
    // The newest story sorts first by identifier, so the order has to come from its evidence.
    for (id, published) in [
        ("a-newest", "2026-03-03"),
        ("b-oldest", "2026-03-01"),
        ("c-middle", "2026-03-02"),
    ] {
        sqlx::query(
            "INSERT INTO stories(id,topic,title,summary,context,updated_at,revision,current_value)
             VALUES ($1,'transport','Title','Summary','Context',$2::text::timestamptz,1,'Value')",
        )
        .bind(id)
        .bind(published)
        .execute(pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO evidence(id,story_id,source_id,publisher,title,url,published_at,attribution)
             VALUES ($1 || '-1',$1,'harbour-transit','Harbour Transit','Title',
                     '/api/v1/evidence/' || $1 || '-1',$2::text::timestamptz,'Fictional')",
        )
        .bind(id)
        .bind(published)
        .execute(pool)
        .await
        .unwrap();
    }
    steps.run(pool).await.unwrap();
    let numbers: Vec<(String, i32)> =
        sqlx::query_as("SELECT id, number FROM visible_stories ORDER BY number")
            .fetch_all(pool)
            .await
            .unwrap();
    assert_eq!(
        numbers,
        [
            ("b-oldest".to_owned(), 1),
            ("c-middle".to_owned(), 2),
            ("a-newest".to_owned(), 3)
        ]
    );
    sqlx::query("DELETE FROM stories WHERE id='a-newest'")
        .execute(pool)
        .await
        .unwrap();
    ingestion::ingest(pool, seed::bulletin("initial").unwrap())
        .await
        .unwrap();
    let route = db::story(pool, "route-24").await.unwrap().unwrap();
    assert_eq!(route.summary.number, 4);
    assert_eq!(db::story_id(pool, 3).await.unwrap(), None);
    // The upgrade also removes everything the in-app analysis stored.
    let leftovers: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM (VALUES (to_regclass('provider_settings')),
                (to_regclass('analysis_budgets')),(to_regclass('story_model_access'))) names(name)
         WHERE name IS NOT NULL",
    )
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(leftovers, 0);
    database.close().await;
}

#[tokio::test]
async fn an_article_follows_the_current_revision_and_cites_only_its_story() {
    let database = support::Database::new().await;
    let pool = &database.pool;
    let reports = market();
    let latest = reports
        .iter()
        .find(|report| report.article.is_some())
        .unwrap()
        .clone();
    let mut foreign = latest.clone();
    let articles = foreign.article.as_mut().unwrap();
    for article in [&mut articles.en, &mut articles.pt] {
        article.sections[0].sources = vec!["route-24-initial".into()];
    }
    ingestion::ingest(pool, seed::bulletin("initial").unwrap())
        .await
        .unwrap();
    let mut rejected = reports.clone();
    rejected.retain(|report| report.id != latest.id);
    rejected.push(foreign);
    assert!(ingestion::ingest_reports(pool, rejected, false)
        .await
        .is_err());
    assert!(db::story(pool, "market-repair").await.unwrap().is_none());

    ingestion::ingest_reports(pool, reports, false)
        .await
        .unwrap();
    let story = db::story(pool, "market-repair").await.unwrap().unwrap();
    let article = story.article.unwrap();
    assert_eq!(article, latest.article.as_ref().unwrap().en);
    for id in article.sections.iter().flat_map(|part| &part.sources) {
        assert!(story.sources.iter().any(|source| &source.id == id));
    }
    let translated = db::story_for(pool, None, "market-repair", "pt-BR")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(translated.article, latest.article.clone().map(|a| a.pt));

    // Repeated coverage keeps the article. A new fact without one removes the old text.
    let mut repeated = latest.clone();
    repeated.id = "market-repeat".into();
    repeated.url = "/api/v1/evidence/market-repeat".into();
    repeated.published += time::Duration::hours(1);
    repeated.article = None;
    let mut changed = repeated.clone();
    ingestion::ingest_reports(pool, vec![repeated], false)
        .await
        .unwrap();
    let story = db::story(pool, "market-repair").await.unwrap().unwrap();
    assert!(story.article.is_some());
    let revision = story.summary.revision;
    changed.id = "market-change".into();
    changed.url = "/api/v1/evidence/market-change".into();
    changed.published += time::Duration::hours(1);
    changed.value = "Tool library closed".into();
    ingestion::ingest_reports(pool, vec![changed], false)
        .await
        .unwrap();
    let story = db::story(pool, "market-repair").await.unwrap().unwrap();
    assert_eq!(story.summary.revision, revision + 1);
    assert!(story.article.is_none());
    database.close().await;
}

#[tokio::test]
async fn an_assistant_reads_visible_stories_and_leaves_no_trace() {
    let database = support::Database::new().await;
    let pool = &database.pool;
    let app = api::router(pool.clone());
    ingestion::ingest_reports(pool, seed::reports(), false)
        .await
        .unwrap();
    let number = |story: &'static str| async move {
        db::story(pool, story)
            .await
            .unwrap()
            .unwrap()
            .summary
            .number
    };
    let market = number("market-repair").await;
    let (failed, text) = ask(
        &app,
        "get_story",
        json!({"number":market,"language":"pt-BR"}),
    )
    .await;
    assert!(!failed);
    assert!(text.starts_with(&format!("# Story #{market}: ")));
    for part in [
        "FICTIONAL",
        "## De oito para dez bancas",
        "| Bancas confirmadas | 8 | 10 |",
        "## Still unknown",
        "Northbank Bulletin",
    ] {
        assert!(text.contains(part), "missing {part:?} in\n{text}");
    }
    let (_, list) = ask(&app, "list_stories", json!({"topic":"economy"})).await;
    assert_eq!(list.lines().count(), 1);
    assert!(list.starts_with(&format!("#{market} · ")));
    let (_, list) = ask(&app, "list_stories", json!({"query":"no such words"})).await;
    assert_eq!(list, "No stories found.");
    assert!(ask(&app, "get_story", json!({"number":9999})).await.0);

    // The model grant covers processing by Tellurium. It does not limit what a
    // reader asks their own assistant to read.
    sqlx::query("UPDATE sources SET allow_ai=false")
        .execute(pool)
        .await
        .unwrap();
    assert!(!ask(&app, "get_story", json!({"number":market})).await.0);
    let states: i64 = sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM reads)+(SELECT count(*) FROM bookmarks)
              +(SELECT count(*) FROM sessions)",
    )
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(states, 0);

    // Withdrawn display permission hides the story here as it does everywhere else.
    sqlx::query("UPDATE sources SET allow_display=false,allow_ai=false,enabled=false")
        .execute(pool)
        .await
        .unwrap();
    assert!(ask(&app, "get_story", json!({"number":market})).await.0);
    assert_eq!(
        ask(&app, "list_stories", json!({})).await.1,
        "No stories found."
    );
    database.close().await;
}

#[test]
fn a_reviewed_brief_can_carry_an_article_that_cites_its_own_publication() {
    let article = |heading: &str| {
        json!({"points":["One fact"],"unknowns":[],
            "sections":[{"heading":heading,"paragraphs":["Original text."]}]})
    };
    let mut brief = json!({
        "source":"cso-ireland","story":"fictional-statistic","topic":"economy",
        "title":["Title","Título"],"summary":["Summary","Resumo"],"context":["Context","Contexto"],
        "development":["Value","Valor"],"byline":"Synthetic Desk","status":"confirmed",
        "url":"https://www.cso.ie/en/releasesandpublications/ep/p-fic/fictional/",
        "published":"2026-03-19T11:00:00Z",
        "article":{"en":article("What changed"),"pt-BR":article("O que mudou")}
    });
    let parse = |brief: &Value| {
        ingestion::parse_reviewed_briefs(&serde_json::to_vec(&json!([brief])).unwrap())
    };
    let report = parse(&brief).unwrap().remove(0);
    assert_eq!(report.article.unwrap().citations(), [report.id]);
    brief["article"]["pt-BR"]["points"] = json!([]);
    assert!(parse(&brief).is_err());
    brief["article"] = json!({"en":article("Only one language")});
    assert!(parse(&brief).is_err());
}
