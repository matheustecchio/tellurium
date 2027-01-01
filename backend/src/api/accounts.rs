use super::{payload, session, Problem};
use crate::db::accounts::{self, Credentials, Preferences, PreferencesPatch, Registration};
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier};
use axum::{
    extract::{rejection::JsonRejection, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use zeroize::Zeroizing;
pub(super) mod lifecycle;
mod limits;
use limits::throttle;

pub(super) fn token_hash(headers: &HeaderMap) -> Option<Vec<u8>> {
    let mut token = None;
    for value in headers.get_all(header::COOKIE) {
        let value = value.to_str().ok()?;
        for part in value.split(';') {
            let Some((name, value)) = part.trim().split_once('=') else {
                continue;
            };
            if name == "tellurium_session" {
                // Ambiguous cookies are never accepted.
                if token.is_some()
                    || value.len() != 43
                    || URL_SAFE_NO_PAD.decode(value).ok()?.len() != 32
                {
                    return None;
                }
                token = Some(Sha256::digest(value.as_bytes()).to_vec());
            }
        }
    }
    token
}
fn random() -> Result<String, Problem> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|_| Problem::unavailable())?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}
fn cookie(token: &str, clear: bool) -> Result<HeaderMap, Problem> {
    let secure = if std::env::var("SESSION_SECURE").as_deref() == Ok("true") {
        "; Secure"
    } else {
        ""
    };
    let value = format!(
        "tellurium_session={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age={}{}",
        if clear { 0 } else { 86400 },
        secure
    );
    let mut headers = HeaderMap::new();
    headers.insert(
        header::SET_COOKIE,
        value.parse().map_err(|_| Problem::unavailable())?,
    );
    Ok(headers)
}
fn normalized(email: &str) -> Result<String, Problem> {
    let email = email.trim().to_lowercase();
    let Some((local, domain)) = email.split_once('@') else {
        return Err(Problem::invalid());
    };
    if email.len() > 254
        || local.len() > 64
        || local.is_empty()
        || domain.is_empty()
        || !email.is_ascii()
        || local.starts_with('.')
        || local.ends_with('.')
        || local.contains("..")
        || !local
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b".!#$%&'*+-/=?^_`{|}~".contains(&c))
        || !domain.contains('.')
        || domain.split('.').any(|label| {
            label.is_empty()
                || label.len() > 63
                || label.starts_with('-')
                || label.ends_with('-')
                || !label
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'-')
        })
    {
        return Err(Problem::invalid());
    }
    Ok(email)
}
fn password_valid(password: &str) -> bool {
    (12..=128).contains(&password.chars().count()) && password.len() <= 512
}

