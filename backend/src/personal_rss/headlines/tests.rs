use super::*;
use crate::personal_rss::{render, Snapshot};
use std::time::Instant;
use time::macros::datetime;

const NOW: OffsetDateTime = datetime!(2026-12-28 23:30 UTC);

#[test]
fn examiner_uses_atom_article_links_and_keeps_original_order() {
    let feed = br#"<feed xmlns="http://www.w3.org/2005/Atom"><title>Examiner test</title>
      <entry><title>First &amp; original</title>
        <link rel="enclosure" href="https://www.irishexaminer.com/photo.jpg" />
        <published>2026-12-28T12:00:00Z</published><content>Excluded content</content>
        <author><name>Test author</name><uri>https://example.invalid/author</uri></author>
        <link rel="alternate" href="https://www.irishexaminer.com/news/arid-123.html" />
      </entry>
      <entry><title>Same item in another section</title>
        <link rel="alternate" href="https://www.irishexaminer.com/other/arid-123.html" />
      </entry>
      <entry><title>Off-site item</title>
        <link rel="alternate" href="https://example.invalid/news/arid-456.html" />
      </entry>
      <entry><title>Second</title>
        <link rel="alternate" href="https://www.irishexaminer.com/news/arid-789.html" />
      </entry>
    </feed>"#;
    let channel = parse(feed, &SOURCES[0], NOW).unwrap();
    assert_eq!(channel.items.len(), 2);
    assert_eq!(channel.items[0].title, "First & original");
    assert_eq!(
        channel.items[0].published.as_deref(),
        Some("2026-12-28T12:00:00Z")
    );
    assert_eq!(channel.items[1].title, "Second");
    let page = render(&SOURCES[0], Some(&snapshot(channel)), true);
    assert!(page.contains("First &amp; original"));
    assert!(!page.contains("Excluded content"));
    assert!(!page.contains("photo.jpg"));
    assert!(!page.contains("example.invalid"));
}

#[test]
fn courts_feed_has_attributed_headlines_without_body_or_media() {
    let feed = br#"<rss version="2.0" xmlns:content="http://purl.org/rss/1.0/modules/content/">
     <channel><title>Courts test</title>
      <image><url>https://example.invalid/court.jpg</url></image>
      <item><title><![CDATA[Original <test> headline]]></title>
         <link>https://courtsnewsireland.ie/fictional-decision/2026/12/21/</link>
         <description><![CDATA[Publisher-supplied article paragraph]]></description>
         <content:encoded>Article body</content:encoded>
      </item>
      <item><title>Invalid date path</title>
         <link>https://courtsnewsireland.ie/invalid-date/2026/02/31/</link>
      </item>
      <item><title>Tracking link</title>
         <link>https://courtsnewsireland.ie/tracking/2026/12/21/?tracker=1</link>
      </item>
     </channel></rss>"#;
    let channel = parse(feed, &SOURCES[1], NOW).unwrap();
    assert_eq!(channel.items.len(), 1);
    let page = render(&SOURCES[1], Some(&snapshot(channel)), false);
    assert!(page.contains("© The Courts News Ireland Limited 2026"));
    assert!(page.contains("Original &lt;test&gt; headline"));
    assert!(page.contains("https://courtsnewsireland.ie/fictional-decision/2026/12/21/"));
    for forbidden in [
        "Publisher-supplied",
        "Article body",
        "example.invalid",
        "Invalid date path",
        "Tracking link",
    ] {
        assert!(!page.contains(forbidden));
    }
}

