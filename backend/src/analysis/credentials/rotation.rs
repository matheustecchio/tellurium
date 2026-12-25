use super::*;

#[derive(Default, Serialize)]
pub struct RotationCounts {
    pub current: usize,
    pub pending: usize,
    pub rotated: usize,
    pub unreadable: usize,
}

pub async fn rotate(
    pool: &PgPool,
    apply: bool,
    size: i64,
) -> Result<RotationCounts, ProviderError> {
    let config = Config::load()?;
    if config.key.is_none() || !(1..=500).contains(&size) {
        return Err(ProviderError::Disabled);
    }
    let mut counts = RotationCounts::default();
    let mut cursor = None;
    loop {
        cursor = batch(pool, &config, apply, size, cursor, &mut counts).await?;
        if cursor.is_none() {
            return Ok(counts);
        }
    }
}

pub(super) async fn batch(
    pool: &PgPool,
    config: &Config,
    apply: bool,
    size: i64,
    cursor: Option<String>,
    counts: &mut RotationCounts,
) -> Result<Option<String>, ProviderError> {
    let mut tx = pool.begin().await?;
    // The locking read observes concurrent edits before rewrapping. Never upsert
    // or take an account lock after locking a settings row.
    let mut query = sqlx::QueryBuilder::<sqlx::Postgres>::new(
        "SELECT reader_id, key_version, provider, model, key_ciphertext, context_ciphertext
         FROM provider_settings
         WHERE (key_ciphertext IS NOT NULL OR context_ciphertext IS NOT NULL)
           AND ($1::text IS NULL OR reader_id > $1)
         ORDER BY reader_id LIMIT $2",
    );
    if apply {
        query.push(" FOR UPDATE");
    }
    let rows: Vec<Row> = query
        .build_query_as()
        .bind(cursor)
        .bind(size)
        .fetch_all(&mut *tx)
        .await?;
    for row in &rows {
        let read = || -> Result<_, ProviderError> {
            let dest = config.destination(&row.provider, &row.model)?;
            let decrypt = |field: &str, data: &Option<Vec<u8>>| {
                data.as_deref()
                    .map(|v| open(config, row.key_version, &row.reader_id, field, &dest, v))
                    .transpose()
            };
            let key = decrypt("key", &row.key_ciphertext)?;
            let context = decrypt("context", &row.context_ciphertext)?;
            Ok((dest, key, context))
        };
        let Ok((dest, key, context)) = read() else {
            counts.unreadable += 1;
            continue;
        };
        if row.key_version == config.version {
            counts.current += 1;
            continue;
        }
        if !apply {
            counts.pending += 1;
            continue;
        }
        let encrypt = |field: &str, data: Option<Zeroizing<String>>| {
            data.map(|s| seal(config, &row.reader_id, field, &dest, &s))
                .transpose()
        };
        let result = sqlx::query(
            "UPDATE provider_settings
            SET key_version=$1, key_ciphertext=$2, context_ciphertext=$3
            WHERE reader_id=$4 AND key_version=$5",
        )
        .bind(config.version)
        .bind(encrypt("key", key)?)
        .bind(encrypt("context", context)?)
        .bind(&row.reader_id)
        .bind(row.key_version)
        .execute(&mut *tx)
        .await?;
        if result.rows_affected() != 1 {
            return Err(ProviderError::Conflict);
        }
        counts.rotated += 1;
    }
    tx.commit().await?;
    Ok(rows.last().map(|row| row.reader_id.clone()))
}
