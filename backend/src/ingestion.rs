use crate::seed::Bulletin;
use chrono::{DateTime, Utc};
use sqlx::PgPool;
pub async fn ingest(pool: &PgPool, b: Bulletin) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    // Stable lock also serializes concurrent creation before the story row exists.
    sqlx::query("SELECT pg_advisory_xact_lock(24001)")
        .execute(&mut *tx)
        .await?;
    let at = b
        .published
        .parse::<DateTime<Utc>>()
        .expect("static fixture timestamp");
    let event_at = format!("2026-03-17T{}:00Z", b.value)
        .parse::<DateTime<Utc>>()
        .expect("static departure");
    let existing: Option<(i32, String, DateTime<Utc>)> = sqlx::query_as(
        "SELECT revision,current_value,updated_at FROM stories WHERE id='route-24' FOR UPDATE",
    )
    .fetch_optional(&mut *tx)
    .await?;
    if existing.is_none() {
        sqlx::query("INSERT INTO stories (id,topic,title,summary,context,event_at,updated_at,revision,current_value) VALUES ('route-24','transport','Route 24 morning departure',$1,'Fictional Route 24 journey from Harbour Square to Northbank on 2026-03-17. Arrival time is unknown.',$4,$2,1,$3)").bind(format!("Departure at {}",b.value)).bind(at).bind(b.value).bind(event_at).execute(&mut *tx).await?;
    }
    let inserted = sqlx::query("INSERT INTO evidence (id,story_id,source_id,publisher,title,url,published_at,attribution) VALUES ($1,'route-24',$2,$3,$4,$5,$6,'Synthetic fixture; fictional reporting, permitted for storage, display and deterministic analysis.') ON CONFLICT(id) DO NOTHING").bind(b.id).bind(b.source).bind(b.publisher).bind(format!("Route 24 departure: {}",b.value)).bind(format!("/api/v1/evidence/{}",b.id)).bind(at).execute(&mut *tx).await?.rows_affected();
    if inserted == 0 {
        tx.commit().await?;
        return Ok(());
    }
    let material = existing
        .as_ref()
        .is_none_or(|(_, value, updated)| value != b.value && at > *updated);
    if material {
        let revision = existing.as_ref().map_or(1, |(r, _, _)| r + 1);
        let previous = existing.as_ref().map(|(_, v, _)| v.clone());
        sqlx::query("INSERT INTO developments (story_id,revision,title,detail,status,previous_value,new_value,evidence_id,occurred_at) VALUES ('route-24',$1,'Departure confirmed',$2,'confirmed',$3,$4,$5,$6)").bind(revision).bind(format!("Reported departure is {}. Arrival time is unknown.",b.value)).bind(previous).bind(b.value).bind(b.id).bind(at).execute(&mut *tx).await?;
        sqlx::query("UPDATE stories SET revision=$1,current_value=$2,summary=$3,updated_at=$4,event_at=$5 WHERE id='route-24'").bind(revision).bind(b.value).bind(format!("Departure at {}",b.value)).bind(at).bind(event_at).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(())
}
