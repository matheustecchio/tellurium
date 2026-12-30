use tellurium_backend::{api, db, ops, personal_rss};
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
    let operator = match std::env::var("OPS_BIND_ADDR") {
        Ok(value) if !value.is_empty() => {
            let socket = tokio::net::TcpListener::bind(ops::loopback_address(&value)?).await?;
            let pool = pool.clone();
            Some(tokio::spawn(async move {
                if axum::serve(socket, ops::router(pool)).await.is_err() {
                    eprintln!("Operator listener failed");
                }
            }))
        }
        Ok(_) | Err(std::env::VarError::NotPresent) => None,
        Err(_) => return Err("invalid operator listener".into()),
    };
    let personal_reader = match std::env::var("PERSONAL_RSS_BIND_ADDR") {
        Ok(value) => {
            let address = ops::loopback_address(&value)?;
            let socket = tokio::net::TcpListener::bind(address).await?;
            Some(tokio::spawn(async move {
                if personal_rss::serve(socket, address).await.is_err() {
                    eprintln!("Personal RSS listener failed");
                }
            }))
        }
        Err(std::env::VarError::NotPresent) => None,
        Err(_) => return Err("invalid personal RSS listener".into()),
    };
    axum::serve(listener, api::router(pool))
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    if let Some(task) = operator {
        task.abort();
    }
    if let Some(task) = personal_reader {
        task.abort();
    }
    Ok(())
}
