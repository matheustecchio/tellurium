use tellurium_backend::{db, ingestion, seed};
#[tokio::main]
async fn main() {
    if run().await.is_err() {
        eprintln!("Fixture failed; use initial|read-0700|duplicate|change and check database configuration");
        std::process::exit(1);
    }
}
async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 1 {
        return Err("one fixture command required".into());
    }
    let case = &args[0];
    if case != "read-0700" && seed::bulletin(case).is_none() {
        return Err("unknown fixture".into());
    }
    let pool = db::connect(&std::env::var("DATABASE_URL")?).await?;
    if case == "read-0700" {
        let reader = std::env::var("FIXTURE_READER_ID").unwrap_or_else(|_| "demo".into());
        if db::read_for(
            &pool,
            &reader,
            "route-24",
            1,
            time::macros::datetime!(2026-03-16 07:00 UTC),
        )
        .await?
            != Some(true)
        {
            return Err("initial fixture required".into());
        }
    } else {
        ingestion::ingest(&pool, seed::bulletin(case).ok_or("unknown fixture")?).await?;
    }
    println!("Fixture completed: {case}");
    Ok(())
}
