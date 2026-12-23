use super::{missing, payload, query, require_session, Language, Problem};
use crate::db;
use crate::db::registry::EnableResult;
use axum::{
    extract::{
        rejection::{JsonRejection, QueryRejection},
        Path, Query, State,
    },
    http::{HeaderMap, StatusCode},
    Json,
};
use serde::Deserialize;
use sqlx::PgPool;
#[derive(Deserialize)]
pub(super) struct Toggle {
    enabled: bool,
}
pub(super) async fn topics(
    State(pool): State<PgPool>,
    headers: HeaderMap,
    input: Result<Query<Language>, QueryRejection>,
) -> Result<Json<serde_json::Value>, Problem> {
    let lang = query(input)?.checked()?;
    let user = super::session(&pool, &headers).await?;
    Ok(Json(
        serde_json::json!({"topics":db::registry::topics(&pool,user.as_ref().map(|u|u.id.as_str()),&lang).await?}),
    ))
}
pub(super) async fn follow(
    State(pool): State<PgPool>,
    headers: HeaderMap,
    Path(id): Path<String>,
    input: Result<Json<Toggle>, JsonRejection>,
) -> Result<StatusCode, Problem> {
    let user = require_session(&pool, &headers).await?;
    let input = payload(input)?;
    if !db::registry::follow(&pool, &user.id, &id, input.enabled).await? {
        return Err(missing());
    }
    Ok(StatusCode::NO_CONTENT)
}
pub(super) async fn bookmark(
    State(pool): State<PgPool>,
    headers: HeaderMap,
    Path(id): Path<String>,
    input: Result<Json<Toggle>, JsonRejection>,
) -> Result<StatusCode, Problem> {
    let user = require_session(&pool, &headers).await?;
    let input = payload(input)?;
    if !db::bookmark(&pool, &user.id, &id, input.enabled).await? {
        return Err(missing());
    }
    Ok(StatusCode::NO_CONTENT)
}
pub(super) async fn sources(
    State(pool): State<PgPool>,
) -> Result<Json<serde_json::Value>, Problem> {
    Ok(Json(
        serde_json::json!({"sources":db::registry::sources(&pool).await?}),
    ))
}
pub(super) async fn source(
    State(pool): State<PgPool>,
    headers: HeaderMap,
    Path(id): Path<String>,
    input: Result<Json<Toggle>, JsonRejection>,
) -> Result<StatusCode, Problem> {
    let user = require_session(&pool, &headers).await?;
    if !user.is_admin {
        return Err(Problem::new(
            StatusCode::FORBIDDEN,
            "admin_required",
            "Administrator access required",
        ));
    }
    let input = payload(input)?;
    match db::registry::enable(
        &pool,
        &id,
        input.enabled,
        std::env::var("ALLOW_LIVE_SOURCES").as_deref() == Ok("true"),
    )
    .await?
    {
        EnableResult::Missing => Err(missing()),
        EnableResult::Denied => Err(Problem::new(
            StatusCode::FORBIDDEN,
            "source_policy",
            "Source cannot be enabled under current policy",
        )),
        EnableResult::Changed => Ok(StatusCode::NO_CONTENT),
    }
}
