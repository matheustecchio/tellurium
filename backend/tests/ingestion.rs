mod support;
use sqlx::PgPool;
use std::time::Duration;
use tellurium_backend::migrations;
use tellurium_backend::{
    db,
    ingestion::{self, EventTiming, Report, WorkerConfig},
    seed,
};

fn changed(mut r: Report, id: &str, time: &str) -> Report {
    r.id = id.into();
    r.url = format!("/api/v1/evidence/{id}");
    r.published =
        time::OffsetDateTime::parse(time, &time::format_description::well_known::Rfc3339).unwrap();
    r
}
async fn revision(pool: &PgPool, story: &str) -> i32 {
    sqlx::query_scalar("SELECT revision FROM stories WHERE id=$1")
        .bind(story)
        .fetch_one(pool)
        .await
        .unwrap()
}
#[test]
fn narrow_official_normalization_and_hostile_inputs() {
    let usgs = include_bytes!("../fixtures/usgs.json");
    let reports = ingestion::parse_usgs(usgs).unwrap();
    assert_eq!(reports.len(), 1);
    assert_eq!(reports[0].id, "usgs-usfiction01-1773820860000");
    assert_eq!(reports[0].status, "unknown");
    assert!(reports[0].value_pt.contains("horário do evento"));
    assert!(reports[0].summary_pt.contains("automática"));
    assert!(!reports[0].value_pt.contains('?'));
    assert!(!format!("{:?}", reports[0]).contains("narrative"));
    assert_ne!(reports[0].event, Some(reports[0].published));
    assert_eq!(reports[0].event_timing, EventTiming::Estimated);
    let mut feed: serde_json::Value = serde_json::from_slice(usgs).unwrap();
    feed["features"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "type": "Feature", "properties": {"net": "us", "type": "quarry blast"}
        }));
    assert_eq!(
        ingestion::parse_usgs(&serde_json::to_vec(&feed).unwrap())
            .unwrap()
            .len(),
        1
    );
    feed["features"][0]["properties"]["url"] = "https://evil.invalid/".into();
    assert!(ingestion::parse_usgs(&serde_json::to_vec(&feed).unwrap()).is_err());
    feed["features"][0]["properties"]["url"] = reports[0].url.clone().into();
    feed["features"][0]["geometry"]["coordinates"][1] = 91.into();
    assert!(ingestion::parse_usgs(&serde_json::to_vec(&feed).unwrap()).is_err());
    assert!(ingestion::parse_usgs(&vec![b' '; 2 * 1024 * 1024 + 1]).is_err());
    let xml = include_str!("../fixtures/ecb.xml");
    let rates = ingestion::parse_ecb(xml.as_bytes()).unwrap();
    assert_eq!(rates[0].value, "1.0800");
    assert_eq!(
        rates[0].published,
        time::macros::datetime!(2026-03-18 00:00 UTC)
    );
    for input in [
        xml.replace("1.0800", "NaN"),
        xml.replace("2026-03-18", "2026-02-30"),
        xml.replace("currency=\"JPY\"", "currency=\"USD\""),
        format!("<!DOCTYPE x [<!ENTITY x SYSTEM 'file:///private'>]>{xml}"),
        xml.replace("currency=\"USD\"", "currency=\"EUR\""),
        xml.replace("</gesmes:Envelope>", ""),
    ] {
        assert!(ingestion::parse_ecb(input.as_bytes()).is_err());
    }
}

#[tokio::test]
async fn usgs_reviewed_time_is_corrected_only_after_a_real_clock_change() {
    let isolated = support::Database::new().await;
    let pool = &isolated.pool;
    sqlx::query("UPDATE sources SET enabled=true WHERE id='usgs'")
        .execute(pool)
        .await
        .unwrap();
    let mut feed: serde_json::Value =
        serde_json::from_slice(include_bytes!("../fixtures/usgs.json")).unwrap();
    feed["features"][0]["properties"]["status"] = "reviewed".into();
    let initial = ingestion::parse_usgs(&serde_json::to_vec(&feed).unwrap())
        .unwrap()
        .remove(0);
    let at = initial.event.unwrap();
    let observation = |id: &str, minute, event| {
        let mut report = initial.clone();
        report.id = id.into();
        report.published += time::Duration::minutes(minute);
        report.event = Some(event);
        report
    };
    let corrected = at + time::Duration::seconds(1);
    ingestion::ingest_reports(
        pool,
        vec![
            initial.clone(),
            observation("usgs-unchanged", 2, at),
            observation("usgs-correction", 4, corrected),
        ],
        true,
    )
    .await
    .unwrap();
    ingestion::ingest_reports(
        pool,
        vec![observation(
            "usgs-stale",
            3,
            at + time::Duration::seconds(2),
        )],
        true,
    )
    .await
    .unwrap();
    let verify = async || {
        let story = db::story(pool, &initial.story).await.unwrap().unwrap();
        assert_eq!(story.summary.event_at, Some(corrected));
        assert_eq!(story.summary.revision, 2);
        assert!(story.timeline[0].time_only);
        for source in story.sources {
            let timing = if source.id == "usgs-correction" {
                "corrected"
            } else {
                "observed"
            };
            assert_eq!(source.event_timing, timing, "{}", source.id);
        }
    };
    verify().await;
    // Recreate legacy evidence labels, then upgrade without touching revisions.
    sqlx::query("UPDATE evidence SET event_timing='corrected' WHERE source_id='usgs'")
        .execute(pool)
        .await
        .unwrap();
    sqlx::raw_sql(include_str!("../migrations/0012_usgs_reviewed_time.sql"))
        .execute(pool)
        .await
        .unwrap();
    verify().await;
    isolated.close().await;
}