async fn password_work(
    password: String,
    existing: Option<String>,
) -> Result<(String, bool), Problem> {
    static JOBS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);
    let permit = JOBS.try_acquire().map_err(|_| Problem::limited())?;
    tokio::task::spawn_blocking(move || {
        // Hold the permit inside the non-cancellable blocking job, even if HTTP disconnects.
        let _permit = permit;
        let password = Zeroizing::new(password);
        if let Some(hash) = existing {
            let parsed = PasswordHash::new(&hash).map_err(|_| Problem::unavailable())?;
            Ok((
                hash.clone(),
                Argon2::default()
                    .verify_password(password.as_bytes(), &parsed)
                    .is_ok(),
            ))
        } else {
            let hash = Argon2::default()
                .hash_password(password.as_bytes())
                .map_err(|_| Problem::unavailable())?
                .to_string();
            Ok((hash, false))
        }
    })
    .await
    .map_err(|_| Problem::unavailable())?
}
pub(super) async fn register(
    State(pool): State<PgPool>,
    input: Result<Json<Registration>, JsonRejection>,
) -> Result<Response, Problem> {
    let input = payload(input)?;
    let email = normalized(&input.email)?;
    throttle(&pool, "register", &email).await?;
    match lifecycle::mode()? {
        lifecycle::Mode::Closed => {
            return Err(Problem::new(
                StatusCode::FORBIDDEN,
                "registration_closed",
                "Registration is closed",
            ))
        }
        lifecycle::Mode::Verified => {
            lifecycle::send_code(&pool, &email, "verify", &input.preferences.locale).await?;
            return Ok((
                StatusCode::ACCEPTED,
                Json(serde_json::json!({"verification_required":true})),
            )
                .into_response());
        }
        lifecycle::Mode::Local => {}
    }
    if !input.preferences.valid() || !password_valid(&input.password) {
        return Err(Problem::invalid());
    }
    let (password_hash, _) = password_work(input.password, None).await?;
    let token = Zeroizing::new(random()?);
    let token_hash = Sha256::digest(token.as_bytes());
    let id = random()?;
    let user = accounts::create(
        &pool,
        &id,
        &email,
        &password_hash,
        &input.preferences,
        &token_hash,
    )
    .await
    .map_err(|e| {
        if e.as_database_error()
            .is_some_and(|e| e.is_unique_violation())
        {
            Problem::new(
                StatusCode::CONFLICT,
                "registration_failed",
                "Unable to register this account",
            )
        } else {
            e.into()
        }
    })?;
    Ok((StatusCode::CREATED, cookie(&token, false)?, Json(user)).into_response())
}
pub(super) async fn login(
    State(pool): State<PgPool>,
    headers: HeaderMap,
    input: Result<Json<Credentials>, JsonRejection>,
) -> Result<Response, Problem> {
    let input = payload(input)?;
    let email = normalized(&input.email)?;
    throttle(&pool, "login", &email).await?;
    if !password_valid(&input.password) {
        return Err(Problem::invalid());
    }
    let verified = lifecycle::mode()? == lifecycle::Mode::Verified;
    let existing = accounts::password(&pool, &email, verified).await?;
    // Unknown and demo identities still perform one normal Argon2id operation.
    let (_, valid) = password_work(
        input.password,
        existing.as_ref().map(|(_, hash)| hash.clone()),
    )
    .await?;
    let Some((id, expected)) = existing.filter(|_| valid) else {
        return Err(invalid_credentials());
    };
    let token = Zeroizing::new(random()?);
    let hash = Sha256::digest(token.as_bytes());
    let old = token_hash(&headers);
    let user = accounts::issue(&pool, &id, &expected, verified, &hash, old.as_deref())
        .await?
        .ok_or_else(invalid_credentials)?;
    Ok((cookie(&token, false)?, Json(user)).into_response())
}
fn invalid_credentials() -> Problem {
    Problem::new(
        StatusCode::UNAUTHORIZED,
        "invalid_credentials",
        "Email or password is incorrect",
    )
}

pub(super) async fn logout(
    State(pool): State<PgPool>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    if let Some(hash) = token_hash(&headers) {
        accounts::logout(&pool, &hash).await?;
    }
    Ok((StatusCode::NO_CONTENT, cookie("", true)?).into_response())
}
pub(super) async fn current(
    State(pool): State<PgPool>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, Problem> {
    Ok(Json(
        serde_json::json!({"user":session(&pool,&headers).await?}),
    ))
}
pub(super) async fn update(
    State(pool): State<PgPool>,
    headers: HeaderMap,
    input: Result<Json<Preferences>, JsonRejection>,
) -> Result<Json<accounts::User>, Problem> {
    let user = super::require_session(&pool, &headers).await?;
    let input = payload(input)?.into();
    save_preferences(&pool, &user.id, input).await
}

pub(super) async fn patch_preferences(
    State(pool): State<PgPool>,
    headers: HeaderMap,
    input: Result<Json<PreferencesPatch>, JsonRejection>,
) -> Result<Json<accounts::User>, Problem> {
    let user = super::require_session(&pool, &headers).await?;
    save_preferences(&pool, &user.id, payload(input)?).await
}

async fn save_preferences(
    pool: &PgPool,
    reader: &str,
    input: PreferencesPatch,
) -> Result<Json<accounts::User>, Problem> {
    if !input.valid() {
        return Err(Problem::invalid());
    }
    Ok(Json(accounts::update(pool, reader, &input).await?))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn account_inputs_follow_the_wire_bounds() {
        assert_eq!(
            normalized(" Reader+tag@Example.Invalid ").unwrap(),
            "reader+tag@example.invalid"
        );
        for email in [
            "no-at-sign",
            "two@@example.invalid",
            "a<bad@example.invalid",
            "a..b@example.invalid",
            "a@-example.invalid",
            "a@example..invalid",
        ] {
            assert!(normalized(email).is_err());
        }
        assert!(!password_valid(&"x".repeat(11)));
        assert!(password_valid(&"x".repeat(12)));
        assert!(password_valid(&"x".repeat(128)));
        assert!(!password_valid(&"x".repeat(129)));
    }
}
