//! Normalize fictional follow-up bulletins independently of their headlines.
//! Only known entities, classifications and source identities can be joined.
use super::{EventTiming, Report};
use crate::article::Articles;
use serde::Deserialize;
use time::OffsetDateTime;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Bulletin {
    id: String,
    source: String,
    subject: String,
    kind: String,
    status: String,
    #[serde(with = "time::serde::rfc3339")]
    event: OffsetDateTime,
    #[serde(default)]
    event_timing: EventTiming,
    #[serde(with = "time::serde::rfc3339")]
    published: OffsetDateTime,
    title: [String; 2],
    summary: [String; 2],
    value: [String; 2],
    article: Option<Articles>,
}

fn normalize(value: &str) -> String {
    value
        .split(|c: char| c.is_whitespace() || c == '-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-")
        .to_ascii_lowercase()
}

fn classify(kind: &str) -> Option<&'static str> {
    match normalize(kind).as_str() {
        "radio-experiment" => Some("science"),
        "oral-history" => Some("culture"),
        "local-trade" => Some("economy"),
        "wireless-pilot" => Some("technology"),
        _ => None,
    }
}

fn accept(item: Bulletin, known: &[Report]) -> Option<Report> {
    let (district, subject) = item.subject.split_once('/')?;
    if normalize(district) != "northbank" || item.published < item.event {
        return None;
    }
    let story = normalize(subject);
    let topic = classify(&item.kind)?;
    let parent = known
        .iter()
        .find(|r| r.synthetic && r.story == story && r.topic == topic)?;
    let [title, title_pt] = item.title;
    let [summary, summary_pt] = item.summary;
    let [value, value_pt] = item.value;
    let publisher = match item.source.as_str() {
        "northbank-bulletin" => "Northbank Bulletin",
        "civic-desk" => "Northbank Civic Desk",
        _ => return None,
    };
    let report = Report {
        url: format!("/api/v1/evidence/{}", item.id),
        id: item.id,
        story,
        title,
        title_pt,
        summary,
        summary_pt,
        value,
        value_pt,
        article: item.article,
        published: item.published,
        event: Some(item.event),
        event_timing: item.event_timing,
        status: item.status,
        source: item.source,
        publisher: publisher.into(),
        ..parent.clone()
    };
    report.validate().ok()?;
    Some(report)
}

pub(crate) fn follow_ups(known: &[Report]) -> Vec<Report> {
    let items: Vec<Bulletin> = serde_json::from_str(include_str!("../../fixtures/follow-ups.json"))
        .expect("valid embedded synthetic bulletins");
    items
        .into_iter()
        .map(|item| accept(item, known).expect("known synthetic event"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unrelated_entities_and_unclassified_bulletins_never_join_a_story() {
        let known = crate::seed::reports();
        let mut input: Vec<Bulletin> =
            serde_json::from_str(include_str!("../../fixtures/follow-ups.json")).unwrap();
        input[0].subject = "Other city / night observatory".into();
        input[1].kind = "Local trade".into();
        input[2].kind = "Unknown".into();
        for item in input.into_iter().take(3) {
            assert!(accept(item, &known).is_none());
        }
        let follow = follow_ups(&known);
        assert_eq!(follow[0].story, follow[1].story);
        assert_ne!(follow[0].title, follow[1].title);
        assert_ne!(follow[0].source, follow[1].source);
        assert_eq!(follow[0].value, follow[1].value);
    }
}
