use super::*;
use axum::response::IntoResponse;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::{Postgres, Transaction};
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::api) enum Mode {
    Local,
    Verified,
    Closed,
}

pub(in crate::api) fn mode() -> Result<Mode, Problem> {
    match std::env::var("ACCOUNT_REGISTRATION").as_deref() {
        Ok("local" | "") | Err(std::env::VarError::NotPresent) => Ok(Mode::Local),
        Ok("verified") => Ok(Mode::Verified),
        Ok("closed") => Ok(Mode::Closed),
        _ => Err(Problem::unavailable()),
    }
}

fn sink_port() -> Result<Option<u16>, Problem> {
    match std::env::var("ACCOUNT_MAIL_SINK_PORT").as_deref() {
        Ok("") | Err(std::env::VarError::NotPresent) => Ok(None),
        Ok(value) => value
            .parse::<u16>()
            .ok()
            .filter(|n| *n > 0)
            .map(Some)
            .ok_or_else(Problem::unavailable),
        _ => Err(Problem::unavailable()),
    }
}

pub(in crate::api) fn validate_configuration() -> Result<(), Problem> {
    let sink = sink_port()?;
    if mode()? == Mode::Verified
        && (sink.is_none() || std::env::var("SESSION_SECURE").as_deref() != Ok("true"))
    {
        return Err(Problem::unavailable());
    }
    Ok(())
}

pub(in crate::api) async fn options() -> Result<Json<Value>, Problem> {
    let registration = match mode()? {
        Mode::Local => "local",
        Mode::Verified => "verified",
        Mode::Closed => "closed",
    };
    Ok(Json(
        json!({"registration":registration,"recovery":sink_port()?.is_some()}),
    ))
}
fn locale_valid(locale: &str) -> bool {
    matches!(locale, "en" | "pt-BR")
}
fn challenge_digest(email: &str, purpose: &str, code: &str) -> Result<Vec<u8>, Problem> {
    if code.len() != 43
        || URL_SAFE_NO_PAD
            .decode(code)
            .ok()
            .is_none_or(|v| v.len() != 32)
    {
        return Err(invalid_code());
    }
    let mut digest = Sha256::new();
    digest.update(b"tellurium-contact-v1\0");
    digest.update(purpose.as_bytes());
    digest.update(b"\0");
    digest.update(email.as_bytes());
    digest.update(b"\0");
    digest.update(code.as_bytes());
    Ok(digest.finalize().to_vec())
}
fn invalid_code() -> Problem {
    Problem::new(
        StatusCode::BAD_REQUEST,
        "invalid_contact_code",
        "The code is invalid or expired",
    )
}

// Use a fixed numeric loopback destination for the disposable mail adapter.
// Both known and unknown recipients return the same public response.
pub(super) async fn send_code(
    pool: &PgPool,
    email: &str,
    purpose: &str,
    locale: &str,
) -> Result<(), Problem> {
    if !locale_valid(locale) {
        return Err(Problem::invalid());
    }
    let started = tokio::time::Instant::now();
    if let Some(port) = sink_port()? {
        let code = Zeroizing::new(random()?);
        let digest = challenge_digest(email, purpose, &code)?;
        let issued=sqlx::query(
            "INSERT INTO account_challenges (purpose,email,reader_id,digest,expires_at)
             SELECT $1,$2,a.id,$3,clock_timestamp()+interval '15 minutes'
             FROM (SELECT $2::text AS address) contact LEFT JOIN accounts a ON a.email=contact.address
             WHERE ($1='verify' AND a.id IS NULL) OR ($1='recover' AND a.contact_verified_at IS NOT NULL)
             ON CONFLICT (purpose,email) DO UPDATE SET reader_id=EXCLUDED.reader_id,digest=EXCLUDED.digest,
                 expires_at=EXCLUDED.expires_at
             WHERE account_challenges.expires_at<=clock_timestamp()",
        ).bind(purpose).bind(email).bind(&digest).execute(pool).await?.rows_affected()==1;
        if issued {
            let client = reqwest::Client::builder()
                .no_proxy()
                .redirect(reqwest::redirect::Policy::none())
                .timeout(Duration::from_millis(300))
                .build()
                .map_err(|_| Problem::unavailable())?;
            let result=client.post(format!("http://127.0.0.1:{port}/mail"))
                .json(&json!({"recipient":email,"purpose":purpose,"locale":locale,"code":code.as_str()}))
                .send().await;
            if !result.is_ok_and(|r| r.status().is_success()) {
                // A failed delivery may be retried. Never return the transport
                // failure or recipient to the requestor.
                sqlx::query(
                    "DELETE FROM account_challenges WHERE purpose=$1 AND email=$2 AND digest=$3",
                )
                .bind(purpose)
                .bind(email)
                .bind(&digest)
                .execute(pool)
                .await?;
            }
        }
    }
    tokio::time::sleep_until(started + Duration::from_millis(350)).await;
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::api) struct Contact {
    email: String,
    locale: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::api) struct Verify {
    email: String,
    code: String,
    password: String,
    preferences: Preferences,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::api) struct Reset {
    email: String,
    code: String,
    password: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::api) struct Proof {
    password: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::api) struct Change {
    password: String,
    new_password: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::api) struct Deletion {
    password: String,
    confirmation: String,
}

