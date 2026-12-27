use serde::Deserialize;
use std::collections::BTreeSet;
use tellurium_backend::ingestion::EventTiming;
use time::{Duration, OffsetDateTime};

const WINDOW: Duration = Duration::minutes(45);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Corpus {
    pub version: String,
    license: String,
    sources: Vec<SourceRule>,
    pub tuning: Cases,
    pub holdout: Cases,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SourceRule {
    id: String,
    approved: bool,
    storage: bool,
    display: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Cases {
    pub anchors: Vec<Bulletin>,
    pub reports: Vec<Bulletin>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Bulletin {
    pub id: String,
    source: String,
    pub lang: String,
    headline: String,
    district: String,
    entity: String,
    kind: String,
    #[serde(with = "time::serde::rfc3339::option")]
    pub event: Option<OffsetDateTime>,
    #[serde(default)]
    pub date_only: bool,
    #[serde(default)]
    pub event_timing: EventTiming,
    #[serde(with = "time::serde::rfc3339")]
    pub publication: OffsetDateTime,
    pub state: String,
    pub status: String,
    legacy: String,
    occurrence: Option<String>,
    exact: Option<String>,
    pub truth: Option<String>,
    #[serde(default)]
    pub advance: bool,
}

impl Corpus {
    pub fn load() -> Self {
        Self::parse(include_str!("../../../fixtures/event-matching-v1.json"))
    }

    pub fn temporal() -> Self {
        Self::parse(include_str!("../../../fixtures/event-matching-v2.json"))
    }

    pub fn temporal_rules(&self) -> bool {
        self.version == "tellurium-event-matching-v2"
    }

    fn parse(fixture: &str) -> Self {
        let corpus: Self = serde_json::from_str(fixture).expect("embedded matching corpus parses");
        assert_eq!(
            corpus.license,
            "https://github.com/matheustecchio/tellurium/blob/main/LICENSE"
        );
        let mut sources = BTreeSet::new();
        assert!(corpus
            .sources
            .iter()
            .all(|source| sources.insert(&source.id)));
        for cases in [&corpus.tuning, &corpus.holdout] {
            let mut ids = BTreeSet::new();
            assert!(cases.anchors.iter().chain(&cases.reports).all(|item| {
                ids.insert(item.id.as_str())
                    && matches!(item.lang.as_str(), "en" | "pt-BR")
                    && !item.headline.trim().is_empty()
                    && item.headline.len() <= 200
                    && !item.headline.chars().any(char::is_control)
                    && matches!(item.status.as_str(), "confirmed" | "disputed" | "unknown")
            }));
            assert!(cases
                .anchors
                .iter()
                .all(|item| corpus.allowed(item) && item.truth.is_none()));
            let anchors: BTreeSet<_> = cases
                .anchors
                .iter()
                .map(|anchor| anchor.id.as_str())
                .collect();
            assert!(cases.reports.iter().all(|item| {
                item.truth
                    .as_deref()
                    .is_some_and(|truth| truth == item.id || anchors.contains(truth))
            }));
        }
        corpus
    }

    pub fn allowed(&self, item: &Bulletin) -> bool {
        self.sources
            .iter()
            .any(|rule| rule.id == item.source && rule.approved && rule.storage && rule.display)
    }
}

fn fold(value: &str) -> String {
    let letters: String = value
        .chars()
        .flat_map(char::to_lowercase)
        .filter_map(|ch| {
            Some(match ch {
                'á' | 'à' | 'â' | 'ã' => 'a',
                'é' | 'ê' => 'e',
                'í' => 'i',
                'ó' | 'ô' | 'õ' => 'o',
                'ú' | 'ü' => 'u',
                'ç' => 'c',
                '\u{300}'..='\u{36f}' => return None,
                ch if ch.is_ascii_alphanumeric() => ch,
                _ => ' ',
            })
        })
        .collect();
    letters.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn district(item: &Bulletin) -> Option<&'static str> {
    match fold(&item.district).as_str() {
        "northbank" | "bairro norte" => Some("northbank"),
        "southbank" | "bairro sul" => Some("southbank"),
        _ => None,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Timetable,
    RadioExperiment,
    Hearing,
    Tide,
}

fn kind(item: &Bulletin) -> Option<Kind> {
    match fold(&item.kind).as_str() {
        "timetable" | "horario de onibus" => Some(Kind::Timetable),
        "radio experiment" | "experimento de radio" => Some(Kind::RadioExperiment),
        "public hearing" | "audiencia publica" => Some(Kind::Hearing),
        "tide reading" | "leitura de mare" => Some(Kind::Tide),
        _ => None,
    }
}

fn entity(item: &Bulletin) -> String {
    let value = fold(&item.entity);
    match value.as_str() {
        "linha 24" => "route 24".into(),
        "observatorio noturno" => "night observatory".into(),
        "salao do rio" => "river hall".into(),
        "medidor de mare" => "tidal gauge".into(),
        _ => value,
    }
}

pub(super) fn precise_time(item: &Bulletin) -> Option<OffsetDateTime> {
    item.event.filter(|_| !item.date_only)
}

fn same_district(left: &Bulletin, right: &Bulletin) -> bool {
    district(left).is_some_and(|value| district(right) == Some(value))
}

pub(super) fn exact<'a>(item: &Bulletin, anchors: &'a [Bulletin]) -> Option<&'a str> {
    let exact = item.exact.as_deref()?;
    let mut matches = anchors.iter().filter(|anchor| {
        same_district(item, anchor)
            && anchor.source == item.source
            && anchor.exact.as_deref() == Some(exact)
    });
    let first = matches.next()?;
    matches.next().is_none().then_some(first.id.as_str())
}

pub(super) fn legacy<'a>(item: &Bulletin, anchors: &'a [Bulletin]) -> Option<&'a str> {
    exact(item, anchors).or_else(|| {
        anchors
            .iter()
            .filter(|anchor| same_district(item, anchor) && item.legacy == anchor.legacy)
            .map(|anchor| anchor.id.as_str())
            .min()
    })
}

