//! Lecture des flux RSS 2.0 et Atom (titre, lien, résumé, date, identifiant).

use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const MAX_ENTRIES: usize = 100;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeedEntry {
    pub id: String,
    pub title: String,
    pub link: String,
    pub summary: String,
    #[serde(default)]
    pub published: Option<String>,
    #[serde(default)]
    pub published_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedFeed {
    pub title: String,
    pub entries: Vec<FeedEntry>,
}

#[derive(Debug, Default)]
struct DraftEntry {
    id: String,
    title: String,
    link: String,
    summary: String,
    published: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Capture {
    FeedTitle,
    EntryTitle,
    EntryLink,
    EntrySummary,
    EntryPublished,
    EntryId,
}

fn local_name(raw: &str) -> &str {
    raw.rsplit(':').next().unwrap_or(raw)
}

fn decode_text(raw: &str) -> String {
    quick_xml::escape::unescape(raw)
        .map(|value| value.into_owned())
        .unwrap_or_else(|_| raw.to_string())
}

fn compact(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn strip_html(raw: &str) -> String {
    let fragment = scraper::Html::parse_fragment(raw);
    let text = fragment.root_element().text().collect::<Vec<_>>().join(" ");
    let compacted = compact(&text);
    compacted.chars().take(2_000).collect()
}

fn parse_date(raw: &str) -> Option<i64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    chrono::DateTime::parse_from_rfc2822(trimmed)
        .ok()
        .or_else(|| chrono::DateTime::parse_from_rfc3339(trimmed).ok())
        .map(|datetime| datetime.timestamp_millis())
        .or_else(|| glm_memory::parse_iso8601_ms(trimmed))
}

fn attr_value(element: &BytesStart<'_>, wanted: &str) -> Option<String> {
    for attribute in element.attributes().flatten() {
        if local_name(attribute.key.as_ref()) == wanted {
            return Some(decode_text(&attribute.value));
        }
    }
    None
}

fn finish_entry(mut draft: DraftEntry) -> FeedEntry {
    let title = compact(&decode_text(&draft.title));
    let link = decode_text(&draft.link).trim().to_string();
    let summary = strip_html(&decode_text(&draft.summary));
    let published_raw = decode_text(&draft.published).trim().to_string();
    let published = if published_raw.is_empty() {
        None
    } else {
        Some(published_raw.clone())
    };
    let published_at = parse_date(&published_raw);
    if draft.id.trim().is_empty() {
        draft.id = if !link.is_empty() {
            link.clone()
        } else {
            let mut hasher = Sha256::new();
            hasher.update(title.as_bytes());
            hasher.update(b"\x1f");
            hasher.update(published_raw.as_bytes());
            hasher.update(b"\x1f");
            hasher.update(summary.as_bytes());
            let digest = hasher.finalize();
            digest.iter().map(|byte| format!("{byte:02x}")).collect()
        };
    }
    let id: String = draft.id.trim().chars().take(300).collect();
    FeedEntry {
        id,
        title: if title.is_empty() {
            link.clone()
        } else {
            title
        },
        link,
        summary,
        published,
        published_at,
    }
}

/// Analyse un flux RSS 2.0 ou Atom. Refuse un document qui n'en est pas un.
pub fn parse_feed(xml: &str) -> Result<ParsedFeed, String> {
    let trimmed = xml.trim_start_matches('\u{feff}').trim();
    if trimmed.is_empty() {
        return Err("Flux vide.".into());
    }
    if trimmed.len() > 8 * 1024 * 1024 {
        return Err("Flux trop volumineux (8 Mio maximum).".into());
    }
    let mut reader = Reader::from_str(trimmed);
    let mut feed_title = String::new();
    let mut entries: Vec<FeedEntry> = Vec::new();
    let mut current: Option<DraftEntry> = None;
    let mut entry_depth = 0usize;
    let mut capture: Option<Capture> = None;
    let mut buffer = String::new();
    let mut root_seen = false;
    let mut root_closed = false;

    loop {
        match reader.read_event() {
            Ok(Event::Start(element)) => {
                let name = local_name(element.name().as_ref()).to_string();
                if name == "item" || name == "entry" {
                    if entries.len() >= MAX_ENTRIES {
                        continue;
                    }
                    current = Some(DraftEntry::default());
                    entry_depth = 0;
                    capture = None;
                    buffer.clear();
                    continue;
                }
                if current.is_some() {
                    entry_depth += 1;
                    if entry_depth == 1 {
                        match name.as_str() {
                            "title" => {
                                begin_capture(&mut capture, &mut buffer, Capture::EntryTitle)
                            }
                            "link" => {
                                if let Some(href) = attr_value(&element, "href") {
                                    if let Some(entry) = current.as_mut() {
                                        if entry.link.trim().is_empty() {
                                            entry.link = href;
                                        }
                                    }
                                } else {
                                    begin_capture(&mut capture, &mut buffer, Capture::EntryLink);
                                }
                            }
                            "summary" | "description" | "content" => {
                                begin_capture(&mut capture, &mut buffer, Capture::EntrySummary)
                            }
                            "pubDate" | "published" | "updated" | "date" => {
                                begin_capture(&mut capture, &mut buffer, Capture::EntryPublished)
                            }
                            "guid" | "id" => {
                                begin_capture(&mut capture, &mut buffer, Capture::EntryId)
                            }
                            _ => {}
                        }
                    }
                } else if name == "channel" || name == "feed" || name == "rss" {
                    root_seen = true;
                } else if name == "title" && feed_title.is_empty() {
                    begin_capture(&mut capture, &mut buffer, Capture::FeedTitle);
                }
            }
            Ok(Event::Empty(element)) => {
                let name = local_name(element.name().as_ref()).to_string();
                if name == "channel" || name == "feed" || name == "rss" {
                    root_seen = true;
                }
                if current.is_some() && entry_depth == 0 && name == "link" {
                    if let Some(href) = attr_value(&element, "href") {
                        if let Some(entry) = current.as_mut() {
                            if entry.link.trim().is_empty() {
                                entry.link = href;
                            }
                        }
                    }
                }
            }
            Ok(Event::Text(text)) => {
                if capture.is_some() {
                    buffer.push_str(&text.xml10_content());
                }
            }
            Ok(Event::GeneralRef(reference)) => {
                if capture.is_some() {
                    let raw = reference.as_ref();
                    if let Some(value) = quick_xml::escape::resolve_predefined_entity(raw) {
                        buffer.push_str(value);
                    } else if let Some(character) = numeric_reference(raw) {
                        buffer.push(character);
                    } else {
                        buffer.push('&');
                        buffer.push_str(raw);
                        buffer.push(';');
                    }
                }
            }
            Ok(Event::CData(data)) => {
                if capture.is_some() {
                    buffer.push_str(&data.xml10_content());
                }
            }
            Ok(Event::End(element)) => {
                let name = local_name(element.name().as_ref()).to_string();
                if name == "item" || name == "entry" {
                    if let Some(draft) = current.take() {
                        if !draft.title.trim().is_empty()
                            || !draft.link.trim().is_empty()
                            || !draft.summary.trim().is_empty()
                        {
                            entries.push(finish_entry(draft));
                        }
                    }
                    entry_depth = 0;
                    capture = None;
                    buffer.clear();
                    continue;
                }
                if name == "channel" || name == "feed" || name == "rss" {
                    root_closed = true;
                }
                if current.is_some() && entry_depth > 0 {
                    if entry_depth == 1 {
                        if let Some(kind) = capture.take() {
                            let value = std::mem::take(&mut buffer);
                            if let Some(entry) = current.as_mut() {
                                match kind {
                                    Capture::EntryTitle => {
                                        if entry.title.is_empty() {
                                            entry.title = value;
                                        }
                                    }
                                    Capture::EntryLink => {
                                        if entry.link.trim().is_empty() {
                                            entry.link = value;
                                        }
                                    }
                                    Capture::EntrySummary => {
                                        if value.trim().len() > entry.summary.trim().len() {
                                            entry.summary = value;
                                        }
                                    }
                                    Capture::EntryPublished => {
                                        if entry.published.is_empty() {
                                            entry.published = value;
                                        }
                                    }
                                    Capture::EntryId => {
                                        if entry.id.is_empty() {
                                            entry.id = value;
                                        }
                                    }
                                    Capture::FeedTitle => {}
                                }
                            }
                        }
                    }
                    entry_depth = entry_depth.saturating_sub(1);
                } else if name == "title" {
                    if let Some(Capture::FeedTitle) = capture.take() {
                        let value = std::mem::take(&mut buffer);
                        if feed_title.is_empty() {
                            feed_title = compact(&decode_text(&value));
                        }
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(error) => return Err(format!("Flux XML invalide : {error}")),
            _ => {}
        }
    }
    if !root_seen {
        return Err("Document XML non reconnu comme flux RSS ou Atom.".into());
    }
    if !root_closed {
        return Err("Flux XML incomplet ou invalide.".into());
    }
    if feed_title.is_empty() {
        feed_title = "Flux RSS".to_string();
    }
    Ok(ParsedFeed {
        title: feed_title,
        entries,
    })
}

fn numeric_reference(raw: &str) -> Option<char> {
    let digits = raw.strip_prefix('#')?;
    let value = if let Some(hex) = digits.strip_prefix(['x', 'X']) {
        u32::from_str_radix(hex, 16).ok()?
    } else {
        digits.parse::<u32>().ok()?
    };
    char::from_u32(value)
}

fn begin_capture(capture: &mut Option<Capture>, buffer: &mut String, kind: Capture) {
    *capture = Some(kind);
    buffer.clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rss_with_description_and_pubdate() {
        let xml = r#"<?xml version="1.0"?>
        <rss version="2.0"><channel>
          <title>Veille Rust</title>
          <item>
            <title>Nouveautés &amp; Rust</title>
            <link>https://example.org/rust</link>
            <description><![CDATA[<p>Un <b>résumé</b> utile.</p>]]></description>
            <pubDate>Mon, 28 Dec 2026 10:00:00 +0000</pubDate>
            <guid isPermaLink="false">rust-1</guid>
          </item>
        </channel></rss>"#;
        let feed = parse_feed(xml).expect("feed");
        assert_eq!(feed.title, "Veille Rust");
        assert_eq!(feed.entries.len(), 1);
        let entry = &feed.entries[0];
        assert_eq!(entry.id, "rust-1");
        assert_eq!(entry.title, "Nouveautés & Rust");
        assert_eq!(entry.link, "https://example.org/rust");
        assert!(entry.summary.contains("résumé"));
        assert!(!entry.summary.contains('<'));
        assert!(entry.published_at.is_some());
    }

    #[test]
    fn parses_atom_with_link_href_and_updated() {
        let xml = r#"<feed xmlns="http://www.w3.org/2005/Atom">
          <title>Journal</title>
          <entry>
            <id>tag:example.org,2026:2</id>
            <title>Article Atom</title>
            <link rel="alternate" href="https://example.org/atom" />
            <updated>2026-12-28T11:30:00Z</updated>
            <summary>Texte court</summary>
          </entry>
        </feed>"#;
        let feed = parse_feed(xml).expect("feed");
        assert_eq!(feed.title, "Journal");
        assert_eq!(feed.entries[0].link, "https://example.org/atom");
        assert_eq!(feed.entries[0].summary, "Texte court");
        assert!(feed.entries[0].published_at.is_some());
    }

    #[test]
    fn rejects_non_feed_documents() {
        assert!(parse_feed("").is_err());
        assert!(parse_feed("<html><body>non</body></html>").is_err());
        assert!(parse_feed("<rss><channel>").is_err());
    }
}