#[tokio::test]
async fn reviewed_briefs_keep_distinct_source_evidence_and_respect_rights() {
    let database = support::Database::new().await;
    let pool = &database.pool;
    let fixture = serde_json::json!([{
        "source": "agencia-brasil",
        "story": "reviewed-fictional-conservation",
        "topic": "science",
        "title": ["Park starts a conservation project", "Parque inicia projeto de conservação"],
        "summary": ["The fictional project began in the reserve.", "O projeto fictício começou na reserva."],
        "context": ["Synthetic article review.", "Revisão de reportagem fictícia."],
        "development": ["Project started", "Projeto iniciado"],
        "byline": "Synthetic Desk",
        "url": "https://agenciabrasil.ebc.com.br/meio-ambiente/noticia/2026-03/fictional-conservation",
        "status": "confirmed",
        "first_party": true,
        "published": "2026-03-19T00:00:00Z",
        "publication_date_only": true
    }]);
    let parse = |value: &serde_json::Value| {
        ingestion::parse_reviewed_briefs(&serde_json::to_vec(value).unwrap())
    };
    let first = &parse(&fixture).unwrap()[0];
    assert!(ingestion::ingest_reports(pool, vec![first.clone()], true)
        .await
        .is_err());
    let mut invalid = fixture.clone();
    invalid[0]["first_party"] = serde_json::Value::Null;
    assert!(parse(&invalid).is_err());
    invalid[0]["first_party"] = true.into();
    invalid[0]["url"] =
        "https://agenciabrasil.ebc.com.br/parceiros/noticia/2026-03/fictional-conservation".into();
    assert!(parse(&invalid).is_err());
    invalid[0]["url"] =
        "https://agenciabrasil.ebc.com.br.example.invalid/noticia/2026-03/test".into();
    assert!(parse(&invalid).is_err());
    invalid[0]["url"] = fixture[0]["url"].clone();
    invalid[0]["byline"] = "".into();
    assert!(parse(&invalid).is_err());
    invalid[0]["byline"] = fixture[0]["byline"].clone();
    invalid[0]["article_body"] = "No full-text field belongs in a brief.".into();
    assert!(parse(&invalid).is_err());

    sqlx::query(
        "UPDATE sources SET enabled=true WHERE id IN ('agencia-brasil', 'agencia-camara', 'usgs')",
    )
    .execute(pool)
    .await
    .unwrap();
    ingestion::ingest_reports(
        pool,
        ingestion::parse_usgs(include_bytes!("../fixtures/usgs.json")).unwrap(),
        true,
    )
    .await
    .unwrap();
    assert!(ingestion::ingest_reports(pool, vec![first.clone()], false)
        .await
        .is_err());
    assert_eq!(
        ingestion::ingest_reports(pool, vec![first.clone(), first.clone()], true)
            .await
            .unwrap(),
        1
    );
    let mut confirmation = fixture.clone();
    confirmation[0]["source"] = "agencia-camara".into();
    confirmation[0]["url"] = "https://www.camara.leg.br/noticias/123-fictional-conservation".into();
    confirmation[0]["published"] = "2026-03-20T00:00:00Z".into();
    ingestion::ingest_reports(pool, parse(&confirmation).unwrap(), true)
        .await
        .unwrap();
    let story = db::story_for(pool, None, &first.story, "pt-BR")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(story.sources.len(), 2);
    assert_eq!(story.summary.source_count, 2);
    assert_eq!(story.summary.revision, 1);
    assert!(!story.summary.ai_allowed);
    assert!(story.summary.date_only);
    for source in story.sources {
        assert!(source.date_only);
        assert!(source.attribution.contains("Synthetic Desk"));
    }
    // A later official measurement remains first in Latest, while the
    // front page can lead with reviewed newsroom reporting.
    sqlx::query("UPDATE stories SET updated_at=now() WHERE id LIKE 'earthquake-%'")
        .execute(pool)
        .await
        .unwrap();
    assert!(db::list(pool).await.unwrap()[0]
        .id
        .starts_with("earthquake-"));
    sqlx::query("UPDATE stories SET updated_at=now() - interval '1 day' WHERE id=$1")
        .bind(&first.story)
        .execute(pool)
        .await
        .unwrap();
    assert_eq!(db::list(pool).await.unwrap()[0].id, first.story);
    let latest = db::FeedQuery {
        view: "latest".into(),
        ..db::FeedQuery::default()
    };
    assert!(db::list_for(pool, None, &latest).await.unwrap()[0]
        .id
        .starts_with("earthquake-"));
    database.close().await;
}

#[tokio::test]
async fn priority_upgrade_backfills_newsroom_developments_without_changing_reads() {
    let database = support::Database::empty().await;
    let pool = &database.pool;
    let steps = migrations::migrator();
    steps.run_to(13, pool).await.unwrap();
    sqlx::raw_sql(
        "INSERT INTO stories(id,topic,title,summary,context,updated_at,revision,current_value,synthetic)
             VALUES ('legacy-brief','science','Brief','Summary','Context',now(),1,'Value',false);
         INSERT INTO evidence(id,story_id,publisher,title,url,published_at,source_id,attribution)
             VALUES ('legacy-evidence','legacy-brief','Desk','Brief',
                     'https://example.invalid/brief',now(),'agencia-brasil','Desk');
         INSERT INTO developments(story_id,revision,title,detail,status,new_value,evidence_id,occurred_at)
             VALUES ('legacy-brief',1,'Brief','Summary','confirmed','Value','legacy-evidence',now());
         INSERT INTO reads(reader_id,story_id,revision,read_at)
             VALUES ('demo','legacy-brief',1,now());",
    )
    .execute(pool)
    .await
    .unwrap();
    steps.run(pool).await.unwrap();
    let migrated: (String, i32, i32) = sqlx::query_as(
        "SELECT d.editorial_priority,s.revision,r.revision
         FROM developments d JOIN stories s ON s.id=d.story_id
         JOIN reads r ON r.story_id=s.id AND r.reader_id='demo'
         WHERE d.story_id='legacy-brief'",
    )
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(migrated, ("standard".to_owned(), 1, 1));
    database.close().await;
}