#[derive(Debug, Eq, PartialEq)]
pub(super) enum Candidate<'a> {
    Attach(&'a str),
    Review(Vec<&'a str>),
    Separate,
}

pub(super) fn candidates<'a>(item: &Bulletin, anchors: &'a [Bulletin]) -> Candidate<'a> {
    if let Some(id) = exact(item, anchors) {
        return Candidate::Attach(id);
    }
    let Some(event_kind) = kind(item) else {
        return Candidate::Separate;
    };
    let subject = entity(item);
    if subject.is_empty() {
        return Candidate::Separate;
    }

    let event = precise_time(item);
    let mut possible = Vec::new();
    for anchor in anchors {
        if !same_district(item, anchor)
            || kind(anchor) != Some(event_kind)
            || entity(anchor) != subject
        {
            continue;
        }
        if matches!((&item.occurrence, &anchor.occurrence), (Some(left), Some(right)) if left != right)
        {
            continue;
        }
        let distance = event
            .zip(precise_time(anchor))
            .map(|(left, right)| (left - right).abs());
        if distance.is_some_and(|distance| distance > WINDOW) {
            continue;
        }
        let recurring = matches!(event_kind, Kind::Hearing | Kind::Timetable)
            || item.occurrence.is_some()
            || anchor.occurrence.is_some();
        let same_occurrence = item.occurrence.is_some() && item.occurrence == anchor.occurrence;
        possible.push((
            anchor.id.as_str(),
            distance.is_some() && (!recurring || same_occurrence),
        ));
    }
    match possible.as_slice() {
        [] => Candidate::Separate,
        [(id, true)] => Candidate::Attach(id),
        _ => {
            let mut ids: Vec<_> = possible.into_iter().map(|(id, _)| id).collect();
            ids.sort_unstable();
            Candidate::Review(ids)
        }
    }
}
