use super::{payload, session, Problem};
use crate::db::accounts::{self, Credentials, Preferences, Registration};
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
use std::{
    collections::HashMap,
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};
use zeroize::Zeroizing;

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

struct Window {
    start: Instant,
    count: u32,
}
impl Window {
    fn take(&mut self, now: Instant, period: Duration, max: u32) -> bool {
        if now.duration_since(self.start) >= period {
            self.start = now;
            self.count = 0;
        }
        if self.count >= max {
            return false;
        }
        self.count += 1;
        true
    }
}
struct Throttle {
    global: Window,
    identities: HashMap<[u8; 32], Window>,
}
fn throttle(email: &str) -> Result<(), Problem> {
    static LIMIT: OnceLock<Mutex<Throttle>> = OnceLock::new();
    let now = Instant::now();
    let mut limit = LIMIT
        .get_or_init(|| {
            Mutex::new(Throttle {
                global: Window {
                    start: now,
                    count: 0,
                },
                identities: HashMap::new(),
            })
        })
        .lock()
        .map_err(|_| Problem::unavailable())?;
    if !limit.global.take(now, Duration::from_secs(60), 60) {
        return Err(Problem::limited());
    }
    limit
        .identities
        .retain(|_, w| now.duration_since(w.start) < Duration::from_secs(600));
    let key: [u8; 32] = Sha256::digest(email.as_bytes()).into();
    if limit.identities.len() >= 1024 && !limit.identities.contains_key(&key) {
        return Err(Problem::limited());
    }
    let window = limit.identities.entry(key).or_insert(Window {
        start: now,
        count: 0,
    });
    if !window.take(now, Duration::from_secs(600), 10) {
        return Err(Problem::limited());
    }
    Ok(())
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
    throttle(&email)?;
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
    throttle(&email)?;
    if !password_valid(&input.password) {
        return Err(Problem::invalid());
    }
    let existing = accounts::password(&pool, &email).await?;
    // Unknown and demo identities still perform one normal Argon2id operation.
    let (_, valid) = password_work(
        input.password,
        existing.as_ref().map(|(_, hash)| hash.clone()),
    )
    .await?;
    let Some((id, _)) = existing.filter(|_| valid) else {
        return Err(Problem::new(
            StatusCode::UNAUTHORIZED,
            "invalid_credentials",
            "Email or password is incorrect",
        ));
    };
    let token = Zeroizing::new(random()?);
    let hash = Sha256::digest(token.as_bytes());
    let old = token_hash(&headers);
    let user = accounts::issue(&pool, &id, &hash, old.as_deref()).await?;
    Ok((cookie(&token, false)?, Json(user)).into_response())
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
    let input = payload(input)?;
    if !input.valid() {
        return Err(Problem::invalid());
    }
    Ok(Json(accounts::update(&pool, &user.id, &input).await?))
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
    #[test]
    fn windows_are_bounded_and_reset() {
        let now = Instant::now();
        let mut w = Window {
            start: now,
            count: 0,
        };
        assert!(w.take(now, Duration::from_secs(10), 1));
        assert!(!w.take(now, Duration::from_secs(10), 1));
        assert!(w.take(now + Duration::from_secs(10), Duration::from_secs(10), 1));
    }
}
