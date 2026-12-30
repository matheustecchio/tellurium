//! Personal browser display of titles and original links from reviewed feeds.
use super::{article_link, Channel, Item, Source, MAX_ITEMS};
use reqwest::Url;
use serde::Deserialize;
use std::collections::HashSet;
use time::{
    format_description::well_known::{Rfc2822, Rfc3339},
    macros::format_description,
    Date, OffsetDateTime,
};

const EXAMINER: &str = "irish-examiner";
const COURTS: &str = "courts-news-ireland";
const IRISH_SUN: &str = "irish-sun";
const CENTRAL_BANK: &str = "central-bank-ireland";
const COUNCIL: &str = "eu-council";
const CONVERSATION: &str = "the-conversation-europe";
const MONITOR: &str = "cs-monitor";

pub(super) const SOURCES: &[Source] = &[
    Source {
        id: EXAMINER,
        label: "Irish Examiner",
        feed: "https://feeds.feedburner.com/ieireland",
        site: "https://www.irishexaminer.com/news/ireland/",
        terms: "https://www.irishexaminer.com/syndication/",
        links: &["www.irishexaminer.com"],
        logo: None,
    },
    Source {
        id: COURTS,
        label: "Courts News Ireland",
        feed: "https://courtsnewsireland.ie/feed/",
        site: "https://courtsnewsireland.ie/",
        terms: "https://courtsnewsireland.ie/copyright-policy/",
        links: &["courtsnewsireland.ie"],
        logo: None,
    },
    Source {
        id: IRISH_SUN,
        label: "Irish Sun",
        feed: "https://feeds.irishsun.com/rss/aba4168066a10b8d",
        site: "https://www.irishsun.com/",
        terms: "https://www.irishsun.com/terms-and-conditions",
        links: &["www.irishsun.com"],
        logo: None,
    },
    Source {
        id: CENTRAL_BANK,
        label: "Central Bank of Ireland",
        feed: "https://www.centralbank.ie/feeds/news-media-feed",
        site: "https://www.centralbank.ie/news",
        terms: "https://www.centralbank.ie/docs/default-source/ftr/ftr-1-3-licence.pdf",
        links: &["www.centralbank.ie"],
        logo: None,
    },
    Source {
        id: COUNCIL,
        label: "Council of the EU",
        feed: "https://www.consilium.europa.eu/en/rss/pressreleases.ashx",
        site: "https://www.consilium.europa.eu/en/press/press-releases/",
        terms: "https://www.consilium.europa.eu/about-site/copyright/",
        links: &["www.consilium.europa.eu"],
        logo: None,
    },
    Source {
        id: CONVERSATION,
        label: "The Conversation Europe",
        feed: "https://theconversation.com/europe/home-page.atom",
        site: "https://theconversation.com/europe",
        terms: "https://theconversation.com/global/feeds",
        links: &["theconversation.com"],
        logo: None,
    },
    Source {
        id: MONITOR,
        label: "The Christian Science Monitor",
        feed: "https://rss.csmonitor.com/feeds/world",
        site: "https://www.csmonitor.com/World",
        terms: "https://www.csmonitor.com/About/RSS",
        links: &["www.csmonitor.com"],
        logo: None,
    },
];

pub(super) fn is_headline_source(source: &Source) -> bool {
    SOURCES.iter().any(|entry| entry.id == source.id)
}

#[derive(Deserialize)]
struct Atom {
    title: String,
    #[serde(rename = "entry", default)]
    entries: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    #[serde(rename = "$value", default)]
    fields: Vec<EntryField>,
}

// FeedBurner separates alternate and enclosure links with other Atom fields.
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum EntryField {
    Title(String),
    Link(AtomLink),
    Published(String),
    Author(AtomAuthor),
    #[serde(other)]
    Ignored,
}

#[derive(Deserialize)]
struct AtomLink {
    #[serde(rename = "@rel")]
    rel: Option<String>,
    #[serde(rename = "@href")]
    href: String,
}

#[derive(Deserialize)]
struct AtomAuthor {
    name: Option<String>,
}

impl Entry {
    fn headline(self, source: &Source, now: OffsetDateTime) -> Option<Item> {
        let mut title = None;
        let mut link = None;
        let mut published = None;
        let mut authors = Vec::new();
        for field in self.fields {
            match field {
                EntryField::Title(value) if title.is_none() => title = Some(value),
                EntryField::Link(value)
                    if value.rel.as_deref() == Some("alternate") && link.is_none() =>
                {
                    link = Some(value.href);
                }
                EntryField::Published(value)
                    if published.is_none()
                        && OffsetDateTime::parse(&value, &Rfc3339).is_ok_and(|at| at <= now) =>
                {
                    published = Some(value);
                }
                EntryField::Author(AtomAuthor { name: Some(name) })
                    if source.id == CONVERSATION && short_text(&name, 512) =>
                {
                    authors.push(name);
                }
                _ => {}
            }
        }
        Some(item(title?, link?, published, byline(authors)))
    }
}

#[derive(Deserialize)]
struct Rss {
    channel: RssChannel,
}

#[derive(Deserialize)]
struct RssChannel {
    title: String,
    #[serde(rename = "item", default)]
    items: Vec<RssItem>,
}

#[derive(Deserialize)]
struct RssItem {
    title: Option<String>,
    link: Option<String>,
    #[serde(rename = "pubDate")]
    published: Option<String>,
    #[serde(rename = "creator", default)]
    creators: Vec<String>,
}

