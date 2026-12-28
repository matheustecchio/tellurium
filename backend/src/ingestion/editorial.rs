use super::{invalid, EventTiming, Report};
use reqwest::Url;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::fmt::Write;
use time::{OffsetDateTime, Time, UtcOffset};

pub const BRIEF_LIMIT: usize = 64 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Brief {
    source: String,
    story: String,
    topic: String,
    title: [String; 2],
    summary: [String; 2],
    context: [String; 2],
    development: [String; 2],
    byline: String,
    url: String,
    status: String,
    #[serde(with = "time::serde::rfc3339")]
    published: OffsetDateTime,
    #[serde(default)]
    publication_date_only: bool,
    #[serde(default, with = "time::serde::rfc3339::option")]
    event: Option<OffsetDateTime>,
}

pub(super) fn publication(source: &str, address: &str) -> Option<String> {
    let url = Url::parse(address).ok()?;
    if url.scheme() != "https"
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || url.as_str() != address
    {
        return None;
    }
    let segments: Vec<_> = url.path_segments()?.collect();
    match (source, url.host_str()?, segments.as_slice()) {
        ("agencia-brasil", "agenciabrasil.ebc.com.br", [_, "noticia", _, slug])
            if !slug.is_empty() =>
        {
            let mut id = String::from("ab-");
            for byte in Sha256::digest(address.as_bytes()) {
                write!(id, "{byte:02x}").ok()?;
            }
            Some(id)
        }
        ("agencia-camara", "www.camara.leg.br", ["noticias", article]) => {
            let (id, title) = article.split_once('-')?;
            (id.parse::<u64>().ok()? > 0 && !title.is_empty()).then(|| format!("camara-{id}"))
        }
        _ => None,
    }
}

pub fn parse_reviewed_briefs(bytes: &[u8]) -> Result<Vec<Report>, sqlx::Error> {
    if bytes.len() > BRIEF_LIMIT {
        return Err(invalid());
    }
    let briefs: Vec<Brief> = serde_json::from_slice(bytes).map_err(|_| invalid())?;
    if !(1..=16).contains(&briefs.len()) {
        return Err(invalid());
    }
    briefs
        .into_iter()
        .map(|brief| {
            let publisher = match brief.source.as_str() {
                "agencia-brasil" => "Agência Brasil",
                "agencia-camara" => "Agência Câmara",
                _ => return Err(invalid()),
            };
            let [title, title_pt] = brief.title;
            let [summary, summary_pt] = brief.summary;
            let [context, context_pt] = brief.context;
            let [value, value_pt] = brief.development;
            let report = Report {
                id: publication(&brief.source, &brief.url).ok_or_else(invalid)?,
                story: brief.story,
                source: brief.source,
                topic: brief.topic,
                publisher: publisher.into(),
                byline: Some(brief.byline),
                title,
                title_pt,
                summary,
                summary_pt,
                context,
                context_pt,
                value,
                value_pt,
                status: brief.status,
                published: brief.published,
                publication_date_only: brief.publication_date_only,
                event: brief.event,
                event_timing: if brief.event.is_some() {
                    EventTiming::Observed
                } else {
                    EventTiming::Undated
                },
                url: brief.url,
                synthetic: false,
            };
            if report.published > OffsetDateTime::now_utc()
                || (report.publication_date_only
                    && (report.published.time() != Time::MIDNIGHT
                        || report.published.offset() != UtcOffset::UTC
                        || report.event.is_some()))
            {
                return Err(invalid());
            }
            report.validate()?;
            Ok(report)
        })
        .collect()
}
