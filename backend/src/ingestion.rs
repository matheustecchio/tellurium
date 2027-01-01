//! Policy-gated, transactional ingestion shared by the fixture CLI and worker.
mod adapters;
mod editorial;
mod fixture_wire;
mod public_data;
pub(crate) use fixture_wire::follow_ups;
mod scheduler;
mod temporal;
pub use adapters::{parse_ecb, parse_usgs};
pub(crate) use editorial::publication as editorial_identity;
pub use editorial::{parse_reviewed_briefs, EditorialPriority, BRIEF_LIMIT};
pub use scheduler::{cycle, heartbeat, WorkerConfig};
pub use temporal::EventTiming;

use crate::{article::Articles, seed::Bulletin};
use sqlx::{PgPool, Postgres, Transaction};
use time::OffsetDateTime;

#[derive(Clone, Debug)]
pub struct Report {
    pub id: String,
    pub story: String,
    pub source: String,
    pub topic: String,
    pub publisher: String,
    pub byline: Option<String>,
    pub title: String,
    pub title_pt: String,
    pub summary: String,
    pub summary_pt: String,
    pub context: String,
    pub context_pt: String,
    pub article: Option<Articles>,
    pub value: String,
    pub value_pt: String,
    pub status: String,
    pub editorial_priority: EditorialPriority,
    pub published: OffsetDateTime,
    pub publication_date_only: bool,
    pub event: Option<OffsetDateTime>,
    pub event_timing: EventTiming,
    pub url: String,
    pub synthetic: bool,
}

#[derive(sqlx::FromRow)]
struct CurrentStory {
    revision: i32,
    current_value: String,
    updated_at: OffsetDateTime,
    status: String,
    event_at: Option<OffsetDateTime>,
}

fn invalid() -> sqlx::Error {
    sqlx::Error::Protocol("ingestion input or source policy rejected".into())
}
fn identifier(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 160
        && s.bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}
impl Report {
    fn validate(&self) -> Result<(), sqlx::Error> {
        let reviewed_publisher = editorial::publisher(&self.source);
        let reviewed_dataset = matches!(
            self.source.as_str(),
            "cso-unemployment" | "eurostat-unemployment" | "oireachtas-acts"
        );
        if !identifier(&self.id)
            || !identifier(&self.story)
            || (reviewed_publisher.is_none()
                && self.editorial_priority != EditorialPriority::Routine
                && !(reviewed_dataset && self.editorial_priority == EditorialPriority::Standard))
            || (self.editorial_priority == EditorialPriority::Urgent
                && (self.status != "confirmed" || self.publication_date_only))
            || (self.event_timing == EventTiming::Undated) != self.event.is_none()
            || (self.event_timing == EventTiming::DateOnly
                && !self.event.is_some_and(|date| {
                    date.offset() == time::UtcOffset::UTC && date.time() == time::Time::MIDNIGHT
                }))
            || !matches!(self.status.as_str(), "confirmed" | "disputed" | "unknown")
            || !matches!(
                self.topic.as_str(),
                "transport"
                    | "climate"
                    | "science"
                    | "economy"
                    | "culture"
                    | "technology"
                    | "public-affairs"
            )
            || [
                &self.title,
                &self.title_pt,
                &self.summary,
                &self.summary_pt,
                &self.context,
                &self.context_pt,
                &self.value,
                &self.value_pt,
                &self.publisher,
            ]
            .iter()
            .any(|s| {
                s.is_empty()
                    || s.len() > 4000
                    || s.chars().any(|c| c.is_control() || c == '<' || c == '>')
            })
        {
            return Err(invalid());
        }
        if self
            .article
            .as_ref()
            .is_some_and(|article| !article.valid())
        {
            return Err(invalid());
        }
        let valid_byline = self.byline.as_ref().is_some_and(|credit| {
            !credit.trim().is_empty()
                && credit.len() <= 160
                && !credit
                    .chars()
                    .any(|c| c.is_control() || c == '<' || c == '>')
        });
        if self.byline.is_some() && !valid_byline {
            return Err(invalid());
        }
        let allowed = match self.source.as_str() {
            "harbour-transit" | "northbank-bulletin" | "civic-desk" => {
                self.synthetic && self.url == format!("/api/v1/evidence/{}", self.id)
            }
            "usgs" => {
                !self.synthetic
                    && self.url
                        == format!(
                            "https://earthquake.usgs.gov/earthquakes/eventpage/{}",
                            self.story.strip_prefix("earthquake-").ok_or_else(invalid)?
                        )
            }
            "ecb" => !self.synthetic && self.url == adapters::ECB_PAGE,
            "cso-unemployment" | "eurostat-unemployment" | "oireachtas-acts" => {
                !self.synthetic && public_data::valid_evidence(self)
            }
            _ if reviewed_publisher == Some(self.publisher.as_str()) => {
                !self.synthetic
                    && valid_byline
                    && editorial::publication(&self.source, &self.url).as_deref()
                        == Some(self.id.as_str())
            }
            _ => false,
        };
        if allowed {
            Ok(())
        } else {
            Err(invalid())
        }
    }
}