pub(super) fn parse(body: &[u8], source: &Source, now: OffsetDateTime) -> Option<Channel> {
    let (title, items) = if matches!(source.id, EXAMINER | CONVERSATION) {
        let feed: Atom = quick_xml::de::from_reader(body).ok()?;
        if feed.entries.len() > MAX_ITEMS {
            return None;
        }
        (
            feed.title,
            feed.entries
                .into_iter()
                .filter_map(|entry| entry.headline(source, now))
                .collect::<Vec<_>>(),
        )
    } else {
        let feed: Rss = quick_xml::de::from_reader(body).ok()?;
        if feed.channel.items.len() > MAX_ITEMS {
            return None;
        }
        (
            feed.channel.title,
            feed.channel
                .items
                .into_iter()
                .filter_map(|entry| {
                    Some(item(
                        entry.title?,
                        entry.link?,
                        entry
                            .published
                            .filter(|date| source.id != COURTS && valid_rss_date(date, now)),
                        (source.id == MONITOR)
                            .then(|| byline(entry.creators))
                            .flatten(),
                    ))
                })
                .collect(),
        )
    };
    if !short_text(&title, 512) {
        return None;
    }
    let mut seen = HashSet::new();
    let items: Vec<_> = items
        .into_iter()
        .filter_map(|mut item| {
            let (link, key) = canonical_link(&item.link, source)?;
            if !short_text(&item.title, 512) || !seen.insert(key) {
                return None;
            }
            item.link = link;
            Some(item)
        })
        .collect();
    if items.is_empty() {
        return None;
    }
    Some(Channel {
        title,
        copyright: credit(source, now),
        image: None,
        items,
    })
}

fn item(title: String, link: String, published: Option<String>, creator: Option<String>) -> Item {
    Item {
        title,
        link,
        published,
        description: None,
        creator,
    }
}

fn short_text(value: &str, max_bytes: usize) -> bool {
    !value.trim().is_empty() && value.len() <= max_bytes
}

fn byline(authors: Vec<String>) -> Option<String> {
    let names = authors
        .into_iter()
        .filter(|name| short_text(name, 512))
        .collect::<Vec<_>>()
        .join(", ");
    short_text(&names, 512).then_some(names)
}

fn valid_rss_date(value: &str, now: OffsetDateTime) -> bool {
    let value = value.trim();
    let parsed = if let Some(prefix) = value.strip_suffix(" Z") {
        // The Central Bank uses Z for UTC in an otherwise RFC 2822 timestamp.
        OffsetDateTime::parse(&format!("{prefix} +0000"), &Rfc2822)
    } else {
        OffsetDateTime::parse(value, &Rfc2822)
    };
    parsed.is_ok_and(|at| at <= now)
}

fn credit(source: &Source, now: OffsetDateTime) -> Option<String> {
    let year = now.year();
    match source.id {
        COURTS => Some(format!("© The Courts News Ireland Limited {year}")),
        CENTRAL_BANK => Some(
            "Contains Irish Public Sector Information licensed under a Creative Commons Attribution 4.0 International (CC BY 4.0) licence."
                .to_owned(),
        ),
        COUNCIL => Some(format!("© European Union, {year}.")),
        MONITOR => Some(format!("© {year} The Christian Science Monitor.")),
        _ => None,
    }
}

// Keep link normalization specific to the source rather than following redirects.
fn canonical_link(address: &str, source: &Source) -> Option<(String, String)> {
    if address.len() > 2048 {
        return None;
    }
    let mut url = Url::parse(address).ok()?;
    if url.fragment().is_some() || url.as_str() != address {
        return None;
    }
    if source.id == IRISH_SUN && url.scheme() == "http" {
        url.set_scheme("https").ok()?;
    }
    if source.id == MONITOR && url.query() == Some("icid=rss") {
        url.set_query(None);
    }
    if url.query().is_some() || !article_link(url.as_str(), source) {
        return None;
    }
    let segments: Vec<_> = url.path_segments()?.collect();
    let key = match (source.id, segments.as_slice()) {
        (EXAMINER, [_, .., article]) => {
            let id = article.strip_prefix("arid-")?.strip_suffix(".html")?;
            digits(id).then_some(id)
        }
        (COURTS, [slug, year, month, day, ""]) if !slug.is_empty() => {
            valid_path_date(year, month, day).then_some(url.as_str())
        }
        (IRISH_SUN, ["news", id, slug]) if !slug.is_empty() => digits(id).then_some(*id),
        (CENTRAL_BANK, ["news", "article", slug]) if !slug.is_empty() => Some(url.as_str()),
        (
            COUNCIL,
            ["en", "press", "press-releases", year, month, day, slug]
            | ["en", "press", "press-releases", year, month, day, slug, ""],
        ) if !slug.is_empty() => valid_path_date(year, month, day).then_some(url.as_str()),
        (CONVERSATION, [article]) => {
            let (slug, id) = article.rsplit_once('-')?;
            (!slug.is_empty() && digits(id)).then_some(id)
        }
        (MONITOR, ["World", .., year, month_day, slug])
            if !slug.is_empty() && month_day.len() == 4 && digits(month_day) =>
        {
            let (month, day) = month_day.split_at(2);
            valid_path_date(year, month, day).then_some(url.as_str())
        }
        _ => None,
    }?;
    Some((url.as_str().to_owned(), key.to_owned()))
}

fn digits(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|c| c.is_ascii_digit())
}

fn valid_path_date(year: &str, month: &str, day: &str) -> bool {
    Date::parse(
        &format!("{year}/{month}/{day}"),
        &format_description!("[year]/[month]/[day]"),
    )
    .is_ok()
}

#[cfg(test)]
mod tests;
