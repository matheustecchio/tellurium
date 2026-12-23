use tellurium_backend::db;
#[tokio::main]
async fn main() {
    if run().await.is_err() {
        eprintln!("Admin promotion failed; provide one existing account email and check database configuration");
        std::process::exit(1);
    }
}
async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 1 {
        return Err("one existing account email required".into());
    }
    let pool = db::connect(&std::env::var("DATABASE_URL")?).await?;
    if !db::accounts::promote(&pool, &args[0]).await? {
        return Err("existing ordinary account required".into());
    }
    println!("Existing account promoted");
    Ok(())
}
