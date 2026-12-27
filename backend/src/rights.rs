//! Monotonic source restrictions and bounded retirement, used by the operator CLI.
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Postgres, Transaction};
use time::Date;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, sqlx::FromRow)]
#[serde(deny_unknown_fields)]
pub struct Decision {
    pub id: String,
    pub source_id: String,
    pub action: String,
    pub reviewer: String,
    pub policy_version: String,
    pub scope: String,
    pub terms_url: String,
    #[serde(with = "date")]
    pub decided_at: Date,
    #[serde(with = "date")]
    pub next_review_at: Date,
}

mod date {
    use serde::{de::Error, Deserialize, Deserializer};
    use time::{macros::format_description, Date};

    pub fn deserialize<'de, D: Deserializer<'de>>(input: D) -> Result<Date, D::Error> {
        Date::parse(
            &String::deserialize(input)?,
            format_description!("[year]-[month]-[day]"),
        )
        .map_err(D::Error::custom)
    }
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Inventory {
    pub stories: i64,
    pub summaries_en: i64,
    pub localized_summaries: i64,
    pub timeline_entries: i64,
    pub observations_en: i64,
    pub localized_observations: i64,
    pub evidence_from_source: i64,
    pub evidence_from_other_sources: i64,
    pub search_entries_and_source_counts: i64,
    pub read_cursors: i64,
    pub bookmarks: i64,
}

fn invalid() -> sqlx::Error {
    sqlx::Error::Protocol("invalid source rights operation".into())
}

pub async fn inventory(pool: &PgPool, source: &str) -> Result<Inventory, sqlx::Error> {
    sqlx::query_as(
        "WITH affected AS (SELECT DISTINCT story_id FROM evidence WHERE source_id=$1)
         SELECT
           (SELECT count(*) FROM affected) AS stories,
           (SELECT count(*) FROM stories s JOIN affected a ON a.story_id=s.id) AS summaries_en,
           (SELECT count(s.summary_pt) FROM stories s JOIN affected a ON a.story_id=s.id) AS localized_summaries,
           (SELECT count(*) FROM developments d JOIN affected a USING (story_id)) AS timeline_entries,
           (SELECT count(e.observation) FROM evidence e JOIN affected a USING (story_id)) AS observations_en,
           (SELECT count(e.observation_pt) FROM evidence e JOIN affected a USING (story_id)) AS localized_observations,
           (SELECT count(*) FROM evidence e JOIN affected a USING (story_id) WHERE e.source_id=$1) AS evidence_from_source,
           (SELECT count(*) FROM evidence e JOIN affected a USING (story_id) WHERE e.source_id<>$1) AS evidence_from_other_sources,
           (SELECT count(*) FROM affected) AS search_entries_and_source_counts,
           (SELECT count(*) FROM reads r JOIN affected a USING (story_id)) AS read_cursors,
           (SELECT count(*) FROM bookmarks b JOIN affected a USING (story_id)) AS bookmarks
         WHERE EXISTS (SELECT 1 FROM sources WHERE id=$1)",
    )
    .bind(source)
    .fetch_one(pool)
    .await
}

async fn maintenance(pool: &PgPool) -> Result<Transaction<'_, Postgres>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    // Drain in-flight external analysis before updating the policy. Then wait
    // for the active ingestion cycle and exclude new writes during maintenance.
    sqlx::query("SELECT pg_advisory_xact_lock(24002)")
        .execute(&mut *tx)
        .await?;
    sqlx::query("SELECT pg_advisory_xact_lock(24001)")
        .execute(&mut *tx)
        .await?;
    Ok(tx)
}

pub async fn apply(pool: &PgPool, decision: &Decision) -> Result<bool, sqlx::Error> {
    let token = |value: &str| {
        !value.is_empty()
            && value.len() <= 80
            && value
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-._@".contains(&b))
    };
    let url = reqwest::Url::parse(&decision.terms_url).map_err(|_| invalid())?;
    if !token(&decision.id)
        || !token(&decision.source_id)
        || !token(&decision.reviewer)
        || !token(&decision.policy_version)
        || decision.scope.trim().is_empty()
        || decision.scope.len() > 400
        || decision.scope.chars().any(char::is_control)
        || decision.terms_url.len() > 512
        || url.scheme() != "https"
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || decision.next_review_at <= decision.decided_at
        || decision.decided_at > time::OffsetDateTime::now_utc().date()
    {
        return Err(invalid());
    }
    let (pause, ai, display, storage) = match decision.action.as_str() {
        "pause" => (true, false, false, false),
        "withdraw-ai" => (false, true, false, false),
        "withdraw-display" => (true, true, true, false),
        "revoke-storage" => (true, true, true, true),
        _ => return Err(invalid()),
    };
    let mut tx = maintenance(pool).await?;
    if let Some(recorded) = sqlx::query_as::<_, Decision>(
        "SELECT id,source_id,action,reviewer,policy_version,scope,terms_url,decided_at,next_review_at
         FROM source_rights_decisions WHERE id=$1",
    ).bind(&decision.id).fetch_optional(&mut *tx).await? {
        return if recorded == *decision { Ok(false) } else { Err(invalid()) };
    }
    sqlx::query(
        "INSERT INTO source_rights_decisions
         (id,source_id,action,reviewer,policy_version,scope,terms_url,decided_at,next_review_at)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)",
    )
    .bind(&decision.id)
    .bind(&decision.source_id)
    .bind(&decision.action)
    .bind(&decision.reviewer)
    .bind(&decision.policy_version)
    .bind(&decision.scope)
    .bind(&decision.terms_url)
    .bind(decision.decided_at)
    .bind(decision.next_review_at)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "UPDATE sources SET enabled=enabled AND NOT $2, allow_ai=allow_ai AND NOT $3,
         allow_display=allow_display AND NOT $4, allow_storage=allow_storage AND NOT $5
         WHERE id=$1",
    )
    .bind(&decision.source_id)
    .bind(pause)
    .bind(ai)
    .bind(display)
    .bind(storage)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(true)
}

// Delete complete dependency groups. Their derived summaries can embed removed
// facts even where a remaining publication corroborates one claim.
pub async fn purge_batch(pool: &PgPool, id: &str) -> Result<u64, sqlx::Error> {
    let mut tx = maintenance(pool).await?;
    let source: String = sqlx::query_scalar(
        "SELECT d.source_id FROM source_rights_decisions d JOIN sources s ON s.id=d.source_id
         WHERE d.id=$1 AND d.action='revoke-storage' AND NOT s.allow_storage",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    let ids: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT story_id FROM evidence WHERE source_id=$1 ORDER BY story_id LIMIT 50",
    )
    .bind(&source)
    .fetch_all(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO retired_stories (story_id,decision_id)
                 SELECT unnest($1::text[]),$2 ON CONFLICT DO NOTHING",
    )
    .bind(&ids)
    .bind(id)
    .execute(&mut *tx)
    .await?;
    // Remove developments before their evidence. Foreign keys remove story
    // bookmarks and reads, leaving accounts, follows and other stories intact.
    sqlx::query("DELETE FROM developments WHERE story_id=ANY($1)")
        .bind(&ids)
        .execute(&mut *tx)
        .await?;
    let count = sqlx::query("DELETE FROM stories WHERE id=ANY($1)")
        .bind(&ids)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    sqlx::query("UPDATE source_rights_decisions SET stories_purged=stories_purged+$2 WHERE id=$1")
        .bind(id)
        .bind(count as i64)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(count)
}
