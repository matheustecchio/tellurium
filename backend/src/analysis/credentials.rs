use super::*;
use aes_gcm::{
    aead::{Aead, Payload},
    Aes256Gcm, KeyInit, Nonce,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use zeroize::Zeroizing;

pub(super) struct Config {
    pub key: Option<Zeroizing<Vec<u8>>>,
    pub endpoint: Option<String>,
    pub enabled: bool,
}
impl Config {
    pub fn load() -> Result<Self, ProviderError> {
        Self::parse(
            std::env::var("AI_ENCRYPTION_KEY").ok(),
            std::env::var("AI_BASE_URL").ok(),
            std::env::var("ALLOW_EXTERNAL_AI").as_deref() == Ok("true"),
            &std::env::var("AI_ALLOWED_HOSTS").unwrap_or_default(),
        )
    }
    fn parse(
        key: Option<String>,
        endpoint: Option<String>,
        enabled: bool,
        allowed: &str,
    ) -> Result<Self, ProviderError> {
        let key = key
            .filter(|value| !value.trim().is_empty())
            .map(|value| {
                let value = Zeroizing::new(value);
                let bytes = Zeroizing::new(
                    STANDARD
                        .decode(value.as_bytes())
                        .map_err(|_| ProviderError::Disabled)?,
                );
                if bytes.len() != 32 {
                    return Err(ProviderError::Disabled);
                }
                Ok(bytes)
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
            key,
            endpoint,
            enabled,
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
    provider: String,
    model: String,
    key_ciphertext: Option<Vec<u8>>,
    context_ciphertext: Option<Vec<u8>>,
}
fn aad(reader: &str, field: &str, destination: &str) -> Vec<u8> {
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
                aad: &aad(reader, field, destination),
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
    reader: &str,
    field: &str,
    destination: &str,
    value: &[u8],
) -> Result<Zeroizing<String>, ProviderError> {
    if value.len() < 30 || value[0] != 1 {
        return Err(ProviderError::Conflict);
    }
    let key = config.key.as_ref().ok_or(ProviderError::Disabled)?;
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| ProviderError::Disabled)?;
    let plain = Zeroizing::new(
        cipher
            .decrypt(
                &Nonce::try_from(&value[1..13]).map_err(|_| ProviderError::Conflict)?,
                Payload {
                    msg: &value[13..],
                    aad: &aad(reader, field, destination),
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
        external_enabled: config.enabled && config.endpoint.is_some() && config.key.is_some(),
    }
}
pub(super) async fn settings(
    pool: &PgPool,
    reader: &str,
    config: &Config,
) -> Result<ProviderSettings, ProviderError> {
    let row: Option<Row> = sqlx::query_as("SELECT provider, model, key_ciphertext, context_ciphertext FROM provider_settings WHERE reader_id = $1").bind(reader).fetch_optional(pool).await?;
    let Some(row) = row else {
        return Ok(defaults(config));
    };
    let destination = config.destination(&row.provider, &row.model)?;
    // Authenticate even when only reporting has_key; reconfiguration must not retain usable credentials.
    if let Some(key) = &row.key_ciphertext {
        open(config, reader, "key", &destination, key)?;
    }
    let context = row
        .context_ciphertext
        .as_ref()
        .map(|value| open(config, reader, "context", &destination, value))
        .transpose()?
        .map(|s| s.to_string())
        .unwrap_or_default();
    Ok(ProviderSettings {
        provider: row.provider,
        model: row.model,
        has_key: row.key_ciphertext.is_some(),
        context,
        ..defaults(config)
    })
}
pub(super) async fn save(
    pool: &PgPool,
    reader: &str,
    input: ProviderInput,
    config: &Config,
) -> Result<ProviderSettings, ProviderError> {
    let api_key = input.api_key.map(Zeroizing::new);
    let context = input.context.map(Zeroizing::new);
    if input.model.is_empty()
        || input.model.len() > 120
        || !input
            .model
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-._:/".contains(&b))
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
    if input.provider == "openai-compatible" && !config.enabled {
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
    let old: Option<Row> = sqlx::query_as("SELECT provider, model, key_ciphertext, context_ciphertext FROM provider_settings WHERE reader_id = $1 FOR UPDATE").bind(reader).fetch_optional(&mut *tx).await?;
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
    sqlx::query("INSERT INTO provider_settings (reader_id, provider, model, key_ciphertext, context_ciphertext) VALUES ($1,$2,$3,$4,$5) ON CONFLICT (reader_id) DO UPDATE SET provider = EXCLUDED.provider, model = EXCLUDED.model, key_ciphertext = EXCLUDED.key_ciphertext, context_ciphertext = EXCLUDED.context_ciphertext, updated_at = now()")
        .bind(reader).bind(&input.provider).bind(&input.model).bind(key_ciphertext).bind(context_ciphertext).execute(&mut *tx).await?;
    tx.commit().await?;
    settings(pool, reader, config).await
}
pub(super) async fn key(
    pool: &PgPool,
    reader: &str,
    model: &str,
    config: &Config,
) -> Result<Zeroizing<String>, ProviderError> {
    let row: Row = sqlx::query_as("SELECT provider, model, key_ciphertext, context_ciphertext FROM provider_settings WHERE reader_id = $1").bind(reader).fetch_one(pool).await?;
    if row.provider != "openai-compatible" || row.model != model {
        return Err(ProviderError::Conflict);
    }
    open(
        config,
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
            key: Some(Zeroizing::new(vec![7; 32])),
            endpoint: Some("https://provider.example/v1".into()),
            enabled: true,
        }
    }
    #[test]
    fn authenticated_envelope_isolation() {
        let c = config();
        let dest = c.destination("openai-compatible", "model").unwrap();
        let a = seal(&c, "reader-a", "key", &dest, "fixture-secret").unwrap();
        let b = seal(&c, "reader-a", "key", &dest, "fixture-secret").unwrap();
        assert_ne!(a, b);
        assert_eq!(
            open(&c, "reader-a", "key", &dest, &a).unwrap().as_str(),
            "fixture-secret"
        );
        for (reader, field, destination) in [
            ("reader-b", "key", dest.as_str()),
            ("reader-a", "context", dest.as_str()),
            ("reader-a", "key", "https://elsewhere.example/v1"),
        ] {
            assert!(open(&c, reader, field, destination, &a).is_err());
        }
        let mut damaged = a.clone();
        damaged[15] ^= 1;
        assert!(open(&c, "reader-a", "key", &dest, &damaged).is_err());
        let wrong = Config {
            key: Some(Zeroizing::new(vec![8; 32])),
            ..config()
        };
        assert!(open(&wrong, "reader-a", "key", &dest, &a).is_err());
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
        use sqlx::postgres::PgPoolOptions;
        let url = Zeroizing::new(
            std::env::var("DATABASE_URL")
                .expect("DATABASE_URL required; persistence tests never skip"),
        );
        let admin = PgPoolOptions::new()
            .connect(&url)
            .await
            .expect("dedicated PostgreSQL must be reachable");
        let schema = format!("test_providers_{}", std::process::id());
        sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA {schema}")))
            .execute(&admin)
            .await
            .unwrap();
        let search = format!("SET search_path TO {schema}");
        let pool = PgPoolOptions::new()
            .max_connections(3)
            .after_connect(move |conn, _| {
                let search = search.clone();
                Box::pin(async move {
                    sqlx::query(sqlx::AssertSqlSafe(search))
                        .execute(conn)
                        .await?;
                    Ok(())
                })
            })
            .connect(&url)
            .await
            .unwrap();
        sqlx::migrate!().run(&pool).await.unwrap();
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
        assert!(open(&c, "reader-a", "key", &old_destination, &after.0).is_err());
        assert!(open(&c, "reader-a", "context", &old_destination, &after.1).is_err());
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
        sqlx::query("INSERT INTO provider_settings SELECT 'reader-b',provider,model,key_ciphertext,context_ciphertext,updated_at FROM provider_settings WHERE reader_id='reader-a'").execute(&pool).await.unwrap();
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
        pool.close().await;
        sqlx::query(sqlx::AssertSqlSafe(format!("DROP SCHEMA {schema} CASCADE")))
            .execute(&admin)
            .await
            .unwrap();
        admin.close().await;
    }
}
