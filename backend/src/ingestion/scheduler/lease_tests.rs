use super::*;
use crate::{db, seed, test_db};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    process::{Child, Command},
    sync::Notify,
    time::{sleep, timeout},
};

fn official_config() -> WorkerConfig {
    WorkerConfig {
        live: true,
        interval: Duration::from_secs(60),
        heartbeat_path: None,
    }
}

// Only this test executable supports loopback transport. The production worker
// still uses the fixed allowlisted HTTPS adapters.
#[tokio::test]
#[ignore = "spawned only by the durable claim test"]
async fn delayed_worker_process() {
    let value = std::env::var("DATABASE_URL").unwrap();
    let url = reqwest::Url::parse(&value).unwrap();
    assert!(matches!(url.host_str(), Some("127.0.0.1" | "localhost")));
    assert_eq!(url.path(), "/integration");
    let schema = url.query_pairs().find(|(k, _)| k == "options").unwrap().1;
    assert!(schema.starts_with("-csearch_path=test_"));
    let port: u16 = std::env::var("TELLURIUM_LEASE_TEST_PORT")
        .unwrap()
        .parse()
        .unwrap();
    let pool = db::connect(&value).await.unwrap();
    live_cycle(&pool, &official_config(), move |source| async move {
        let client = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap();
        let reply = client
            .get(format!("http://127.0.0.1:{port}/{source}"))
            .send()
            .await
            .map_err(|_| "source_unavailable")?;
        if !reply.status().is_success() {
            return Err("source_http_status");
        }
        let body = reply.bytes().await.map_err(|_| "source_unavailable")?;
        match source {
            "usgs" => adapters::parse_usgs(&body),
            "ecb" => adapters::parse_ecb(&body),
            _ => Err("source_not_allowed"),
        }
    })
    .await
    .unwrap();
    pool.close().await;
}

async fn wait_for(mut condition: impl AsyncFnMut() -> bool) {
    timeout(Duration::from_secs(15), async {
        while !condition().await {
            sleep(Duration::from_millis(40)).await;
        }
    })
    .await
    .expect("fixture condition timed out");
}
async fn count(pool: &PgPool, sql: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .fetch_one(pool)
        .await
        .unwrap()
}
async fn succeeded(mut child: Child) {
    assert!(timeout(Duration::from_secs(15), child.wait())
        .await
        .unwrap()
        .unwrap()
        .success());
}
fn spawn_child(url: &reqwest::Url, port: u16) -> Child {
    Command::new(std::env::current_exe().unwrap())
        .args([
            "--ignored",
            "--exact",
            "ingestion::scheduler::lease_tests::delayed_worker_process",
        ])
        .env("DATABASE_URL", url.as_str())
        .env("TELLURIUM_LEASE_TEST_PORT", port.to_string())
        .kill_on_drop(true)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap()
}

