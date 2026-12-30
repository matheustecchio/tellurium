//! Personal feed display on a dedicated loopback listener. No story or model access.
mod headlines;
mod review;

use axum::{
    extract::{Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{Html, IntoResponse, Response},
    routing::get,
    Router,
};
use reqwest::{redirect::Policy, Client, Url};
use serde::Deserialize;
use std::{
    collections::HashMap,
    fmt::Write,
    net::SocketAddr,
    sync::Arc,
    time::{Duration, Instant},
};
use time::{macros::date, OffsetDateTime};
use tokio::{net::TcpListener, sync::RwLock};

const BODY_LIMIT: usize = 512 * 1024;
const MAX_ITEMS: usize = 150;
const POLL: Duration = Duration::from_secs(900);
const MAX_AGE: Duration = Duration::from_secs(3600);
const REVIEW_UNTIL: time::Date = date!(2027 - 03 - 28);
const BBC_TERMS: &str =
    "https://downloads.bbc.co.uk/usingthebbc/bbc_terms_of_use_19September2022english.pdf#page=20";
const RTE_TERMS: &str =
    "https://www.rte.ie/documents/eile/2023/11/terms-and-conditions-for-rte.ie-23-october-2023.pdf#page=2";
const BBC_LOGO: &str = "https://news.bbcimg.co.uk/nol/shared/img/bbc_news_120x60.gif";

struct Source {
    id: &'static str,
    label: &'static str,
    feed: &'static str,
    site: &'static str,
    terms: &'static str,
    links: &'static [&'static str],
    logo: Option<(&'static str, &'static str)>,
}

// Each listing is a different feed view. The feed order and item text are preserved.
const SOURCES: &[Source] = &[
    Source {
        id: "bbc", label: "BBC News", feed: "https://feeds.bbci.co.uk/news/rss.xml",
        site: "https://www.bbc.com/news", terms: BBC_TERMS,
        links: &["www.bbc.co.uk", "www.bbc.com", "bbc.in"],
        logo: Some((BBC_LOGO, BBC_LOGO)),
    },
    Source {
        id: "rte", label: "RTÉ News", feed: "https://www.rte.ie/feeds/rss/?index=/news/&limit=20",
        site: "https://www.rte.ie/news/", terms: RTE_TERMS,
        links: &["www.rte.ie"], logo: None,
    },
    Source {
        id: "bbc-brasil", label: "BBC News Brasil", feed: "https://feeds.bbci.co.uk/portuguese/rss.xml",
        site: "https://www.bbc.com/portuguese", terms: BBC_TERMS,
        links: &["www.bbc.com", "www.bbc.co.uk", "bbc.in"],
        logo: None,
    },
    Source {
        id: "monde", label: "Le Monde", feed: "https://www.lemonde.fr/en/rss/une.xml",
        site: "https://www.lemonde.fr/en/",
        terms: "https://www.lemonde.fr/en/about-us/article/2026/03/27/le-monde-rss-feeds_6751860_115.html",
        links: &["www.lemonde.fr"], logo: None,
    },
    Source {
        id: "cna", label: "CNA", feed: "https://www.channelnewsasia.com/api/v1/rss-outbound-feed?_format=xml",
        site: "https://www.channelnewsasia.com/", terms: "https://www.channelnewsasia.com/rss/rssterms",
        links: &["www.channelnewsasia.com"],
        logo: Some((
            "https://www.channelnewsasia.com/image/8395694/1x1/114/114/eb06a179c414e4534ff4417b64f3710c/kC/apple-touch-icon.png",
            "https://www.channelnewsasia.com/image/8395694/1x1/114/114/eb06a179c414e4534ff4417b64f3710c/kC/apple-touch-icon.png",
        )),
    },
    Source {
        id: "independent", label: "The Independent", feed: "https://www.independent.co.uk/news/world/rss",
        site: "https://www.independent.co.uk/news/world",
        terms: "https://www.independent.co.uk/service/rss-feeds-775086.html",
        links: &["www.independent.co.uk"], logo: None,
    },
    Source {
        id: "latimes", label: "Los Angeles Times", feed: "https://www.latimes.com/world-nation/rss2.0.xml",
        site: "https://www.latimes.com/world-nation", terms: "https://www.latimes.com/feeds",
        links: &["www.latimes.com"], logo: None,
    },
    Source {
        id: "elpais", label: "El País América",
        feed: "https://feeds.elpais.com/mrss-s/pages/ep/site/elpais.com/section/america/portada",
        site: "https://elpais.com/america/", terms: "https://elpais.com/info/rss/",
        links: &["elpais.com", "cincodias.elpais.com", "english.elpais.com"], logo: None,
    },
];