#[test]
fn new_rss_feeds_keep_only_reviewed_links_and_publication_fields() {
    let cases = [
        (
            IRISH_SUN,
            "http://www.irishsun.com/news/123/first-story",
            "https://www.irishsun.com/news/123/first-story",
            "https://www.irishsun.com/news/123/alternate-title",
            Some("Mon, 28 Dec 2026 14:00:00 GMT"),
            None,
        ),
        (
            CENTRAL_BANK,
            "https://www.centralbank.ie/news/article/first-statement",
            "https://www.centralbank.ie/news/article/first-statement",
            "https://www.centralbank.ie/news/article/first-statement",
            Some("Mon, 28 Dec 2026 14:00:00 Z"),
            Some("Contains Irish Public Sector Information"),
        ),
        (
            COUNCIL,
            "https://www.consilium.europa.eu/en/press/press-releases/2026/12/28/first-release/",
            "https://www.consilium.europa.eu/en/press/press-releases/2026/12/28/first-release/",
            "https://www.consilium.europa.eu/en/press/press-releases/2026/12/28/first-release/",
            None,
            Some("© European Union, 2026."),
        ),
        (
            MONITOR,
            "https://www.csmonitor.com/World/Europe/2026/1228/first-story?icid=rss",
            "https://www.csmonitor.com/World/Europe/2026/1228/first-story",
            "https://www.csmonitor.com/World/Europe/2026/1228/first-story",
            Some("Mon, 28 Dec 2026 14:00:00 EST"),
            Some("© 2026 The Christian Science Monitor."),
        ),
    ];
    for (id, original, canonical, duplicate, published, credit) in cases {
        let source = SOURCES.iter().find(|source| source.id == id).unwrap();
        let timestamp =
            published.map_or(String::new(), |date| format!("<pubDate>{date}</pubDate>"));
        let feed = format!(
            r#"<rss xmlns:atom="http://www.w3.org/2005/Atom" xmlns:dc="http://purl.org/dc/elements/1.1/">
            <channel><title>Test headlines</title><image><url>https://example.invalid/logo</url></image>
            <item><title>First &amp; original</title><link>{original}</link>{timestamp}
                <atom:updated>2026-12-28T15:00:00Z</atom:updated>
                <dc:creator>Test Reporter</dc:creator><dc:creator>Second Reporter</dc:creator>
                <description>Excluded body</description></item>
            <item><title>Duplicate</title><link>{duplicate}</link></item>
            <item><title>Unknown tracker</title><link>{canonical}?unreviewed=true</link></item>
            <item><title>Off-site item</title><link>https://example.invalid/news/123/story</link></item>
            <item><title>Missing original link</title></item>
            </channel></rss>"#
        );
        let channel = parse(feed.as_bytes(), source, NOW).unwrap_or_else(|| panic!("{id}"));
        assert_eq!(channel.items.len(), 1, "{id}");
        let item = &channel.items[0];
        assert_eq!(item.title, "First & original");
        assert_eq!(item.link, canonical);
        assert_eq!(item.published.as_deref(), published, "{id}");
        assert_eq!(
            item.creator.as_deref(),
            (id == MONITOR).then_some("Test Reporter, Second Reporter")
        );
        let page = render(source, Some(&snapshot(channel)), true);
        if let Some(credit) = credit {
            assert!(page.contains(credit), "{id}");
        }
        for excluded in [
            "Excluded body",
            "example.invalid",
            "Unknown tracker",
            "icid=rss",
        ] {
            assert!(!page.contains(excluded), "{id}: {excluded}");
        }
    }
}

#[test]
fn conversation_preserves_authors_and_discards_updates_and_content() {
    let feed = br#"<feed xmlns="http://www.w3.org/2005/Atom"><title>Academic reporting</title>
      <entry><title>Original commentary</title>
        <author><name>Test Author</name><email>private@example.invalid</email></author>
        <author><name>Second Author</name></author>
        <published>2026-12-28T14:00:00Z</published><updated>2026-12-29T14:00:00Z</updated>
        <link rel="alternate" href="https://theconversation.com/test-commentary-456" />
        <content type="html">Excluded article body</content>
      </entry>
      <entry><title>Undated</title><published>2028-01-01T00:00:00Z</published>
        <link rel="alternate" href="https://theconversation.com/another-piece-789" />
      </entry>
    </feed>"#;
    let source = SOURCES
        .iter()
        .find(|source| source.id == CONVERSATION)
        .unwrap();
    let channel = parse(feed, source, NOW).unwrap();
    assert_eq!(
        channel.items[0].published.as_deref(),
        Some("2026-12-28T14:00:00Z")
    );
    assert!(channel.items[1].published.is_none());
    let page = render(source, Some(&snapshot(channel)), false);
    assert!(page.contains("Test Author, Second Author"));
    assert!(!page.contains("private@example.invalid"));
    assert!(!page.contains("Excluded article body"));
    assert!(!page.contains("2026-12-29T14:00:00Z"));
}

fn snapshot(channel: Channel) -> Snapshot {
    Snapshot {
        channel,
        fetched: Instant::now(),
        at: "2026-12-28 23:30 UTC".to_owned(),
    }
}
