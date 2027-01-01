use super::{invalid, EventTiming, Report};
use crate::article::Articles;
use reqwest::Url;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::fmt::Write;
use time::{OffsetDateTime, Time, UtcOffset};

pub const BRIEF_LIMIT: usize = 64 * 1024;
const GLOBAL_VOICES_ORIGIN: &str = "https://globalvoices.org";

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum EditorialPriority {
    #[default]
    Routine,
    Standard,
    Consequential,
    Urgent,
}

impl EditorialPriority {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Routine => "routine",
            Self::Standard => "standard",
            Self::Consequential => "consequential",
            Self::Urgent => "urgent",
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Brief {
    source: String,
    story: String,
    topic: String,
    title: [String; 2],
    summary: [String; 2],
    context: [String; 2],
    article: Option<Articles>,
    development: [String; 2],
    byline: String,
    url: String,
    status: String,
    priority: Option<EditorialPriority>,
    first_party: Option<bool>,
    #[serde(with = "time::serde::rfc3339")]
    published: OffsetDateTime,
    #[serde(default)]
    publication_date_only: bool,
    #[serde(default, with = "time::serde::rfc3339::option")]
    event: Option<OffsetDateTime>,
}

pub(super) fn publisher(source: &str) -> Option<&'static str> {
    Some(match source {
        "agencia-brasil" => "Agência Brasil",
        "agencia-camara" => "Agência Câmara",
        "cso-ireland" => "Central Statistics Office Ireland",
        "oireachtas" => "Houses of the Oireachtas Service",
        "eurostat" => "Eurostat",
        "360info" => "360info",
        "global-voices" => "Global Voices",
        "esri" => "Economic and Social Research Institute",
        _ => return None,
    })
}

fn address_id(prefix: &str, address: &str) -> String {
    let mut id = format!("{prefix}-");
    for byte in Sha256::digest(address.as_bytes()) {
        // Writing to a String is infallible.
        write!(id, "{byte:02x}").expect("format evidence identity");
    }
    id
}

pub(crate) fn publication(source: &str, address: &str) -> Option<String> {
    use super::identifier as slug;
    let url = Url::parse(address).ok()?;
    if url.scheme() != "https"
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || (source != "oireachtas" && url.fragment().is_some())
        || url.as_str() != address
    {
        return None;
    }
    let segments: Vec<_> = url.path_segments()?.collect();
    match (source, url.host_str()?, segments.as_slice()) {
        ("agencia-brasil", "agenciabrasil.ebc.com.br", [section, "noticia", _, article])
            if slug(section)
                && !matches!(*section, "parceiros" | "parceiro")
                && !article.is_empty() =>
        {
            Some(address_id("ab", address))
        }
        ("agencia-camara", "www.camara.leg.br", ["noticias", article]) => {
            let (id, title) = article.split_once('-')?;
            (id.parse::<u64>().ok()? > 0 && !title.is_empty()).then(|| format!("camara-{id}"))
        }
        (
            "cso-ireland",
            "www.cso.ie",
            ["en", "releasesandpublications", format, series, article, ""],
        ) if matches!(*format, "ep" | "fp")
            && series.starts_with(if *format == "ep" { "p-" } else { "fp-" })
            && slug(series)
            && slug(article) =>
        {
            Some(address_id("cso", address))
        }
        (
            "oireachtas",
            "data.oireachtas.ie",
            ["ie", "oireachtas", "debateRecord", house, date, "debate", "mul@", "main.pdf"],
        ) if matches!(*house, "dail" | "seanad")
            && time::Date::parse(
                date,
                &time::macros::format_description!("[year]-[month]-[day]"),
            )
            .is_ok() =>
        {
            let page = url.fragment()?.strip_prefix("page=")?;
            let number: u16 = page.parse().ok()?;
            (number > 0 && page == number.to_string())
                .then(|| format!("oireachtas-{house}-{date}-{page}"))
        }
        (
            "eurostat",
            "ec.europa.eu",
            ["eurostat", "web", "products-eurostat-news", "w", article],
        ) => {
            let (date, number) = article.strip_prefix("ddn-")?.split_once('-')?;
            time::Date::parse(
                date,
                &time::macros::format_description!("[year][month][day]"),
            )
            .ok()?;
            let number: u16 = number.parse().ok()?;
            (number > 0 && article == &format!("ddn-{date}-{number}"))
                .then(|| format!("eurostat-{date}-{number}"))
        }
        ("360info", "360info.org", [article, ""]) if slug(article) && article.contains('-') => {
            Some(address_id("360info", address))
        }
        ("esri", "www.esri.ie", ["publications", article]) => match *article {
            "assessing-economic-trends-in-ireland-and-northern-ireland-2nd-edition" => {
                Some("esri-sustat149".into())
            }
            "regional-income-inequality-on-the-island-of-ireland-evidence-from-spatial" => {
                Some("esri-rs247".into())
            }
            _ => None,
        },
        ("global-voices", "globalvoices.org", [year, month, day, article, ""])
            if slug(article)
                && time::Date::parse(
                    &format!("{year}/{month}/{day}"),
                    &time::macros::format_description!("[year]/[month]/[day]"),
                )
                .is_ok() =>
        {
            Some(address_id("global-voices", address))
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
            if brief.first_party == Some(false)
                || (matches!(
                    brief.source.as_str(),
                    "agencia-brasil" | "agencia-camara" | "global-voices" | "esri"
                ) && brief.first_party != Some(true))
            {
                return Err(invalid());
            }
            if brief.source == "global-voices" {
                let date = brief.published.date().to_string().replace('-', "/");
                let edition = format!("{GLOBAL_VOICES_ORIGIN}/{date}/");
                if !brief.url.starts_with(&edition) {
                    return Err(invalid());
                }
            }
            let publisher = publisher(&brief.source).ok_or_else(invalid)?;
            let [title, title_pt] = brief.title;
            let [summary, summary_pt] = brief.summary;
            let [context, context_pt] = brief.context;
            let [value, value_pt] = brief.development;
            let id = publication(&brief.source, &brief.url).ok_or_else(invalid)?;
            let report = Report {
                article: brief.article.map(|article| article.cite_by_default(&id)),
                id,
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
                editorial_priority: brief.priority.unwrap_or(EditorialPriority::Standard),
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
