use std::{fs::File, io::Read};
use tellurium_backend::{
    db,
    ingestion::{ingest_reports, parse_reviewed_briefs, BRIEF_LIMIT},
};

#[tokio::main]
async fn main() {
    if run().await.is_err() {
        eprintln!("Editorial import rejected. Check the reviewed file and source permissions.");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let paths: Vec<_> = std::env::args_os().skip(1).collect();
    if paths.len() != 1 || std::env::var("ALLOW_LIVE_SOURCES").as_deref() != Ok("true") {
        return Err("Supply one reviewed file and enable live sources explicitly".into());
    }
    let mut bytes = Vec::new();
    File::open(&paths[0])?
        .take((BRIEF_LIMIT + 1) as u64)
        .read_to_end(&mut bytes)?;
    let reports = parse_reviewed_briefs(&bytes)?;
    let pool = db::connect(&std::env::var("DATABASE_URL")?).await?;
    let added = ingest_reports(&pool, reports, true).await?;
    println!("Editorial evidence added: {added}");
    Ok(())
}
