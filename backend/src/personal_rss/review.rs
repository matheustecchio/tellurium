//! Metadata-only leads for operator review. Feed contents confer no story or AI grant.
use super::{Channel, Item, Source, MAX_ITEMS};
use crate::ingestion::editorial_identity;
use serde::Deserialize;
use std::collections::HashSet;
use time::{format_description::well_known::Rfc2822, OffsetDateTime};

pub(super) const SOURCES: &[Source] = &[
    Source {
        id: "agencia-brasil",
        label: "Agência Brasil",
        feed: "https://agenciabrasil.ebc.com.br/rss/ultimasnoticias/feed.xml",
        site: "https://agenciabrasil.ebc.com.br/",
        terms: "https://agenciabrasil.ebc.com.br/feed/",
        links: &["agenciabrasil.ebc.com.br"],
        logo: None,
    },
    Source {
        id: "agencia-camara",
        label: "Agência Câmara",
        feed: "https://www.camara.leg.br/noticias/rss/ultimas-noticias",
        site: "https://www.camara.leg.br/noticias/",
        terms: "https://www2.camara.leg.br/agencia/assinarRSS.html",
        links: &["www.camara.leg.br"],
        logo: None,
    },
    Source {
        id: "global-voices",
        label: "Global Voices",
        feed: "https://globalvoices.org/feed/",
        site: "https://globalvoices.org/",
        terms: "https://globalvoices.org/about/global-voices-attribution-policy/",
        links: &["globalvoices.org"],
        logo: None,
    },
];

pub(super) fn is_review_source(source: &Source) -> bool {
    SOURCES.iter().any(|known| known.id == source.id)
}

#[derive(Deserialize)]
struct ReviewFeed {
    channel: ReviewChannel,
}

#[derive(Deserialize)]
struct ReviewChannel {
    title: String,
    #[serde(rename = "item", default)]
    items: Vec<Lead>,
}

#[derive(Deserialize)]
struct Lead {
    #[serde(default)]
    title: String,
    #[serde(default)]
    link: String,
    creator: Option<String>,
    #[serde(rename = "pubDate")]
    published: Option<String>,
    #[serde(rename = "category", default)]
    categories: Vec<String>,
}

pub(super) fn parse(body: &[u8], source: &Source, now: OffsetDateTime) -> Option<Channel> {
    let feed: ReviewFeed = quick_xml::de::from_reader(body).ok()?;
    let channel = feed.channel;
    if channel.items.len() > MAX_ITEMS || channel.title.trim().is_empty() {
        return None;
    }
    let mut identities = HashSet::new();
    let items = channel
        .items
        .into_iter()
        .filter_map(|item| {
            let permitted_metadata = !item.title.trim().is_empty()
                && item.title.len() <= 512
                && item.published.as_ref().is_some_and(|date| {
                    OffsetDateTime::parse(date.trim(), &Rfc2822)
                        .is_ok_and(|published| published <= now)
                })
                && !item.categories.iter().any(|category| {
                    matches!(
                        category.trim().to_ascii_lowercase().as_str(),
                        "parceiros" | "partner content" | "republication"
                    )
                });
            if !permitted_metadata || !identities.insert(editorial_identity(source.id, &item.link)?)
            {
                return None;
            }
            let creator = item.creator.filter(|byline| {
                !byline.trim().is_empty()
                    && byline.len() <= 160
                    && !byline.trim().eq_ignore_ascii_case("Guest Contributor")
            });
            Some(Item {
                title: item.title,
                link: item.link,
                description: None,
                creator,
                published: item.published,
            })
        })
        .collect();
    Some(Channel {
        title: channel.title,
        copyright: None,
        image: None,
        items,
    })
}