#[derive(Deserialize)]
struct Rss {
    channel: Channel,
}

#[derive(Deserialize)]
struct Channel {
    title: String,
    copyright: Option<String>,
    image: Option<Logo>,
    #[serde(rename = "item", default)]
    items: Vec<Item>,
}

#[derive(Deserialize)]
struct Logo {
    url: String,
}

#[derive(Deserialize)]
struct Item {
    title: String,
    link: String,
    description: Option<String>,
    creator: Option<String>,
    #[serde(rename = "pubDate")]
    published: Option<String>,
}

struct Snapshot {
    channel: Channel,
    fetched: Instant,
    at: String,
}

type Snapshots = Arc<RwLock<HashMap<&'static str, Snapshot>>>;

fn approved() -> bool {
    OffsetDateTime::now_utc().date() <= REVIEW_UNTIL
}

fn sources() -> impl Iterator<Item = &'static Source> {
    SOURCES
        .iter()
        .chain(headlines::SOURCES)
        .chain(review::SOURCES)
}

fn article_link(link: &str, source: &Source) -> bool {
    Url::parse(link).is_ok_and(|url| {
        url.scheme() == "https"
            && url.port().is_none()
            && url.username().is_empty()
            && url.password().is_none()
            && url
                .host_str()
                .is_some_and(|host| source.links.contains(&host))
    })
}

fn parse(body: &[u8], source: &Source) -> Option<Channel> {
    if body.len() > BODY_LIMIT || body.windows(9).any(|bytes| bytes == b"<!DOCTYPE") {
        return None;
    }
    if review::is_review_source(source) {
        return review::parse(body, source, OffsetDateTime::now_utc());
    }
    if headlines::is_headline_source(source) {
        return headlines::parse(body, source, OffsetDateTime::now_utc());
    }
    let feed: Rss = quick_xml::de::from_reader(body).ok()?;
    let channel = feed.channel;
    if channel.items.is_empty()
        || channel.items.len() > MAX_ITEMS
        || channel.title.trim().is_empty()
        || channel.items.iter().any(|item| {
            item.title.trim().is_empty()
                || item.title.len() > 512
                || !article_link(&item.link, source)
        })
    {
        return None;
    }
    Some(channel)
}

async fn retrieve(client: &Client, source: &Source) -> Option<Channel> {
    let mut response = client.get(source.feed).send().await.ok()?;
    if !response.status().is_success()
        || response
            .content_length()
            .is_some_and(|len| len > BODY_LIMIT as u64)
        || !response
            .headers()
            .get(header::CONTENT_TYPE)
            .is_some_and(|value| {
                value.to_str().is_ok_and(|text| {
                    matches!(
                        text.split(';').next(),
                        Some(
                            "text/xml"
                                | "application/xml"
                                | "application/rss+xml"
                                | "application/atom+xml"
                        )
                    )
                })
            })
    {
        return None;
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if body.len() + chunk.len() > BODY_LIMIT {
            return None;
        }
        body.extend_from_slice(&chunk);
    }
    parse(&body, source)
}

async fn poll(client: Client, source: &'static Source, snapshots: Snapshots) {
    while approved() {
        let next = if let Some(channel) = retrieve(&client, source).await {
            let now = OffsetDateTime::now_utc();
            let snapshot = Snapshot {
                at: format!("{} {:02}:{:02} UTC", now.date(), now.hour(), now.minute()),
                channel,
                fetched: Instant::now(),
            };
            snapshots.write().await.insert(source.id, snapshot);
            POLL
        } else {
            if headlines::is_headline_source(source) {
                snapshots.write().await.remove(source.id);
            }
            POLL * 2
        };
        tokio::time::sleep(next).await;
    }
}

#[derive(Default, Deserialize)]
struct Selection {
    source: Option<String>,
    lang: Option<String>,
}

#[derive(Clone)]
struct Reader {
    host: Arc<str>,
    snapshots: Snapshots,
}

fn allowed_request(headers: &HeaderMap, host: &str) -> bool {
    headers.get(header::HOST).is_some_and(|value| value == host)
        && !headers
            .get("sec-fetch-site")
            .is_some_and(|value| value == "cross-site")
}

