use crate::dto::{Story, StorySummary};
use sqlx_postgres::{PgPool, PgPoolOptions};
use time::OffsetDateTime;
pub mod accounts;
pub mod registry;

pub const MAX_CONNECTIONS: u32 = 8;

pub async fn connect(url: &str) -> Result<PgPool, sqlx::Error> {
    let pool = PgPoolOptions::new()
        .max_connections(MAX_CONNECTIONS)
        .connect(url)
        .await?;
    crate::migrations::migrator().run(&pool).await?;
    Ok(pool)
}

macro_rules! summaries {
    ($suffix:literal) => { summaries!("", "", $suffix) };
    ($prefix:literal, $extra:literal, $suffix:literal) => { concat!(
        $prefix,
        "SELECT s.id, s.number, s.topic,
                CASE WHEN $2='pt-BR' THEN COALESCE(s.title_pt,s.title) ELSE s.title END AS title,
                CASE WHEN $2='pt-BR' THEN COALESCE(s.summary_pt,s.summary) ELSE s.summary END AS summary,
                s.updated_at, s.event_at, s.revision,
                CASE WHEN r.revision IS NULL THEN 0 ELSE s.revision-r.revision END AS unread_count,
                (SELECT count(DISTINCT publisher) FROM evidence e WHERE e.story_id=s.id) AS source_count,
                r.revision AS read_revision, b.story_id IS NOT NULL AS bookmarked,
                r.read_at, s.synthetic, s.ai_allowed, d.status AS latest_status, latest.date_only,
                src.kind AS source_kind", $extra, "
         FROM visible_stories s
         JOIN developments d ON d.story_id=s.id AND d.revision=s.revision
         JOIN evidence latest ON latest.id=d.evidence_id AND latest.story_id=s.id
         JOIN sources src ON src.id=latest.source_id
         LEFT JOIN reads r ON r.story_id=s.id AND r.reader_id=$1
         LEFT JOIN bookmarks b ON b.story_id=s.id AND b.reader_id=$1
         LEFT JOIN follows f ON f.topic=s.topic AND f.reader_id=$1", $suffix)
    };
}

#[derive(serde::Deserialize)]
#[serde(default)]
pub struct FeedQuery {
    pub lang: String,
    pub q: String,
    pub topic: String,
    pub view: String,
    pub limit: i64,
    pub offset: i64,
}
impl Default for FeedQuery {
    fn default() -> Self {
        Self {
            lang: "en".into(),
            q: String::new(),
            topic: String::new(),
            view: "home".into(),
            limit: 30,
            offset: 0,
        }
    }
}
impl FeedQuery {
    pub fn valid(&self) -> bool {
        matches!(self.lang.as_str(), "en" | "pt-BR")
            && self.q.chars().count() <= 120
            && self.topic.len() <= 120
            && matches!(
                self.view.as_str(),
                "home" | "latest" | "following" | "bookmarks" | "history" | "updates"
            )
            && (1..=100).contains(&self.limit)
            && (0..=10000).contains(&self.offset)
    }
    pub fn personal(&self) -> bool {
        matches!(
            self.view.as_str(),
            "following" | "bookmarks" | "history" | "updates"
        )
    }
}

pub async fn list(pool: &PgPool) -> Result<Vec<StorySummary>, sqlx::Error> {
    list_for(pool, None, &FeedQuery::default()).await
}
pub async fn list_for(
    pool: &PgPool,
    reader: Option<&str>,
    query: &FeedQuery,
) -> Result<Vec<StorySummary>, sqlx::Error> {
    if query.view == "home" && query.q.is_empty() && query.topic.is_empty() {
        return home(pool, reader, query).await;
    }
    list_rows(pool, reader, query, false).await
}

pub(crate) async fn assistant_list(
    pool: &PgPool,
    query: &FeedQuery,
) -> Result<Vec<StorySummary>, sqlx::Error> {
    list_rows(pool, None, query, true).await
}

async fn list_rows(
    pool: &PgPool,
    reader: Option<&str>,
    query: &FeedQuery,
    assistant: bool,
) -> Result<Vec<StorySummary>, sqlx::Error> {
    sqlx::query_as(summaries!(
        "
        WHERE ($3='' OR strpos(
                  lower(s.title || ' ' || s.summary || ' ' ||
                        COALESCE(s.title_pt,'') || ' ' || COALESCE(s.summary_pt,'')),
                  lower($3))>0)
          AND ($4='' OR s.topic=$4)
          AND ($5<>'following' OR f.topic IS NOT NULL)
          AND ($5<>'bookmarks' OR b.story_id IS NOT NULL)
          AND ($5<>'history' OR r.story_id IS NOT NULL)
          AND ($5<>'updates' OR r.revision < s.revision)
          AND (NOT $8 OR EXISTS (
                SELECT 1 FROM story_model_access access
                WHERE access.id=s.id AND access.hosted_ai_allowed))
        ORDER BY CASE WHEN $5='home' THEN (f.topic IS NOT NULL)::int ELSE 0 END DESC,
                 CASE WHEN $5='home' AND r.revision<s.revision THEN 1 ELSE 0 END DESC,
                 CASE WHEN $5='history' THEN r.read_at END DESC,
                 CASE WHEN $5='bookmarks' THEN b.created_at END DESC,
                 s.updated_at DESC, s.id
        LIMIT $6 OFFSET $7"
    ))
    .bind(reader)
    .bind(&query.lang)
    .bind(&query.q)
    .bind(&query.topic)
    .bind(&query.view)
    .bind(query.limit)
    .bind(query.offset)
    .bind(assistant)
    .fetch_all(pool)
    .await
}

async fn home(
    pool: &PgPool,
    reader: Option<&str>,
    query: &FeedQuery,
) -> Result<Vec<StorySummary>, sqlx::Error> {
    // Order the whole edition before paging. Only ordinary stories from the
    // last 30 days share publisher slots. Personal and urgent rows use none.
    sqlx::query_as(summaries!(
        "WITH candidates AS (",
        ",
          latest.publisher,
          f.topic IS NOT NULL AS followed,
          s.updated_at >= now() - interval '30 days' AS recent,
          d.editorial_priority='standard'
            AND s.updated_at >= now() - interval '7 days' AS recent_reporting,
          CASE
            WHEN d.editorial_priority='urgent' AND s.updated_at >= now() - interval '24 hours' THEN 2
            WHEN d.editorial_priority IN ('urgent', 'consequential')
                 AND s.updated_at >= now() - interval '7 days' THEN 1
            ELSE 0
          END AS priority",
        "
        ), edition AS (
          SELECT *, recent AND priority=0 AND NOT followed AND unread_count=0 AS shares_slots
          FROM candidates
        )
        SELECT * FROM edition
        ORDER BY priority DESC, followed DESC, (unread_count > 0) DESC,
                 CASE WHEN shares_slots THEN
                   (row_number() OVER (PARTITION BY shares_slots,publisher
                      ORDER BY recent_reporting DESC,updated_at DESC,id) - 1) / 2
                 END NULLS LAST,
                 recent_reporting DESC, updated_at DESC, id
        LIMIT $3 OFFSET $4"
    ))
    .bind(reader)
    .bind(&query.lang)
    .bind(query.limit)
    .bind(query.offset)
    .fetch_all(pool)
    .await
}
pub async fn story(pool: &PgPool, id: &str) -> Result<Option<Story>, sqlx::Error> {
    story_for(pool, None, id, "en").await
}
pub async fn story_for(
    pool: &PgPool,
    reader: Option<&str>,
    id: &str,
    lang: &str,
) -> Result<Option<Story>, sqlx::Error> {
    story_by_key(pool, reader, lang, StoryKey::Id(id)).await
}

