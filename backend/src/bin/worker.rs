use tellurium_backend::{
    db,
    ingestion::{cycle, heartbeat, WorkerConfig},
};
#[tokio::main]
async fn main() {
    if run().await.is_err() {
        eprintln!("Worker failed; check local configuration and database availability");
        std::process::exit(1);
    }
}
async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if !(args.is_empty() || args == ["--once"]) {
        return Err("worker_arguments".into());
    }
    let config = WorkerConfig::from_env()?;
    heartbeat(&config).await?;
    let pool = db::connect(&std::env::var("DATABASE_URL")?).await?;
    loop {
        cycle(&pool, &config).await?;
        heartbeat(&config).await?;
        if !args.is_empty() {
            break;
        }
        tokio::select! {
            _ = tokio::time::sleep(config.interval) => {},
            result = tokio::signal::ctrl_c() => { result?; break; },
        }
    }
    pool.close().await;
    Ok(())
}