pub(in crate::api) async fn recover(
    State(pool): State<PgPool>,
    input: Result<Json<Contact>, JsonRejection>,
) -> Result<StatusCode, Problem> {
    let input = payload(input)?;
    let address = normalized(&input.email)?;
    throttle(&pool, "recover", &address).await?;
    send_code(&pool, &address, "recover", &input.locale).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(in crate::api) async fn verify(
    State(pool): State<PgPool>,
    input: Result<Json<Verify>, JsonRejection>,
) -> Result<Response, Problem> {
    let input = payload(input)?;
    let email = normalized(&input.email)?;
    throttle(&pool, "verify", &email).await?;
    if mode()? != Mode::Verified || !input.preferences.valid() || !password_valid(&input.password) {
        return Err(Problem::invalid());
    }
    let code = Zeroizing::new(input.code);
    let digest = challenge_digest(&email, "verify", &code)?;
    let mut tx = pool.begin().await?;
    let consumed = sqlx::query(
        "DELETE FROM account_challenges WHERE purpose='verify' AND email=$1
                AND digest=$2 AND expires_at>clock_timestamp()",
    )
    .bind(&email)
    .bind(digest)
    .execute(&mut *tx)
    .await?
    .rows_affected()
        == 1;
    if !consumed {
        return Err(invalid_code());
    }
    let (password, _) = password_work(input.password, None).await?;
    let id = random()?;
    let Some(user):Option<accounts::User>=sqlx::query_as(
        "INSERT INTO accounts (id,email,password_hash,display_name,locale,theme,contact_verified_at)
         VALUES ($1,$2,$3,$4,$5,$6,clock_timestamp()) ON CONFLICT (email) DO NOTHING
         RETURNING id,email,display_name,locale,theme,is_admin",
    ).bind(&id).bind(email).bind(password).bind(input.preferences.display_name.trim())
        .bind(&input.preferences.locale).bind(&input.preferences.theme).fetch_optional(&mut *tx).await?
        else {return Err(invalid_code())};
    let token = Zeroizing::new(random()?);
    insert_session(&mut tx, &id, &token).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, cookie(&token, false)?, Json(user)).into_response())
}

