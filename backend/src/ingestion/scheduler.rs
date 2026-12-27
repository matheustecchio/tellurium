use super::{adapters, apply, Report};
use sqlx::{Acquire, PgPool, Postgres, Transaction};
use std::{collections::HashSet, future::Future, path::PathBuf, time::Duration};
use time::OffsetDateTime;

#[derive(Clone, Debug)]
pub struct WorkerConfig {
    pub live: bool,
    pub interval: Duration,
    pub heartbeat_path: Option<PathBuf>,
}
impl WorkerConfig {
    pub fn from_env() -> Result<Self, &'static str> {
        let live = match std::env::var("INGESTION_MODE").as_deref() {
            Err(_) | Ok("fixtures") => false,
            Ok("live") if std::env::var("ALLOW_LIVE_SOURCES").as_deref() == Ok("true") => true,
            _ => return Err("worker_configuration"),
        };
        let seconds = match std::env::var("WORKER_INTERVAL_SECONDS") {
            Ok(s) => s.parse::<u64>().map_err(|_| "worker_configuration")?,
            Err(_) => 900,
        };
        if !(60..=86400).contains(&seconds) {
            return Err("worker_configuration");
        }
        Ok(Self {
            live,
            interval: Duration::from_secs(seconds),
            heartbeat_path: std::env::var_os("WORKER_HEARTBEAT_PATH").map(PathBuf::from),
        })
    }
}

/// Small local liveness marker containing only a UTC Unix timestamp.
pub async fn heartbeat(config: &WorkerConfig) -> Result<(), std::io::Error> {
    if let Some(path) = &config.heartbeat_path {
        tokio::fs::write(path, OffsetDateTime::now_utc().unix_timestamp().to_string()).await?;
    }
    Ok(())
}

const FIXTURES: [&str; 3] = ["harbour-transit", "northbank-bulletin", "civic-desk"];
const OFFICIAL: [&str; 2] = ["usgs", "ecb"];

struct Claim {
    source: &'static str,
    id: i64,
    epoch: i64,
    failures: i32,
}
type FetchResult = Result<Vec<Report>, &'static str>;

#[derive(sqlx::FromRow)]
struct Schedule {
    eligible: bool,
    epoch: i64,
    failures: i32,
}

pub async fn cycle(pool: &PgPool, config: &WorkerConfig) -> Result<(), sqlx::Error> {
    if config.live {
        return live_cycle(pool, config, adapters::fetch).await;
    }
    let mut tx = pool.begin().await?;
    // The local fixtures share story identities and historical publication
    // order. Claim that instant batch together so two workers cannot split it.
    let available: bool = sqlx::query_scalar("SELECT pg_try_advisory_xact_lock(24001)")
        .fetch_one(&mut *tx)
        .await?;
    if !available {
        return Ok(());
    }
    let active: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM ingestion_runs r JOIN sources s ON s.id=r.source_id
         WHERE s.kind='fixture' AND r.status='running' AND r.lease_expires_at>clock_timestamp())",
    )
    .fetch_one(&mut *tx)
    .await?;
    if active {
        return Ok(());
    }
    let mut claims = Vec::new();
    for source in FIXTURES {
        if let Some(claim) = claim_source(&mut tx, config, source).await? {
            claims.push(claim);
        }
    }
    tx.commit().await?;
    if claims.is_empty() {
        return Ok(());
    }
    let reports = crate::seed::reports();
    let outcomes = claims
        .into_iter()
        .map(|claim| {
            let eligible = reports
                .iter()
                .filter(|r| r.source == claim.source)
                .cloned()
                .collect();
            (claim, Ok(eligible))
        })
        .collect();
    finish(pool, config, outcomes).await
}

