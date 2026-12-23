use crate::dto::{Story, StorySummary};
use sqlx::{postgres::PgPoolOptions, PgPool};
pub async fn connect(url: &str) -> Result<PgPool, sqlx::Error> {
    let pool = PgPoolOptions::new().max_connections(8).connect(url).await?;
    sqlx::migrate!().run(&pool).await?;
    Ok(pool)
}
macro_rules! summaries {
    ($suffix:literal) => {
        concat!(
            "SELECT s.id, s.topic, s.title, s.summary, s.updated_at, s.event_at, s.revision,
                    CASE WHEN r.revision IS NULL THEN 0 ELSE s.revision-r.revision END AS unread_count,
                    (SELECT count(DISTINCT publisher) FROM evidence e WHERE e.story_id=s.id) AS source_count,
                    r.revision AS read_revision, false AS bookmarked, r.read_at, s.synthetic, s.ai_allowed,
                    d.status AS latest_status
             FROM visible_stories s
             JOIN developments d ON d.story_id=s.id AND d.revision=s.revision
             LEFT JOIN reads r ON r.story_id=s.id AND r.reader_id='demo'",
            $suffix
        )
    };
}
pub async fn list(pool: &PgPool) -> Result<Vec<StorySummary>, sqlx::Error> {
    sqlx::query_as(summaries!(" ORDER BY s.updated_at DESC,s.id"))
        .fetch_all(pool)
        .await
}
pub async fn story(pool: &PgPool, id: &str) -> Result<Option<Story>, sqlx::Error> {
    // One repeatable-read snapshot keeps revision, timeline and citations consistent.
    let mut tx = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
        .execute(&mut *tx)
        .await?;
    let summary = sqlx::query_as(summaries!(" WHERE s.id=$1"))
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?;
    let Some(summary) = summary else {
        return Ok(None);
    };
    let context = sqlx::query_scalar("SELECT context FROM stories WHERE id=$1")
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    let timeline = sqlx::query_as("SELECT revision,title,detail,status,previous_value,new_value,evidence_id,occurred_at FROM developments WHERE story_id=$1 ORDER BY revision DESC").bind(id).fetch_all(&mut *tx).await?;
    let sources = sqlx::query_as("SELECT id,publisher,title,url,published_at,attribution FROM evidence WHERE story_id=$1 ORDER BY published_at,id").bind(id).fetch_all(&mut *tx).await?;
    tx.commit().await?;
    Ok(Some(Story {
        summary,
        context,
        timeline,
        sources,
    }))
}
pub async fn read(
    pool: &PgPool,
    id: &str,
    revision: i32,
    at: chrono::DateTime<chrono::Utc>,
) -> Result<Option<bool>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let current: Option<i32> =
        sqlx::query_scalar("SELECT revision FROM stories WHERE id=$1 FOR UPDATE")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
    let Some(current) = current else {
        return Ok(None);
    };
    if revision < 1 || revision > current {
        return Ok(Some(false));
    }
    sqlx::query("INSERT INTO reads(reader_id,story_id,revision,read_at) VALUES ('demo',$1,$2,$3) ON CONFLICT(reader_id,story_id) DO UPDATE SET revision=EXCLUDED.revision,read_at=EXCLUDED.read_at WHERE reads.revision < EXCLUDED.revision").bind(id).bind(revision).bind(at).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Some(true))
}
