use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
#[derive(Serialize, Deserialize, sqlx::FromRow)]
pub struct StorySummary {
    pub id: String,
    pub topic: String,
    pub title: String,
    pub summary: String,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    pub event_at: Option<OffsetDateTime>,
    pub revision: i32,
    pub unread_count: i32,
    pub source_count: i64,
    pub read_revision: Option<i32>,
    pub bookmarked: bool,
    #[serde(with = "time::serde::rfc3339::option")]
    pub read_at: Option<OffsetDateTime>,
    pub synthetic: bool,
    pub ai_allowed: bool,
    pub latest_status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_kind: Option<String>,
    #[serde(default)]
    pub date_only: bool,
}
#[derive(Serialize, Deserialize, sqlx::FromRow)]
pub struct Evidence {
    pub id: String,
    pub publisher: String,
    pub title: String,
    pub url: String,
    #[serde(with = "time::serde::rfc3339")]
    pub published_at: OffsetDateTime,
    pub attribution: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub license_url: Option<String>,
    pub observation: Option<String>,
    #[serde(default)]
    pub date_only: bool,
    #[serde(default, with = "time::serde::rfc3339::option")]
    pub reported_event_at: Option<OffsetDateTime>,
    #[serde(default)]
    pub event_timing: String,
}
#[derive(Serialize, Deserialize, sqlx::FromRow)]
pub struct Development {
    pub revision: i32,
    pub title: String,
    pub detail: String,
    pub status: String,
    pub previous_value: Option<String>,
    pub new_value: String,
    pub evidence_id: String,
    #[serde(default)]
    pub time_only: bool,
    #[serde(with = "time::serde::rfc3339")]
    pub occurred_at: OffsetDateTime,
}
#[derive(Serialize, Deserialize)]
pub struct Story {
    #[serde(flatten)]
    pub summary: StorySummary,
    pub context: String,
    pub timeline: Vec<Development>,
    pub sources: Vec<Evidence>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnalysisRequest {
    #[serde(default)]
    pub context: String,
    pub consent: bool,
    pub revision: Option<i32>,
    pub provider: Option<String>,
    pub model: Option<String>,
    pub endpoint: Option<String>,
}
#[derive(Serialize)]
pub struct Analysis {
    pub provider: String,
    pub model: String,
    pub reporting: String,
    pub text: String,
    pub question: Option<String>,
    pub evidence_ids: Vec<String>,
    pub used_context: bool,
}
