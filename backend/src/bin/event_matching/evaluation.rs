use crate::model::{self, Bulletin, Candidate, Cases, Corpus};
use crate::review::{Action, Entry};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Default)]
struct Counts<'a> {
    correct_pairs: usize,
    false_pairs: usize,
    missed_pairs: usize,
    merges: BTreeSet<&'a str>,
    splits: BTreeSet<&'a str>,
}

#[derive(Debug, Serialize, PartialEq)]
struct PairMetrics {
    precision: Option<f64>,
    recall: Option<f64>,
    correct_pairs: usize,
    false_pairs: usize,
    missed_pairs: usize,
    merged_clusters: usize,
    split_events: usize,
}

impl Counts<'_> {
    fn metrics(self) -> PairMetrics {
        let fraction = |denominator: usize| {
            if denominator == 0 {
                None
            } else {
                Some(self.correct_pairs as f64 / denominator as f64)
            }
        };
        PairMetrics {
            precision: fraction(self.correct_pairs + self.false_pairs),
            recall: fraction(self.correct_pairs + self.missed_pairs),
            correct_pairs: self.correct_pairs,
            false_pairs: self.false_pairs,
            missed_pairs: self.missed_pairs,
            merged_clusters: self.merges.len(),
            split_events: self.splits.len(),
        }
    }
}

#[derive(Debug, Serialize, PartialEq)]
struct Comparison<'a> {
    pairs: BTreeMap<&'a str, PairMetrics>,
    false_material_updates: Vec<&'a str>,
    missed_material_updates: Vec<&'a str>,
}

#[derive(Debug, Serialize, PartialEq)]
pub(super) struct Evaluation<'a> {
    legacy: Comparison<'a>,
    candidate: Comparison<'a>,
    #[serde(skip_serializing_if = "Option::is_none")]
    candidate_without_timing: Option<Comparison<'a>>,
    review_queue: BTreeMap<&'a str, Vec<&'a str>>,
    excluded_sources: usize,
    attached_stories: BTreeMap<&'a str, &'a str>,
}

fn truth(row: &Bulletin) -> &str {
    row.truth.as_deref().unwrap_or(&row.id)
}

fn pair_counts<'a>(
    members: &[&'a Bulletin],
    assigned: &BTreeMap<&'a str, &'a str>,
) -> BTreeMap<&'a str, PairMetrics> {
    let mut groups = BTreeMap::from([
        ("all", Counts::default()),
        ("en", Counts::default()),
        ("pt-BR", Counts::default()),
        ("mixed", Counts::default()),
    ]);
    for (index, left) in members.iter().enumerate() {
        for right in &members[index + 1..] {
            let actual = truth(left) == truth(right);
            let left_id = assigned[left.id.as_str()];
            let predicted = left_id == assigned[right.id.as_str()];
            let lang = if left.lang == right.lang {
                left.lang.as_str()
            } else {
                "mixed"
            };
            for group in ["all", lang] {
                let count = groups.get_mut(group).expect("known language");
                match (actual, predicted) {
                    (true, true) => count.correct_pairs += 1,
                    (false, true) => {
                        count.false_pairs += 1;
                        count.merges.insert(left_id);
                    }
                    (true, false) => {
                        count.missed_pairs += 1;
                        count.splits.insert(truth(left));
                    }
                    (false, false) => {}
                }
            }
        }
    }
    groups
        .into_iter()
        .map(|(lang, count)| (lang, count.metrics()))
        .collect()
}

