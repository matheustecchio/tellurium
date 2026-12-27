use super::*;
use aes_gcm::{
    aead::{Aead, Payload},
    Aes256Gcm, KeyInit, Nonce,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use zeroize::Zeroizing;

mod rotation;
pub use rotation::{rotate, RotationCounts};

type Secret = Zeroizing<Vec<u8>>;

fn decode_key(encoded: &str) -> Result<Secret, ProviderError> {
    let bytes = Zeroizing::new(
        STANDARD
            .decode(encoded)
            .map_err(|_| ProviderError::Disabled)?,
    );
    if bytes.len() != 32 {
        return Err(ProviderError::Disabled);
    }
    Ok(bytes)
}

pub(super) struct Config {
    version: i32,
    previous: std::collections::BTreeMap<i32, Secret>,
    pub key: Option<Zeroizing<Vec<u8>>>,
    pub endpoint: Option<String>,
    pub enabled: bool,
    reviewed_models: Vec<String>,
}
impl Config {
    pub fn load() -> Result<Self, ProviderError> {
        let env = |name| match std::env::var(name) {
            Ok(value) => Ok(value),
            Err(std::env::VarError::NotPresent) => Ok(String::new()),
            Err(_) => Err(ProviderError::Disabled),
        };
        Self::parse(
            Some(env("AI_ENCRYPTION_KEY")?),
            std::env::var("AI_BASE_URL").ok(),
            std::env::var("ALLOW_EXTERNAL_AI").as_deref() == Ok("true"),
            &std::env::var("AI_ALLOWED_HOSTS").unwrap_or_default(),
        )?
        .with_versions(
            &env("AI_KEY_VERSION")?,
            &Zeroizing::new(env("AI_PREVIOUS_KEYS")?),
        )?
        .with_reviewed_models(&env("AI_REVIEWED_MODELS")?)
    }
    pub(super) fn with_reviewed_models(mut self, setting: &str) -> Result<Self, ProviderError> {
        if setting.is_empty() || !self.enabled {
            return Ok(self);
        }
        for name in setting.split(',').map(str::trim) {
            if !valid_model(name)
                || self.reviewed_models.len() >= 16
                || self.reviewed_models.iter().any(|existing| existing == name)
            {
                return Err(ProviderError::Disabled);
            }
            self.reviewed_models.push(name.to_owned());
        }
        Ok(self)
    }
    pub(super) fn allows_model(&self, model: &str) -> bool {
        self.enabled
            && self
                .reviewed_models
                .iter()
                .any(|approved| approved == model)
    }
    fn with_versions(mut self, active: &str, previous: &str) -> Result<Self, ProviderError> {
        self.version = if active.is_empty() {
            1
        } else {
            active.parse().map_err(|_| ProviderError::Disabled)?
        };
        if self.version < 1 {
            return Err(ProviderError::Disabled);
        }
        if previous.is_empty() {
            return Ok(self);
        }
        let current = self.key.as_ref().ok_or(ProviderError::Disabled)?;
        for entry in previous.split(',') {
            let (id, value) = entry.split_once(':').ok_or(ProviderError::Disabled)?;
            let id: i32 = id.parse().map_err(|_| ProviderError::Disabled)?;
            if !(1..self.version).contains(&id)
                || self.previous.len() >= 4
                || self.previous.contains_key(&id)
            {
                return Err(ProviderError::Disabled);
            }
            let key = decode_key(value)?;
            if current == &key || self.previous.values().any(|other| other == &key) {
                return Err(ProviderError::Disabled);
            }
            self.previous.insert(id, key);
        }
        Ok(self)
    }
    pub(super) fn parse(
        key: Option<String>,
        endpoint: Option<String>,
        enabled: bool,
        allowed: &str,
    ) -> Result<Self, ProviderError> {
        let key = key
            .filter(|value| !value.trim().is_empty())
            .map(|value| {
                let value = Zeroizing::new(value);
                decode_key(&value)
            })
            .transpose()?;
        let endpoint = endpoint
            .filter(|value| !value.trim().is_empty())
            .map(|base| checked_endpoint(&base, allowed))
            .transpose();
        // An unused, unapproved destination must never block local analysis.
        // When the operator opts in we reject a misconfigured destination.
        let endpoint = if enabled {
            endpoint?
        } else {
            endpoint.unwrap_or(None)
        };
        Ok(Self {
            version: 1,
            previous: Default::default(),
            key,
            endpoint,
            enabled,
            reviewed_models: Vec::new(),
        })
    }
    fn destination(&self, provider: &str, model: &str) -> Result<String, ProviderError> {
        match provider {
            "deterministic" if model == "local-v1" => Ok("deterministic/local-v1".into()),
            "openai-compatible" => Ok(format!(
                "openai-compatible/{}/{}",
                self.endpoint.as_deref().ok_or(ProviderError::Disabled)?,
                model
            )),
            _ => Err(ProviderError::Invalid),
        }
    }
}
pub(super) fn checked_endpoint(base: &str, allowed: &str) -> Result<String, ProviderError> {
    let url = reqwest::Url::parse(base).map_err(|_| ProviderError::Disabled)?;
    let host = url.host_str().ok_or(ProviderError::Disabled)?;
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || url.path() != "/v1"
        || url.port_or_known_default() != Some(443)
        || host.parse::<std::net::IpAddr>().is_ok()
        || host == "localhost"
        || !host.contains('.')
        || !allowed
            .split(',')
            .any(|h| !h.trim().is_empty() && h.trim() == host)
    {
        return Err(ProviderError::Disabled);
    }
    Ok(url.to_string())
}
#[derive(sqlx::FromRow)]
struct Row {
    reader_id: String,
    key_version: i32,
    provider: String,
    model: String,
    key_ciphertext: Option<Vec<u8>>,
    context_ciphertext: Option<Vec<u8>>,
}
fn aad(version: i32, reader: &str, field: &str, destination: &str) -> Vec<u8> {
    // Version 1 must match the bytes authenticated before migration 0007.
    if version != 1 {
        return serde_json::to_vec(&("tellurium-provider-v2", version, reader, field, destination))
            .expect("string serialization");
    }
    serde_json::to_vec(&["tellurium-provider-v1", reader, field, destination])
        .expect("string serialization")
}
fn seal(
    config: &Config,
    reader: &str,
    field: &str,
    destination: &str,
    value: &str,
) -> Result<Vec<u8>, ProviderError> {
    let key = config.key.as_ref().ok_or(ProviderError::Disabled)?;
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| ProviderError::Disabled)?;
    let mut nonce = [0; 12];
    getrandom::fill(&mut nonce).map_err(|_| ProviderError::Unavailable)?;
    let encrypted = cipher
        .encrypt(
            &Nonce::from(nonce),
            Payload {
                msg: value.as_bytes(),
                aad: &aad(config.version, reader, field, destination),
            },
        )
        .map_err(|_| ProviderError::Unavailable)?;
    let mut envelope = vec![1];
    envelope.extend_from_slice(&nonce);
    envelope.extend(encrypted);
    Ok(envelope)
}
fn open(
    config: &Config,
    version: i32,
    reader: &str,
    field: &str,
    destination: &str,
    value: &[u8],
) -> Result<Zeroizing<String>, ProviderError> {
    if value.len() < 30 || value[0] != 1 {
        return Err(ProviderError::Conflict);
    }
    let key = if version == config.version {
        config.key.as_ref()
    } else {
        config.previous.get(&version)
    }
    .ok_or(ProviderError::Disabled)?;
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| ProviderError::Disabled)?;
    let plain = Zeroizing::new(
        cipher
            .decrypt(
                &Nonce::try_from(&value[1..13]).map_err(|_| ProviderError::Conflict)?,
                Payload {
                    msg: &value[13..],
                    aad: &aad(version, reader, field, destination),
                },
            )
            .map_err(|_| ProviderError::Conflict)?,
    );
    Ok(Zeroizing::new(
        std::str::from_utf8(&plain)
            .map_err(|_| ProviderError::Conflict)?
            .to_owned(),
    ))
}
pub(super) fn defaults(config: &Config) -> ProviderSettings {
    ProviderSettings {
        provider: "deterministic".into(),
        model: "local-v1".into(),
        has_key: false,
        context: String::new(),
        endpoint: config.endpoint.clone(),
        storage_available: config.key.is_some(),
        external_enabled: config.enabled
            && config.endpoint.is_some()
            && config.key.is_some()
            && !config.reviewed_models.is_empty(),
        local_runtime: super::runtime::Runtime::load(),
    }
}
pub(super) async fn settings(
    pool: &PgPool,
    reader: &str,
    config: &Config,
) -> Result<ProviderSettings, ProviderError> {
    let row: Option<Row> = sqlx::query_as("SELECT reader_id, key_version, provider, model, key_ciphertext, context_ciphertext FROM provider_settings WHERE reader_id = $1").bind(reader).fetch_optional(pool).await?;
    let Some(row) = row else {
        return Ok(defaults(config));
    };
    let destination = config.destination(&row.provider, &row.model)?;
    // Authenticate even when only reporting has_key; reconfiguration must not retain usable credentials.
    if let Some(key) = &row.key_ciphertext {
        open(config, row.key_version, reader, "key", &destination, key)?;
    }
    let context = row
        .context_ciphertext
        .as_ref()
        .map(|value| {
            open(
                config,
                row.key_version,
                reader,
                "context",
                &destination,
                value,
            )
        })
        .transpose()?
        .map(|s| s.to_string())
        .unwrap_or_default();
    let mut defaults = defaults(config);
    if row.provider == "openai-compatible" {
        defaults.external_enabled &= config.allows_model(&row.model);
    }
    Ok(ProviderSettings {
        provider: row.provider,
        model: row.model,
        has_key: row.key_ciphertext.is_some(),
        context,
        ..defaults
    })
}
pub(super) fn valid_model(model: &str) -> bool {
    !model.is_empty()
        && model.len() <= 120
        && model
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-._:/".contains(&b))
}