#[tokio::test]
async fn reviewed_international_briefs_require_an_active_grant_and_keep_their_credits() {
    let database = support::Database::new().await;
    let pool = &database.pool;
    let examples = [
        ("cso-ireland", "https://www.cso.ie/en/releasesandpublications/fp/fp-example/fictional-employment/", "official"),
        ("oireachtas", "https://data.oireachtas.ie/ie/oireachtas/debateRecord/dail/2026-03-19/debate/mul@/main.pdf#page=42", "official"),
        ("eurostat", "https://ec.europa.eu/eurostat/web/products-eurostat-news/w/ddn-20260319-1", "official"),
        ("360info", "https://360info.org/fictional-experiment/", "editorial"),
        ("global-voices", "https://globalvoices.org/2026/03/20/fictional-language-project/", "editorial"),
        ("esri", "https://www.esri.ie/publications/assessing-economic-trends-in-ireland-and-northern-ireland-2nd-edition", "editorial"),
    ];
    let parse = |entry: &serde_json::Value| {
        ingestion::parse_reviewed_briefs(&serde_json::to_vec(&[entry]).unwrap())
    };
    for (source, url, kind) in examples {
        let entry = serde_json::json!({
            "source": source, "story": format!("{source}-test"), "topic": "economy",
            "title": ["Test report", "Relatório de teste"],
            "summary": ["Fictional finding.", "Resultado fictício."],
            "context": ["Synthetic exercise.", "Cenário fictício."],
            "development": ["New report", "Novo relatório"], "byline": "Test author",
            "url": url, "status": "confirmed", "first_party": true,
            "published": "2026-03-20T00:00:00Z", "publication_date_only": true
        });
        for field in ["url", "byline"] {
            let mut invalid = entry.clone();
            invalid[field] = "".into();
            assert!(parse(&invalid).is_err());
        }
        let mut invalid = entry.clone();
        invalid["url"] = url.replace("https://", "https://example.invalid/").into();
        assert!(parse(&invalid).is_err());
        if matches!(source, "global-voices" | "esri") {
            let mut invalid = entry.clone();
            invalid["first_party"] = false.into();
            assert!(parse(&invalid).is_err());
            invalid["first_party"] = serde_json::Value::Null;
            assert!(parse(&invalid).is_err());
        }
        if source == "esri" {
            let mut invalid = entry.clone();
            invalid["url"] = "https://www.esri.ie/publications/unreviewed-report".into();
            assert!(parse(&invalid).is_err());
        }
        if source == "global-voices" {
            let mut invalid = entry.clone();
            invalid["first_party"] = true.into();
            invalid["published"] = "2026-03-19T00:00:00Z".into();
            assert!(parse(&invalid).is_err());
            invalid = entry.clone();
            invalid["url"] = url
                .replace("globalvoices.org", "pt.globalvoices.org")
                .into();
            assert!(parse(&invalid).is_err());
        }
        let reports = parse(&entry).unwrap();
        assert!(ingestion::ingest_reports(pool, reports.clone(), true)
            .await
            .is_err());
        sqlx::query("UPDATE sources SET enabled=true WHERE id=$1")
            .bind(source)
            .execute(pool)
            .await
            .unwrap();
        assert!(ingestion::ingest_reports(pool, reports.clone(), false)
            .await
            .is_err());
        assert_eq!(
            ingestion::ingest_reports(pool, reports.clone(), true)
                .await
                .unwrap(),
            1
        );
        assert_eq!(
            ingestion::ingest_reports(pool, reports.clone(), true)
                .await
                .unwrap(),
            0
        );
        let story = db::story_for(pool, None, &reports[0].story, "pt-BR")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(story.summary.source_kind.as_deref(), Some(kind));
        assert_eq!(story.summary.title, "Relatório de teste");
        assert_eq!(story.summary.revision, 1);
        assert!(!story.summary.ai_allowed);
        assert_eq!(story.sources.len(), 1);
        let evidence = &story.sources[0];
        assert_eq!(evidence.url, url);
        assert!(evidence.attribution.contains("Test author"));
        assert_eq!(
            evidence.license_url.as_deref(),
            Some(if source == "global-voices" {
                "https://creativecommons.org/licenses/by/3.0/"
            } else {
                "https://creativecommons.org/licenses/by/4.0/"
            })
        );
        sqlx::query(
            "UPDATE sources SET reviewed_at=CURRENT_DATE-2, next_review_at=CURRENT_DATE-1
             WHERE id=$1",
        )
        .bind(source)
        .execute(pool)
        .await
        .unwrap();
        assert!(db::story(pool, &reports[0].story).await.unwrap().is_none());
        assert!(ingestion::ingest_reports(pool, reports, true)
            .await
            .is_err());
    }
    database.close().await;
}

