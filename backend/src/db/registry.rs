use serde::Serialize;
use sqlx::PgPool;
use time::OffsetDateTime;
#[derive(Serialize, sqlx::FromRow)]
pub struct Source {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub terms_url: String,
    pub license_url: Option<String>,
    pub attribution: String,
    pub review_status: String,
    pub reviewed_at: Option<time::Date>,
    pub allow_storage: bool,
    pub allow_display: bool,
    pub allow_ai: bool,
    pub enabled: bool,
    #[serde(with = "time::serde::rfc3339::option")]
    pub last_attempt_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub last_success_at: Option<OffsetDateTime>,
    pub last_error: Option<String>,
    pub failure_count: i32,
    #[serde(with = "time::serde::rfc3339::option")]
    pub next_attempt_at: Option<OffsetDateTime>,
    pub items_processed: i32,
}
pub async fn sources(pool: &PgPool) -> Result<Vec<Source>, sqlx::Error> {
    sqlx::query_as("
        SELECT s.id,name,kind,terms_url,license_url,attribution,review_status,reviewed_at,
               p.storage AS allow_storage,p.display AS allow_display,p.ai AS allow_ai,
               enabled AND p.display AS enabled,last_attempt_at,last_success_at,
               CASE WHEN EXISTS (SELECT 1 FROM ingestion_runs r WHERE r.source_id=s.id AND
                    r.status='running' AND r.lease_expires_at<=clock_timestamp())
                    OR last_error='interrupted' THEN 'Source attempt interrupted'
                    WHEN last_error IS NOT NULL THEN 'Source temporarily unavailable' END AS last_error,
               failure_count,next_attempt_at,items_processed
        FROM sources s JOIN source_permissions p ON p.id=s.id ORDER BY name,s.id").fetch_all(pool).await
}
#[derive(Serialize, sqlx::FromRow)]
pub struct Topic {
    pub id: String,
    pub name: String,
    pub followed: bool,
}
pub async fn topics(
    pool: &PgPool,
    reader: Option<&str>,
    lang: &str,
) -> Result<Vec<Topic>, sqlx::Error> {
    sqlx::query_as(
        "
        SELECT t.id,CASE WHEN $2='pt-BR' THEN COALESCE(t.name_pt,t.name) ELSE t.name END AS name,
               f.topic IS NOT NULL AS followed
        FROM topics t LEFT JOIN follows f ON f.topic=t.id AND f.reader_id=$1 ORDER BY t.id",
    )
    .bind(reader)
    .bind(lang)
    .fetch_all(pool)
    .await
}
pub async fn follow(
    pool: &PgPool,
    reader: &str,
    id: &str,
    enabled: bool,
) -> Result<bool, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let exists: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM topics WHERE id=$1)")
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    if !exists {
        return Ok(false);
    }
    if enabled {
        sqlx::query("INSERT INTO follows (reader_id,topic) VALUES ($1,$2) ON CONFLICT DO NOTHING")
            .bind(reader)
            .bind(id)
            .execute(&mut *tx)
            .await?;
    } else {
        sqlx::query("DELETE FROM follows WHERE reader_id=$1 AND topic=$2")
            .bind(reader)
            .bind(id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(true)
}
pub enum EnableResult {
    Missing,
    Denied,
    Changed,
}
// Serialize against ingestion's source row lock.
pub async fn enable(
    pool: &PgPool,
    id: &str,
    enabled: bool,
    live_allowed: bool,
) -> Result<EnableResult, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let policy: Option<(String, bool)> = sqlx::query_as(
        "
        SELECT s.kind,p.display FROM sources s JOIN source_permissions p ON p.id=s.id WHERE s.id=$1 FOR UPDATE OF s",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((kind, display)) = policy else {
        return Ok(EnableResult::Missing);
    };
    if enabled && (!display || kind == "discovery" || (kind == "official" && !live_allowed)) {
        return Ok(EnableResult::Denied);
    }
    sqlx::query("UPDATE sources SET enabled=$2 WHERE id=$1")
        .bind(id)
        .bind(enabled)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(EnableResult::Changed)
}
