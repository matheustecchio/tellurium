use serde_json::json;
use sqlx::postgres::PgPoolOptions;
use std::process::ExitCode;
use tellurium_backend::rights;

#[tokio::main]
async fn main() -> ExitCode {
    if let Ok(result) = run().await {
        println!("{result}");
        ExitCode::SUCCESS
    } else {
        eprintln!("Source rights operation failed");
        ExitCode::FAILURE
    }
}

async fn run() -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let pool = PgPoolOptions::new()
        .max_connections(1)
        .connect(&std::env::var("DATABASE_URL")?)
        .await?;
    // Use the migrated operator database. The tool does not migrate or call external services.
    match args.as_slice() {
        [mode, source] if mode == "preview" => Ok(json!(rights::inventory(&pool, source).await?)),
        [mode, file, flag, id] if mode == "apply" && flag == "--confirm" => {
            use std::io::Read;
            let mut input = Vec::new();
            std::fs::File::open(file)?
                .take(8193)
                .read_to_end(&mut input)?;
            if input.len() > 8192 {
                return Err("decision too large".into());
            }
            let decision: rights::Decision = serde_json::from_slice(&input)?;
            if decision.id != *id {
                return Err("decision confirmation mismatch".into());
            }
            Ok(json!({"applied": rights::apply(&pool, &decision).await?}))
        }
        [mode, id, flag, confirmed]
            if mode == "purge" && flag == "--confirm" && id == confirmed =>
        {
            Ok(json!({"stories_purged": rights::purge_batch(&pool, id).await?}))
        }
        _ => Err("invalid invocation".into()),
    }
}
