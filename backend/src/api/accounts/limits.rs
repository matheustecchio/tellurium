use super::*;

// Serialize only small counter changes. Release before Argon2id or mail.
pub(super) async fn throttle(pool: &PgPool, scope: &str, identity: &str) -> Result<(), Problem> {
    let digest = Sha256::digest(identity.as_bytes());
    let mut tx = pool.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock(24003)")
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM account_attempt_limits WHERE expires_at<=clock_timestamp()")
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM account_challenges WHERE expires_at<=clock_timestamp()")
        .execute(&mut *tx)
        .await?;
    let global = sqlx::query(
        "INSERT INTO account_attempt_limits VALUES ('global',''::bytea,1,clock_timestamp()+interval '60 seconds')
         ON CONFLICT (scope,fingerprint) DO UPDATE SET attempts=account_attempt_limits.attempts+1
         WHERE account_attempt_limits.attempts<60",
    ).execute(&mut *tx).await?.rows_affected();
    if global != 1 {
        tx.commit().await?;
        return Err(Problem::limited());
    }
    let identity = sqlx::query(
        "INSERT INTO account_attempt_limits
         SELECT $1,$2,1,clock_timestamp()+interval '10 minutes'
         WHERE (SELECT count(*) FROM account_attempt_limits WHERE scope<>'global') < 1024
           OR EXISTS (SELECT 1 FROM account_attempt_limits WHERE scope=$1 AND fingerprint=$2)
         ON CONFLICT (scope,fingerprint) DO UPDATE SET attempts=account_attempt_limits.attempts+1
         WHERE account_attempt_limits.attempts<10",
    )
    .bind(scope)
    .bind(digest.as_slice())
    .execute(&mut *tx)
    .await?
    .rows_affected();
    tx.commit().await?;
    if identity == 1 {
        Ok(())
    } else {
        Err(Problem::limited())
    }
}