async fn live_cycle<F, Fut>(
    pool: &PgPool,
    config: &WorkerConfig,
    fetch: F,
) -> Result<(), sqlx::Error>
where
    F: Fn(&'static str) -> Fut + Copy + Send + 'static,
    Fut: Future<Output = FetchResult> + Send + 'static,
{
    let mut jobs = tokio::task::JoinSet::new();
    // The static adapter list bounds concurrency. Each task completes its
    // own write as soon as its response is ready.
    for source in OFFICIAL {
        let pool = pool.clone();
        let config = config.clone();
        jobs.spawn(async move {
            let mut tx = pool.begin().await?;
            let claim = claim_source(&mut tx, &config, source).await?;
            tx.commit().await?;
            let Some(claim) = claim else { return Ok(()) };
            let allowed = dispatch_allowed(&pool, &claim).await?;
            let result = if allowed {
                tokio::time::timeout(Duration::from_secs(25), fetch(source))
                    .await
                    .unwrap_or(Err("source_timeout"))
            } else {
                Err("policy_changed")
            };
            finish(&pool, &config, vec![(claim, result)]).await
        });
    }
    let mut failure = None;
    while let Some(outcome) = jobs.join_next().await {
        match outcome {
            Ok(Ok(())) => {}
            Ok(Err(err)) => {
                failure.get_or_insert(err);
            }
            Err(_) => {
                failure.get_or_insert(sqlx::Error::Protocol("ingestion task failed".into()));
            }
        }
    }
    failure.map_or(Ok(()), Err)
}

async fn claim_source(
    tx: &mut Transaction<'_, Postgres>,
    config: &WorkerConfig,
    source: &'static str,
) -> Result<Option<Claim>, sqlx::Error> {
    let schedule: Option<Schedule> = sqlx::query_as(
        "SELECT s.enabled AND p.display AND s.kind=$2
          AND COALESCE(s.next_attempt_at, '-infinity'::timestamptz)<=clock_timestamp() AS eligible,
          s.ingestion_epoch AS epoch, s.failure_count AS failures
         FROM sources s JOIN source_permissions p ON p.id=s.id WHERE s.id=$1 FOR UPDATE OF s",
    )
    .bind(source)
    .bind(if config.live { "official" } else { "fixture" })
    .fetch_optional(&mut **tx)
    .await?;
    let Some(schedule) = schedule else {
        return Ok(None);
    };
    // Mark an expired claim even if a rights change disabled the source.
    let expired: Option<OffsetDateTime> = sqlx::query_scalar(
        "UPDATE ingestion_runs SET status='interrupted', finished_at=clock_timestamp(), error_code='interrupted'
         WHERE source_id=$1 AND status='running' AND lease_expires_at<=clock_timestamp()
         RETURNING started_at",
    ).bind(source).fetch_optional(&mut **tx).await?;
    if let Some(started) = expired {
        let delay = retry_seconds(schedule.failures, config);
        sqlx::query(
            "UPDATE sources SET last_error='interrupted', failure_count=LEAST(failure_count+1, 1000000),
             next_attempt_at=GREATEST(next_attempt_at,$2::timestamptz+make_interval(secs=>$3))
             WHERE id=$1",
        ).bind(source).bind(started).bind(delay as f64).execute(&mut **tx).await?;
        // A recovery is a completed attempt and is visible even if the retry
        // is already due. Another scheduler pass can then claim a fresh ID.
        return Ok(None);
    }
    if !schedule.eligible {
        return Ok(None);
    }
    let id: Option<i64> = sqlx::query_scalar(
        "INSERT INTO ingestion_runs(source_id,status,started_at,lease_expires_at)
         VALUES ($1,'running',clock_timestamp(),clock_timestamp()+interval '90 seconds')
         ON CONFLICT (source_id) WHERE status='running' DO NOTHING RETURNING id",
    )
    .bind(source)
    .fetch_optional(&mut **tx)
    .await?;
    let Some(id) = id else { return Ok(None) };
    sqlx::query(
        "UPDATE sources s SET last_attempt_at=r.started_at,
         next_attempt_at=r.started_at+make_interval(secs=>$3)
         FROM ingestion_runs r WHERE s.id=$1 AND r.id=$2",
    )
    .bind(source)
    .bind(id)
    .bind(source_interval(config) as f64)
    .execute(&mut **tx)
    .await?;
    Ok(Some(Claim {
        source,
        id,
        epoch: schedule.epoch,
        failures: schedule.failures,
    }))
}

async fn dispatch_allowed(pool: &PgPool, claim: &Claim) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM ingestion_runs r
          JOIN sources s ON s.id=r.source_id JOIN source_permissions p ON p.id=s.id
          WHERE r.id=$1 AND r.source_id=$2 AND r.status='running' AND r.lease_expires_at>clock_timestamp()
          AND s.ingestion_epoch=$3 AND s.enabled AND p.display)",
    ).bind(claim.id).bind(claim.source).bind(claim.epoch).fetch_one(pool).await
}

struct Completion {
    claim: Claim,
    count: i32,
    error: Option<&'static str>,
    blocked: HashSet<String>,
}

async fn finish(
    pool: &PgPool,
    config: &WorkerConfig,
    outcomes: Vec<(Claim, FetchResult)>,
) -> Result<(), sqlx::Error> {
    tokio::time::timeout(Duration::from_secs(30), commit(pool, config, outcomes))
        .await
        .map_err(|_| sqlx::Error::Protocol("ingestion commit timed out".into()))?
}