// Replay the materiality rule against the anchors' initial states. A publication
// older than the evidence watermark is retained as evidence without a revision.
// A standalone report is a new story and is never counted as a returning update.
fn changes<'a>(
    anchors: &[&'a Bulletin],
    reports: &[&'a Bulletin],
    assigned: &BTreeMap<&'a str, &'a str>,
    temporal_rules: bool,
) -> (Vec<&'a str>, Vec<&'a str>) {
    let mut current: BTreeMap<_, _> = anchors
        .iter()
        .map(|a| {
            let clock = if temporal_rules {
                a.event_timing.canonical(None, a.event)
            } else {
                a.event
            };
            (a.id.as_str(), (*a, a.publication, clock))
        })
        .collect();
    let mut false_updates = Vec::new();
    let mut missed_updates = Vec::new();
    for report in reports {
        let parent = assigned[report.id.as_str()];
        let mut advanced = false;
        if let Some((latest, watermark, clock)) = current.get_mut(parent) {
            if report.publication > *watermark {
                let next_clock = if temporal_rules {
                    report.event_timing.canonical(*clock, report.event)
                } else {
                    report.event
                };
                if (temporal_rules || model::precise_time(report).is_some())
                    && (latest.state != report.state
                        || latest.status != report.status
                        || *clock != next_clock)
                {
                    *latest = report;
                    *clock = next_clock;
                    advanced = true;
                }
                *watermark = report.publication;
            }
        }
        let correct_story = parent == truth(report);
        if advanced && (!report.advance || !correct_story) {
            false_updates.push(report.id.as_str());
        }
        if report.advance && (!advanced || !correct_story) {
            missed_updates.push(report.id.as_str());
        }
    }
    (false_updates, missed_updates)
}

pub(super) fn evaluate<'a>(corpus: &Corpus, cases: &'a Cases, review: &[Entry]) -> Evaluation<'a> {
    let anchors: Vec<_> = cases
        .anchors
        .iter()
        .filter(|row| corpus.allowed(row))
        .collect();
    let mut unique = BTreeMap::new();
    for row in &cases.reports {
        if let Some(previous) = unique.insert(row.id.as_str(), row) {
            assert_eq!(previous, row, "conflicting fixture identity");
        }
    }
    let mut reports: Vec<_> = unique
        .values()
        .copied()
        .filter(|row| corpus.allowed(row))
        .collect();
    let excluded_sources = unique.len() - reports.len();
    reports.sort_by_key(|row| (row.publication, row.id.as_str()));
    let mut legacy: BTreeMap<_, _> = anchors
        .iter()
        .map(|a| (a.id.as_str(), a.id.as_str()))
        .collect();
    let mut selected = legacy.clone();
    let mut review_queue = BTreeMap::new();
    for report in &reports {
        let id = report.id.as_str();
        legacy.insert(id, model::legacy(report, &cases.anchors).unwrap_or(id));
        let proposal = model::candidates(report, &cases.anchors);
        let choice = review.iter().rev().find(|entry| entry.report == id);
        let target = match choice.map(|e| e.action) {
            Some(Action::Join) => {
                let anchor = &choice.expect("join has an entry").anchor;
                cases
                    .anchors
                    .iter()
                    .find(|row| row.id == *anchor)
                    .expect("reviewed anchor")
                    .id
                    .as_str()
            }
            Some(Action::Split) => id,
            _ => match proposal {
                Candidate::Attach(anchor) => anchor,
                Candidate::Review(options) => {
                    review_queue.insert(id, options);
                    id
                }
                Candidate::Separate => id,
            },
        };
        selected.insert(id, target);
    }
    let members: Vec<_> = anchors.iter().chain(&reports).copied().collect();
    let compare = |assigned, temporal_rules| {
        let (false_material_updates, missed_material_updates) =
            changes(&anchors, &reports, assigned, temporal_rules);
        Comparison {
            pairs: pair_counts(&members, assigned),
            false_material_updates,
            missed_material_updates,
        }
    };
    Evaluation {
        legacy: compare(&legacy, false),
        candidate: compare(&selected, corpus.temporal_rules()),
        candidate_without_timing: corpus.temporal_rules().then(|| compare(&selected, false)),
        review_queue,
        excluded_sources,
        attached_stories: selected,
    }
}