#[tokio::test]
async fn home_shares_recent_slots_by_publisher_across_channels_before_paging() {
    use tellurium_backend::dto::StorySummary;
    use time::{format_description::well_known::Rfc3339, Duration, OffsetDateTime};

    let database = support::Database::new().await;
    let pool = &database.pool;
    let now = OffsetDateTime::now_utc();
    sqlx::query(
        "UPDATE sources SET enabled=true, reviewed_at=CURRENT_DATE-1, next_review_at=CURRENT_DATE+1
                 WHERE id IN ('oireachtas','oireachtas-acts','agencia-brasil','360info')",
    )
    .execute(pool)
    .await
    .unwrap();

    let brief = |source, story: &str, topic, url: &str, age: Duration| {
        let body = serde_json::json!([{
            "source": source, "story": story, "topic": topic,
            "title": [story, "Relatório fictício"], "summary": ["Fictional finding.", "Resultado fictício."],
            "context": ["Synthetic exercise.", "Cenário fictício."],
            "development": ["New report", "Novo relatório"], "byline": "Test author",
            "url": url, "status": "confirmed", "first_party": true,
            "published": (now - age).format(&Rfc3339).unwrap()
        }]);
        ingestion::parse_reviewed_briefs(&serde_json::to_vec(&body).unwrap())
            .unwrap()
            .remove(0)
    };
    let mut edition: Vec<_> = (0..6).map(|i| brief(
        "oireachtas", &format!("parliament-report-{i}"), "public-affairs",
        &format!("https://data.oireachtas.ie/ie/oireachtas/debateRecord/dail/2026-03-19/debate/mul@/main.pdf#page={}", i+1),
        Duration::minutes(i+2),
    )).collect();
    let mut act = edition[0].clone();
    act.id = "ireland-act-2026-900".into();
    act.story.clone_from(&act.id);
    act.source = "oireachtas-acts".into();
    act.url = "https://www.oireachtas.ie/en/bills/bill/2026/900/".into();
    act.published = now - Duration::minutes(1);
    edition.push(act);
    edition.push(brief(
        "agencia-brasil",
        "brazil-report",
        "economy",
        "https://agenciabrasil.ebc.com.br/economia/noticia/2026-03/fixture-report",
        Duration::days(2),
    ));
    edition.push(brief(
        "360info",
        "international-report",
        "science",
        "https://360info.org/fictional-report/",
        Duration::days(3),
    ));
    edition.push(brief(
        "360info",
        "expired-report",
        "science",
        "https://360info.org/fictional-archive/",
        Duration::days(31),
    ));
    assert_eq!(
        ingestion::ingest_reports(pool, edition, true)
            .await
            .unwrap(),
        10
    );

    let ids = |stories: Vec<StorySummary>| {
        stories
            .into_iter()
            .map(|story| story.id)
            .collect::<Vec<_>>()
    };
    let page = db::FeedQuery {
        limit: 4,
        ..db::FeedQuery::default()
    };
    let first = ids(db::list_for(pool, None, &page).await.unwrap());
    assert_eq!(
        first,
        [
            "ireland-act-2026-900",
            "parliament-report-0",
            "brazil-report",
            "international-report"
        ]
    );
    let rest = ids(
        db::list_for(pool, None, &db::FeedQuery { offset: 4, ..page })
            .await
            .unwrap(),
    );
    assert_eq!(
        rest,
        [
            "parliament-report-1",
            "parliament-report-2",
            "parliament-report-3",
            "parliament-report-4"
        ]
    );
    let mut whole = first;
    whole.extend(rest);
    assert_eq!(
        whole,
        ids(db::list_for(
            pool,
            None,
            &db::FeedQuery {
                limit: 8,
                ..db::FeedQuery::default()
            }
        )
        .await
        .unwrap())
    );

    let latest = db::FeedQuery {
        view: "latest".into(),
        limit: 4,
        ..db::FeedQuery::default()
    };
    let chronological = [
        "ireland-act-2026-900",
        "parliament-report-0",
        "parliament-report-1",
        "parliament-report-2",
    ];
    assert_eq!(
        ids(db::list_for(pool, None, &latest).await.unwrap()),
        chronological
    );
    sqlx::query("INSERT INTO follows(reader_id,topic) VALUES ('demo','public-affairs')")
        .execute(pool)
        .await
        .unwrap();
    let personal = db::FeedQuery {
        limit: 4,
        ..db::FeedQuery::default()
    };
    assert_eq!(
        ids(db::list_for(pool, Some("demo"), &personal).await.unwrap()),
        chronological
    );
    let archive_query = db::FeedQuery {
        q: "expired-report".into(),
        ..db::FeedQuery::default()
    };
    assert_eq!(
        ids(db::list_for(pool, None, &archive_query).await.unwrap()),
        ["expired-report"]
    );
    database.close().await;
}