#[tokio::test]
async fn killed_source_worker_is_recovered_and_slow_fetches_do_not_block_siblings() {
    let isolated = test_db::Database::new().await;
    let pool = &isolated.pool;
    let mut url = reqwest::Url::parse(&std::env::var("DATABASE_URL").unwrap()).unwrap();
    url.query_pairs_mut()
        .clear()
        .append_pair("options", &format!("-csearch_path={}", isolated.schema));
    sqlx::query("UPDATE sources SET enabled=true WHERE id IN ('usgs','ecb')")
        .execute(pool)
        .await
        .unwrap();
    ingest_timetable(pool).await;

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let slow = Arc::new(AtomicUsize::new(0));
    let fast = Arc::new(AtomicUsize::new(0));
    let release = Arc::new(Notify::new());
    let serving = tokio::spawn({
        let (slow, fast, release) = (slow.clone(), fast.clone(), release.clone());
        async move {
            let mut replies = tokio::task::JoinSet::new();
            while let Ok((mut stream, _)) = listener.accept().await {
                let (slow, fast, release) = (slow.clone(), fast.clone(), release.clone());
                replies.spawn(async move {
                    let mut request = [0; 512];
                    let n = stream.read(&mut request).await.unwrap();
                    let body: &[u8] = if request[..n].starts_with(b"GET /usgs ") {
                        let ready = release.notified();
                        tokio::pin!(ready);
                        ready.as_mut().enable();
                        slow.fetch_add(1, Ordering::SeqCst);
                        ready.await;
                        include_bytes!("../../../fixtures/usgs.json")
                    } else if request[..n].starts_with(b"GET /ecb ") {
                        fast.fetch_add(1, Ordering::SeqCst);
                        include_bytes!("../../../fixtures/ecb.xml")
                    } else {
                        return;
                    };
                    let header = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = stream.write_all(header.as_bytes()).await;
                    let _ = stream.write_all(body).await;
                });
                while replies.try_join_next().is_some() {}
            }
        }
    });

    let mut first = spawn_child(&url, port);
    wait_for(async || {
        slow.load(Ordering::SeqCst) == 1
            && count(
                pool,
                "SELECT count(*) FROM ingestion_runs WHERE source_id='ecb' AND status='success'",
            )
            .await
                == 1
    })
    .await;
    assert_eq!(
        count(pool, "SELECT count(*) FROM evidence WHERE source_id='ecb'").await,
        1
    );
    succeeded(spawn_child(&url, port)).await;
    assert_eq!(
        (slow.load(Ordering::SeqCst), fast.load(Ordering::SeqCst)),
        (1, 1)
    );
    first.kill().await.unwrap();
    // Simulate time passing with the lease and rate floor adjusted together.
    sqlx::raw_sql(
        "UPDATE ingestion_runs SET started_at=clock_timestamp()-interval '91 seconds',
         lease_expires_at=clock_timestamp()-interval '1 second' WHERE source_id='usgs' AND status='running';
         UPDATE sources SET next_attempt_at=clock_timestamp()+interval '809 seconds' WHERE id='usgs'",
    ).execute(pool).await.unwrap();
    let visible = db::registry::sources(pool).await.unwrap();
    assert_eq!(
        visible
            .iter()
            .find(|s| s.id == "usgs")
            .unwrap()
            .last_error
            .as_deref(),
        Some("Source attempt interrupted")
    );
    succeeded(spawn_child(&url, port)).await;
    assert_eq!(
        count(
            pool,
            "SELECT count(*) FROM ingestion_runs WHERE source_id='usgs' AND status='interrupted'"
        )
        .await,
        1
    );
    assert_eq!(
        count(
            pool,
            "SELECT count(*) FROM sources WHERE id='usgs' AND failure_count=1 AND
        next_attempt_at>clock_timestamp()+interval '790 seconds'"
        )
        .await,
        1
    );
    succeeded(spawn_child(&url, port)).await;
    assert_eq!(slow.load(Ordering::SeqCst), 1);
    // Release the orphaned mock response, then simulate the retry due time.
    release.notify_waiters();
    sqlx::query(
        "UPDATE sources SET next_attempt_at=clock_timestamp()-interval '1 second' WHERE id='usgs'",
    )
    .execute(pool)
    .await
    .unwrap();
    let newer = spawn_child(&url, port);
    wait_for(async || slow.load(Ordering::SeqCst) == 2).await;
    // Even a rapid pause/resume fences a response that has already started.
    db::registry::enable(pool, "usgs", false, true)
        .await
        .unwrap();
    db::registry::enable(pool, "usgs", true, true)
        .await
        .unwrap();
    release.notify_waiters();
    succeeded(newer).await;
    assert_eq!(
        count(
            pool,
            "SELECT count(*) FROM ingestion_runs WHERE source_id='usgs'
        AND status='skipped' AND error_code='policy_changed' AND items_processed=0"
        )
        .await,
        1
    );
    assert_eq!(
        count(pool, "SELECT count(*) FROM evidence WHERE source_id='usgs'").await,
        0
    );
    assert_eq!(count(pool,"SELECT count(*) FROM reads WHERE reader_id='demo' AND story_id='route-24' AND revision=1").await,1);
    assert_eq!(
        (slow.load(Ordering::SeqCst), fast.load(Ordering::SeqCst)),
        (2, 1)
    );
    serving.abort();
    isolated.close().await;
}

