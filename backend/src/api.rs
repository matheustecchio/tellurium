use crate::{db, dto::Story};
use axum::{
    extract::{
        rejection::{JsonRejection, QueryRejection},
        DefaultBodyLimit, Path, Query, Request, State,
    },
    http::{header, HeaderMap, HeaderValue, Method, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post, put},
    Json, Router,
};
use serde::Deserialize;
use sqlx::PgPool;
mod accounts;
mod mcp;
mod registry;

#[derive(Debug)]
pub struct Problem(pub StatusCode, pub &'static str, pub &'static str);
impl Problem {
    pub fn new(status: StatusCode, code: &'static str, message: &'static str) -> Self {
        Self(status, code, message)
    }
    pub fn invalid() -> Self {
        Self::new(
            StatusCode::BAD_REQUEST,
            "invalid_request",
            "Invalid request",
        )
    }
    pub fn unavailable() -> Self {
        Self::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "unavailable",
            "Service temporarily unavailable",
        )
    }
    pub fn limited() -> Self {
        Self::new(
            StatusCode::TOO_MANY_REQUESTS,
            "rate_limited",
            "Too many attempts; try again later",
        )
    }
}
impl IntoResponse for Problem {
    fn into_response(self) -> Response {
        let mut response = (
            self.0,
            Json(serde_json::json!({"code":self.1,"message":self.2})),
        )
            .into_response();
        response.headers_mut().insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static("private, no-store"),
        );
        if self.0 == StatusCode::TOO_MANY_REQUESTS {
            response
                .headers_mut()
                .insert(header::RETRY_AFTER, HeaderValue::from_static("600"));
        }
        response
    }
}
impl From<sqlx::Error> for Problem {
    fn from(_: sqlx::Error) -> Self {
        Self::unavailable()
    }
}
pub fn missing() -> Problem {
    Problem::new(StatusCode::NOT_FOUND, "not_found", "Resource not found")
}
pub fn invalid() -> Problem {
    Problem::invalid()
}
pub fn payload<T>(input: Result<Json<T>, JsonRejection>) -> Result<T, Problem> {
    input.map(|Json(v)| v).map_err(|_| invalid())
}
fn query<T>(input: Result<Query<T>, QueryRejection>) -> Result<T, Problem> {
    input.map(|Query(v)| v).map_err(|_| invalid())
}

/// Resolve an unexpired session from the opaque HttpOnly cookie. Guests return None.
/// The CLI demo reader is never a session identity.
pub async fn session(
    pool: &PgPool,
    headers: &HeaderMap,
) -> Result<Option<db::accounts::User>, Problem> {
    let Some(hash) = accounts::token_hash(headers) else {
        return Ok(None);
    };
    let verified = accounts::lifecycle::mode()? == accounts::lifecycle::Mode::Verified;
    Ok(db::accounts::session(pool, &hash, verified).await?)
}
pub async fn require_session(
    pool: &PgPool,
    headers: &HeaderMap,
) -> Result<db::accounts::User, Problem> {
    session(pool, headers).await?.ok_or_else(|| {
        Problem::new(
            StatusCode::UNAUTHORIZED,
            "session_required",
            "Sign in to continue",
        )
    })
}
/// A consistent localized visible story, including only this session's reader state.
pub async fn story_for(
    pool: &PgPool,
    headers: &HeaderMap,
    id: &str,
    lang: &str,
) -> Result<Story, Problem> {
    if !matches!(lang, "en" | "pt-BR") {
        return Err(invalid());
    }
    let user = session(pool, headers).await?;
    db::story_for(pool, user.as_ref().map(|u| u.id.as_str()), id, lang)
        .await?
        .ok_or_else(missing)
}
#[derive(Deserialize)]
#[serde(default)]
pub struct Language {
    pub lang: String,
}
impl Default for Language {
    fn default() -> Self {
        Self { lang: "en".into() }
    }
}
impl Language {
    pub fn checked(self) -> Result<String, Problem> {
        if matches!(self.lang.as_str(), "en" | "pt-BR") {
            Ok(self.lang)
        } else {
            Err(invalid())
        }
    }
}

pub fn validate_account_configuration() -> bool {
    accounts::lifecycle::validate_configuration().is_ok()
}