#[tokio::test]
async fn material_priority_survives_measurement_volume_and_corroboration() {
    use time::{format_description::well_known::Rfc3339, Duration, OffsetDateTime};

    let database = support::Database::new().await;
    let pool = &database.pool;
    let now = OffsetDateTime::now_utc();
    let story_id = "fictional-regional-service-closure";
    let manifest = |source, url, priority, value, hours_ago| {
        let published = now - Duration::hours(hours_ago);
        serde_json::json!([{
            "source": source, "story": story_id, "topic": "transport",
            "title": ["Regional service interruption", "Interrupção do serviço regional"],
            "summary": ["Fictional timetable for the region.", "Horário fictício da região."],
            "context": ["Synthetic exercise.", "Cenário fictício."],
            "development": [value, value], "byline": "Synthetic Desk",
            "url": url, "status": "confirmed", "priority": priority, "first_party": true,
            "published": published.format(&Rfc3339).unwrap()
        }])
    };
    let parse = |value: &serde_json::Value| {
        ingestion::parse_reviewed_briefs(&serde_json::to_vec(value).unwrap())
    };
    let initial = manifest(
        "agencia-brasil",
        "https://agenciabrasil.ebc.com.br/geral/noticia/2026-03/fixture-service-closure",
        "consequential",
        "08:15",
        4,
    );
    let mut invalid = initial.clone();
    invalid[0]["priority"] = "urgent".into();
    invalid[0]["status"] = "unknown".into();
    assert!(parse(&invalid).is_err());
    invalid[0]["status"] = "confirmed".into();
    invalid[0]["published"] = "2026-03-19T00:00:00Z".into();
    invalid[0]["publication_date_only"] = true.into();
    assert!(parse(&invalid).is_err());

    sqlx::raw_sql(
        "UPDATE sources SET enabled=true WHERE id IN ('agencia-brasil','agencia-camara','usgs');
         INSERT INTO follows(reader_id,topic) VALUES ('demo','science');",
    )
    .execute(pool)
    .await
    .unwrap();
    ingestion::ingest_reports(pool, parse(&initial).unwrap(), true)
        .await
        .unwrap();
    let measurement = ingestion::parse_usgs(include_bytes!("../fixtures/usgs.json"))
        .unwrap()
        .remove(0);
    let measurements = (0..15)
        .map(|index| {
            let mut observed = measurement.clone();
            let event_id = format!("us-fixture-{index}");
            observed.id = event_id.clone();
            observed.story = format!("earthquake-{event_id}");
            observed.url = format!("https://earthquake.usgs.gov/earthquakes/eventpage/{event_id}");
            observed.published = now - Duration::minutes(index + 1);
            observed
        })
        .collect();
    ingestion::ingest_reports(pool, measurements, true)
        .await
        .unwrap();
    let home = db::FeedQuery {
        limit: 12,
        ..db::FeedQuery::default()
    };
    let latest = db::FeedQuery {
        view: "latest".into(),
        limit: 12,
        ..db::FeedQuery::default()
    };
    assert_eq!(
        db::list_for(pool, Some("demo"), &home).await.unwrap()[0].id,
        story_id
    );
    assert!(db::list_for(pool, Some("demo"), &latest)
        .await
        .unwrap()
        .iter()
        .all(|story| story.id.starts_with("earthquake-")));
    assert_eq!(
        db::read_for(pool, "demo", story_id, 1, now - Duration::hours(3))
            .await
            .unwrap(),
        Some(true)
    );

    let repeat = manifest(
        "agencia-camara",
        "https://www.camara.leg.br/noticias/12345-fixture-confirmation",
        "urgent",
        "08:15",
        2,
    );
    assert_eq!(
        ingestion::ingest_reports(pool, parse(&repeat).unwrap(), true)
            .await
            .unwrap(),
        1
    );
    let state: (i32, String) =
        sqlx::query_as("SELECT revision,editorial_priority FROM developments WHERE story_id=$1")
            .bind(story_id)
            .fetch_one(pool)
            .await
            .unwrap();
    assert_eq!(state, (1, "consequential".to_owned()));
    let updates = db::FeedQuery {
        view: "updates".into(),
        ..db::FeedQuery::default()
    };
    assert!(db::list_for(pool, Some("demo"), &updates)
        .await
        .unwrap()
        .is_empty());

    let change = manifest(
        "agencia-camara",
        "https://www.camara.leg.br/noticias/12346-fixture-new-departure",
        "urgent",
        "08:35",
        1,
    );
    let reports = parse(&change).unwrap();
    assert_eq!(
        ingestion::ingest_reports(pool, reports.clone(), true)
            .await
            .unwrap(),
        1
    );
    assert_eq!(
        ingestion::ingest_reports(pool, reports, true)
            .await
            .unwrap(),
        0
    );
    let changed = db::list_for(pool, Some("demo"), &updates).await.unwrap();
    assert_eq!(changed.len(), 1);
    assert_eq!(changed[0].id, story_id);
    assert_eq!(changed[0].unread_count, 1);
    let story = db::story_for(pool, Some("demo"), story_id, "en")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(story.sources.len(), 3);
    assert_eq!(story.timeline[0].previous_value.as_deref(), Some("08:15"));
    assert_eq!(story.timeline[0].new_value, "08:35");
    assert_eq!(story.timeline[0].evidence_id, "camara-12346");
    // An urgent change yields to a more recent consequential story after 24
    // hours. Once both windows expire, the guest edition uses recency again.
    let other_story = "fictional-regional-service-restoration";
    let mut other = manifest(
        "agencia-brasil",
        "https://agenciabrasil.ebc.com.br/geral/noticia/2026-03/fixture-service-restoration",
        "consequential",
        "09:15",
        0,
    );
    other[0]["story"] = other_story.into();
    other[0]["published"] = (now - Duration::minutes(30))
        .format(&Rfc3339)
        .unwrap()
        .into();
    ingestion::ingest_reports(pool, parse(&other).unwrap(), true)
        .await
        .unwrap();
    assert_eq!(db::list(pool).await.unwrap()[0].id, story_id);
    sqlx::query("UPDATE stories SET updated_at=now() - interval '25 hours' WHERE id=$1")
        .bind(story_id)
        .execute(pool)
        .await
        .unwrap();
    assert_eq!(db::list(pool).await.unwrap()[0].id, other_story);
    sqlx::query("UPDATE stories SET updated_at=now() - interval '8 days' WHERE id IN ($1,$2)")
        .bind(story_id)
        .bind(other_story)
        .execute(pool)
        .await
        .unwrap();
    assert!(db::list(pool).await.unwrap()[0]
        .id
        .starts_with("earthquake-"));
    database.close().await;
}

