//! Apply ordinary migrations, or explicitly retire the empty legacy analysis tables.
use sqlx::{Connection, Error, PgConnection};
use sqlx_core::migrate::MigrateError;
use std::process::ExitCode;
use tellurium_backend::{db, migrations};

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let retire = match args.as_slice() {
        [] => false,
        [flag] if flag == "--retire-provider-data" => true,
        _ => {
            eprintln!("Usage: migrate [--retire-provider-data]");
            return ExitCode::FAILURE;
        }
    };
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("Migration failed: DATABASE_URL is required");
        return ExitCode::FAILURE;
    };
    let result = if retire {
        retire_provider_data(&url).await
    } else {
        match db::connect(&url).await {
            Ok(pool) => {
                pool.close().await;
                Ok(())
            }
            Err(_) => Err("Migration failed"),
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

async fn retire_provider_data(url: &str) -> Result<(), &'static str> {
    let failed = "Provider retirement migration failed; check database and migration state";
    let prerequisite = "Provider retirement requires migration 0019; run migrate first";
    let mut conn = PgConnection::connect(url).await.map_err(|_| failed)?;
    sqlx::query("SET lock_timeout = '3s'")
        .execute(&mut conn)
        .await
        .map_err(|_| failed)?;

    let applied: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM _sqlx_migrations WHERE version=$1 AND success)",
    )
    .bind(migrations::AUTOMATIC_VERSION)
    .fetch_one(&mut conn)
    .await
    .map_err(|error| {
        if error
            .as_database_error()
            .and_then(|db| db.code())
            .as_deref()
            == Some("42P01")
        {
            prerequisite
        } else {
            failed
        }
    })?;
    if !applied {
        return Err(prerequisite);
    }

    let result = migrations::migrator()
        .run_to(migrations::RETIRE_PROVIDER_VERSION, &mut conn)
        .await;
    // End the session after success or failure to release SQLx's advisory lock.
    let closed = conn.close().await;
    result.map_err(|error| match &error {
        MigrateError::ExecuteMigration(Error::Database(db), _) if db.code().as_deref() == Some("TD020") => {
            "Provider retirement blocked: legacy rows remain; follow the retirement runbook"
        }
        MigrateError::Execute(Error::Database(db)) | MigrateError::ExecuteMigration(Error::Database(db), _)
            if db.code().as_deref() == Some("55P03") =>
        {
            "Provider retirement blocked: lock timed out; stop concurrent database activity and retry"
        }
        _ => failed,
    })?;
    closed.map_err(|_| failed)
}