async fn ingest_timetable(pool: &PgPool) {
    super::super::ingest(pool, seed::bulletin("initial").unwrap())
        .await
        .unwrap();
    db::read(pool, "route-24", 1, OffsetDateTime::now_utc())
        .await
        .unwrap();
}

#[tokio::test]
async fn expired_owner_cannot_finish_after_a_newer_claim() {
    let isolated = test_db::Database::new().await;
    let pool = &isolated.pool;
    let config = official_config();
    sqlx::query("UPDATE sources SET enabled=true WHERE id='ecb'")
        .execute(pool)
        .await
        .unwrap();
    let mut tx = pool.begin().await.unwrap();
    let stale = claim_source(&mut tx, &config, "ecb")
        .await
        .unwrap()
        .unwrap();
    let stale_id = stale.id;
    tx.commit().await.unwrap();
    sqlx::raw_sql(
        "UPDATE ingestion_runs SET started_at=clock_timestamp()-interval '1 day',
         lease_expires_at=clock_timestamp()-interval '1 day' WHERE source_id='ecb' AND status='running';
         UPDATE sources SET next_attempt_at=clock_timestamp()-interval '1 day' WHERE id='ecb'",
    ).execute(pool).await.unwrap();
    let mut tx = pool.begin().await.unwrap();
    assert!(claim_source(&mut tx, &config, "ecb")
        .await
        .unwrap()
        .is_none());
    tx.commit().await.unwrap();
    let mut tx = pool.begin().await.unwrap();
    let current = claim_source(&mut tx, &config, "ecb")
        .await
        .unwrap()
        .unwrap();
    assert!(current.id > stale_id);
    tx.commit().await.unwrap();
    let data = adapters::parse_ecb(include_bytes!("../../../fixtures/ecb.xml")).unwrap();
    finish(pool, &config, vec![(stale, Ok(data.clone()))])
        .await
        .unwrap();
    assert_eq!(count(pool, "SELECT count(*) FROM evidence").await, 0);
    finish(pool, &config, vec![(current, Ok(data))])
        .await
        .unwrap();
    assert_eq!(count(pool, "SELECT count(*) FROM evidence").await, 1);
    assert_eq!(
        count(
            pool,
            "SELECT count(*) FROM ingestion_runs WHERE status='success'"
        )
        .await,
        1
    );
    sqlx::query(
        "UPDATE sources SET next_attempt_at=clock_timestamp()-interval '1 second' WHERE id='ecb'",
    )
    .execute(pool)
    .await
    .unwrap();
    let mut tx = pool.begin().await.unwrap();
    let timing_out = claim_source(&mut tx, &config, "ecb")
        .await
        .unwrap()
        .unwrap();
    tx.commit().await.unwrap();
    finish(pool, &config, vec![(timing_out, Err("source_timeout"))])
        .await
        .unwrap();
    assert_eq!(count(pool,"SELECT count(*) FROM ingestion_runs WHERE status='failure' AND error_code='source_timeout'").await,1);
    assert_eq!(count(pool,"SELECT count(*) FROM sources WHERE id='ecb' AND last_success_at IS NOT NULL AND failure_count=1").await,1);
    isolated.close().await;
}

#[tokio::test]
async fn upgrade_reconciles_an_old_attempt_without_a_lease() {
    let isolated = test_db::Database::empty().await;
    let pool = &isolated.pool;
    let migrations = crate::migrations::migrator();
    migrations.run_to(8, pool).await.unwrap();
    sqlx::query("INSERT INTO ingestion_runs(source_id,status) VALUES ('ecb','running')")
        .execute(pool)
        .await
        .unwrap();
    migrations.run(pool).await.unwrap();
    assert_eq!(
        count(
            pool,
            "SELECT count(*) FROM ingestion_runs WHERE status='interrupted'
        AND error_code='interrupted' AND finished_at IS NOT NULL AND lease_expires_at IS NULL"
        )
        .await,
        1
    );
    isolated.close().await;
}