pub fn router(pool: PgPool) -> Router {
    Router::new()
        .route("/api/v1/health", get(health))
        .route("/api/v1/stories", get(list))
        .route("/api/v1/stories/{id}", get(story))
        .route("/api/v1/stories/{id}/read", put(read))
        .route("/api/v1/stories/{id}/bookmark", put(registry::bookmark))
        .route("/api/v1/evidence/{id}", get(evidence))
        .route("/api/v1/session", get(accounts::current))
        .route("/api/v1/auth/register", post(accounts::register))
        .route("/api/v1/auth/login", post(accounts::login))
        .route("/api/v1/auth/logout", post(accounts::logout))
        .route("/api/v1/auth/options", get(accounts::lifecycle::options))
        .route("/api/v1/auth/verify", post(accounts::lifecycle::verify))
        .route("/api/v1/auth/recover", post(accounts::lifecycle::recover))
        .route("/api/v1/auth/reset", post(accounts::lifecycle::reset))
        .route(
            "/api/v1/account",
            put(accounts::update)
                .patch(accounts::patch_preferences)
                .delete(accounts::lifecycle::delete),
        )
        .route(
            "/api/v1/account/password",
            post(accounts::lifecycle::change),
        )
        .route(
            "/api/v1/account/sessions",
            get(accounts::lifecycle::sessions),
        )
        .route(
            "/api/v1/account/sessions/revoke-others",
            post(accounts::lifecycle::revoke),
        )
        .route("/api/v1/account/export", post(accounts::lifecycle::export))
        .route("/api/v1/topics", get(registry::topics))
        .route("/api/v1/topics/{id}/follow", put(registry::follow))
        .route("/api/v1/sources", get(registry::sources))
        .route("/api/v1/sources/{id}", put(registry::source))
        .route(mcp::PATH, post(mcp::handle))
        .fallback(|| async { missing() })
        .method_not_allowed_fallback(|| async {
            Problem::new(
                StatusCode::METHOD_NOT_ALLOWED,
                "method_not_allowed",
                "Method not allowed",
            )
        })
        .layer(DefaultBodyLimit::max(16 * 1024))
        .layer(middleware::from_fn(boundary))
        .with_state(pool)
}
async fn boundary(request: Request, next: Next) -> Response {
    let started = std::time::Instant::now();
    let writing = !matches!(
        *request.method(),
        Method::GET | Method::HEAD | Method::OPTIONS
    );
    // Assistants cannot send the application header. Their endpoint is read-only,
    // ignores cookies and refuses requests from web pages by itself.
    let mut response = if writing
        && request.uri().path() != mcp::PATH
        && (request
            .headers()
            .get("X-Tellurium-Client")
            .and_then(|v| v.to_str().ok())
            != Some("1")
            || request
                .headers()
                .get("sec-fetch-site")
                .and_then(|v| v.to_str().ok())
                == Some("cross-site"))
    {
        Problem::new(
            StatusCode::FORBIDDEN,
            "client_required",
            "Use the same-origin application client",
        )
        .into_response()
    } else {
        next.run(request).await
    };
    // Axum can reject path decoding before a handler runs. Keep those responses
    // inside the same sanitized JSON boundary as JSON and query rejections.
    if (response.status().is_client_error() || response.status().is_server_error())
        && !response
            .headers()
            .get(header::CONTENT_TYPE)
            .is_some_and(|value| value == "application/json")
    {
        response =
            Problem::new(response.status(), "invalid_request", "Invalid request").into_response();
    }
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    response.headers_mut().insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );
    crate::ops::observe(response.status().as_u16(), started.elapsed());
    response
}
async fn health(State(pool): State<PgPool>) -> Result<Json<serde_json::Value>, Problem> {
    sqlx::query("SELECT 1").execute(&pool).await?;
    Ok(Json(serde_json::json!({"status":"ok"})))
}
async fn list(
    State(pool): State<PgPool>,
    headers: HeaderMap,
    input: Result<Query<db::FeedQuery>, QueryRejection>,
) -> Result<Json<serde_json::Value>, Problem> {
    let query = query(input)?;
    if !query.valid() {
        return Err(invalid());
    }
    let user = session(&pool, &headers).await?;
    if query.personal() && user.is_none() {
        return Err(Problem::new(
            StatusCode::UNAUTHORIZED,
            "session_required",
            "Sign in to continue",
        ));
    }
    Ok(Json(
        serde_json::json!({"stories":db::list_for(&pool,user.as_ref().map(|u|u.id.as_str()),&query).await?}),
    ))
}
async fn story(
    State(pool): State<PgPool>,
    headers: HeaderMap,
    Path(id): Path<String>,
    input: Result<Query<Language>, QueryRejection>,
) -> Result<Json<Story>, Problem> {
    let lang = query(input)?.checked()?;
    Ok(Json(story_for(&pool, &headers, &id, &lang).await?))
}
#[derive(Deserialize)]
struct ReadRequest {
    revision: i32,
}
async fn read(
    State(pool): State<PgPool>,
    headers: HeaderMap,
    Path(id): Path<String>,
    input: Result<Json<ReadRequest>, JsonRejection>,
) -> Result<StatusCode, Problem> {
    let user = require_session(&pool, &headers).await?;
    let input = payload(input)?;
    match db::read_for(
        &pool,
        &user.id,
        &id,
        input.revision,
        time::OffsetDateTime::now_utc(),
    )
    .await?
    {
        Some(true) => Ok(StatusCode::NO_CONTENT),
        Some(false) => Err(invalid()),
        None => Err(missing()),
    }
}
async fn evidence(
    State(pool): State<PgPool>,
    Path(id): Path<String>,
    input: Result<Query<Language>, QueryRejection>,
) -> Result<Json<crate::dto::Evidence>, Problem> {
    let lang = query(input)?.checked()?;
    Ok(Json(
        sqlx::query_as(
            "
        SELECT e.id,e.publisher,
               CASE WHEN $2='pt-BR' THEN COALESCE(e.title_pt,e.title) ELSE e.title END AS title,
               e.url,e.published_at,e.attribution,e.date_only,e.reported_event_at,e.event_timing,licensed.license_url,
               CASE WHEN $2='pt-BR' THEN COALESCE(e.observation_pt,e.observation) ELSE e.observation END AS observation
        FROM evidence e JOIN visible_stories s ON s.id=e.story_id
        LEFT JOIN evidence_licenses licensed ON licensed.id=e.source_id WHERE e.id=$1",
        )
        .bind(id)
        .bind(lang)
        .fetch_optional(&pool)
        .await?
        .ok_or_else(missing)?,
    ))
}