pub(crate) async fn assistant_story(
    pool: &PgPool,
    number: i32,
    lang: &str,
) -> Result<Option<Story>, sqlx::Error> {
    story_by_key(pool, None, lang, StoryKey::AssistantNumber(number)).await
}

enum StoryKey<'a> {
    Id(&'a str),
    AssistantNumber(i32),
}

async fn story_by_key(
    pool: &PgPool,
    reader: Option<&str>,
    lang: &str,
    key: StoryKey<'_>,
) -> Result<Option<Story>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
        .execute(&mut *tx)
        .await?;
    let (id, number) = match key {
        StoryKey::Id(id) => (Some(id), None),
        StoryKey::AssistantNumber(number) => (None, Some(number)),
    };
    let summary: Option<StorySummary> = sqlx::query_as(summaries!(
        " WHERE s.id=$3 OR (s.number=$4 AND EXISTS (
                SELECT 1 FROM story_model_access access
                WHERE access.id=s.id AND access.hosted_ai_allowed))"
    ))
    .bind(reader)
    .bind(lang)
    .bind(id)
    .bind(number)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(summary) = summary else {
        return Ok(None);
    };
    let id = &summary.id;
    let (context, article): (String, Option<String>) = sqlx::query_as(
        "
        SELECT CASE WHEN $2='pt-BR' THEN COALESCE(context_pt,context) ELSE context END,
               (article->$2)::text
        FROM visible_stories WHERE id=$1",
    )
    .bind(id)
    .bind(lang)
    .fetch_one(&mut *tx)
    .await?;
    let article = article
        .map(|value| serde_json::from_str(&value))
        .transpose()
        .map_err(|error| sqlx::Error::Decode(Box::new(error)))?;
    let timeline = sqlx::query_as("
        SELECT revision,
               CASE WHEN $2='pt-BR' THEN COALESCE(title_pt,title) ELSE title END AS title,
               CASE WHEN $2='pt-BR' THEN COALESCE(detail_pt,detail) ELSE detail END AS detail,
               status,
               CASE WHEN $2='pt-BR' THEN COALESCE(previous_value_pt,previous_value) ELSE previous_value END AS previous_value,
               CASE WHEN $2='pt-BR' THEN COALESCE(new_value_pt,new_value) ELSE new_value END AS new_value,
               evidence_id, occurred_at, time_only
        FROM developments WHERE story_id=$1 ORDER BY revision DESC")
        .bind(id)
        .bind(lang)
        .fetch_all(&mut *tx)
        .await?;
    let sources = sqlx::query_as("
        SELECT e.id,e.publisher,CASE WHEN $2='pt-BR' THEN COALESCE(e.title_pt,e.title) ELSE e.title END AS title,
               e.url,e.published_at,e.attribution,e.date_only,e.reported_event_at,e.event_timing,
               licensed.license_url,
               CASE WHEN $2='pt-BR' THEN COALESCE(e.observation_pt,e.observation) ELSE e.observation END AS observation
        FROM evidence e LEFT JOIN evidence_licenses licensed ON licensed.id=e.source_id
        WHERE e.story_id=$1 ORDER BY e.published_at,e.id")
        .bind(id)
        .bind(lang)
        .fetch_all(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Some(Story {
        summary,
        context,
        article,
        timeline,
        sources,
    }))
}

// Compatibility for the local fixture CLI only. Never call this from HTTP handlers.
pub async fn read(
    pool: &PgPool,
    id: &str,
    revision: i32,
    at: OffsetDateTime,
) -> Result<Option<bool>, sqlx::Error> {
    read_for(pool, "demo", id, revision, at).await
}
pub async fn read_for(
    pool: &PgPool,
    reader_id: &str,
    id: &str,
    revision: i32,
    at: OffsetDateTime,
) -> Result<Option<bool>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let current: Option<i32> = sqlx::query_scalar(
        "
        SELECT s.revision FROM stories s
        WHERE s.id=$1 AND EXISTS (SELECT 1 FROM visible_stories v WHERE v.id=s.id)
        FOR UPDATE OF s",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(current) = current else {
        return Ok(None);
    };
    if revision < 1 || revision > current {
        return Ok(Some(false));
    }
    sqlx::query(
        "
        INSERT INTO reads (reader_id,story_id,revision,read_at) VALUES ($1,$2,$3,$4)
        ON CONFLICT (reader_id,story_id) DO UPDATE
        SET revision=EXCLUDED.revision, read_at=GREATEST(reads.read_at,EXCLUDED.read_at)
        WHERE reads.revision<=EXCLUDED.revision",
    )
    .bind(reader_id)
    .bind(id)
    .bind(revision)
    .bind(at)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Some(true))
}

pub async fn bookmark(
    pool: &PgPool,
    reader: &str,
    id: &str,
    enabled: bool,
) -> Result<bool, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let exists: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM visible_stories WHERE id=$1)")
            .bind(id)
            .fetch_one(&mut *tx)
            .await?;
    if !exists {
        return Ok(false);
    }
    if enabled {
        sqlx::query(
            "INSERT INTO bookmarks (reader_id,story_id) VALUES ($1,$2) ON CONFLICT DO NOTHING",
        )
        .bind(reader)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    } else {
        sqlx::query("DELETE FROM bookmarks WHERE reader_id=$1 AND story_id=$2")
            .bind(reader)
            .bind(id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(true)
}