async fn read(
    State(reader): State<Reader>,
    headers: HeaderMap,
    Query(selection): Query<Selection>,
) -> Response {
    if !allowed_request(&headers, &reader.host) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let Some(source) =
        sources().find(|source| source.id == selection.source.as_deref().unwrap_or("bbc"))
    else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let snapshots = reader.snapshots.read().await;
    let snapshot = snapshots
        .get(source.id)
        .filter(|s| approved() && s.fetched.elapsed() < MAX_AGE);
    (
        [
            (header::CACHE_CONTROL, "no-store"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (header::REFERRER_POLICY, "no-referrer"),
            (header::CONTENT_SECURITY_POLICY, "default-src 'none'; style-src 'unsafe-inline'; img-src https://news.bbcimg.co.uk https://www.bbc.co.uk https://www.bbc.com https://www.channelnewsasia.com; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"),
        ],
        Html(render(source, snapshot, selection.lang.as_deref() != Some("en"))),
    ).into_response()
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn render(source: &Source, snapshot: Option<&Snapshot>, pt: bool) -> String {
    let in_review = review::is_review_source(source);
    let headlines_only = headlines::is_headline_source(source);
    let review_label = if pt {
        "Pautas para revisão"
    } else {
        "For editorial review"
    };
    let (lang, title, back, terms, raw, wait, updated) = if pt {
        (
            "pt-BR",
            "RSS pessoal",
            "Primeira página",
            "Termos da fonte",
            "Feed original",
            "Feed indisponível agora. Também é possível abrir a fonte diretamente.",
            "Consultado em",
        )
    } else {
        (
            "en",
            "Personal RSS",
            "Front page",
            "Source terms",
            "Original feed",
            "The feed is unavailable right now. You can also open the source directly.",
            "Retrieved at",
        )
    };
    let view_title = if in_review { review_label } else { title };
    let mut page = format!(
        r#"<!doctype html><html lang="{lang}"><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>{view_title} — Tellurium</title><style>{}</style><div class="workspace"><aside><a class="wordmark" href="/">Tellurium</a><nav aria-label="{title}">"#,
        include_str!("personal_rss.css"),
    );
    for candidate in sources() {
        if candidate.id == review::SOURCES[0].id {
            let _ = write!(
                page,
                r#"</nav><nav aria-label="{review_label}"><p class="nav-label">{review_label}</p>"#
            );
        }
        let current = if candidate.id == source.id {
            r#" aria-current="page""#
        } else {
            ""
        };
        let _ = write!(
            page,
            r#"<a href="/personal-rss?source={}&amp;lang={lang}"{current}>{}</a>"#,
            candidate.id, candidate.label
        );
    }
    let _ = write!(
        page,
        r#"</nav><a class="back" href="/">{back}</a></aside><div class="reader"><header class="toolbar"><h1>{view_title}</h1></header><main><section><header class="source" data-source="{}"><h2><a href="{}">{}</a></h2><p><a href="{}">{terms}</a> <span>·</span> <a href="{}">{raw}</a></p></header>"#,
        source.id,
        source.site,
        source.label,
        escape(source.terms),
        escape(source.feed),
    );
    if in_review {
        let instruction = if pt {
            "Confira a autoria e a licença na página original antes de importar uma síntese."
        } else {
            "Check authorship and reuse rights on the original page before importing a summary."
        };
        let _ = write!(page, "<p>{instruction}</p>");
    }
    if let Some(snapshot) = snapshot {
        let channel = &snapshot.channel;
        if let (Some(image), Some((original, safe))) = (&channel.image, source.logo) {
            if image.url == original {
                let _ = write!(
                    page,
                    r#"<img class="brand" src="{safe}" alt="" referrerpolicy="no-referrer">"#
                );
            }
        }
        if let Some(copyright) = channel.copyright.as_ref().filter(|_| headlines_only) {
            let _ = write!(page, "<p class=\"meta\">{}</p>", escape(copyright));
        }
        let _ = write!(
            page,
            "<p class=\"meta\">{} · {updated} {}</p><ol>",
            escape(&channel.title),
            snapshot.at
        );
        if in_review && channel.items.is_empty() {
            let empty = if pt {
                "Nenhuma pauta disponível nesta consulta."
            } else {
                "No leads in this feed snapshot."
            };
            let _ = write!(page, "<li>{empty}</li>");
        }
        for item in &channel.items {
            let _ = write!(
                page,
                r#"<li><article><h3><a href="{}">{}</a></h3>"#,
                escape(&item.link),
                escape(&item.title)
            );
            if let Some(description) = item
                .description
                .as_deref()
                .filter(|text| !text.is_empty() && text.len() <= 512 && !text.contains('<'))
            {
                let _ = write!(page, "<p>{}</p>", escape(description));
            }
            if let Some(published) = &item.published {
                let _ = write!(page, "<p class=\"meta\">{}</p>", escape(published));
            }
            if let Some(creator) = &item.creator {
                let _ = write!(page, "<p class=\"meta\">{}</p>", escape(creator));
            } else if in_review {
                let verify = if pt {
                    "Confirme a autoria na fonte"
                } else {
                    "Check the byline at the source"
                };
                let _ = write!(page, "<p class=\"meta\">{verify}</p>");
            }
            page.push_str("</article></li>");
        }
        page.push_str("</ol>");
        if let Some(copyright) = channel.copyright.as_ref().filter(|_| !headlines_only) {
            let _ = write!(page, "<p class=\"meta\">{}</p>", escape(copyright));
        }
    } else {
        let _ = write!(page, "<p role=\"status\">{wait}</p>");
    }
    page.push_str("</section></main></div></div></html>");
    page
}

pub async fn serve(listener: TcpListener, address: SocketAddr) -> std::io::Result<()> {
    if !address.ip().is_loopback() || listener.local_addr()? != address {
        return Err(std::io::Error::other(
            "personal RSS requires a known loopback listener",
        ));
    }
    let client = Client::builder()
        .https_only(true)
        .redirect(Policy::none())
        .no_proxy()
        .timeout(Duration::from_secs(12))
        .user_agent("Tellurium/0.1 (personal RSS reader)")
        .build()
        .map_err(std::io::Error::other)?;
    let reader = Reader {
        host: address.to_string().into(),
        snapshots: Snapshots::default(),
    };
    let tasks = sources()
        .map(|source| tokio::spawn(poll(client.clone(), source, reader.snapshots.clone())))
        .collect::<Vec<_>>();
    let result = axum::serve(
        listener,
        Router::new()
            .route("/personal-rss", get(read))
            .with_state(reader),
    )
    .await;
    for task in tasks {
        task.abort();
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{body::Body, http::Request};
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    const SAMPLE: &str = r#"<rss version="2.0"><channel>
      <title>BBC Test &amp; Reports</title>
      <image><url>https://news.bbcimg.co.uk/nol/shared/img/bbc_news_120x60.gif</url></image>
      <item><title><![CDATA[Original <sample> first]]></title><link>https://www.bbc.com/news/first?a=1&amp;b=2</link>
      <description>Local test facts only</description><pubDate>Mon, 28 Dec 2026 10:00:00 GMT</pubDate></item>
      <item><title>Original second</title><link>https://www.bbc.com/news/second</link>
      <description><![CDATA[<img src="https://test.invalid/pixel">]]></description></item>
    </channel></rss>"#;

    #[test]
    fn displays_original_order_and_escapes_untrusted_rss_fields() {
        let bbc = &SOURCES[0];
        let channel = parse(SAMPLE.as_bytes(), bbc).unwrap();
        let page = render(
            bbc,
            Some(&Snapshot {
                channel,
                fetched: Instant::now(),
                at: "2026-12-28 10:00 UTC".into(),
            }),
            true,
        );
        let first = page.find("Original &lt;sample&gt; first").unwrap();
        assert!(first < page.find("Original second").unwrap());
        assert!(page.contains(BBC_LOGO));
        assert!(page.contains("a=1&amp;b=2"));
        assert!(page.contains("Mon, 28 Dec 2026 10:00:00 GMT"));
        assert!(page.contains("Local test facts only"));
        assert!(!page.contains("test.invalid/pixel"));
    }

    #[test]
    fn refuses_unsafe_origins_and_documents_outside_bounds() {
        let bbc = &SOURCES[0];
        for invalid in [
            "https://www.bbc.com.evil.invalid/news/first",
            "http://www.bbc.com/news/first",
            "https://credentials@www.bbc.com/news/first",
            "https://www.bbc.com:9999/news/first",
            "javascript:alert(1)",
        ] {
            assert!(parse(
                SAMPLE
                    .replace("https://www.bbc.com/news/first", invalid)
                    .as_bytes(),
                bbc
            )
            .is_none());
        }
        assert!(parse(SAMPLE.as_bytes(), &SOURCES[1]).is_none());
        assert!(parse(format!("<!DOCTYPE rss>{SAMPLE}").as_bytes(), bbc).is_none());
        assert!(parse(&vec![b' '; BODY_LIMIT + 1], bbc).is_none());
    }

    #[test]
    fn review_feeds_keep_only_dated_canonical_leads_and_drop_body_content() {
        let feed = r#"<rss version="2.0" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd"><channel>
          <title>Original test feed</title><copyright>Not carried into review</copyright>
          <itunes:image href="https://example.invalid/podcast.jpg"/>
          <image><url>https://example.invalid/channel.jpg</url></image>
          <item><title><![CDATA[Original <sample> story]]></title>
            <link>https://www.camara.leg.br/noticias/123-original</link>
            <description>Excluded body fragment</description>
            <pubDate>Thu, 19 Mar 2026 10:00:00 GMT</pubDate>
          </item>
          <item><title>Same article under another title</title>
            <link>https://www.camara.leg.br/noticias/123-renamed</link>
            <pubDate>Thu, 19 Mar 2026 10:01:00 GMT</pubDate>
          </item>
          <item><title>Known partner item</title>
            <link>https://www.camara.leg.br/noticias/124-partner</link>
            <pubDate>Thu, 19 Mar 2026 09:00:00 GMT</pubDate>
            <category>Política</category><category>Parceiros</category>
          </item>
          <item><title>Unsafe origin</title>
            <link>https://www.camara.leg.br.example.invalid/noticias/125-unsafe</link>
            <pubDate>Thu, 19 Mar 2026 08:00:00 GMT</pubDate>
          </item>
          <item><title>Undated</title><link>https://www.camara.leg.br/noticias/126-undated</link></item>
        </channel></rss>"#;
        let source = &review::SOURCES[1];
        let channel = parse(feed.as_bytes(), source).unwrap();
        assert_eq!(channel.items.len(), 1);
        assert!(channel.items[0].description.is_none());
        assert!(channel.copyright.is_none());
        let snapshot = Snapshot {
            channel,
            fetched: Instant::now(),
            at: "2026-03-19 10:01 UTC".into(),
        };
        let page = render(source, Some(&snapshot), false);
        assert!(page.contains("For editorial review"));
        assert!(page.contains("Original &lt;sample&gt; story"));
        assert!(page.contains("Check the byline at the source"));
        assert!(!page.contains("Excluded body fragment"));
        assert!(!page.contains("Known partner item"));
        assert!(!page.contains("example.invalid"));
    }

    #[tokio::test]
    async fn only_local_reader_can_fetch_live_views_and_expired_snapshots_stay_hidden() {
        let reader = Reader {
            host: "127.0.0.1:4188".into(),
            snapshots: Snapshots::default(),
        };
        reader.snapshots.write().await.insert(
            "bbc",
            Snapshot {
                channel: parse(SAMPLE.as_bytes(), &SOURCES[0]).unwrap(),
                fetched: Instant::now() - MAX_AGE,
                at: "2026-12-28 09:00 UTC".into(),
            },
        );
        let app = Router::new()
            .route("/personal-rss", get(read))
            .with_state(reader);
        for (host, site, expected) in [
            ("public.invalid", "same-origin", StatusCode::NOT_FOUND),
            ("127.0.0.1:4188", "cross-site", StatusCode::NOT_FOUND),
            ("127.0.0.1:4188", "same-origin", StatusCode::OK),
        ] {
            let res = app
                .clone()
                .oneshot(
                    Request::builder()
                        .uri("/personal-rss?source=bbc&lang=en")
                        .header(header::HOST, host)
                        .header("sec-fetch-site", site)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(res.status(), expected);
            if expected == StatusCode::OK {
                assert_eq!(res.headers()[header::CACHE_CONTROL], "no-store");
                let bytes = res.into_body().collect().await.unwrap().to_bytes();
                let html = std::str::from_utf8(&bytes).unwrap();
                assert!(html.contains("The feed is unavailable"));
                assert!(!html.contains("Original second"));
            }
        }
    }
}
