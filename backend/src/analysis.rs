use crate::dto::{Analysis, AnalysisRequest, Story};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
mod budget;
mod credentials;
pub use credentials::{rotate, RotationCounts};
mod external;
mod local;
mod provider;
mod runtime;
use provider::{AnalysisProvider, Deterministic, OpenAiCompatible};
#[cfg(test)]
mod tests;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProviderInput {
    pub provider: String,
    pub model: String,
    pub api_key: Option<String>,
    pub context: Option<String>,
}
impl std::fmt::Debug for ProviderInput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ProviderInput { redacted }")
    }
}
#[derive(Serialize)]
pub struct ProviderSettings {
    pub provider: String,
    pub model: String,
    pub has_key: bool,
    pub context: String,
    pub endpoint: Option<String>,
    pub storage_available: bool,
    pub external_enabled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub local_runtime: Option<runtime::Runtime>,
}
impl std::fmt::Debug for ProviderSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ProviderSettings { redacted }")
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderError {
    Invalid,
    Consent,
    Conflict,
    Disabled,
    Policy,
    Limited,
    Unavailable,
    Response,
    ModelMissing,
    Timeout,
}
impl ProviderError {
    pub fn status(&self) -> u16 {
        match self {
            Self::Limited => 429,
            Self::Invalid | Self::Consent => 400,
            Self::Conflict => 409,
            Self::Disabled | Self::Policy => 403,
            Self::Unavailable | Self::Response | Self::ModelMissing | Self::Timeout => 503,
        }
    }
    pub fn code(&self) -> &'static str {
        match self {
            Self::Invalid => "invalid_analysis",
            Self::Consent => "consent_required",
            Self::Conflict => "analysis_changed",
            Self::Disabled => "provider_disabled",
            Self::Policy => "source_policy",
            Self::Limited => "rate_limited",
            Self::Unavailable => "provider_unavailable",
            Self::Response => "invalid_provider_response",
            Self::ModelMissing => "local_model_missing",
            Self::Timeout => "local_runtime_timeout",
        }
    }
    pub fn message(&self) -> &'static str {
        match self {
            Self::Invalid => "Invalid provider or analysis request",
            Self::Consent => "Explicit context consent required",
            Self::Conflict => "Refresh the story and provider configuration",
            Self::Disabled => "Provider is not enabled",
            Self::Policy => "Source policy forbids model use",
            Self::Limited => "Too many analysis requests. Try again later.",
            Self::Unavailable => "Provider temporarily unavailable",
            Self::Response => "Provider returned an unsupported interpretation",
            Self::ModelMissing => "Load the configured model on the API host",
            Self::Timeout => "The local runtime exceeded its time limit",
        }
    }
}
impl std::fmt::Display for ProviderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.message())
    }
}
impl std::error::Error for ProviderError {}
impl From<sqlx::Error> for ProviderError {
    fn from(_: sqlx::Error) -> Self {
        Self::Unavailable
    }
}

pub async fn settings(pool: &PgPool, reader: &str) -> Result<ProviderSettings, ProviderError> {
    credentials::settings(pool, reader, &credentials::Config::load()?).await
}
pub async fn save(
    pool: &PgPool,
    reader: &str,
    input: ProviderInput,
) -> Result<ProviderSettings, ProviderError> {
    credentials::save(pool, reader, input, &credentials::Config::load()?).await
}
pub async fn clear(pool: &PgPool, reader: &str) -> Result<(), ProviderError> {
    sqlx::query("DELETE FROM provider_settings WHERE reader_id = $1")
        .bind(reader)
        .execute(pool)
        .await?;
    Ok(())
}
pub async fn analyze_for(
    pool: &PgPool,
    reader: Option<&str>,
    story: &Story,
    request: &AnalysisRequest,
    lang: &str,
) -> Result<Analysis, ProviderError> {
    if request.provider.as_deref() == Some("local-runtime") {
        return runtime::analyze(pool, reader, story, request, lang, runtime::Runtime::load())
            .await;
    }
    if let Some(result) = explicit_local(story, request, lang).await {
        return result;
    }
    analyze_with(
        pool,
        reader,
        story,
        request,
        lang,
        &credentials::Config::load()?,
    )
    .await
}
async fn analyze_with(
    pool: &PgPool,
    reader: Option<&str>,
    story: &Story,
    request: &AnalysisRequest,
    lang: &str,
    config: &credentials::Config,
) -> Result<Analysis, ProviderError> {
    validate(story, request, lang)?;
    let settings = match reader {
        Some(id) => credentials::settings(pool, id, config).await?,
        None => credentials::defaults(config),
    };
    if request
        .provider
        .as_deref()
        .is_some_and(|p| p != settings.provider)
        || request
            .model
            .as_deref()
            .is_some_and(|m| m != settings.model)
    {
        return Err(ProviderError::Conflict);
    }
    if settings.provider == "deterministic" {
        return Deterministic.interpret(story, request, lang).await;
    }
    let (key, gate) = authorize_external(pool, reader, story, request, &settings, config).await?;
    let result = OpenAiCompatible {
        config,
        model: &settings.model,
        key: &key,
    }
    .interpret(story, request, lang)
    .await;
    gate.rollback().await?;
    if matches!(
        result,
        Err(ProviderError::Unavailable | ProviderError::Response)
    ) {
        crate::ops::provider_failure();
    }
    result
}

