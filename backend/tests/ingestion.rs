use sqlx::{postgres::PgPoolOptions, PgPool};
use std::time::Duration;
use tellurium_backend::{
    ingestion::{self, Report, WorkerConfig},
    seed,
};

async fn database() -> (PgPool, PgPool, String) {
    let url =
        std::env::var("DATABASE_URL").expect("DATABASE_URL required; persistence tests never skip");
    let admin = PgPoolOptions::new().connect(&url).await.unwrap();
    let schema = format!("test_ingestion_{}", std::process::id());
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA {schema}")))
        .execute(&admin)
        .await
        .unwrap();
    let search = format!("SET search_path TO {schema}");
    let pool = PgPoolOptions::new()
        .max_connections(8)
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
    (admin, pool, schema)
}
fn changed(mut r: Report, id: &str, time: &str) -> Report {
    r.id = id.into();
    r.url = format!("/api/v1/evidence/{id}");
    r.published = time.parse().unwrap();
    r
}
async fn revision(pool: &PgPool, story: &str) -> i32 {
    sqlx::query_scalar("SELECT revision FROM stories WHERE id=$1")
        .bind(story)
        .fetch_one(pool)
        .await
        .unwrap()
}
#[test]
fn narrow_official_normalization_and_hostile_inputs() {
    let usgs = include_bytes!("../fixtures/usgs.json");
    let reports = ingestion::parse_usgs(usgs).unwrap();
    assert_eq!(reports.len(), 1);
    assert_eq!(reports[0].id, "usgs-usfiction01-1773820860000");
    assert_eq!(reports[0].status, "unknown");
    assert!(reports[0].value_pt.contains("horário do evento"));
    assert!(reports[0].summary_pt.contains("automática"));
    assert!(!reports[0].value_pt.contains('?'));
    assert!(!format!("{:?}", reports[0]).contains("narrative"));
    assert_ne!(reports[0].event, reports[0].published);
    let mut feed: serde_json::Value = serde_json::from_slice(usgs).unwrap();
    feed["features"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "type": "Feature", "properties": {"net": "us", "type": "quarry blast"}
        }));
    assert_eq!(
        ingestion::parse_usgs(&serde_json::to_vec(&feed).unwrap())
            .unwrap()
            .len(),
        1
    );
    feed["features"][0]["properties"]["url"] = "https://evil.invalid/".into();
    assert!(ingestion::parse_usgs(&serde_json::to_vec(&feed).unwrap()).is_err());
    feed["features"][0]["properties"]["url"] = reports[0].url.clone().into();
    feed["features"][0]["geometry"]["coordinates"][1] = 91.into();
    assert!(ingestion::parse_usgs(&serde_json::to_vec(&feed).unwrap()).is_err());
    assert!(ingestion::parse_usgs(&vec![b' '; 2 * 1024 * 1024 + 1]).is_err());
    let xml = include_str!("../fixtures/ecb.xml");
    let rates = ingestion::parse_ecb(xml.as_bytes()).unwrap();
    assert_eq!(rates[0].value, "1.0800");
    assert_eq!(rates[0].published.to_rfc3339(), "2026-03-18T00:00:00+00:00");
    for input in [
        xml.replace("1.0800", "NaN"),
        xml.replace("2026-03-18", "2026-02-30"),
        xml.replace("currency=\"JPY\"", "currency=\"USD\""),
        format!("<!DOCTYPE x [<!ENTITY x SYSTEM 'file:///private'>]>{xml}"),
        xml.replace("currency=\"USD\"", "currency=\"EUR\""),
        xml.replace("</gesmes:Envelope>", ""),
    ] {
        assert!(ingestion::parse_ecb(input.as_bytes()).is_err());
    }
}

