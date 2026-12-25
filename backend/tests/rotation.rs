mod support;
use aes_gcm::{
    aead::{Aead, Payload},
    Aes256Gcm, KeyInit, Nonce,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::json;
use std::process::Command;
use tellurium_backend::{analysis, migrations};

fn legacy(key: &[u8; 32], reader: &str) -> Vec<u8> {
    let mut iv = [0; 12];
    getrandom::fill(&mut iv).unwrap();
    let mut bytes = vec![1];
    bytes.extend(iv);
    let aad = serde_json::to_vec(&[
        "tellurium-provider-v1",
        reader,
        "context",
        "deterministic/local-v1",
    ])
    .unwrap();
    bytes.extend(
        Aes256Gcm::new_from_slice(key)
            .unwrap()
            .encrypt(
                &Nonce::from(iv),
                Payload {
                    msg: b"private sample",
                    aad: &aad,
                },
            )
            .unwrap(),
    );
    bytes
}

#[tokio::test]
async fn legacy_backup_recovery_and_count_only_maintenance() {
    let db = support::Database::empty().await;
    let pool = &db.pool;
    let mut old = [0; 32];
    let mut active = [0; 32];
    getrandom::fill(&mut old).unwrap();
    getrandom::fill(&mut active).unwrap();
    let backup = legacy(&old, "fixture");
    let migration = migrations::migrator();
    migration.run_to(6, pool).await.unwrap();
    sqlx::query("INSERT INTO accounts(id,email,password_hash,display_name) VALUES ('fixture','fixture@example.invalid','unused','Fixture')").execute(pool).await.unwrap();
    sqlx::query("INSERT INTO provider_settings(reader_id,provider,model,context_ciphertext) VALUES ('fixture','deterministic','local-v1',$1)").bind(&backup).execute(pool).await.unwrap();
    migration.run(pool).await.unwrap();
    let mut url = reqwest::Url::parse(&std::env::var("DATABASE_URL").unwrap()).unwrap();
    url.query_pairs_mut()
        .append_pair("options", &format!("-csearch_path={}", db.schema));
    let run = |mode: &str, history: bool, counts: serde_json::Value| {
        let previous = if history {
            format!("1:{}", STANDARD.encode(old))
        } else {
            String::new()
        };
        let result = Command::new(env!("CARGO_BIN_EXE_rotate_provider_keys"))
            .args([mode, "1"])
            .env("DATABASE_URL", url.as_str())
            .env("ALLOW_EXTERNAL_AI", "false")
            .env("AI_KEY_VERSION", "2")
            .env("AI_ENCRYPTION_KEY", STANDARD.encode(active))
            .env("AI_PREVIOUS_KEYS", previous)
            .output()
            .unwrap();
        assert_eq!(
            result.status.code(),
            Some(if counts["unreadable"] == 0 { 0 } else { 2 })
        );
        assert!(result.stderr.is_empty());
        assert!(
            serde_json::from_slice::<serde_json::Value>(&result.stdout).is_ok_and(|v| v == counts)
        );
    };
    let snapshot = || {
        sqlx::query_as::<_, (i32, Vec<u8>)>(
            "SELECT key_version, context_ciphertext FROM provider_settings WHERE reader_id='fixture'",
        ).fetch_one(pool)
    };
    run(
        "--dry-run",
        true,
        json!({"current":0,"pending":1,"rotated":0,"unreadable":0}),
    );
    run(
        "--apply",
        false,
        json!({"current":0,"pending":0,"rotated":0,"unreadable":1}),
    );
    assert!(snapshot().await.unwrap() == (1, backup.clone()));
    let mut last = backup.clone();
    for _ in 0..2 {
        run(
            "--apply",
            true,
            json!({"current":0,"pending":0,"rotated":1,"unreadable":0}),
        );
        let (version, bytes) = snapshot().await.unwrap();
        assert_eq!(version, 2);
        assert!(bytes[1..13] != last[1..13]);
        run(
            "--apply",
            false,
            json!({"current":1,"pending":0,"rotated":0,"unreadable":0}),
        );
        assert!(snapshot().await.unwrap().1 == bytes);
        last = bytes;
        // Restore the pre-migration envelope with its original version.
        sqlx::query("UPDATE provider_settings SET key_version=1,context_ciphertext=$1 WHERE reader_id='fixture'").bind(&backup).execute(pool).await.unwrap();
    }
    analysis::clear(pool, "fixture").await.unwrap();
    run(
        "--apply",
        false,
        json!({"current":0,"pending":0,"rotated":0,"unreadable":0}),
    );
    db.close().await;
}

#[tokio::test]
async fn empty_install_has_no_keys_to_rotate() {
    let db = support::Database::new().await;
    let count: i64 = sqlx::query_scalar("SELECT count(key_version) FROM provider_settings")
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
    db.close().await;
}