#[tokio::test]
async fn postgres_pipeline_policy_replay_concurrency_and_health() {
    let isolated = support::Database::new().await;
    let pool = isolated.pool.clone();
    let schema = &isolated.schema;
    let url = std::env::var("DATABASE_URL").unwrap();
    let separator = if url.contains('?') { "&" } else { "?" };
    let isolated_url = format!("{url}{separator}options=-c%20search_path%3D{schema}");
    for case in ["initial", "read-0700", "duplicate", "change"] {
        let output = tokio::process::Command::new(env!("CARGO_BIN_EXE_fixture"))
            .arg(case)
            .env("DATABASE_URL", &isolated_url)
            .output()
            .await
            .unwrap();
        assert!(output.status.success(), "fixture subprocess failed");
        assert_eq!(
            String::from_utf8(output.stdout).unwrap().trim(),
            format!("Fixture completed: {case}")
        );
    }

    for case in ["initial", "duplicate", "change"] {
        ingestion::ingest(&pool, seed::bulletin(case).unwrap())
            .await
            .unwrap();
    }
    assert_eq!(revision(&pool, "route-24").await, 2);
    let localized: String = sqlx::query_scalar(
        "SELECT detail_pt FROM developments WHERE story_id='route-24' AND revision=2",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(localized.contains("informada é às 08:35"));
    assert!(localized.contains("horário de chegada é desconhecido"));
    assert!(!localized.contains('?'));
    let original_presentation: (String, String) = sqlx::query_as(
        "SELECT e.title, d.title FROM evidence e JOIN developments d ON d.evidence_id=e.id
                WHERE e.id='route-24-change'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        original_presentation,
        (
            "Route 24 departure: 08:35".into(),
            "Departure confirmed".into()
        )
    );

    let announcement: time::OffsetDateTime = sqlx::query_scalar(
        "SELECT occurred_at FROM developments WHERE story_id='route-24' AND revision=2",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(announcement, time::macros::datetime!(2026-03-16 19:05 UTC));
    let template = seed::reports()
        .into_iter()
        .find(|r| r.id == "route-24-change")
        .unwrap();
    let corroboration = changed(template.clone(), "route-24-later", "2026-03-16T21:00:00Z");
    ingestion::ingest_reports(&pool, vec![corroboration], false)
        .await
        .unwrap();
    let mut stale = changed(template.clone(), "route-24-stale", "2026-03-16T20:00:00Z");
    stale.value = "09:00".into();
    ingestion::ingest_reports(&pool, vec![stale], false)
        .await
        .unwrap();
    assert_eq!(
        revision(&pool, "route-24").await,
        2,
        "newer duplicate must advance observation watermark"
    );
    let mut collision = template.clone();
    collision.story = "empty-collision".into();
    assert!(ingestion::ingest_reports(&pool, vec![collision], false)
        .await
        .is_err());
    assert!(!sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM stories WHERE id='empty-collision')"
    )
    .fetch_one(&pool)
    .await
    .unwrap());
    sqlx::query("UPDATE sources SET enabled=false WHERE id='civic-desk'")
        .execute(&pool)
        .await
        .unwrap();
    assert!(ingestion::ingest_reports(&pool, seed::reports(), false)
        .await
        .is_err());
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM stories",)
            .fetch_one(&pool)
            .await
            .unwrap(),
        1
    );
    sqlx::query("UPDATE sources SET enabled=true WHERE id='civic-desk'")
        .execute(&pool)
        .await
        .unwrap();
    let config = WorkerConfig {
        live: false,
        interval: Duration::from_secs(900),
        heartbeat_path: None,
    };
    let heartbeat = std::env::temp_dir().join(format!(
        "tellurium-ingestion-heartbeat-{}",
        std::process::id()
    ));
    let mut workers = Vec::new();
    for _ in 0..2 {
        workers.push(
            tokio::process::Command::new(env!("CARGO_BIN_EXE_worker"))
                .arg("--once")
                .env("DATABASE_URL", &isolated_url)
                .env("INGESTION_MODE", "fixtures")
                .env("ALLOW_LIVE_SOURCES", "false")
                .env("WORKER_INTERVAL_SECONDS", "60")
                .env("WORKER_HEARTBEAT_PATH", &heartbeat)
                .spawn()
                .unwrap(),
        );
    }
    for mut worker in workers {
        assert!(worker.wait().await.unwrap().success());
    }
    let timestamp = tokio::fs::read_to_string(&heartbeat)
        .await
        .unwrap()
        .parse::<i64>()
        .unwrap();
    assert!((time::OffsetDateTime::now_utc().unix_timestamp() - timestamp).abs() < 60);
    tokio::fs::remove_file(heartbeat).await.unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM stories",)
            .fetch_one(&pool)
            .await
            .unwrap(),
        6
    );
    assert_eq!(revision(&pool, "tidal-garden").await, 3);
    assert_eq!(revision(&pool, "night-observatory").await, 4);
    let evidence: i64 =
        sqlx::query_scalar("SELECT count(*) FROM evidence WHERE story_id='night-observatory'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(evidence, 6);
    let acknowledged_at = time::macros::datetime!(2026-03-19 07:00 UTC);
    assert_eq!(
        db::read(&pool, "night-observatory", 4, acknowledged_at)
            .await
            .unwrap(),
        Some(true)
    );
    let read_radio = || db::story_for(&pool, Some("demo"), "night-observatory", "pt-BR");
    let radio = read_radio().await.unwrap().unwrap();
    assert_eq!(radio.summary.read_revision, Some(4));
    assert_eq!(radio.timeline[0].evidence_id, "observatory-field-log");
    let fast_interval: bool = sqlx::query_scalar(
        "SELECT bool_and(next_attempt_at > clock_timestamp()+interval '45 seconds'
         AND next_attempt_at <= clock_timestamp()+interval '60 seconds')
         FROM sources WHERE kind='fixture'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(fast_interval, "fixture interval must honor 60 seconds");
    let total: i64 = sqlx::query_scalar("SELECT count(*) FROM evidence")
        .fetch_one(&pool)
        .await
        .unwrap();
    let zero_runs: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM ingestion_runs WHERE status='success' AND items_processed=0",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    sqlx::query("UPDATE sources SET next_attempt_at=NULL")
        .execute(&pool)
        .await
        .unwrap();
    let replay = tokio::process::Command::new(env!("CARGO_BIN_EXE_worker"))
        .arg("--once")
        .env("DATABASE_URL", &isolated_url)
        .env("INGESTION_MODE", "fixtures")
        .env("ALLOW_LIVE_SOURCES", "false")
        .env("WORKER_INTERVAL_SECONDS", "900")
        .env_remove("WORKER_HEARTBEAT_PATH")
        .output()
        .await
        .unwrap();
    assert!(replay.status.success());
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM evidence",)
            .fetch_one(&pool)
            .await
            .unwrap(),
        total
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM ingestion_runs WHERE status='success' AND items_processed=0"
        )
        .fetch_one(&pool)
        .await
        .unwrap(),
        zero_runs + 3
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM ingestion_runs WHERE source_id IN ('usgs', 'ecb')"
        )
        .fetch_one(&pool)
        .await
        .unwrap(),
        0
    );
    let mut reordered = seed::reports();
    reordered.reverse();
    let report = reordered
        .iter()
        .find(|report| report.id == "observatory-confirmation")
        .unwrap()
        .clone();
    let mut separate = changed(report, "south-observatory-log", "2026-03-18T20:45:00Z");
    separate.story = "south-observatory".into();
    separate.title = "An independent signal in the Southbank district".into();
    separate.title_pt = "Um sinal independente no Bairro Sul".into();
    reordered.insert(0, separate);
    assert_eq!(
        ingestion::ingest_reports(&pool, reordered, false)
            .await
            .unwrap(),
        1
    );
    assert_eq!(revision(&pool, "south-observatory").await, 1);
    assert_eq!(
        serde_json::to_value(read_radio().await.unwrap().unwrap()).unwrap(),
        serde_json::to_value(radio).unwrap(),
        "replay and a similar separate event must preserve the reader cursor and source list"
    );
    // Force a persistence failure inside a report savepoint, without HTTP.
    // A bad early report must not starve a different event from the same feed.
    sqlx::query(
        "DELETE FROM evidence WHERE id IN ('route-24-duplicate','tidal-garden-corroboration')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "ALTER TABLE evidence ADD CONSTRAINT test_failure CHECK (id <> 'route-24-duplicate')
                NOT VALID",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("UPDATE sources SET next_attempt_at=NULL WHERE id='northbank-bulletin'")
        .execute(&pool)
        .await
        .unwrap();
    ingestion::cycle(&pool, &config).await.unwrap();
    let health: (String, i32, bool) = sqlx::query_as(
        "SELECT last_error, failure_count, next_attempt_at>now() FROM sources WHERE
                id='northbank-bulletin'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(health, ("pipeline_rejected".into(), 1, true));
    let recovered: (bool, i32) = sqlx::query_as(
        "SELECT EXISTS(SELECT 1 FROM evidence WHERE id='tidal-garden-corroboration'),
                items_processed FROM ingestion_runs WHERE source_id='northbank-bulletin'
                ORDER BY id DESC LIMIT 1",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        recovered,
        (true, 1),
        "an unrelated later event must be accepted"
    );
    assert_eq!(revision(&pool, "tidal-garden").await, 3);
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM ingestion_runs WHERE status='failure' AND
                error_code='pipeline_rejected'",
        )
        .fetch_one(&pool)
        .await
        .unwrap(),
        1
    );
    sqlx::query("UPDATE sources SET next_attempt_at=NULL WHERE id='northbank-bulletin'")
        .execute(&pool)
        .await
        .unwrap();
    ingestion::cycle(&pool, &config).await.unwrap();
    let retry: (i32, f64) = sqlx::query_as(
        "SELECT failure_count, extract(epoch FROM next_attempt_at-clock_timestamp())::float8
                FROM sources WHERE id='northbank-bulletin'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(retry.0, 2);
    assert!(retry.1 > 1790.0 && retry.1 <= 1800.0);
    sqlx::query("ALTER TABLE evidence DROP CONSTRAINT test_failure")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE sources SET next_attempt_at=NULL WHERE id='northbank-bulletin'")
        .execute(&pool)
        .await
        .unwrap();
    ingestion::cycle(&pool, &config).await.unwrap();
    let health: (bool, i32, bool) = sqlx::query_as(
        "SELECT last_error IS NULL, failure_count, last_success_at IS NOT NULL FROM sources
                WHERE id='northbank-bulletin'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(health, (true, 0, true));
    let accounting: (i64, i64) = sqlx::query_as(
        "SELECT (SELECT sum(items_processed)::bigint FROM sources), (SELECT
                sum(items_processed)::bigint FROM ingestion_runs)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(accounting.0, accounting.1);
    // Live configuration does not fetch independently disabled official sources.
    let live_config = WorkerConfig {
        live: true,
        ..config.clone()
    };
    ingestion::cycle(&pool, &live_config).await.unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM ingestion_runs WHERE source_id IN ('usgs', 'ecb')"
        )
        .fetch_one(&pool)
        .await
        .unwrap(),
        0
    );
    // Estimates, unknown dates and independent observations add evidence.
    // An explicit correction can then advance the canonical time only once.
    let mut observation = changed(
        template.clone(),
        "event-clock-initial",
        "2026-03-19T08:00:00Z",
    );
    observation.story = "event-clock".into();
    ingestion::ingest_reports(&pool, vec![observation.clone()], false)
        .await
        .unwrap();
    let original_time = observation.event.unwrap();
    assert_eq!(
        db::read(&pool, "event-clock", 1, observation.published)
            .await
            .unwrap(),
        Some(true)
    );
    let mut estimate = changed(
        observation.clone(),
        "event-clock-estimate",
        "2026-03-19T08:10:00Z",
    );
    estimate.event = Some(original_time + time::Duration::minutes(3));
    estimate.event_timing = EventTiming::Estimated;
    let mut undated = changed(
        observation.clone(),
        "event-clock-undated",
        "2026-03-19T08:20:00Z",
    );
    undated.event = None;
    undated.event_timing = EventTiming::Undated;
    let mut independent = changed(
        observation.clone(),
        "event-clock-observed",
        "2026-03-19T08:30:00Z",
    );
    independent.event = Some(original_time + time::Duration::minutes(2));
    independent.event_timing = EventTiming::Observed;
    ingestion::ingest_reports(
        &pool,
        vec![independent, undated, estimate.clone(), estimate],
        false,
    )
    .await
    .unwrap();
    let unchanged = db::story_for(&pool, Some("demo"), "event-clock", "en")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(unchanged.summary.revision, 1);
    assert_eq!(unchanged.summary.event_at, Some(original_time));
    assert_eq!(unchanged.summary.read_revision, Some(1));
    assert_eq!(unchanged.summary.unread_count, 0);
    assert_eq!(unchanged.sources.len(), 4);
    let approximate = unchanged
        .sources
        .iter()
        .find(|row| row.id == "event-clock-estimate")
        .unwrap();
    assert_eq!(approximate.event_timing, "estimated");
    assert_eq!(
        approximate.reported_event_at,
        Some(original_time + time::Duration::minutes(3))
    );
    assert_ne!(
        approximate.reported_event_at,
        Some(approximate.published_at)
    );
    observation = changed(observation, "event-clock-corrected", "2026-03-19T09:00:00Z");
    observation.event = Some(original_time + time::Duration::minutes(1));
    observation.event_timing = EventTiming::Corrected;
    let mut stale = changed(
        observation.clone(),
        "event-clock-stale-correction",
        "2026-03-19T08:55:00Z",
    );
    stale.event = Some(original_time + time::Duration::minutes(10));
    let (left, right) = tokio::join!(
        ingestion::ingest_reports(&pool, vec![observation.clone()], false),
        ingestion::ingest_reports(&pool, vec![observation], false)
    );
    assert_eq!(left.unwrap() + right.unwrap(), 1);
    ingestion::ingest_reports(&pool, vec![stale], false)
        .await
        .unwrap();
    let corrected = db::story_for(&pool, Some("demo"), "event-clock", "en")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(corrected.summary.revision, 2);
    assert_eq!(corrected.summary.read_revision, Some(1));
    assert_eq!(corrected.summary.unread_count, 1);
    assert_eq!(corrected.sources.len(), 6);
    assert!(corrected.timeline[0].time_only);
    let format = &time::format_description::well_known::Rfc3339;
    assert_eq!(
        corrected.timeline[0].previous_value,
        Some(original_time.format(format).unwrap())
    );
    assert_eq!(
        corrected.timeline[0].new_value,
        (original_time + time::Duration::minutes(1))
            .format(format)
            .unwrap()
    );
    assert_eq!(corrected.timeline[0].evidence_id, "event-clock-corrected");
    // USGS formats the source clock alongside its measurements. A new
    // automatic estimate alone must not look like a measurement change.
    sqlx::query("UPDATE sources SET enabled=true WHERE id='usgs'")
        .execute(&pool)
        .await
        .unwrap();
    let mut automatic = ingestion::parse_usgs(include_bytes!("../fixtures/usgs.json"))
        .unwrap()
        .remove(0);
    let first = automatic.clone();
    automatic.id.push_str("-estimate");
    automatic.published += time::Duration::minutes(5);
    let estimated_clock = automatic.event.unwrap() + time::Duration::minutes(1);
    automatic.event = Some(estimated_clock);
    let (observations, _) = automatic.value.split_once("; event time ").unwrap();
    automatic.value = format!(
        "{observations}; event time {}",
        estimated_clock.format(format).unwrap()
    );
    ingestion::ingest_reports(&pool, vec![automatic, first.clone()], true)
        .await
        .unwrap();
    let seismic = db::story(&pool, &first.story).await.unwrap().unwrap();
    assert_eq!(seismic.summary.revision, 1);
    assert!(seismic.summary.event_at.is_none());
    assert_eq!(seismic.sources.len(), 2);
    assert_eq!(seismic.sources[1].reported_event_at, Some(estimated_clock));
    // Even approved external data fails without both independent permissions.
    let external = ingestion::parse_ecb(include_bytes!("../fixtures/ecb.xml")).unwrap();
    assert!(ingestion::ingest_reports(&pool, external.clone(), true)
        .await
        .is_err());
    sqlx::query("UPDATE sources SET enabled=true WHERE id='ecb'")
        .execute(&pool)
        .await
        .unwrap();
    assert!(ingestion::ingest_reports(&pool, external.clone(), false)
        .await
        .is_err());
    ingestion::ingest_reports(&pool, external, true)
        .await
        .unwrap();
    let official = tellurium_backend::db::story_for(&pool, None, "ecb-usd-20260318", "pt-BR")
        .await
        .unwrap()
        .unwrap();
    assert!(official.summary.date_only && official.sources[0].date_only);
    assert!(official.sources[0]
        .observation
        .as_ref()
        .unwrap()
        .contains("Valor de referência"));
    assert!(!sqlx::query_scalar::<_, bool>(
        "SELECT ai_allowed FROM visible_stories WHERE id='ecb-usd-20260318'"
    )
    .fetch_one(&pool)
    .await
    .unwrap());
    sqlx::query("UPDATE sources SET allow_display=false, enabled=false WHERE id='ecb'")
        .execute(&pool)
        .await
        .unwrap();
    assert!(!sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM visible_stories WHERE id='ecb-usd-20260318')"
    )
    .fetch_one(&pool)
    .await
    .unwrap());
    isolated.close().await;
    // The worker lock is database-wide, so exercise the recovery case serially.
    verify_same_story_retry().await;
}

