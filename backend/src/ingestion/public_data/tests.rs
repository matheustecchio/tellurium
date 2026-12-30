use super::*;
use crate::{db, ingestion::ingest_reports, test_db::Database};
use serde_json::json;
use time::macros::datetime;

const NOW: OffsetDateTime = datetime!(2026-12-28 17:00 UTC);

fn ireland() -> Value {
    json!({
        "version": "2.0", "class": "dataset", "updated": "2026-12-02T11:00:00Z",
        "id": ["STATISTIC", "TLIST(M1)", "C02076V02508", "C02199V02655"],
        "size": [2, 2, 2, 2],
        "extension": {"matrix": "MUM01", "official": true, "copyright": {"code": "CSO"},
                      "contact": {"name": "untrusted unrelated field"}},
        "dimension": {
            "STATISTIC": {"category": {"index": ["MUM01C01","MUM01C02"], "unit": {"MUM01C02":{"label":"%"}}}},
            "TLIST(M1)": {"category": {"index": ["202610","202611"]}},
            "C02076V02508": {"category": {"index": ["310","316"]}},
            "C02199V02655": {"category": {"index": ["-","1"]}}
        },
        "value": [90, 91, 92, 93, 94, 95, 96, 97, 8.0, 7.9, 4.8, 4.7, 8.1, 8.2, 4.6, 4.5]
    })
}

fn eu() -> Value {
    json!({
        "version": "2.0", "class": "dataset", "updated": "2026-12-22T11:00:00+0100",
        "id": ["freq","s_adj","age","unit","sex","geo","time"], "size": [1,1,1,1,1,1,3],
        "extension": {"id": "UNE_RT_M", "agencyId": "ESTAT"},
        "dimension": {
            "freq":{"category":{"index":{"M":0}}}, "s_adj":{"category":{"index":{"SA":0}}},
            "age":{"category":{"index":{"TOTAL":0}}}, "unit":{"category":{"index":{"PC_ACT":0}}},
            "sex":{"category":{"index":{"T":0}}}, "geo":{"category":{"index":{"EU27_2020":0}}},
            "time":{"category":{"index":{"2026-09":1,"2026-10":0,"2026-11":2}}}
        },
        "value":{"0":6.2,"1":6.0,"2":6.5}, "status":{"2":"p"}
    })
}

fn enacted() -> Value {
    json!({"results":[{"bill":{
        "status":"Enacted","billYear":"2026","billNo":"52","lastUpdated":"2026-12-23T11:15:05.780+00:00",
        "act":{"actNo":"43","actYear":"2026","dateSigned":"2026-12-17",
               "shortTitleEn":"Fictional Transport Act 2026",
               "statutebookURI":"https://untrusted.invalid/ignore",
               "longTitleEn":"<p>untrusted text</p>"}
    }}]})
}

#[test]
fn extracts_the_reviewed_coordinates_and_keeps_dates_distinct() {
    let cso = cso(&ireland(), NOW).unwrap();
    assert_eq!(cso.value, "4.6% in November 2026");
    assert_eq!(cso.published, datetime!(2026-12-02 11:00 UTC));
    assert!(cso.event.is_none());
    let eu = eurostat(&eu(), NOW).unwrap();
    assert_eq!(eu.value, "6.2% in October 2026");
    assert_eq!(
        eu.published.to_offset(time::UtcOffset::UTC),
        datetime!(2026-12-22 10:00 UTC)
    );
    let act = acts(&enacted(), NOW).unwrap().remove(0);
    assert_eq!(act.event, Some(datetime!(2026-12-17 00:00 UTC)));
    assert_eq!(act.event_timing, EventTiming::DateOnly);
    assert_eq!(act.published.date().day(), 23);
    assert_eq!(act.url, "https://www.oireachtas.ie/en/bills/bill/2026/52/");
    assert!(!act.summary.contains("untrusted"));
}

#[test]
fn rejects_unknown_dimensions_invalid_rates_future_dates_and_unenacted_rows() {
    let mut invalid = ireland();
    invalid["extension"]["copyright"]["code"] = "other".into();
    assert!(cso(&invalid, NOW).is_err());
    let mut invalid = ireland();
    invalid["value"][14] = 120.into();
    assert!(cso(&invalid, NOW).is_err());
    let mut invalid = eu();
    invalid["dimension"]["geo"]["category"]["index"] = json!({"IE":0});
    assert!(eurostat(&invalid, NOW).is_err());
    let mut invalid = eu();
    invalid["updated"] = "2026-12-31T12:00:00Z".into();
    assert!(eurostat(&invalid, NOW).is_err());
    let mut invalid = enacted();
    invalid["results"][0]["bill"]["status"] = "Current".into();
    assert!(acts(&invalid, NOW).is_err());
}

#[tokio::test]
async fn replay_and_correction_preserve_one_story_and_enforce_separate_grants() {
    let database = Database::new().await;
    let pool = &database.pool;
    sqlx::query(
        "UPDATE sources SET reviewed_at=CURRENT_DATE-1, next_review_at=CURRENT_DATE+1
                 WHERE id IN ('cso-unemployment','eurostat-unemployment','oireachtas-acts')",
    )
    .execute(pool)
    .await
    .unwrap();
    let initial = cso(&ireland(), NOW).unwrap();
    assert!(ingest_reports(pool, vec![initial.clone()], true)
        .await
        .is_err());
    sqlx::query("UPDATE sources SET enabled=true WHERE id IN ('cso-unemployment','eurostat-unemployment','oireachtas-acts')")
        .execute(pool).await.unwrap();
    assert!(ingest_reports(pool, vec![initial.clone()], false)
        .await
        .is_err());
    let set = vec![
        initial.clone(),
        eurostat(&eu(), NOW).unwrap(),
        acts(&enacted(), NOW).unwrap().remove(0),
    ];
    assert_eq!(ingest_reports(pool, set.clone(), true).await.unwrap(), 3);
    assert_eq!(ingest_reports(pool, set, true).await.unwrap(), 0);
    let mut corrected = ireland();
    corrected["value"][14] = 4.8.into();
    corrected["updated"] = "2026-12-05T11:00:00Z".into();
    assert_eq!(
        ingest_reports(pool, vec![cso(&corrected, NOW).unwrap()], true)
            .await
            .unwrap(),
        1
    );
    let story = db::story(pool, &initial.story).await.unwrap().unwrap();
    assert_eq!(story.summary.revision, 2);
    assert!(story.summary.ai_allowed);
    let hosted_ai_allowed: bool =
        sqlx::query_scalar("SELECT hosted_ai_allowed FROM story_model_access WHERE id=$1")
            .bind(&story.summary.id)
            .fetch_one(pool)
            .await
            .unwrap();
    assert!(!hosted_ai_allowed);
    assert_eq!(
        story.timeline[0].previous_value.as_deref(),
        Some("4.6% in November 2026")
    );
    assert_eq!(story.timeline[0].new_value, "4.8% in November 2026");
    let legislation = db::story(pool, "ireland-act-2026-43")
        .await
        .unwrap()
        .unwrap();
    assert!(!legislation.summary.ai_allowed);
    database.close().await;
}
