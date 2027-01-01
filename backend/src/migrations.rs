//! Embed only reviewed PostgreSQL migrations in every executable.
//! The parity test rejects a missing, renamed or out-of-order SQL file.
use sqlx::{Error, PgPool, SqlSafeStr};
use sqlx_core::migrate::{MigrateError, Migration, MigrationType, Migrator};

pub const AUTOMATIC_VERSION: i64 = 19;
pub const RETIRE_PROVIDER_VERSION: i64 = 20;

/// Keep the maintenance migration known to SQLx while leaving its application
/// to the explicit retirement command.
pub async fn run_automatic(pool: &PgPool) -> Result<(), Error> {
    let steps = migrator();
    steps.run_to(AUTOMATIC_VERSION, pool).await?;
    // run_to checks checksums only through its target. Check retirement too
    // when an operator has already applied it.
    let retired_checksum: Option<Vec<u8>> =
        sqlx::query_scalar("SELECT checksum FROM _sqlx_migrations WHERE version=$1 AND success")
            .bind(RETIRE_PROVIDER_VERSION)
            .fetch_optional(pool)
            .await?;
    if retired_checksum.is_some_and(|checksum| {
        !steps.iter().any(|migration| {
            migration.version == RETIRE_PROVIDER_VERSION && migration.checksum.as_ref() == checksum
        })
    }) {
        return Err(MigrateError::VersionMismatch(RETIRE_PROVIDER_VERSION).into());
    }
    Ok(())
}

pub fn migrator() -> Migrator {
    let files = [
        (1, "stories", include_str!("../migrations/0001_stories.sql")),
        (
            2,
            "accounts",
            include_str!("../migrations/0002_accounts.sql"),
        ),
        (3, "sources", include_str!("../migrations/0003_sources.sql")),
        (
            4,
            "provider settings",
            include_str!("../migrations/0004_provider_settings.sql"),
        ),
        (
            5,
            "analysis budget",
            include_str!("../migrations/0005_analysis_budget.sql"),
        ),
        (
            6,
            "evidence notes",
            include_str!("../migrations/0006_evidence_notes.sql"),
        ),
        (
            7,
            "provider key version",
            include_str!("../migrations/0007_provider_key_version.sql"),
        ),
        (
            8,
            "source rights",
            include_str!("../migrations/0008_source_rights.sql"),
        ),
        (
            9,
            "ingestion leases",
            include_str!("../migrations/0009_ingestion_leases.sql"),
        ),
        (
            10,
            "account lifecycle",
            include_str!("../migrations/0010_account_lifecycle.sql"),
        ),
        (
            11,
            "temporal evidence",
            include_str!("../migrations/0011_temporal_evidence.sql"),
        ),
        (
            12,
            "usgs reviewed time",
            include_str!("../migrations/0012_usgs_reviewed_time.sql"),
        ),
        (
            13,
            "editorial sources",
            include_str!("../migrations/0013_editorial_sources.sql"),
        ),
        (
            14,
            "editorial priority",
            include_str!("../migrations/0014_editorial_priority.sql"),
        ),
        (
            15,
            "international sources",
            include_str!("../migrations/0015_international_sources.sql"),
        ),
        (
            16,
            "scheduled public sources",
            include_str!("../migrations/0016_scheduled_public_sources.sql"),
        ),
        (
            17,
            "global voices briefs",
            include_str!("../migrations/0017_global_voices_briefs.sql"),
        ),
        (
            18,
            "esri briefs",
            include_str!("../migrations/0018_esri_briefs.sql"),
        ),
        (
            AUTOMATIC_VERSION,
            "story numbers and articles",
            include_str!("../migrations/0019_story_numbers_and_articles.sql"),
        ),
        (
            RETIRE_PROVIDER_VERSION,
            "retire provider data",
            include_str!("../migrations/0020_retire_provider_data.sql"),
        ),
    ];
    Migrator::with_migrations(
        files
            .into_iter()
            .map(|(version, name, statement)| {
                Migration::new(
                    version,
                    name.into(),
                    MigrationType::Simple,
                    statement.into_sql_str(),
                    false,
                )
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[tokio::test]
    async fn embedded_versions_and_checksums_match_sqlx_directory_loading() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations");
        let from_disk = Migrator::new(path).await.unwrap();
        let embedded = migrator();
        assert_eq!(from_disk.iter().count(), embedded.iter().count());
        for (disk, binary) in from_disk.iter().zip(embedded.iter()) {
            assert_eq!(disk.version, binary.version);
            assert_eq!(disk.description, binary.description);
            assert_eq!(disk.migration_type, binary.migration_type);
            assert_eq!(disk.checksum, binary.checksum);
            assert_eq!(disk.no_tx, binary.no_tx);
        }
    }
}
