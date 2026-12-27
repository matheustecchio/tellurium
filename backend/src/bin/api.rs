use tellurium_backend::{api, db};
#[tokio::main]
async fn main() {
    if run().await.is_err() {
        eprintln!("API startup or serving failed; check database and listener configuration");
        std::process::exit(1);
    }
}
async fn run() -> Result<(), Box<dyn std::error::Error>> {
    for name in ["SESSION_SECURE", "ALLOW_LIVE_SOURCES", "ALLOW_EXTERNAL_AI"] {
        match std::env::var(name) {
            Ok(value) if !matches!(value.as_str(), "true" | "false") => {
                return Err("invalid boolean configuration".into());
            }
            Err(std::env::VarError::NotUnicode(_)) => {
                return Err("invalid boolean configuration".into());
            }
            _ => {}
        }
    }
    if !api::validate_account_configuration() {
        return Err("invalid account configuration".into());
    }
    let pool = db::connect(&std::env::var("DATABASE_URL")?).await?;
    let listener = tokio::net::TcpListener::bind(
        std::env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".into()),
    )
    .await?;
    axum::serve(listener, api::router(pool))
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}