// An explicit per-request local choice never reads saved external settings or
// sends context anywhere. Keep the same consent and story-revision checks.
async fn explicit_local(
    story: &Story,
    request: &AnalysisRequest,
    lang: &str,
) -> Option<Result<Analysis, ProviderError>> {
    if request.provider.as_deref() != Some("deterministic")
        || request.model.as_deref() != Some("local-v1")
        || request.endpoint.is_some()
        || request.revision.is_none()
    {
        return None;
    }
    if !request.consent {
        return Some(Err(ProviderError::Consent));
    }
    if let Err(error) = validate(story, request, lang) {
        return Some(Err(error));
    }
    Some(Deterministic.interpret(story, request, lang).await)
}

async fn authorize_external<'a>(
    pool: &'a PgPool,
    reader: Option<&str>,
    story: &Story,
    request: &AnalysisRequest,
    settings: &ProviderSettings,
    config: &credentials::Config,
) -> Result<
    (
        zeroize::Zeroizing<String>,
        sqlx::Transaction<'a, sqlx::Postgres>,
    ),
    ProviderError,
> {
    if settings.provider != "openai-compatible" {
        return Err(ProviderError::Disabled);
    }
    if !request.consent {
        return Err(ProviderError::Consent);
    }
    if request.revision != Some(story.summary.revision)
        || request.provider.as_deref() != Some(settings.provider.as_str())
        || request.model.as_deref() != Some(settings.model.as_str())
        // Compare the endpoint the reader saw. Never use client input for routing.
        || request.endpoint.is_none()
        || request.endpoint != settings.endpoint
    {
        return Err(ProviderError::Conflict);
    }
    if !config.allows_model(&settings.model) || reader.is_none() {
        return Err(ProviderError::Disabled);
    }
    // Recheck the authoritative policy and revision immediately before sending data.
    let allowed: Option<(i32, bool)> =
        sqlx::query_as("SELECT revision, hosted_ai_allowed FROM story_model_access WHERE id = $1")
            .bind(&story.summary.id)
            .fetch_optional(pool)
            .await?;
    match allowed {
        Some((revision, true)) if revision == story.summary.revision => (),
        Some((_, false)) | None => return Err(ProviderError::Policy),
        _ => return Err(ProviderError::Conflict),
    }
    let key = credentials::key(
        pool,
        reader.ok_or(ProviderError::Disabled)?,
        &settings.model,
        config,
    )
    .await?;
    budget::reserve_external(pool, reader.ok_or(ProviderError::Disabled)?).await?;
    let gate = dispatch_guard(pool, story, ModelDestination::Hosted).await?;
    Ok((key, gate))
}

enum ModelDestination {
    Loopback,
    Hosted,
}

async fn dispatch_guard<'a>(
    pool: &'a PgPool,
    story: &Story,
    destination: ModelDestination,
) -> Result<sqlx::Transaction<'a, sqlx::Postgres>, ProviderError> {
    let mut tx = pool.begin().await?;
    // The operator uses the exclusive form before applying restrictions.
    // Hold this lock through the bounded exchange to serialize committed
    // rights changes and dispatches, including requests queued on this lock.
    sqlx::query("SELECT pg_advisory_xact_lock_shared(24002)")
        .execute(&mut *tx)
        .await?;
    let current: Option<(i32, bool, i64)> = sqlx::query_as(
        "SELECT revision,CASE WHEN $2 THEN hosted_ai_allowed ELSE ai_allowed END,
                (SELECT count(*) FROM evidence e WHERE e.story_id=s.id)
         FROM story_model_access s WHERE s.id=$1",
    )
    .bind(&story.summary.id)
    .bind(matches!(destination, ModelDestination::Hosted))
    .fetch_optional(&mut *tx)
    .await?;
    match current {
        Some((revision, true, count))
            if revision == story.summary.revision && count == story.sources.len() as i64 =>
        {
            Ok(tx)
        }
        None | Some((_, false, _)) => Err(ProviderError::Policy),
        _ => Err(ProviderError::Conflict),
    }
}
fn validate(story: &Story, request: &AnalysisRequest, lang: &str) -> Result<(), ProviderError> {
    if !matches!(lang, "en" | "pt-BR")
        || request.context.chars().count() > 2000
        || request.context.len() > 8000
        || story.sources.len() > 100
        || story.timeline.len() > 100
        || serde_json::to_vec(story)
            .map_err(|_| ProviderError::Invalid)?
            .len()
            > 65536
    {
        return Err(ProviderError::Invalid);
    }
    if !request.context.is_empty() && !request.consent {
        return Err(ProviderError::Consent);
    }
    if request
        .revision
        .is_some_and(|r| r != story.summary.revision)
    {
        return Err(ProviderError::Conflict);
    }
    if !story.summary.ai_allowed {
        return Err(ProviderError::Policy);
    }
    if story.timeline.iter().any(|d| {
        d.revision > story.summary.revision || !story.sources.iter().any(|s| s.id == d.evidence_id)
    }) {
        return Err(ProviderError::Invalid);
    }
    Ok(())
}
#[cfg(test)]
fn analyze(story: &Story, request: &AnalysisRequest) -> Analysis {
    local::interpret(story, request, "en")
}
