use crate::{db, dto::AnalysisRequest};
use axum::{
    extract::{rejection::JsonRejection, Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post, put},
    Json, Router,
};
use serde::Deserialize;
use sqlx::PgPool;
pub struct Problem(StatusCode, &'static str, &'static str);
impl IntoResponse for Problem {
    fn into_response(self) -> Response {
        (
            self.0,
            Json(serde_json::json!({"code":self.1,"message":self.2})),
        )
            .into_response()
    }
}
impl From<sqlx::Error> for Problem {
    fn from(_: sqlx::Error) -> Self {
        Self(
            StatusCode::SERVICE_UNAVAILABLE,
            "unavailable",
            "Service temporarily unavailable",
        )
    }
}
fn missing() -> Problem {
    Problem(StatusCode::NOT_FOUND, "not_found", "Resource not found")
}
fn invalid() -> Problem {
    Problem(
        StatusCode::BAD_REQUEST,
        "invalid_request",
        "Invalid request",
    )
}
fn payload<T>(input: Result<Json<T>, JsonRejection>) -> Result<T, Problem> {
    input.map(|Json(v)| v).map_err(|_| invalid())
}
pub fn router(pool: PgPool) -> Router {
    Router::new()
        .route("/api/v1/health", get(health))
        .route("/api/v1/stories", get(list))
        .route("/api/v1/stories/{id}", get(story))
        .route("/api/v1/stories/{id}/read", put(read))
        .route("/api/v1/stories/{id}/analysis", post(analysis))
        .route("/api/v1/evidence/{id}", get(evidence))
        .fallback(|| async { missing() })
        .with_state(pool)
}
async fn health(State(pool): State<PgPool>) -> Result<Json<serde_json::Value>, Problem> {
    sqlx::query("SELECT 1").execute(&pool).await?;
    Ok(Json(serde_json::json!({"status":"ok"})))
}
async fn list(State(pool): State<PgPool>) -> Result<Json<serde_json::Value>, Problem> {
    Ok(Json(serde_json::json!({"stories":db::list(&pool).await?})))
}
async fn story(
    State(pool): State<PgPool>,
    Path(id): Path<String>,
) -> Result<Json<crate::dto::Story>, Problem> {
    Ok(Json(db::story(&pool, &id).await?.ok_or_else(missing)?))
}
#[derive(Deserialize)]
struct ReadRequest {
    revision: i32,
}
async fn read(
    State(pool): State<PgPool>,
    Path(id): Path<String>,
    input: Result<Json<ReadRequest>, JsonRejection>,
) -> Result<StatusCode, Problem> {
    let input = payload(input)?;
    match db::read(&pool, &id, input.revision, chrono::Utc::now()).await? {
        Some(true) => Ok(StatusCode::NO_CONTENT),
        Some(false) => Err(invalid()),
        None => Err(missing()),
    }
}
async fn analysis(
    State(pool): State<PgPool>,
    Path(id): Path<String>,
    input: Result<Json<AnalysisRequest>, JsonRejection>,
) -> Result<Json<crate::dto::Analysis>, Problem> {
    let input = payload(input)?;
    if input.context.chars().count() > 2000 || (!input.context.is_empty() && !input.consent) {
        return Err(invalid());
    }
    let story = db::story(&pool, &id).await?.ok_or_else(missing)?;
    if !story.summary.ai_allowed {
        return Err(Problem(
            StatusCode::FORBIDDEN,
            "analysis_forbidden",
            "Source policy excludes analysis",
        ));
    }
    if input.revision.is_some_and(|r| r != story.summary.revision) {
        return Err(Problem(
            StatusCode::CONFLICT,
            "story_changed",
            "Reload the story before analysis",
        ));
    }
    Ok(Json(crate::analysis::analyze(&story, &input)))
}
async fn evidence(
    State(pool): State<PgPool>,
    Path(id): Path<String>,
) -> Result<Json<crate::dto::Evidence>, Problem> {
    let evidence = sqlx::query_as(
        "SELECT e.id,e.publisher,e.title,e.url,e.published_at,e.attribution
         FROM evidence e JOIN visible_stories s ON s.id=e.story_id WHERE e.id=$1",
    )
    .bind(id)
    .fetch_optional(&pool)
    .await?
    .ok_or_else(missing)?;
    Ok(Json(evidence))
}
