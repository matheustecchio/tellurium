use super::{adapters, apply};
use sqlx::{Acquire, PgPool};
use std::{collections::HashSet, path::PathBuf, time::Duration};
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

/// One bounded attempt per eligible source; no network in fixture mode.
/// A single transaction orders all source reports by publication. Savepoints isolate
/// invalid reports, while the advisory lock serializes cycles and CLI ingestion.
pub async fn cycle(pool: &PgPool, config: &WorkerConfig) -> Result<(), sqlx::Error> {
    let sources: &[&str] = if config.live {
        &["usgs", "ecb"]
    } else {
        &["harbour-transit", "northbank-bulletin", "civic-desk"]
    };
    let mut tx = pool.begin().await?;
    let locked: bool = sqlx::query_scalar("SELECT pg_try_advisory_xact_lock(24001)")
        .fetch_one(&mut *tx)
        .await?;
    if !locked {
        tx.rollback().await?;
        return Ok(());
    }
    struct Attempt {
        source: String,
        run: i64,
        failures: i32,
        count: i32,
        error: Option<&'static str>,
        blocked_stories: HashSet<String>,
    }
    let mut attempts = Vec::new();
    let mut batch = Vec::new();
    for source in sources {
        let row: Option<(bool, OffsetDateTime, i32)> = sqlx::query_as(
            "SELECT enabled AND review_status='approved' AND reviewed_at IS NOT NULL AND
                license_url IS NOT NULL AND allow_storage AND allow_display AND
                kind=$2,  COALESCE(next_attempt_at, 'epoch'::timestamptz),
                failure_count FROM sources WHERE id=$1 FOR UPDATE",
        )
        .bind(source)
        .bind(if config.live { "official" } else { "fixture" })
        .fetch_optional(&mut *tx)
        .await?;
        let Some((allowed, next, failures)) = row else {
            continue;
        };
        if !allowed || next > OffsetDateTime::now_utc() {
            continue;
        }
        let run: i64 = sqlx::query_scalar(
            "INSERT INTO ingestion_runs(source_id, status, started_at) VALUES ($1, 'running',
                clock_timestamp()) RETURNING id",
        )
        .bind(source)
        .fetch_one(&mut *tx)
        .await?;
        sqlx::query("UPDATE sources SET last_attempt_at=clock_timestamp() WHERE id=$1")
            .bind(source)
            .execute(&mut *tx)
            .await?;
        let reports = if config.live {
            match tokio::time::timeout(Duration::from_secs(25), adapters::fetch(source)).await {
                Ok(result) => result,
                Err(_) => Err("source_timeout"),
            }
        } else {
            Ok(crate::seed::reports()
                .into_iter()
                .filter(|r| r.source == *source)
                .collect())
        };
        let error = match reports {
            Ok(reports) => {
                batch.extend(reports);
                None
            }
            Err(code) => Some(code),
        };
        attempts.push(Attempt {
            source: source.to_string(),
            run,
            failures,
            count: 0,
            error,
            blocked_stories: HashSet::new(),
        });
    }
    batch.sort_by(|a, b| (a.published, &a.id).cmp(&(b.published, &b.id)));
    for report in batch {
        let attempt = attempts
            .iter_mut()
            .find(|a| a.source == report.source)
            .expect("only eligible source adapters populate the batch");
        // Preserve the order of revisions within a failed event without starving
        // unrelated events from the same feed. Fetch failures yield no reports.
        if attempt.blocked_stories.contains(&report.story) {
            continue;
        }
        let story_id = report.story.clone();
        let mut savepoint = tx.begin().await?;
        match apply(&mut savepoint, vec![report], config.live).await {
            Ok(count) => {
                savepoint.commit().await?;
                attempt.count += count as i32;
            }
            Err(_) => {
                savepoint.rollback().await?;
                attempt.blocked_stories.insert(story_id);
                attempt.error = Some("pipeline_rejected");
            }
        }
    }
    for attempt in attempts {
        let status = if let Some(code) = attempt.error {
            let delay = retry_seconds(attempt.failures, config);
            sqlx::query(
                "UPDATE sources SET last_error=$2, failure_count=LEAST(failure_count+1, 1000000),
                items_processed=items_processed+$3,
                next_attempt_at=clock_timestamp()+make_interval(secs=>$4) WHERE
                id=$1",
            )
            .bind(&attempt.source)
            .bind(code)
            .bind(attempt.count)
            .bind(delay as f64)
            .execute(&mut *tx)
            .await?;
            eprintln!("Ingestion source attempt failed: {code}");
            "failure"
        } else {
            let delay = source_interval(config);
            sqlx::query(
                "UPDATE sources SET last_success_at=clock_timestamp(), last_error=NULL,
                failure_count=0,  items_processed=items_processed+$2,
                next_attempt_at=clock_timestamp()+make_interval(secs=>$3) WHERE
                id=$1",
            )
            .bind(&attempt.source)
            .bind(attempt.count)
            .bind(delay as f64)
            .execute(&mut *tx)
            .await?;
            "success"
        };
        sqlx::query(
            "UPDATE ingestion_runs SET status=$2, finished_at=clock_timestamp(),
                items_processed=$3, error_code=$4 WHERE id=$1",
        )
        .bind(attempt.run)
        .bind(status)
        .bind(attempt.count)
        .bind(attempt.error)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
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