pub(in crate::api) async fn reset(
    State(pool): State<PgPool>,
    input: Result<Json<Reset>, JsonRejection>,
) -> Result<Response, Problem> {
    let input = payload(input)?;
    let email = normalized(&input.email)?;
    throttle(&pool, "reset", &email).await?;
    if !password_valid(&input.password) {
        return Err(Problem::invalid());
    }
    let code = Zeroizing::new(input.code);
    let digest = challenge_digest(&email, "recover", &code)?;
    let mut tx = pool.begin().await?;
    let id: String = sqlx::query_scalar(
        "SELECT id FROM accounts WHERE email=$1 AND contact_verified_at IS NOT NULL FOR UPDATE",
    )
    .bind(&email)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(invalid_code)?;
    let consumed = sqlx::query(
        "DELETE FROM account_challenges WHERE purpose='recover' AND email=$1
             AND digest=$2 AND reader_id=$3 AND expires_at>clock_timestamp()",
    )
    .bind(&email)
    .bind(digest)
    .bind(&id)
    .execute(&mut *tx)
    .await?
    .rows_affected()
        == 1;
    if !consumed {
        return Err(invalid_code());
    }
    let (password, _) = password_work(input.password, None).await?;
    replace_password(&mut tx, &id, &password).await?;
    tx.commit().await?;
    Ok((StatusCode::NO_CONTENT, cookie("", true)?).into_response())
}

async fn insert_session(
    tx: &mut Transaction<'_, Postgres>,
    id: &str,
    token: &str,
) -> Result<(), Problem> {
    sqlx::query(
        "INSERT INTO sessions (reader_id,token_hash,expires_at) VALUES
        ($1,$2,clock_timestamp()+interval '24 hours')",
    )
    .bind(id)
    .bind(Sha256::digest(token.as_bytes()).as_slice())
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn replace_password(
    tx: &mut Transaction<'_, Postgres>,
    id: &str,
    hash: &str,
) -> Result<(), Problem> {
    sqlx::query("UPDATE accounts SET password_hash=$2 WHERE id=$1")
        .bind(id)
        .bind(hash)
        .execute(&mut **tx)
        .await?;
    sqlx::query("DELETE FROM sessions WHERE reader_id=$1")
        .bind(id)
        .execute(&mut **tx)
        .await?;
    sqlx::query("DELETE FROM account_challenges WHERE reader_id=$1")
        .bind(id)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

async fn recent<'a>(
    pool: &'a PgPool,
    headers: &HeaderMap,
    secret: String,
) -> Result<(accounts::User, Vec<u8>, Transaction<'a, Postgres>), Problem> {
    let user = super::super::require_session(pool, headers).await?;
    throttle(pool, "sensitive", &user.id).await?;
    if !password_valid(&secret) {
        return Err(invalid_credentials());
    }
    let verified = mode()? == Mode::Verified;
    let Some((_, expected)) = accounts::password(pool, &user.email, verified).await? else {
        return Err(invalid_credentials());
    };
    let (expected, ok) = password_work(secret, Some(expected)).await?;
    if !ok {
        return Err(invalid_credentials());
    }
    let current = token_hash(headers).ok_or_else(invalid_credentials)?;
    let mut tx = pool.begin().await?;
    let account: Option<String> =
        sqlx::query_scalar("SELECT id FROM accounts WHERE id=$1 AND password_hash=$2 FOR UPDATE")
            .bind(&user.id)
            .bind(&expected)
            .fetch_optional(&mut *tx)
            .await?;
    let active: Option<i32> = sqlx::query_scalar(
        "SELECT 1 FROM sessions WHERE reader_id=$1 AND token_hash=$2
        AND expires_at>clock_timestamp() FOR UPDATE",
    )
    .bind(&user.id)
    .bind(&current)
    .fetch_optional(&mut *tx)
    .await?;
    if account.is_none() || active.is_none() {
        return Err(invalid_credentials());
    }
    Ok((user, current, tx))
}

pub(in crate::api) async fn sessions(
    State(pool): State<PgPool>,
    headers: HeaderMap,
) -> Result<Json<Value>, Problem> {
    let user = super::super::require_session(&pool, &headers).await?;
    let data = session_list(&pool, &user.id, token_hash(&headers).as_deref()).await?;
    Ok(Json(json!({"sessions":data})))
}

async fn session_list<'a>(
    executor: impl sqlx::Executor<'a, Database = Postgres>,
    id: &str,
    current: Option<&[u8]>,
) -> Result<Value, sqlx::Error> {
    let data: String=sqlx::query_scalar("SELECT COALESCE(jsonb_agg(jsonb_build_object('created_at',created_at,
        'expires_at',expires_at,'current',COALESCE(token_hash=$2,false)) ORDER BY created_at DESC),'[]'::jsonb)::text
        FROM sessions WHERE reader_id=$1 AND expires_at>clock_timestamp()")
        .bind(id).bind(current).fetch_one(executor).await?;
    serde_json::from_str(&data).map_err(|_| sqlx::Error::Protocol("invalid account data".into()))
}

