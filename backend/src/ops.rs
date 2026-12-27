//! Process-level aggregates for the optional loopback operator listener.
use axum::{extract::State, http::HeaderValue, response::IntoResponse, routing::get, Json, Router};
use serde_json::{json, Value};
use sqlx::PgPool;
use std::{
    net::SocketAddr,
    sync::atomic::{AtomicU64, Ordering::Relaxed},
    time::Duration,
};
use time::OffsetDateTime;

static REQUESTS: AtomicU64 = AtomicU64::new(0);
static CLIENT_ERRORS: AtomicU64 = AtomicU64::new(0);
static SERVER_ERRORS: AtomicU64 = AtomicU64::new(0);
static ELAPSED_MS: AtomicU64 = AtomicU64::new(0);
static SLOW_REQUESTS: AtomicU64 = AtomicU64::new(0);
static PROVIDER_FAILURES: AtomicU64 = AtomicU64::new(0);

pub(crate) fn observe(status: u16, elapsed: Duration) {
    REQUESTS.fetch_add(1, Relaxed);
    ELAPSED_MS.fetch_add(elapsed.as_millis() as u64, Relaxed);
    if elapsed >= Duration::from_secs(1) {
        SLOW_REQUESTS.fetch_add(1, Relaxed);
    }
    if status >= 500 {
        SERVER_ERRORS.fetch_add(1, Relaxed);
    } else if status >= 400 {
        CLIENT_ERRORS.fetch_add(1, Relaxed);
    }
}

pub(crate) fn provider_failure() {
    PROVIDER_FAILURES.fetch_add(1, Relaxed);
}

pub fn loopback_address(value: &str) -> Result<SocketAddr, &'static str> {
    value
        .parse::<SocketAddr>()
        .ok()
        .filter(|address| address.ip().is_loopback() && address.port() > 0)
        .ok_or("operator listener must be on loopback")
}

pub fn router(pool: PgPool) -> Router {
    Router::new().route("/status", get(status)).with_state(pool)
}

#[derive(sqlx::FromRow)]
struct Ingestion {
    stale: i64,
    success: i64,
    failure: i64,
    interrupted: i64,
    expired: i64,
    last_success: Option<OffsetDateTime>,
    last_useful: Option<OffsetDateTime>,
}

async fn status(State(pool): State<PgPool>) -> impl IntoResponse {
    let capacity = crate::db::MAX_CONNECTIONS;
    let size = pool.size();
    let idle = pool.num_idle();
    let query = sqlx::query_as::<_, Ingestion>(
        "SELECT
          (SELECT count(*) FROM sources s JOIN source_permissions p ON p.id=s.id
             WHERE p.display AND s.enabled AND (s.last_success_at IS NULL
               OR s.last_success_at<clock_timestamp()-interval '1 hour')) AS stale,
          count(*) FILTER(WHERE status='success' AND finished_at>=clock_timestamp()-interval '1 day') AS success,
          count(*) FILTER(WHERE status='failure' AND finished_at>=clock_timestamp()-interval '1 day') AS failure,
          count(*) FILTER(WHERE status='interrupted' AND finished_at>=clock_timestamp()-interval '1 day') AS interrupted,
          count(*) FILTER(WHERE status='running' AND lease_expires_at<=clock_timestamp()) AS expired,
          max(finished_at) FILTER(WHERE status='success') AS last_success,
          max(finished_at) FILTER(WHERE items_processed>0) AS last_useful
         FROM ingestion_runs",
    );
    let jobs = tokio::time::timeout(Duration::from_millis(800), query.fetch_one(&pool)).await;
    let time = |value: Option<OffsetDateTime>| {
        value.and_then(|ts| {
            ts.format(&time::format_description::well_known::Rfc3339)
                .ok()
        })
    };
    let ingestion: Option<Value> = jobs.ok().and_then(Result::ok).map(|row| {
        json!({
            "stale_sources":row.stale, "success_24h":row.success,"failure_24h":row.failure,
            "interrupted_24h":row.interrupted,"expired_claims":row.expired,
            "last_success_at":time(row.last_success),"last_useful_ingest_at":time(row.last_useful),
        })
    });
    (
        [(
            axum::http::header::CACHE_CONTROL,
            HeaderValue::from_static("private, no-store"),
        )],
        Json(json!({
             "http":{"requests":REQUESTS.load(Relaxed),"client_errors":CLIENT_ERRORS.load(Relaxed),
               "server_errors":SERVER_ERRORS.load(Relaxed),"elapsed_ms":ELAPSED_MS.load(Relaxed),
               "requests_at_least_one_second":SLOW_REQUESTS.load(Relaxed)},
             "provider":{"failures":PROVIDER_FAILURES.load(Relaxed)},
             "database":{"probe_ok":ingestion.is_some(),"pool_capacity":capacity,"pool_connections":size,
               "pool_idle":idle,"pool_saturated":size==capacity && idle==0},
             "ingestion":ingestion,
        })),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn operator_listener_rejects_non_loopback_and_ephemeral_ports() {
        for addr in [
            "0.0.0.0:8081",
            "192.0.2.1:8081",
            "localhost:8081",
            "127.0.0.1:0",
            "[::]:8081",
        ] {
            assert!(loopback_address(addr).is_err());
        }
        for addr in ["127.0.0.1:8081", "[::1]:8081"] {
            assert!(loopback_address(addr).is_ok());
        }
    }
}
