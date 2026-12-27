mod support;

use tellurium_backend::{db, ingestion, migrations, rights, seed};
use time::macros::date;

fn decision(id: &str, action: &str) -> rights::Decision {
    rights::Decision {
        id: id.into(),
        source_id: "harbour-transit".into(),
        action: action.into(),
        reviewer: "fixture-reviewer".into(),
        policy_version: "fixture-v1".into(),
        scope: "Synthetic bus timetable".into(),
        terms_url: "https://example.invalid/terms".into(),
        decided_at: date!(2026 - 03 - 16),
        next_review_at: date!(2027 - 03 - 16),
    }
}

#[tokio::test]
async fn restrictions_preserve_reader_state_until_scoped_retirement() {
    let isolated = support::Database::new().await;
    let pool = &isolated.pool;
    for stage in ["initial", "duplicate"] {
        ingestion::ingest(pool, seed::bulletin(stage).unwrap())
            .await
            .unwrap();
    }
    let civic = seed::reports()
        .into_iter()
        .filter(|r| r.source == "civic-desk")
        .collect();
    ingestion::ingest_reports(pool, civic, false).await.unwrap();
    let unrelated = db::story(pool, "tidal-garden").await.unwrap().unwrap();
    assert!(unrelated.timeline.iter().any(|d| d.status == "disputed"));
    db::read(pool, "route-24", 1, time::OffsetDateTime::now_utc())
        .await
        .unwrap();
    let book = sqlx::query("INSERT INTO bookmarks (reader_id,story_id) VALUES ('demo','route-24')")
        .execute(pool)
        .await
        .unwrap();
    assert_eq!(book.rows_affected(), 1);
    let inv = rights::inventory(pool, "harbour-transit").await.unwrap();
    assert_eq!(
        (
            inv.stories,
            inv.localized_summaries,
            inv.timeline_entries,
            inv.evidence_from_source,
            inv.evidence_from_other_sources,
            inv.search_entries_and_source_counts,
            inv.read_cursors,
            inv.bookmarks
        ),
        (1, 1, 1, 1, 1, 1, 1, 1)
    );
    assert!(inv.observations_en > 0 && inv.localized_observations > 0);

    rights::apply(pool, &decision("pause", "pause"))
        .await
        .unwrap();
    let paused = db::story_for(pool, Some("demo"), "route-24", "pt-BR")
        .await
        .unwrap()
        .unwrap();
    assert!(paused.summary.ai_allowed && paused.summary.bookmarked);
    assert_eq!(paused.summary.read_revision, Some(1));
    assert!(ingestion::ingest(pool, seed::bulletin("change").unwrap())
        .await
        .is_err());
    assert!(matches!(
        db::registry::enable(pool, "harbour-transit", true, false)
            .await
            .unwrap(),
        db::registry::EnableResult::Changed
    ));

    let withdraw = decision("model", "withdraw-ai");
    assert!(rights::apply(pool, &withdraw).await.unwrap());
    assert!(!rights::apply(pool, &withdraw).await.unwrap());
    assert!(
        !db::story(pool, "route-24")
            .await
            .unwrap()
            .unwrap()
            .summary
            .ai_allowed
    );
    assert!(rights::apply(pool, &decision("model", "pause"))
        .await
        .is_err());
    assert!(rights::purge_batch(pool, "model").await.is_err());

    sqlx::query(
        "UPDATE sources SET next_review_at=(clock_timestamp() AT TIME ZONE 'UTC')::date
                 WHERE id='northbank-bulletin'",
    )
    .execute(pool)
    .await
    .unwrap();
    assert!(db::story(pool, "route-24").await.unwrap().is_none());
    sqlx::query("UPDATE sources SET next_review_at=NULL WHERE id='northbank-bulletin'")
        .execute(pool)
        .await
        .unwrap();
    assert!(db::story(pool, "route-24").await.unwrap().is_none());
    sqlx::query(
        "UPDATE sources SET next_review_at=(clock_timestamp() AT TIME ZONE 'UTC')::date+1
                 WHERE id='northbank-bulletin'",
    )
    .execute(pool)
    .await
    .unwrap();

    let baseline = seed::reports()
        .into_iter()
        .find(|report| report.id == "route-24-initial")
        .unwrap();
    // Cross the batch boundary without relying on process-local state.
    let additional = (0..50)
        .map(|i| {
            let mut report = baseline.clone();
            report.id = format!("retirement-fixture-{i:02}");
            report.story = report.id.clone();
            report.url = format!("/api/v1/evidence/{}", report.id);
            report
        })
        .collect();
    ingestion::ingest_reports(pool, additional, false)
        .await
        .unwrap();

    rights::apply(pool, &decision("hide", "withdraw-display"))
        .await
        .unwrap();
    assert!(db::story(pool, "route-24").await.unwrap().is_none());
    assert_eq!(
        rights::inventory(pool, "harbour-transit")
            .await
            .unwrap()
            .read_cursors,
        1
    );
    rights::apply(pool, &decision("erase", "revoke-storage"))
        .await
        .unwrap();
    assert_eq!(rights::purge_batch(pool, "erase").await.unwrap(), 50);
    assert_eq!(
        rights::inventory(pool, "harbour-transit")
            .await
            .unwrap()
            .stories,
        1
    );
    assert_eq!(rights::purge_batch(pool, "erase").await.unwrap(), 1);
    assert_eq!(rights::purge_batch(pool, "erase").await.unwrap(), 0);
    // Corroboration cannot recreate the retired story after an operator restart.
    ingestion::ingest(pool, seed::bulletin("duplicate").unwrap())
        .await
        .unwrap();
    assert!(db::story(pool, "route-24").await.unwrap().is_none());
    let saved: (String,String,i64) = sqlx::query_as(
        "SELECT reviewer,policy_version,stories_purged FROM source_rights_decisions WHERE id='erase'"
    ).fetch_one(pool).await.unwrap();
    assert_eq!(saved, ("fixture-reviewer".into(), "fixture-v1".into(), 51));
    assert_eq!(
        db::story(pool, "tidal-garden")
            .await
            .unwrap()
            .unwrap()
            .summary
            .revision,
        unrelated.summary.revision
    );
    let counts: (i64,i64,i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM accounts),(SELECT count(*) FROM reads),(SELECT count(*) FROM bookmarks)"
    ).fetch_one(pool).await.unwrap();
    assert_eq!(counts, (1, 0, 0));
    isolated.close().await;
}