pub(in crate::api) async fn revoke(
    State(pool): State<PgPool>,
    headers: HeaderMap,
    input: Result<Json<Proof>, JsonRejection>,
) -> Result<StatusCode, Problem> {
    let (user, current, mut tx) = recent(&pool, &headers, payload(input)?.password).await?;
    sqlx::query("DELETE FROM sessions WHERE reader_id=$1 AND token_hash<>$2")
        .bind(user.id)
        .bind(current)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(in crate::api) async fn change(
    State(pool): State<PgPool>,
    headers: HeaderMap,
    input: Result<Json<Change>, JsonRejection>,
) -> Result<Response, Problem> {
    let input = payload(input)?;
    if !password_valid(&input.new_password) {
        return Err(Problem::invalid());
    }
    let (user, _, mut tx) = recent(&pool, &headers, input.password).await?;
    let (password, _) = password_work(input.new_password, None).await?;
    replace_password(&mut tx, &user.id, &password).await?;
    let token = Zeroizing::new(random()?);
    insert_session(&mut tx, &user.id, &token).await?;
    tx.commit().await?;
    Ok((StatusCode::NO_CONTENT, cookie(&token, false)?).into_response())
}

pub(in crate::api) async fn export(
    State(pool): State<PgPool>,
    headers: HeaderMap,
    input: Result<Json<Proof>, JsonRejection>,
) -> Result<Json<Value>, Problem> {
    let (user, current, mut tx) = recent(&pool, &headers, payload(input)?.password).await?;
    let state: String=sqlx::query_scalar(
        "SELECT jsonb_build_object('follows',COALESCE((SELECT jsonb_agg(topic ORDER BY topic) FROM follows WHERE reader_id=$1),'[]'),
          'bookmarks',COALESCE((SELECT jsonb_agg(jsonb_build_object('story_id',story_id,'created_at',created_at) ORDER BY story_id)
              FROM bookmarks WHERE reader_id=$1),'[]'),
          'reads',COALESCE((SELECT jsonb_agg(jsonb_build_object('story_id',story_id,'revision',revision,'read_at',read_at) ORDER BY story_id)
              FROM reads WHERE reader_id=$1),'[]'))::text",
    ).bind(&user.id).fetch_one(&mut *tx).await?;
    let state: Value = serde_json::from_str(&state).map_err(|_| Problem::unavailable())?;
    let sessions = session_list(&mut *tx, &user.id, Some(&current)).await?;
    tx.commit().await?;
    let provider=crate::analysis::settings(&pool,&user.id).await.ok().map(|settings|
        json!({"provider":settings.provider,"model":settings.model,"context":settings.context}));
    Ok(Json(
        json!({"account":user,"reading":state,"sessions":sessions,"provider":provider}),
    ))
}

pub(in crate::api) async fn delete(
    State(pool): State<PgPool>,
    headers: HeaderMap,
    input: Result<Json<Deletion>, JsonRejection>,
) -> Result<Response, Problem> {
    let input = payload(input)?;
    if input.confirmation != "DELETE" {
        return Err(Problem::invalid());
    }
    let (user, _, mut tx) = recent(&pool, &headers, input.password).await?;
    sqlx::query("DELETE FROM account_challenges WHERE email=$1")
        .bind(&user.email)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM accounts WHERE id=$1")
        .bind(&user.id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok((StatusCode::NO_CONTENT, cookie("", true)?).into_response())
}