async fn verify_same_story_retry() {
    let isolated = support::Database::new().await;
    let pool = &isolated.pool;
    let config = WorkerConfig {
        live: false,
        interval: Duration::from_secs(60),
        heartbeat_path: None,
    };
    sqlx::query("UPDATE sources SET enabled=false WHERE id <> 'harbour-transit'")
        .execute(pool)
        .await
        .unwrap();
    sqlx::query(
        "ALTER TABLE evidence ADD CONSTRAINT unavailable_origin CHECK (id <> 'route-24-initial')",
    )
    .execute(pool)
    .await
    .unwrap();
    ingestion::cycle(pool, &config).await.unwrap();
    let partial: i64 =
        sqlx::query_scalar("SELECT count(*) FROM evidence WHERE story_id='route-24'")
            .fetch_one(pool)
            .await
            .unwrap();
    assert_eq!(
        partial, 0,
        "a later correction must not replace the missing first report"
    );
    sqlx::query("ALTER TABLE evidence DROP CONSTRAINT unavailable_origin")
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("UPDATE sources SET next_attempt_at=NULL WHERE id='harbour-transit'")
        .execute(pool)
        .await
        .unwrap();
    ingestion::cycle(pool, &config).await.unwrap();
    assert_eq!(revision(pool, "route-24").await, 2);
    let change: (String, String) = sqlx::query_as(
        "SELECT previous_value, new_value FROM developments WHERE story_id='route-24' AND revision=2"
    ).fetch_one(pool).await.unwrap();
    assert_eq!(change, ("08:15".into(), "08:35".into()));
    isolated.close().await;
}

#[tokio::test]
async fn worker_configuration_fails_closed() {
    for (mode, allow, interval) in [
        ("live", "false", "900"),
        ("unknown", "true", "900"),
        ("fixtures", "false", "0"),
    ] {
        let output = tokio::process::Command::new(env!("CARGO_BIN_EXE_worker"))
            .arg("--once")
            .env_remove("DATABASE_URL")
            .env_remove("WORKER_HEARTBEAT_PATH")
            .env("INGESTION_MODE", mode)
            .env("ALLOW_LIVE_SOURCES", allow)
            .env("WORKER_INTERVAL_SECONDS", interval)
            .output()
            .await
            .unwrap();
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        assert_eq!(
            String::from_utf8(output.stderr).unwrap().trim(),
            "Worker failed; check local configuration and database availability"
        );
    }
}
