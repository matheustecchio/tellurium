use super::ProviderError;
use sqlx::PgPool;

// This atomic reservation prevents double clicks and concurrent web/desktop
// requests from both dispatching a chargeable call. There are no automatic retries.
pub(super) async fn reserve_external(pool: &PgPool, reader: &str) -> Result<(), ProviderError> {
    let reserved = sqlx::query(
        "INSERT INTO analysis_budgets AS b (reader_id, window_started_at, last_attempt_at, attempts)
         VALUES ($1, now(), now(), 1)
         ON CONFLICT (reader_id) DO UPDATE SET
            window_started_at = CASE WHEN b.window_started_at <= now() - interval '10 minutes'
                                     THEN now() ELSE b.window_started_at END,
            attempts = CASE WHEN b.window_started_at <= now() - interval '10 minutes'
                            THEN 1 ELSE b.attempts + 1 END,
            last_attempt_at = now()
         WHERE b.last_attempt_at <= now() - interval '20 seconds'
           AND (b.attempts < 5 OR b.window_started_at <= now() - interval '10 minutes')",
    )
    .bind(reader)
    .execute(pool)
    .await?;
    if reserved.rows_affected() != 1 {
        return Err(ProviderError::Limited);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn reservations_serialize_and_expire_without_reserving_real_calls() {
        let isolated = crate::test_db::Database::new().await;
        let pool = isolated.pool.clone();
        let reader = "budget-reader".to_owned();
        sqlx::query(
            "INSERT INTO accounts (id, email, password_hash, display_name)
             VALUES ($1, $2, 'unusable', 'Budget test')",
        )
        .bind(&reader)
        .bind(format!("{reader}@fixture.invalid"))
        .execute(&pool)
        .await
        .unwrap();
        let (one, two) = tokio::join!(
            reserve_external(&pool, &reader),
            reserve_external(&pool, &reader)
        );
        assert_ne!(one.is_ok(), two.is_ok());
        sqlx::query(
            "UPDATE analysis_budgets SET attempts=5, last_attempt_at=now()-interval '30 seconds'
             WHERE reader_id=$1",
        )
        .bind(&reader)
        .execute(&pool)
        .await
        .unwrap();
        assert_eq!(
            reserve_external(&pool, &reader).await.unwrap_err(),
            ProviderError::Limited
        );
        sqlx::query(
            "UPDATE analysis_budgets SET window_started_at=now()-interval '11 minutes' WHERE reader_id=$1",
        ).bind(&reader).execute(&pool).await.unwrap();
        assert!(reserve_external(&pool, &reader).await.is_ok());
        isolated.close().await;
    }
}
