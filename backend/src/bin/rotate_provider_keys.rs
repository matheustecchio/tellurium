use std::process::ExitCode;
use tellurium_backend::analysis::{rotate, RotationCounts};

async fn run() -> Option<RotationCounts> {
    let mut args = std::env::args_os().skip(1);
    let apply = match args.next()?.to_str()? {
        "--dry-run" => false,
        "--apply" => true,
        _ => return None,
    };
    let size = match args.next() {
        None => 50,
        Some(value) => value.to_str()?.parse().ok()?,
    };
    if args.next().is_some() || !(1..=500).contains(&size) {
        return None;
    }
    // Never auto-migrate from maintenance, including dry runs.
    let url = zeroize::Zeroizing::new(std::env::var("DATABASE_URL").ok()?);
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .connect(&url)
        .await
        .ok()?;
    rotate(&pool, apply, size).await.ok()
}

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Some(counts) => {
            println!("{}", serde_json::json!(counts));
            if counts.unreadable == 0 {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(2)
            }
        }
        None => {
            eprintln!("Provider key rotation failed");
            ExitCode::FAILURE
        }
    }
}
