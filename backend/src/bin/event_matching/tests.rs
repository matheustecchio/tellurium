use super::*;
use model::Candidate;
use review::Action;
use serde_json::Value;

fn summary(corpus: &Corpus, history: &[review::Entry]) -> Value {
    serde_json::to_value(evaluation::evaluate(corpus, &corpus.holdout, history)).unwrap()
}

#[test]
fn temporal_evidence_prevents_false_updates_on_the_expanded_holdout() {
    let corpus = Corpus::temporal();
    let evaluation = evaluation::evaluate(&corpus, &corpus.holdout, &[]);
    assert_eq!(
        evaluation,
        evaluation::evaluate(&corpus, &shuffled(&corpus.holdout), &[])
    );
    let measured = summary(&corpus, &[]);
    for estimate in [
        "radio-minute-estimate",
        "radio-third-repeat",
        "tide-early-estimate",
    ] {
        assert!(
            measured["candidate_without_timing"]["false_material_updates"]
                .as_array()
                .unwrap()
                .contains(&Value::from(estimate))
        );
    }
    assert_eq!(
        measured["candidate"]["false_material_updates"],
        Value::Array(Vec::new())
    );
    assert_eq!(
        measured["candidate"]["missed_material_updates"],
        Value::Array(Vec::new())
    );
    assert_eq!(measured["candidate"]["pairs"]["all"]["false_pairs"], 0);
    assert_eq!(
        measured["attached_stories"]["hearing-other-district"],
        "hearing-other-district"
    );
    assert_eq!(
        measured["attached_stories"]["tide-reviewed-time"],
        "tide-morning"
    );
}

#[test]
fn offline_holdout_preserves_exact_id_rights_and_occurrences() {
    let corpus = Corpus::load();
    let run = evaluation::evaluate(&corpus, &corpus.holdout, &[]);
    assert_eq!(
        run,
        evaluation::evaluate(&corpus, &shuffled(&corpus.holdout), &[])
    );
    let measured = summary(&corpus, &[]);
    let attached = &measured["attached_stories"];
    for (report, story) in [
        ("route-duplicate", "route-24"),
        ("route-change", "route-24"),
        ("route-change-repeat", "route-24"),
        ("south-route-repeat", "south-route-24"),
        ("radio-log", "radio-main"),
        ("radio-confirm", "radio-main"),
        ("radio-south-confirm", "radio-south"),
        ("radio-third-repeat", "radio-third"),
        ("hearing-late-repeat", "hearing-late"),
        ("hearing-late-correction", "hearing-late"),
        ("tide-exact-correction", "tide-morning"),
    ] {
        assert_eq!(attached[report], story, "{report}");
    }
    assert_eq!(measured["excluded_sources"], 2);
    assert!(attached.get("unlicensed-rumor").is_none());
    assert!(attached.get("revoked-rumor").is_none());
    for report in [
        "radio-undated",
        "radio-ambiguous",
        "hearing-missing-slot",
        "tide-date-only",
    ] {
        assert_eq!(attached[report], report);
        assert!(measured["review_queue"][report].is_array());
    }
    assert_eq!(measured["candidate"]["pairs"]["all"]["false_pairs"], 0);
    assert!(
        measured["candidate"]["false_material_updates"]
            .as_array()
            .unwrap()
            .len()
            < measured["legacy"]["false_material_updates"]
                .as_array()
                .unwrap()
                .len()
    );
    for correction in [
        "route-change",
        "radio-log",
        "radio-dispute",
        "hearing-late-correction",
        "tide-exact-correction",
    ] {
        assert!(!measured["candidate"]["missed_material_updates"]
            .as_array()
            .unwrap()
            .contains(&Value::from(correction)));
    }
}

#[test]
fn ambiguous_bilingual_candidate_enforces_district_and_recurring_slot() {
    let corpus = Corpus::load();
    let cases = &corpus.holdout;
    for (id, expected) in [
        (
            "radio-ambiguous",
            Candidate::Review(vec!["radio-second", "radio-third"]),
        ),
        (
            "hearing-missing-slot",
            Candidate::Review(vec!["hearing-am", "hearing-late"]),
        ),
        ("hearing-late-repeat", Candidate::Attach("hearing-late")),
        ("radio-south-confirm", Candidate::Attach("radio-south")),
    ] {
        let report = cases.reports.iter().find(|row| row.id == id).unwrap();
        assert_eq!(model::candidates(report, &cases.anchors), expected);
    }
}

#[test]
fn journal_joins_and_splits_with_replayable_audit_history() {
    let corpus = Corpus::load();
    let mut tag = [0; 8];
    getrandom::fill(&mut tag).unwrap();
    let journal = std::env::temp_dir().join(format!(
        "tellurium-event-review-{}.jsonl",
        u64::from_ne_bytes(tag),
    ));
    std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&journal)
        .unwrap();
    let record = |id, anchor, action| review::record(&journal, &corpus, id, anchor, action);
    let assigned = |report: &str| {
        let history = review::read(&journal, &corpus).unwrap();
        summary(&corpus, &history)["attached_stories"][report].clone()
    };
    assert!(record("unlicensed-rumor", "radio-main", Action::Join).is_err());
    assert!(record("hearing-late-repeat", "hearing-am", Action::Join).is_err());
    assert!(record("route-change", "route-24", Action::Split).is_err());
    assert_eq!(
        record("radio-ambiguous", "radio-second", Action::Join).unwrap(),
        1
    );
    assert_eq!(assigned("radio-ambiguous"), "radio-second");
    assert!(record("radio-ambiguous", "radio-third", Action::Split).is_err());
    assert_eq!(
        record("radio-ambiguous", "radio-second", Action::Split).unwrap(),
        2
    );
    assert_eq!(assigned("radio-ambiguous"), "radio-ambiguous");
    assert_eq!(
        record("radio-third-repeat", "radio-third", Action::Split).unwrap(),
        3
    );
    assert_eq!(assigned("radio-third-repeat"), "radio-third-repeat");
    assert_eq!(
        record("radio-third-repeat", "radio-third", Action::Reset).unwrap(),
        4
    );
    assert_eq!(assigned("radio-third-repeat"), "radio-third");
    let history = review::read(&journal, &corpus).unwrap();
    assert_eq!(
        history.iter().map(|entry| entry.action).collect::<Vec<_>>(),
        [Action::Join, Action::Split, Action::Split, Action::Reset]
    );
    std::fs::remove_file(journal).unwrap();
}