async fn commit(
    pool: &PgPool,
    config: &WorkerConfig,
    outcomes: Vec<(Claim, FetchResult)>,
) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    // Source workers hold no PostgreSQL locks while waiting on transport.
    // Keep the existing common lock for editorial writes and rights changes.
    sqlx::query("SELECT pg_advisory_xact_lock(24001)")
        .execute(&mut *tx)
        .await?;
    let mut attempts = Vec::new();
    let mut batch = Vec::new();
    for (claim, outcome) in outcomes {
        let authorized: Option<bool> = sqlx::query_scalar(
            "SELECT s.ingestion_epoch=$3 AND s.enabled AND p.display
             FROM ingestion_runs r JOIN sources s ON s.id=r.source_id
             JOIN source_permissions p ON p.id=s.id
             WHERE r.id=$1 AND r.source_id=$2 AND r.status='running'
               AND r.lease_expires_at>clock_timestamp() FOR UPDATE OF s,r",
        )
        .bind(claim.id)
        .bind(claim.source)
        .bind(claim.epoch)
        .fetch_optional(&mut *tx)
        .await?;
        let Some(authorized) = authorized else {
            continue;
        };
        let error = if !authorized {
            Some("policy_changed")
        } else {
            match outcome {
                Ok(reports) if reports.iter().all(|r| r.source == claim.source) => {
                    batch.extend(reports);
                    None
                }
                Ok(_) => Some("pipeline_rejected"),
                Err(code) => Some(safe_error(code)),
            }
        };
        attempts.push(Completion {
            claim,
            count: 0,
            error,
            blocked: HashSet::new(),
        });
    }

    batch.sort_by(|a, b| (a.published, &a.id).cmp(&(b.published, &b.id)));
    for report in batch {
        let attempt = attempts
            .iter_mut()
            .find(|a| a.claim.source == report.source)
            .expect("only current claims populate the batch");
        if attempt.blocked.contains(&report.story) {
            continue;
        }
        let story = report.story.clone();
        let mut savepoint = tx.begin().await?;
        match apply(&mut savepoint, vec![report], config.live).await {
            Ok(count) => {
                savepoint.commit().await?;
                attempt.count += count as i32;
            }
            Err(_) => {
                savepoint.rollback().await?;
                attempt.blocked.insert(story);
                attempt.error = Some("pipeline_rejected");
            }
        }
    }
    for attempt in attempts {
        complete(&mut tx, config, attempt).await?;
    }
    tx.commit().await?;
    Ok(())
}

fn safe_error(code: &'static str) -> &'static str {
    match code {
        "source_timeout"
        | "source_unavailable"
        | "source_http_status"
        | "source_content_type"
        | "source_body_limit"
        | "source_schema"
        | "source_not_allowed"
        | "transport_configuration"
        | "policy_changed" => code,
        _ => "source_schema",
    }
}

async fn complete(
    tx: &mut Transaction<'_, Postgres>,
    config: &WorkerConfig,
    attempt: Completion,
) -> Result<(), sqlx::Error> {
    let (status, delay) = match attempt.error {
        Some("policy_changed") => ("skipped", source_interval(config)),
        Some(_) => ("failure", retry_seconds(attempt.claim.failures, config)),
        None => ("success", source_interval(config)),
    };
    sqlx::query(
        "UPDATE sources SET
           last_success_at=CASE WHEN $2='success' THEN clock_timestamp() ELSE last_success_at END,
           last_error=CASE WHEN $2='skipped' THEN last_error ELSE $5 END,
           failure_count=CASE WHEN $2='success' THEN 0
                              WHEN $2='failure' THEN LEAST(failure_count+1,1000000)
                              ELSE failure_count END,
           items_processed=items_processed+$3,
           next_attempt_at=GREATEST(next_attempt_at,clock_timestamp()+make_interval(secs=>$4))
         WHERE id=$1",
    )
    .bind(attempt.claim.source)
    .bind(status)
    .bind(attempt.count)
    .bind(delay as f64)
    .bind(attempt.error)
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "UPDATE ingestion_runs SET status=$2, finished_at=clock_timestamp(),
         items_processed=$3, error_code=$4 WHERE id=$1",
    )
    .bind(attempt.claim.id)
    .bind(status)
    .bind(attempt.count)
    .bind(attempt.error)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

fn source_interval(config: &WorkerConfig) -> u64 {
    config
        .interval
        .as_secs()
        .max(if config.live { 900 } else { 60 })
}
fn retry_seconds(failures: i32, config: &WorkerConfig) -> u64 {
    source_interval(config)
        .saturating_mul(2_u64.pow(failures.clamp(0, 10) as u32))
        .min(86400)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retry_is_bounded_exponential() {
        let config = WorkerConfig {
            live: false,
            interval: Duration::from_secs(900),
            heartbeat_path: None,
        };
        assert_eq!(retry_seconds(0, &config), 900);
        assert_eq!(retry_seconds(1, &config), 1800);
        assert_eq!(retry_seconds(2, &config), 3600);
        assert_eq!(retry_seconds(i32::MAX, &config), 86400);
        let fast = WorkerConfig {
            interval: Duration::from_secs(60),
            ..config
        };
        assert_eq!(source_interval(&fast), 60);
        assert_eq!(retry_seconds(1, &fast), 120);
        let official = WorkerConfig { live: true, ..fast };
        assert_eq!(source_interval(&official), 900);
        assert_eq!(retry_seconds(1, &official), 1800);
    }
}

#[cfg(test)]
mod lease_tests;
