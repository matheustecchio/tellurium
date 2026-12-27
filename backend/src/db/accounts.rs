use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use time::OffsetDateTime;
#[derive(Serialize, sqlx::FromRow)]
pub struct User {
    pub id: String,
    pub email: String,
    pub display_name: String,
    pub locale: String,
    pub theme: String,
    pub is_admin: bool,
}
#[derive(Deserialize)]
pub struct Preferences {
    pub display_name: String,
    pub locale: String,
    pub theme: String,
}
impl Preferences {
    pub fn valid(&self) -> bool {
        (1..=80).contains(&self.display_name.chars().count())
            && !self.display_name.trim().is_empty()
            && !self.display_name.chars().any(char::is_control)
            && matches!(self.locale.as_str(), "en" | "pt-BR")
            && matches!(self.theme.as_str(), "system" | "light" | "dark")
    }
}
#[derive(Deserialize)]
pub struct Credentials {
    pub email: String,
    pub password: String,
}
#[derive(Deserialize)]
pub struct Registration {
    pub email: String,
    pub password: String,
    #[serde(flatten)]
    pub preferences: Preferences,
}
pub async fn session(
    pool: &PgPool,
    hash: &[u8],
    verified: bool,
) -> Result<Option<User>, sqlx::Error> {
    sqlx::query_as(
        "
        SELECT a.id,a.email,a.display_name,a.locale,a.theme,a.is_admin
        FROM sessions s JOIN accounts a ON a.id=s.reader_id
        WHERE s.token_hash=$1 AND s.expires_at>now() AND a.id<>'demo'
            AND (NOT $2 OR a.contact_verified_at IS NOT NULL)",
    )
    .bind(hash)
    .bind(verified)
    .fetch_optional(pool)
    .await
}
pub async fn password(
    pool: &PgPool,
    email: &str,
    verified: bool,
) -> Result<Option<(String, String)>, sqlx::Error> {
    sqlx::query_as("SELECT id,password_hash FROM accounts WHERE email=$1 AND id<>'demo' AND (NOT $2 OR contact_verified_at IS NOT NULL)")
        .bind(email)
        .bind(verified)
        .fetch_optional(pool)
        .await
}
pub async fn create(
    pool: &PgPool,
    id: &str,
    email: &str,
    password_hash: &str,
    p: &Preferences,
    token_hash: &[u8],
) -> Result<User, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let user = sqlx::query_as(
        "
        INSERT INTO accounts (id,email,password_hash,display_name,locale,theme)
        VALUES ($1,$2,$3,$4,$5,$6)
        RETURNING id,email,display_name,locale,theme,is_admin",
    )
    .bind(id)
    .bind(email)
    .bind(password_hash)
    .bind(p.display_name.trim())
    .bind(&p.locale)
    .bind(&p.theme)
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query("INSERT INTO sessions (token_hash,reader_id,expires_at) VALUES ($1,$2,$3)")
        .bind(token_hash)
        .bind(id)
        .bind(OffsetDateTime::now_utc() + time::Duration::hours(24))
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(user)
}
pub async fn issue(
    pool: &PgPool,
    id: &str,
    expected_password: &str,
    verified: bool,
    hash: &[u8],
    old: Option<&[u8]>,
) -> Result<Option<User>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    // Account row serializes the session cap for simultaneous logins.
    let user = sqlx::query_as(
        "SELECT id,email,display_name,locale,theme,is_admin FROM accounts WHERE id=$1
            AND password_hash=$2 AND (NOT $3 OR contact_verified_at IS NOT NULL) FOR UPDATE",
    )
    .bind(id)
    .bind(expected_password)
    .bind(verified)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(user) = user else { return Ok(None) };
    sqlx::query("DELETE FROM sessions WHERE reader_id=$1 AND (expires_at<=now() OR token_hash=$2)")
        .bind(id)
        .bind(old)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "
        DELETE FROM sessions WHERE token_hash IN (
            SELECT token_hash FROM sessions WHERE reader_id=$1
            ORDER BY created_at DESC,token_hash OFFSET 9)",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    sqlx::query("INSERT INTO sessions (token_hash,reader_id,expires_at) VALUES ($1,$2,$3)")
        .bind(hash)
        .bind(id)
        .bind(OffsetDateTime::now_utc() + time::Duration::hours(24))
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Some(user))
}
pub async fn logout(pool: &PgPool, hash: &[u8]) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM sessions WHERE token_hash=$1")
        .bind(hash)
        .execute(pool)
        .await?;
    Ok(())
}
pub async fn update(pool: &PgPool, id: &str, p: &Preferences) -> Result<User, sqlx::Error> {
    sqlx::query_as(
        "
        UPDATE accounts SET display_name=$2,locale=$3,theme=$4 WHERE id=$1
        RETURNING id,email,display_name,locale,theme,is_admin",
    )
    .bind(id)
    .bind(p.display_name.trim())
    .bind(&p.locale)
    .bind(&p.theme)
    .fetch_one(pool)
    .await
}
pub async fn promote(pool: &PgPool, email: &str) -> Result<bool, sqlx::Error> {
    Ok(
        sqlx::query("UPDATE accounts SET is_admin=true WHERE email=$1 AND id<>'demo'")
            .bind(email.trim().to_lowercase())
            .execute(pool)
            .await?
            .rows_affected()
            == 1,
    )
}
