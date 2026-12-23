use super::{missing, payload, query, require_session, session, Language, Problem};
use crate::{
    analysis::{self, ProviderError, ProviderInput, ProviderSettings},
    db,
    dto::{Analysis, AnalysisRequest},
};
use axum::{
    extract::{
        rejection::{JsonRejection, QueryRejection},
        Path, Query, State,
    },
    http::{HeaderMap, StatusCode},
    Json,
};
use sqlx::PgPool;

impl From<ProviderError> for Problem {
    fn from(error: ProviderError) -> Self {
        Self::new(
            StatusCode::from_u16(error.status()).unwrap_or(StatusCode::SERVICE_UNAVAILABLE),
            error.code(),
            error.message(),
        )
    }
}

pub(super) async fn settings(
    State(pool): State<PgPool>,
    headers: HeaderMap,
) -> Result<Json<ProviderSettings>, Problem> {
    let reader = require_session(&pool, &headers).await?;
    Ok(Json(analysis::settings(&pool, &reader.id).await?))
}

pub(super) async fn save(
    State(pool): State<PgPool>,
    headers: HeaderMap,
    input: Result<Json<ProviderInput>, JsonRejection>,
) -> Result<Json<ProviderSettings>, Problem> {
    let reader = require_session(&pool, &headers).await?;
    Ok(Json(
        analysis::save(&pool, &reader.id, payload(input)?).await?,
    ))
}

pub(super) async fn clear(
    State(pool): State<PgPool>,
    headers: HeaderMap,
) -> Result<StatusCode, Problem> {
    let reader = require_session(&pool, &headers).await?;
    analysis::clear(&pool, &reader.id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn analyze(
    State(pool): State<PgPool>,
    headers: HeaderMap,
    Path(id): Path<String>,
    lang: Result<Query<Language>, QueryRejection>,
    input: Result<Json<AnalysisRequest>, JsonRejection>,
) -> Result<Json<Analysis>, Problem> {
    let lang = query(lang)?.checked()?;
    let input = payload(input)?;
    let user = session(&pool, &headers).await?;
    let reader = user.as_ref().map(|u| u.id.as_str());
    let story = db::story_for(&pool, reader, &id, &lang)
        .await?
        .ok_or_else(missing)?;
    Ok(Json(
        analysis::analyze_for(&pool, reader, &story, &input, &lang).await?,
    ))
}