pub(super) async fn save(
    pool: &PgPool,
    reader: &str,
    input: ProviderInput,
    config: &Config,
) -> Result<ProviderSettings, ProviderError> {
    let api_key = input.api_key.map(Zeroizing::new);
    let context = input.context.map(Zeroizing::new);
    if !valid_model(&input.model)
        || context
            .as_ref()
            .is_some_and(|s| s.chars().count() > 2000 || s.len() > 8000)
        || api_key.as_ref().is_some_and(|s| {
            s.is_empty() || s.len() > 4096 || !s.bytes().all(|b| (33..=126).contains(&b))
        })
    {
        return Err(ProviderError::Invalid);
    }
    if config.key.is_none() {
        return Err(ProviderError::Disabled);
    }
    let destination = config.destination(&input.provider, &input.model)?;
    if input.provider == "openai-compatible" && !config.allows_model(&input.model) {
        return Err(ProviderError::Disabled);
    }
    let mut tx = pool.begin().await?;
    // Lock account first, including the first insert, so omitted fields cannot race replacement/revoke.
    let account: Option<String> =
        sqlx::query_scalar("SELECT id FROM accounts WHERE id = $1 AND id <> 'demo' FOR UPDATE")
            .bind(reader)
            .fetch_optional(&mut *tx)
            .await?;
    if account.is_none() {
        return Err(ProviderError::Invalid);
    }
    let old: Option<Row> = sqlx::query_as("SELECT reader_id, key_version, provider, model, key_ciphertext, context_ciphertext FROM provider_settings WHERE reader_id = $1 FOR UPDATE").bind(reader).fetch_optional(&mut *tx).await?;
    let retained = |field: &str| -> Result<Option<Zeroizing<String>>, ProviderError> {
        let Some(row) = old.as_ref() else {
            return Ok(None);
        };
        let value = if field == "key" {
            &row.key_ciphertext
        } else {
            &row.context_ciphertext
        };
        value
            .as_ref()
            .map(|v| {
                open(
                    config,
                    row.key_version,
                    reader,
                    field,
                    &config.destination(&row.provider, &row.model)?,
                    v,
                )
            })
            .transpose()
    };
    let key = if input.provider == "deterministic" {
        None
    } else {
        match api_key {
            Some(value) => Some(value),
            None => retained("key")?,
        }
    };
    if input.provider == "openai-compatible" && key.is_none() {
        return Err(ProviderError::Disabled);
    }
    let context = match context {
        Some(s) => Some(s),
        None => retained("context")?,
    };
    let key_ciphertext = key
        .as_ref()
        .map(|s| seal(config, reader, "key", &destination, s))
        .transpose()?;
    let context_ciphertext = context
        .as_ref()
        .filter(|s| !s.is_empty())
        .map(|s| seal(config, reader, "context", &destination, s))
        .transpose()?;
    sqlx::query("INSERT INTO provider_settings (reader_id, provider, model, key_ciphertext, context_ciphertext, key_version) VALUES ($1,$2,$3,$4,$5,$6) ON CONFLICT (reader_id) DO UPDATE SET key_version = EXCLUDED.key_version, provider = EXCLUDED.provider, model = EXCLUDED.model, key_ciphertext = EXCLUDED.key_ciphertext, context_ciphertext = EXCLUDED.context_ciphertext, updated_at = now()")
        .bind(reader).bind(&input.provider).bind(&input.model).bind(key_ciphertext).bind(context_ciphertext).bind(config.version).execute(&mut *tx).await?;
    tx.commit().await?;
    settings(pool, reader, config).await
}
pub(super) async fn key(
    pool: &PgPool,
    reader: &str,
    model: &str,
    config: &Config,
) -> Result<Zeroizing<String>, ProviderError> {
    let row: Row = sqlx::query_as("SELECT reader_id, key_version, provider, model, key_ciphertext, context_ciphertext FROM provider_settings WHERE reader_id = $1").bind(reader).fetch_one(pool).await?;
    if row.provider != "openai-compatible" || row.model != model {
        return Err(ProviderError::Conflict);
    }
    open(
        config,
        row.key_version,
        reader,
        "key",
        &config.destination(&row.provider, &row.model)?,
        row.key_ciphertext
            .as_deref()
            .ok_or(ProviderError::Disabled)?,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blank_config_is_absent_and_invalid_keys_close_storage() {
        let c = Config::parse(Some("  ".into()), Some("".into()), false, "").unwrap();
        assert!(c.key.is_none());
        assert!(c.endpoint.is_none());
        assert!(!defaults(&c).storage_available);
        assert!(!defaults(&c).external_enabled);
        for value in ["invalid base64", "c2hvcnQ="] {
            assert!(Config::parse(Some(value.into()), None, false, "").is_err());
        }
    }
    #[test]
    fn operator_endpoint_allowlist() {
        let unused = Some("https://provider.example/v1".to_owned());
        let offline = Config::parse(None, unused.clone(), false, "").unwrap();
        assert!(offline.endpoint.is_none());
        assert!(!defaults(&offline).external_enabled);
        assert_eq!(defaults(&offline).provider, "deterministic");
        assert!(Config::parse(None, unused, true, "").is_err());
        assert_eq!(
            checked_endpoint("https://provider.example/v1", "provider.example").unwrap(),
            "https://provider.example/v1"
        );
        for (endpoint, allowed) in [
            ("https://provider.example/v1", ""),
            ("https://evil.example/v1", "provider.example"),
            ("http://provider.example/v1", "provider.example"),
            ("https://secret@provider.example/v1", "provider.example"),
            (
                "https://provider.example/v1?key=private",
                "provider.example",
            ),
            ("https://provider.example/v1#fragment", "provider.example"),
            ("https://provider.example:444/v1", "provider.example"),
            ("https://127.0.0.1/v1", "127.0.0.1"),
            ("https://[::1]/v1", "[::1]"),
            ("https://localhost/v1", "localhost"),
            ("https://provider.example/other", "provider.example"),
            (
                "https://provider.example.evil.example/v1",
                "provider.example",
            ),
        ] {
            assert_eq!(
                checked_endpoint(endpoint, allowed),
                Err(ProviderError::Disabled)
            );
        }
    }
    fn config() -> Config {
        Config {
            version: 1,
            previous: Default::default(),
            key: Some(Zeroizing::new(vec![7; 32])),
            endpoint: Some("https://provider.example/v1".into()),
            enabled: true,
            reviewed_models: vec!["model".into(), "replacement-model".into()],
        }
    }
    #[test]
    fn ring_rejects_reuse_and_ambiguous_versions() {
        let v = STANDARD.encode([1; 32]);
        for old in [
            format!("2:{v}"),
            format!("1:{v},1:{v}"),
            format!("1:{}", STANDARD.encode([7; 32])),
            format!("0:{v}"),
            "1:bad".into(),
        ] {
            assert!(config().with_versions("2", &old).is_err());
        }
        let many = (1..=5)
            .map(|id| format!("{id}:{}", STANDARD.encode([id; 32])))
            .collect::<Vec<_>>()
            .join(",");
        assert!(config().with_versions("6", &many).is_err());
        assert!(config().with_versions("0", "").is_err());
    }

    #[tokio::test]
    async fn restart_and_concurrent_changes_preserve_reader_intent() {
        let db = crate::test_db::Database::new().await;
        let pool = &db.pool;
        let old = config();
        let current = Config {
            key: Some(Zeroizing::new(vec![8; 32])),
            ..config()
        }
        .with_versions("2", &format!("1:{}", STANDARD.encode([7; 32])))
        .unwrap();
        for id in ["a", "b", "c"] {
            sqlx::query("INSERT INTO accounts (id,email,password_hash,display_name) VALUES ($1,$2,'test-only','Test')").bind(id).bind(format!("{id}@fixture.invalid")).execute(pool).await.unwrap();
            save(
                pool,
                id,
                input("openai-compatible", Some("original"), Some("commute")),
                &old,
            )
            .await
            .unwrap();
        }
        // Fail the second update after the first row has already been processed.
        sqlx::query(
            "ALTER TABLE provider_settings ADD CONSTRAINT fail_second
                     CHECK (reader_id <> 'b' OR key_version = 1)",
        )
        .execute(pool)
        .await
        .unwrap();
        let mut failed = RotationCounts::default();
        assert!(rotation::batch(pool, &current, true, 2, None, &mut failed)
            .await
            .is_err());
        let unchanged: i64 =
            sqlx::query_scalar("SELECT count(*) FROM provider_settings WHERE key_version = 1")
                .fetch_one(pool)
                .await
                .unwrap();
        assert_eq!(unchanged, 3);
        sqlx::query("ALTER TABLE provider_settings DROP CONSTRAINT fail_second")
            .execute(pool)
            .await
            .unwrap();

        let mut counts = RotationCounts::default();
        rotation::batch(pool, &current, true, 1, None, &mut counts)
            .await
            .unwrap();
        assert_eq!(counts.rotated, 1);
        assert!(settings(pool, "a", &old).await.is_err());
        assert_eq!(
            settings(pool, "a", &current).await.unwrap().context,
            "commute"
        );
        assert!(key(pool, "a", "model", &current).await.unwrap().as_str() == "original");
        // Discard the cursor as a process restart would. Either writer can win
        // the row lock, but rotation must never undo a user operation.
        let mut resumed = RotationCounts::default();
        let (rotated, edited, removed) = tokio::join!(
            rotation::batch(pool, &current, true, 10, None, &mut resumed),
            save(
                pool,
                "b",
                input("openai-compatible", Some("replacement"), Some("cycling")),
                &current
            ),
            super::super::clear(pool, "c")
        );
        rotated.unwrap();
        edited.unwrap();
        removed.unwrap();
        assert_eq!(resumed.unreadable, 0);
        let only_active = Config {
            key: Some(Zeroizing::new(vec![8; 32])),
            ..config()
        }
        .with_versions("2", "")
        .unwrap();
        assert_eq!(
            settings(pool, "b", &only_active).await.unwrap().context,
            "cycling"
        );
        assert!(
            key(pool, "b", "model", &only_active)
                .await
                .unwrap()
                .as_str()
                == "replacement"
        );
        assert!(!settings(pool, "c", &current).await.unwrap().has_key);
        let mut rerun = RotationCounts::default();
        rotation::batch(pool, &only_active, true, 10, None, &mut rerun)
            .await
            .unwrap();
        assert_eq!((rerun.current, rerun.rotated, rerun.unreadable), (2, 0, 0));
        db.close().await;
    }

    #[test]
    fn authenticated_envelope_isolation() {
        let c = config();
        let dest = c.destination("openai-compatible", "model").unwrap();
        let a = seal(&c, "reader-a", "key", &dest, "fixture-secret").unwrap();
        let b = seal(&c, "reader-a", "key", &dest, "fixture-secret").unwrap();
        assert_ne!(a, b);
        assert_eq!(
            open(&c, 1, "reader-a", "key", &dest, &a).unwrap().as_str(),
            "fixture-secret"
        );
        for (reader, field, destination) in [
            ("reader-b", "key", dest.as_str()),
            ("reader-a", "context", dest.as_str()),
            ("reader-a", "key", "https://elsewhere.example/v1"),
        ] {
            assert!(open(&c, 1, reader, field, destination, &a).is_err());
        }
        let mut damaged = a.clone();
        damaged[15] ^= 1;
        assert!(open(&c, 1, "reader-a", "key", &dest, &damaged).is_err());
        let wrong = Config {
            key: Some(Zeroizing::new(vec![8; 32])),
            ..config()
        };
        assert!(open(&wrong, 1, "reader-a", "key", &dest, &a).is_err());
        assert!(!format!(
            "{:?}",
            ProviderInput {
                provider: "deterministic".into(),
                model: "local-v1".into(),
                api_key: Some("fixture-secret".into()),
                context: Some("private".into())
            }
        )
        .contains("fixture-secret"));
    }
    fn input(provider: &str, key: Option<&str>, context: Option<&str>) -> ProviderInput {
        ProviderInput {
            provider: provider.into(),
            model: if provider == "deterministic" {
                "local-v1"
            } else {
                "model"
            }
            .into(),
            api_key: key.map(str::to_owned),
            context: context.map(str::to_owned),
        }
    }
    #[tokio::test]
    async fn postgres_profiles_and_closed_gates() {
        let isolated = crate::test_db::Database::new().await;
        let pool = isolated.pool.clone();
        for id in ["reader-a", "reader-b"] {
            sqlx::query("INSERT INTO accounts (id,email,password_hash,display_name) VALUES ($1,$2,'test-only','Test')").bind(id).bind(format!("{id}@fixture.invalid")).execute(&pool).await.unwrap();
        }
        let c = config();
        assert_eq!(
            settings(&pool, "reader-a", &c).await.unwrap().model,
            "local-v1"
        );
        assert_eq!(
            save(
                &pool,
                "reader-a",
                input("openai-compatible", None, None),
                &c
            )
            .await
            .unwrap_err(),
            ProviderError::Disabled
        );
        let saved = save(
            &pool,
            "reader-a",
            input(
                "openai-compatible",
                Some("fixture-secret"),
                Some("saved suggestion"),
            ),
            &c,
        )
        .await
        .unwrap();
        assert!(saved.has_key);
        assert_eq!(saved.context, "saved suggestion");
        assert!(!serde_json::to_string(&saved)
            .unwrap()
            .contains("fixture-secret"));
        assert!(!settings(&pool, "reader-b", &c).await.unwrap().has_key);
        let stored:(Vec<u8>,Vec<u8>)=sqlx::query_as("SELECT key_ciphertext,context_ciphertext FROM provider_settings WHERE reader_id='reader-a'").fetch_one(&pool).await.unwrap();
        assert!(!String::from_utf8_lossy(&stored.0).contains("fixture-secret"));
        assert!(!String::from_utf8_lossy(&stored.1).contains("saved suggestion"));
        save(
            &pool,
            "reader-a",
            input("openai-compatible", Some("replacement"), None),
            &c,
        )
        .await
        .unwrap();
        assert_eq!(
            key(&pool, "reader-a", "model", &c).await.unwrap().as_str(),
            "replacement"
        );
        assert_eq!(
            settings(&pool, "reader-a", &c).await.unwrap().context,
            "saved suggestion"
        );
        let before: (Vec<u8>, Vec<u8>) = sqlx::query_as("SELECT key_ciphertext,context_ciphertext FROM provider_settings WHERE reader_id='reader-a'").fetch_one(&pool).await.unwrap();
        let updated = save(
            &pool,
            "reader-a",
            ProviderInput {
                provider: "openai-compatible".into(),
                model: "replacement-model".into(),
                api_key: None,
                context: None,
            },
            &c,
        )
        .await
        .unwrap();
        assert_eq!(updated.model, "replacement-model");
        assert_eq!(updated.context, "saved suggestion");
        assert!(updated.has_key);
        assert_eq!(
            key(&pool, "reader-a", "replacement-model", &c)
                .await
                .unwrap()
                .as_str(),
            "replacement"
        );
        assert!(matches!(
            key(&pool, "reader-a", "model", &c).await,
            Err(ProviderError::Conflict)
        ));
        let after: (Vec<u8>, Vec<u8>) = sqlx::query_as("SELECT key_ciphertext,context_ciphertext FROM provider_settings WHERE reader_id='reader-a'").fetch_one(&pool).await.unwrap();
        assert_ne!(before.0, after.0);
        assert_ne!(before.1, after.1);
        let old_destination = c.destination("openai-compatible", "model").unwrap();
        assert!(open(&c, 1, "reader-a", "key", &old_destination, &after.0).is_err());
        assert!(open(&c, 1, "reader-a", "context", &old_destination, &after.1).is_err());
        save(
            &pool,
            "reader-a",
            input("openai-compatible", None, Some("")),
            &c,
        )
        .await
        .unwrap();
        assert!(settings(&pool, "reader-a", &c)
            .await
            .unwrap()
            .context
            .is_empty());
        let changed = Config {
            endpoint: Some("https://other.example/v1".into()),
            ..config()
        };
        assert!(settings(&pool, "reader-a", &changed).await.is_err());
        let disabled = Config {
            enabled: false,
            ..config()
        };
        let story = super::super::tests::story();
        let mut req = super::super::tests::request("");
        req.provider = Some("openai-compatible".into());
        req.model = Some("model".into());
        for disclosed in [None, Some("https://other.example/v1".to_string())] {
            req.endpoint = disclosed;
            assert!(matches!(
                analyze_with(&pool, Some("reader-a"), &story, &req, "en", &c).await,
                Err(ProviderError::Conflict)
            ));
        }
        req.endpoint = c.endpoint.clone();
        assert!(matches!(
            analyze_with(&pool, Some("reader-a"), &story, &req, "en", &disabled).await,
            Err(ProviderError::Disabled)
        ));
        assert!(matches!(
            analyze_with(&pool, None, &story, &req, "en", &c).await,
            Err(ProviderError::Conflict)
        ));
        req.consent = false;
        assert!(matches!(
            analyze_with(&pool, Some("reader-a"), &story, &req, "en", &c).await,
            Err(ProviderError::Consent)
        ));
        req.consent = true;
        req.revision = None;
        assert!(matches!(
            analyze_with(&pool, Some("reader-a"), &story, &req, "en", &c).await,
            Err(ProviderError::Conflict)
        ));
        req.revision = Some(2);
        assert!(matches!(
            analyze_with(&pool, Some("reader-a"), &story, &req, "en", &c).await,
            Err(ProviderError::Policy)
        ));
        crate::ingestion::ingest(&pool, crate::seed::bulletin("initial").unwrap())
            .await
            .unwrap();
        crate::ingestion::ingest(&pool, crate::seed::bulletin("change").unwrap())
            .await
            .unwrap();
        sqlx::query("UPDATE sources SET allow_ai=false WHERE id='harbour-transit'")
            .execute(&pool)
            .await
            .unwrap();
        // Even a stale in-memory ai_allowed=true cannot override current source rights.
        assert!(matches!(
            analyze_with(&pool, Some("reader-a"), &story, &req, "en", &c).await,
            Err(ProviderError::Policy)
        ));
        sqlx::query("UPDATE sources SET allow_ai=true WHERE id='harbour-transit'")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("UPDATE stories SET revision=3 WHERE id='route-24'")
            .execute(&pool)
            .await
            .unwrap();
        assert!(matches!(
            analyze_with(&pool, Some("reader-a"), &story, &req, "en", &c).await,
            Err(ProviderError::Conflict)
        ));
        // Copying ciphertext between accounts does not make it usable by the other reader.
        sqlx::query("INSERT INTO provider_settings SELECT 'reader-b',provider,model,key_ciphertext,context_ciphertext,updated_at,key_version FROM provider_settings WHERE reader_id='reader-a'").execute(&pool).await.unwrap();
        assert!(settings(&pool, "reader-b", &c).await.is_err());
        super::super::clear(&pool, "reader-b").await.unwrap();
        super::super::clear(&pool, "reader-a").await.unwrap();
        let no_key = Config {
            key: None,
            ..config()
        };
        assert!(matches!(
            save(
                &pool,
                "reader-a",
                input("deterministic", None, Some("profile")),
                &no_key
            )
            .await,
            Err(ProviderError::Disabled)
        ));
        let no_context = super::super::tests::request("");
        assert!(
            analyze_with(&pool, None, &story, &no_context, "en", &no_key)
                .await
                .is_ok()
        );
        for reader in [None, Some("reader-a")] {
            for lang in ["en", "pt-BR"] {
                let result = analyze_with(
                    &pool,
                    reader,
                    &story,
                    &super::super::tests::request("I cycle"),
                    lang,
                    &no_key,
                )
                .await
                .unwrap();
                assert!(result.used_context);
                assert_eq!(result.provider, "deterministic");
                assert!(!result.text.contains("I cycle"));
                let mut denied = super::super::tests::request("I cycle");
                denied.consent = false;
                assert!(matches!(
                    analyze_with(&pool, reader, &story, &denied, lang, &no_key).await,
                    Err(ProviderError::Consent)
                ));
            }
        }
        // Saved context is returned as an editable suggestion but never implicitly consumed.
        save(
            &pool,
            "reader-a",
            input("deterministic", None, Some("I cycle")),
            &c,
        )
        .await
        .unwrap();
        let a = analyze_with(&pool, Some("reader-a"), &story, &no_context, "en", &c)
            .await
            .unwrap();
        assert!(!a.used_context);
        assert!(!a.text.contains("no direct effect"));
        super::super::clear(&pool, "reader-a").await.unwrap();
        assert!(!settings(&pool, "reader-a", &c).await.unwrap().has_key);
        isolated.close().await;
    }
}
