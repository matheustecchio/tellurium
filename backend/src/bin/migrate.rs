//! Apply pending migrations without starting a listener or the ingestion worker.
use std::process::ExitCode;

#[tokio::main]
async fn main() -> ExitCode {
    if std::env::args_os().len() == 1 {
        if let Ok(url) = std::env::var("DATABASE_URL") {
            if let Ok(pool) = tellurium_backend::db::connect(&url).await {
                pool.close().await;
                return ExitCode::SUCCESS;
            }
        }
    }
    eprintln!("Migration failed");
    ExitCode::FAILURE
}