// USGS observations historically include the source's timestamp in the
// displayed value. Compare its independent measurements separately.
fn material_value<'a>(source: &str, value: &'a str) -> &'a str {
    if source == "usgs" {
        return value
            .split_once("; event time ")
            .map_or(value, |(facts, _)| facts);
    }
    value
}

pub async fn ingest(pool: &PgPool, b: Bulletin) -> Result<(), sqlx::Error> {
    ingest_reports(pool, vec![crate::seed::report(b)?], false)
        .await
        .map(|_| ())
}

/// Returns newly inserted evidence count, including duplicate factual coverage.
/// External reports require both the caller's opt-in and an enabled reviewed row.
pub async fn ingest_reports(
    pool: &PgPool,
    reports: Vec<Report>,
    live: bool,
) -> Result<u64, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let count = apply(&mut tx, reports, live).await?;
    tx.commit().await?;
    Ok(count)
}

async fn apply(
    tx: &mut Transaction<'_, Postgres>,
    mut reports: Vec<Report>,
    live: bool,
) -> Result<u64, sqlx::Error> {
    reports.sort_by(|a, b| (a.published, &a.id).cmp(&(b.published, &b.id)));
    sqlx::query("SELECT pg_advisory_xact_lock(24001)")
        .execute(&mut **tx)
        .await?;
    let mut count = 0;
    for r in reports {
        r.validate()?;
        let article = r
            .article
            .as_ref()
            .map(serde_json::to_string)
            .transpose()
            .map_err(|_| invalid())?;
        let retired: bool =
            sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM retired_stories WHERE story_id=$1)")
                .bind(&r.story)
                .fetch_one(&mut **tx)
                .await?;
        if retired {
            continue;
        }
        let policy: Option<(bool, String)> = sqlx::query_as(
            "SELECT s.enabled AND p.display,s.kind FROM sources s
             JOIN source_permissions p ON p.id=s.id WHERE s.id=$1 FOR SHARE OF s",
        )
        .bind(&r.source)
        .fetch_optional(&mut **tx)
        .await?;
        if !policy.is_some_and(|(allowed, kind)| {
            allowed
                && ((r.synthetic && kind == "fixture")
                    || (!r.synthetic && matches!(kind.as_str(), "official" | "editorial") && live))
        }) {
            return Err(invalid());
        }
        let identity: Option<(String, String)> =
            sqlx::query_as("SELECT story_id, source_id FROM evidence WHERE id=$1")
                .bind(&r.id)
                .fetch_optional(&mut **tx)
                .await?;
        if let Some((story, source)) = identity {
            if story != r.story || source != r.source {
                return Err(invalid());
            }
            continue;
        }
        let watermark: Option<OffsetDateTime> =
            sqlx::query_scalar("SELECT max(published_at) FROM evidence WHERE story_id=$1")
                .bind(&r.story)
                .fetch_one(&mut **tx)
                .await?;
        let existing: Option<CurrentStory> = sqlx::query_as(
            "SELECT s.revision, s.current_value, s.updated_at, d.status, s.event_at FROM stories
                s JOIN developments d ON d.story_id=s.id AND d.revision=s.revision
                WHERE s.id=$1 FOR UPDATE OF s",
        )
        .bind(&r.story)
        .fetch_optional(&mut **tx)
        .await?;
        let previous_event = existing.as_ref().and_then(|current| current.event_at);
        let next_event = r.event_timing.canonical(previous_event, r.event);
        let current_report = existing
            .as_ref()
            .is_none_or(|current| r.published > watermark.unwrap_or(current.updated_at));
        // USGS "reviewed" supplies a usable time. It corrects the story clock
        // only when this observation changes an established time.
        let evidence_timing = if r.source == "usgs"
            && r.event_timing == EventTiming::Corrected
            && (!current_report || previous_event.is_none() || previous_event == next_event)
        {
            EventTiming::Observed
        } else {
            r.event_timing
        };
        if existing.is_none() {
            sqlx::query(
                "INSERT INTO stories(id, topic, title, title_pt, summary, summary_pt, context,
                context_pt, event_at, updated_at, revision, current_value,
                synthetic, article) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, 1, $11,
                $12, $13::text::jsonb)",
            )
            .bind(&r.story)
            .bind(&r.topic)
            .bind(&r.title)
            .bind(&r.title_pt)
            .bind(&r.summary)
            .bind(&r.summary_pt)
            .bind(&r.context)
            .bind(&r.context_pt)
            .bind(next_event)
            .bind(r.published)
            .bind(&r.value)
            .bind(r.synthetic)
            .bind(&article)
            .execute(&mut **tx)
            .await?;
        }
        // Preserve the original M1 evidence and timeline presentation as well
        // as its public Bulletin interface and deterministic identifiers.
        let legacy = r.synthetic && r.story == "route-24";
        let evidence_title = if legacy {
            format!("Route 24 departure: {}", r.value)
        } else {
            r.title.clone()
        };
        let evidence_title_pt = if legacy {
            format!("Partida da linha 24: {}", r.value_pt)
        } else {
            r.title_pt.clone()
        };
        let development_title = if legacy {
            "Departure confirmed"
        } else {
            &r.title
        };
        let development_title_pt = if legacy {
            "Partida confirmada"
        } else {
            &r.title_pt
        };
        let detail = if legacy {
            format!(
                "Reported departure is {}. Arrival time is unknown.",
                r.value
            )
        } else {
            r.summary.clone()
        };
        let detail_pt = if legacy {
            format!(
                "A partida informada é às {}. O horário de chegada é desconhecido.",
                r.value_pt
            )
        } else {
            r.summary_pt.clone()
        };
        let inserted = sqlx::query(
            "INSERT INTO evidence(id, story_id, source_id, publisher, title, title_pt, url,
                published_at, attribution, observation, observation_pt, date_only,
                reported_event_at, event_timing)
             SELECT $1, $2, id, $3, $4, $5, $6, $7,
                 COALESCE(attribution || ' · ' || $13::text, attribution),
                 $9, $10, $14, $11, $12
             FROM sources WHERE id=$8 ON CONFLICT (id) DO NOTHING",
        )
        .bind(&r.id)
        .bind(&r.story)
        .bind(&r.publisher)
        .bind(&evidence_title)
        .bind(&evidence_title_pt)
        .bind(&r.url)
        .bind(r.published)
        .bind(&r.source)
        .bind(&detail)
        .bind(&detail_pt)
        .bind(r.event)
        .bind(evidence_timing.label())
        .bind(&r.byline)
        .bind(r.publication_date_only)
        .execute(&mut **tx)
        .await?
        .rows_affected();
        if inserted == 0 {
            // The advisory lock makes this unreachable for our writers. Fail
            // closed if an independent writer races evidence insertion.
            return Err(invalid());
        }
        count += inserted;
        let fact_or_status_changed = existing.as_ref().is_some_and(|current| {
            material_value(&r.source, &current.current_value) != material_value(&r.source, &r.value)
                || current.status != r.status
        });
        if current_report
            && existing
                .as_ref()
                .is_none_or(|current| fact_or_status_changed || current.event_at != next_event)
        {
            let revision = existing.as_ref().map_or(1, |current| current.revision + 1);
            let time_only = existing.is_some() && !fact_or_status_changed;
            let (previous, previous_pt, value, value_pt) = if time_only {
                let format = |time: OffsetDateTime| {
                    time.format(&time::format_description::well_known::Rfc3339)
                        .map_err(|_| invalid())
                };
                let previous = existing
                    .as_ref()
                    .and_then(|current| current.event_at)
                    .map(format)
                    .transpose()?;
                let value = format(next_event.ok_or_else(invalid)?)?;
                (previous.clone(), previous, value.clone(), value)
            } else {
                let previous = existing
                    .as_ref()
                    .map(|current| current.current_value.clone());
                let previous_pt: Option<String> = sqlx::query_scalar(
                    "SELECT new_value_pt FROM developments WHERE story_id=$1 AND NOT time_only
                     ORDER BY revision DESC LIMIT 1",
                )
                .bind(&r.story)
                .fetch_optional(&mut **tx)
                .await?
                .flatten();
                (previous, previous_pt, r.value.clone(), r.value_pt.clone())
            };
            sqlx::query(
                "INSERT INTO developments(story_id, revision, title, title_pt, detail, detail_pt,
                status, previous_value, previous_value_pt, new_value, new_value_pt,
                evidence_id, occurred_at, time_only, editorial_priority)
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)",
            )
            .bind(&r.story)
            .bind(revision)
            .bind(development_title)
            .bind(development_title_pt)
            .bind(&detail)
            .bind(&detail_pt)
            .bind(&r.status)
            .bind(previous)
            .bind(previous_pt)
            .bind(&value)
            .bind(&value_pt)
            .bind(&r.id)
            .bind(r.published)
            .bind(time_only)
            .bind(r.editorial_priority.label())
            .execute(&mut **tx)
            .await?;
            sqlx::query(
                "UPDATE stories SET revision=$2, current_value=$3, title=$4, title_pt=$5, summary=$6,
                summary_pt=$7, context=$8, context_pt=$9, event_at=$10,
                updated_at=$11, article=$12::text::jsonb WHERE id=$1",
            )
            .bind(&r.story)
            .bind(revision)
            .bind(&r.value)
            .bind(&r.title)
            .bind(&r.title_pt)
            .bind(&r.summary)
            .bind(&r.summary_pt)
            .bind(&r.context)
            .bind(&r.context_pt)
            .bind(next_event)
            .bind(r.published)
            .bind(&article)
            .execute(&mut **tx)
            .await?;
            if let Some(article) = &r.article {
                // Every citation must open evidence that belongs to this story.
                let cited = article.citations();
                let known: i64 = sqlx::query_scalar(
                    "SELECT count(*) FROM evidence WHERE story_id=$1 AND id=ANY($2)",
                )
                .bind(&r.story)
                .bind(&cited)
                .fetch_one(&mut **tx)
                .await?;
                if known != cited.len() as i64 {
                    return Err(invalid());
                }
            }
        }
    }
    Ok(count)
}