#[tokio::test]
async fn postgres_pipeline_policy_replay_concurrency_and_health() {
    let (admin, pool, schema) = database().await;
    let url = std::env::var("DATABASE_URL").unwrap();
    let separator = if url.contains('?') { "&" } else { "?" };
    let isolated_url = format!("{url}{separator}options=-c%20search_path%3D{schema}");
    for case in ["initial", "read-0700", "duplicate", "change"] {
        let output = tokio::process::Command::new(env!("CARGO_BIN_EXE_fixture"))
            .arg(case)
            .env("DATABASE_URL", &isolated_url)
            .output()
            .await
            .unwrap();
        assert!(output.status.success(), "fixture subprocess failed");
        assert_eq!(
            String::from_utf8(output.stdout).unwrap().trim(),
            format!("Fixture completed: {case}")
        );
    }

    for case in ["initial", "duplicate", "change"] {
        ingestion::ingest(&pool, seed::bulletin(case).unwrap())
            .await
            .unwrap();
    }
    assert_eq!(revision(&pool, "route-24").await, 2);
    let localized: String = sqlx::query_scalar(
        "SELECT detail_pt FROM developments WHERE story_id='route-24' AND revision=2",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(localized.contains("informada é às 08:35"));
    assert!(localized.contains("horário de chegada é desconhecido"));
    assert!(!localized.contains('?'));
    let original_presentation: (String, String) = sqlx::query_as(
        "SELECT e.title, d.title FROM evidence e JOIN developments d ON d.evidence_id=e.id
                WHERE e.id='route-24-change'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        original_presentation,
        (
            "Route 24 departure: 08:35".into(),
            "Departure confirmed".into()
        )
    );

    let announcement: chrono::DateTime<chrono::Utc> = sqlx::query_scalar(
        "SELECT occurred_at FROM developments WHERE story_id='route-24' AND revision=2",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(announcement.to_rfc3339(), "2026-03-16T19:05:00+00:00");
    let template = seed::reports()
        .into_iter()
        .find(|r| r.id == "route-24-change")
        .unwrap();
    let corroboration = changed(template.clone(), "route-24-later", "2026-03-16T21:00:00Z");
    ingestion::ingest_reports(&pool, vec![corroboration], false)
        .await
        .unwrap();
    let mut stale = changed(template.clone(), "route-24-stale", "2026-03-16T20:00:00Z");
    stale.value = "09:00".into();
    ingestion::ingest_reports(&pool, vec![stale], false)
        .await
        .unwrap();
    assert_eq!(
        revision(&pool, "route-24").await,
        2,
        "newer duplicate must advance observation watermark"
    );
    let mut collision = template.clone();
    collision.story = "empty-collision".into();
    assert!(ingestion::ingest_reports(&pool, vec![collision], false)
        .await
        .is_err());
    assert!(!sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM stories WHERE id='empty-collision')"
    )
    .fetch_one(&pool)
    .await
    .unwrap());
    sqlx::query("UPDATE sources SET enabled=false WHERE id='civic-desk'")
        .execute(&pool)
        .await
        .unwrap();
    assert!(ingestion::ingest_reports(&pool, seed::reports(), false)
        .await
        .is_err());
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM stories",)
            .fetch_one(&pool)
            .await
            .unwrap(),
        1
    );
    sqlx::query("UPDATE sources SET enabled=true WHERE id='civic-desk'")
        .execute(&pool)
        .await
        .unwrap();
    let config = WorkerConfig {
        live: false,
        interval: Duration::from_secs(900),
        heartbeat_path: None,
    };
    let heartbeat = std::env::temp_dir().join(format!(
        "tellurium-ingestion-heartbeat-{}",
        std::process::id()
    ));
    let mut workers = Vec::new();
    for _ in 0..2 {
        workers.push(
            tokio::process::Command::new(env!("CARGO_BIN_EXE_worker"))
                .arg("--once")
                .env("DATABASE_URL", &isolated_url)
                .env("INGESTION_MODE", "fixtures")
                .env("ALLOW_LIVE_SOURCES", "false")
                .env("WORKER_INTERVAL_SECONDS", "60")
                .env("WORKER_HEARTBEAT_PATH", &heartbeat)
                .spawn()
                .unwrap(),
        );
    }
    for mut worker in workers {
        assert!(worker.wait().await.unwrap().success());
    }
    let timestamp = tokio::fs::read_to_string(&heartbeat)
        .await
        .unwrap()
        .parse::<i64>()
        .unwrap();
    assert!((chrono::Utc::now().timestamp() - timestamp).abs() < 60);
    tokio::fs::remove_file(heartbeat).await.unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM stories",)
            .fetch_one(&pool)
            .await
            .unwrap(),
        6
    );
    assert_eq!(revision(&pool, "tidal-garden").await, 3);
    let fast_interval: bool = sqlx::query_scalar(
        "SELECT bool_and(next_attempt_at > clock_timestamp()+interval '45 seconds'
         AND next_attempt_at <= clock_timestamp()+interval '60 seconds')
         FROM sources WHERE kind='fixture'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(fast_interval, "fixture interval must honor 60 seconds");
    let total: i64 = sqlx::query_scalar("SELECT count(*) FROM evidence")
        .fetch_one(&pool)
        .await
        .unwrap();
    let zero_runs: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM ingestion_runs WHERE status='success' AND items_processed=0",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    sqlx::query("UPDATE sources SET next_attempt_at=NULL")
        .execute(&pool)
        .await
        .unwrap();
    let replay = tokio::process::Command::new(env!("CARGO_BIN_EXE_worker"))
        .arg("--once")
        .env("DATABASE_URL", &isolated_url)
        .env("INGESTION_MODE", "fixtures")
        .env("ALLOW_LIVE_SOURCES", "false")
        .env("WORKER_INTERVAL_SECONDS", "900")
        .env_remove("WORKER_HEARTBEAT_PATH")
        .output()
        .await
        .unwrap();
    assert!(replay.status.success());
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM evidence",)
            .fetch_one(&pool)
            .await
            .unwrap(),
        total
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM ingestion_runs WHERE status='success' AND items_processed=0"
        )
        .fetch_one(&pool)
        .await
        .unwrap(),
        zero_runs + 3
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM ingestion_runs WHERE source_id IN ('usgs', 'ecb')"
        )
        .fetch_one(&pool)
        .await
        .unwrap(),
        0
    );
    // Force a persistence failure inside a report savepoint, without HTTP.
    sqlx::query("DELETE FROM evidence WHERE id='route-24-duplicate'")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "ALTER TABLE evidence ADD CONSTRAINT test_failure CHECK (id <> 'route-24-duplicate')
                NOT VALID",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("UPDATE sources SET next_attempt_at=NULL WHERE id='northbank-bulletin'")
        .execute(&pool)
        .await
        .unwrap();
    ingestion::cycle(&pool, &config).await.unwrap();
    let health: (String, i32, bool) = sqlx::query_as(
        "SELECT last_error, failure_count, next_attempt_at>now() FROM sources WHERE
                id='northbank-bulletin'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(health, ("pipeline_rejected".into(), 1, true));
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM ingestion_runs WHERE status='failure' AND
                error_code='pipeline_rejected'",
        )
        .fetch_one(&pool)
        .await
        .unwrap(),
        1
    );
    sqlx::query("UPDATE sources SET next_attempt_at=NULL WHERE id='northbank-bulletin'")
        .execute(&pool)
        .await
        .unwrap();
    ingestion::cycle(&pool, &config).await.unwrap();
    let retry: (i32, f64) = sqlx::query_as(
        "SELECT failure_count, extract(epoch FROM next_attempt_at-clock_timestamp())::float8
                FROM sources WHERE id='northbank-bulletin'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(retry.0, 2);
    assert!(retry.1 > 1790.0 && retry.1 <= 1800.0);
    sqlx::query("ALTER TABLE evidence DROP CONSTRAINT test_failure")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE sources SET next_attempt_at=NULL WHERE id='northbank-bulletin'")
        .execute(&pool)
        .await
        .unwrap();
    ingestion::cycle(&pool, &config).await.unwrap();
    let health: (bool, i32, bool) = sqlx::query_as(
        "SELECT last_error IS NULL, failure_count, last_success_at IS NOT NULL FROM sources
                WHERE id='northbank-bulletin'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(health, (true, 0, true));
    let accounting: (i64, i64) = sqlx::query_as(
        "SELECT (SELECT sum(items_processed)::bigint FROM sources), (SELECT
                sum(items_processed)::bigint FROM ingestion_runs)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(accounting.0, accounting.1);
    // Live configuration does not fetch independently disabled official sources.
    let live_config = WorkerConfig {
        live: true,
        ..config.clone()
    };
    ingestion::cycle(&pool, &live_config).await.unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM ingestion_runs WHERE source_id IN ('usgs', 'ecb')"
        )
        .fetch_one(&pool)
        .await
        .unwrap(),
        0
    );
    // A changed event time is material even if the primary value is unchanged.
    let mut observation = changed(
        template.clone(),
        "event-clock-initial",
        "2026-03-19T08:00:00Z",
    );
    observation.story = "event-clock".into();
    ingestion::ingest_reports(&pool, vec![observation.clone()], false)
        .await
        .unwrap();
    observation = changed(observation, "event-clock-corrected", "2026-03-19T09:00:00Z");
    observation.event += chrono::Duration::minutes(1);
    ingestion::ingest_reports(&pool, vec![observation], false)
        .await
        .unwrap();
    assert_eq!(revision(&pool, "event-clock").await, 2);
    // Even approved external data fails without both independent permissions.
    let external = ingestion::parse_ecb(include_bytes!("../fixtures/ecb.xml")).unwrap();
    assert!(ingestion::ingest_reports(&pool, external.clone(), true)
        .await
        .is_err());
    sqlx::query("UPDATE sources SET enabled=true WHERE id='ecb'")
        .execute(&pool)
        .await
        .unwrap();
    assert!(ingestion::ingest_reports(&pool, external.clone(), false)
        .await
        .is_err());
    ingestion::ingest_reports(&pool, external, true)
        .await
        .unwrap();
    assert!(!sqlx::query_scalar::<_, bool>(
        "SELECT ai_allowed FROM visible_stories WHERE id='ecb-usd-20260318'"
    )
    .fetch_one(&pool)
    .await
    .unwrap());
    sqlx::query("UPDATE sources SET allow_display=false, enabled=false WHERE id='ecb'")
        .execute(&pool)
        .await
        .unwrap();
    assert!(!sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM visible_stories WHERE id='ecb-usd-20260318')"
    )
    .fetch_one(&pool)
    .await
    .unwrap());
    pool.close().await;
    sqlx::query(sqlx::AssertSqlSafe(format!("DROP SCHEMA {schema} CASCADE")))
        .execute(&admin)
        .await
        .unwrap();
    admin.close().await;
}

#[tokio::test]
async fn worker_configuration_fails_closed() {
    for (mode, allow, interval) in [
        ("live", "false", "900"),
        ("unknown", "true", "900"),
        ("fixtures", "false", "0"),
    ] {
        let output = tokio::process::Command::new(env!("CARGO_BIN_EXE_worker"))
            .arg("--once")
            .env_remove("DATABASE_URL")
            .env_remove("WORKER_HEARTBEAT_PATH")
            .env("INGESTION_MODE", mode)
            .env("ALLOW_LIVE_SOURCES", allow)
            .env("WORKER_INTERVAL_SECONDS", interval)
            .output()
            .await
            .unwrap();
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        assert_eq!(
            String::from_utf8(output.stderr).unwrap().trim(),
            "Worker failed; check local configuration and database availability"
        );
    }
}
