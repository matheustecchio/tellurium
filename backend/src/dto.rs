use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
#[derive(Serialize, Deserialize, sqlx::FromRow)]
pub struct StorySummary {
    pub id: String,
    pub topic: String,
    pub title: String,
    pub summary: String,
    pub updated_at: DateTime<Utc>,
    pub event_at: Option<DateTime<Utc>>,
    pub revision: i32,
    pub unread_count: i32,
    pub source_count: i64,
    pub read_revision: Option<i32>,
    pub bookmarked: bool,
    pub read_at: Option<DateTime<Utc>>,
    pub synthetic: bool,
    pub ai_allowed: bool,
    pub latest_status: String,
}
#[derive(Serialize, Deserialize, sqlx::FromRow)]
pub struct Evidence {
    pub id: String,
    pub publisher: String,
    pub title: String,
    pub url: String,
    pub published_at: DateTime<Utc>,
    pub attribution: String,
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
    pub occurred_at: DateTime<Utc>,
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
