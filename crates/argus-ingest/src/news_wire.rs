use argus_core::types::{OsintNews, ThreatSeverity};
use chrono::{DateTime, Utc};
use futures_util::future::join_all;
use quick_xml::events::Event;
use quick_xml::reader::Reader;

fn stable_news_id(source: &str, link: &str, title: &str) -> String {
    let key = if !link.trim().is_empty() {
        link.trim()
    } else {
        title.trim()
    };
    // 64-bit FNV-1a sabit özet (yenilemeler arası kararlı kimlik)
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in source.as_bytes().iter().chain(b"|").chain(key.as_bytes()) {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{}-{:016x}", source, hash)
}

pub fn parse_rss_items(source_name: &str, xml_text: &str) -> Vec<OsintNews> {
    let mut items = Vec::new();
    let mut reader = Reader::from_str(xml_text);
    reader.config_mut().trim_text(false);

    let mut in_item = false;
    let mut active_field: Option<&'static str> = None;
    let mut have_title = false;
    let mut have_link = false;
    let mut have_pub_date = false;
    let mut title = String::new();
    let mut link = String::new();
    let mut pub_date = String::new();

    let mut buf = Vec::new();
    while let Ok(event) = reader.read_event_into(&mut buf) {
        match event {
            Event::Start(e) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if name == "item" {
                    in_item = true;
                    active_field = None;
                    have_title = false;
                    have_link = false;
                    have_pub_date = false;
                    title.clear();
                    link.clear();
                    pub_date.clear();
                } else if in_item {
                    active_field = match name.as_str() {
                        "title" if !have_title => Some("title"),
                        "link" if !have_link => Some("link"),
                        "pubDate" if !have_pub_date => Some("pubDate"),
                        _ => None,
                    };
                }
            }
            Event::Text(e) => {
                if let Some(field) = active_field {
                    let text = e.unescape().unwrap_or_default();
                    match field {
                        "title" => title.push_str(&text),
                        "link" => link.push_str(&text),
                        "pubDate" => pub_date.push_str(&text),
                        _ => {}
                    }
                }
            }
            Event::CData(e) => {
                if let Some(field) = active_field {
                    let text = String::from_utf8_lossy(e.as_ref());
                    match field {
                        "title" => title.push_str(&text),
                        "link" => link.push_str(&text),
                        "pubDate" => pub_date.push_str(&text),
                        _ => {}
                    }
                }
            }
            Event::End(e) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                match name.as_str() {
                    "title" if active_field == Some("title") => {
                        have_title = true;
                        active_field = None;
                    }
                    "link" if active_field == Some("link") => {
                        have_link = true;
                        active_field = None;
                    }
                    "pubDate" if active_field == Some("pubDate") => {
                        have_pub_date = true;
                        active_field = None;
                    }
                    "item" => {
                        in_item = false;
                        active_field = None;
                        let clean_title = title.trim().to_string();
                        let clean_link = link.trim().to_string();
                        if !clean_title.is_empty() {
                            let lower = clean_title.to_lowercase();
                            let severity = if lower.contains("strike")
                                || lower.contains("missile")
                                || lower.contains("kill")
                                || lower.contains("explosion")
                                || lower.contains("saldırı")
                            {
                                ThreatSeverity::Critical
                            } else if lower.contains("warning")
                                || lower.contains("threat")
                                || lower.contains("crash")
                                || lower.contains("sanction")
                                || lower.contains("kriz")
                            {
                                ThreatSeverity::Warning
                            } else if lower.contains("defense")
                                || lower.contains("military")
                                || lower.contains("army")
                                || lower.contains("navy")
                            {
                                ThreatSeverity::Advisory
                            } else {
                                ThreatSeverity::Low
                            };

                            let category = if [
                                "cyber", "hack", "cve", "ransomware", "breach", "data", "telecom",
                            ]
                            .iter()
                            .any(|k| lower.contains(k))
                            {
                                "P203 SİBER".to_string()
                            } else if [
                                "oil", "gas", "energy", "pipeline", "power", "nuclear", "grid",
                                "opec",
                            ]
                            .iter()
                            .any(|k| lower.contains(k))
                            {
                                "P204 ENERJİ".to_string()
                            } else if [
                                "missile",
                                "strike",
                                "military",
                                "war",
                                "army",
                                "navy",
                                "air force",
                                "defense",
                                "drone",
                                "attack",
                                "conflict",
                                "nato",
                            ]
                            .iter()
                            .any(|k| lower.contains(k))
                            {
                                "P202 ASKERİ/KRİZ".to_string()
                            } else {
                                "P201 KÜRESEL".to_string()
                            };

                            let published = DateTime::parse_from_rfc2822(pub_date.trim())
                                .or_else(|_| DateTime::parse_from_rfc3339(pub_date.trim()))
                                .map(|dt| dt.with_timezone(&Utc))
                                .unwrap_or_else(|_| Utc::now());

                            let id = stable_news_id(source_name, &clean_link, &clean_title);
                            items.push(OsintNews {
                                id,
                                source: source_name.to_string(),
                                title: clean_title,
                                link: clean_link,
                                published,
                                category,
                                severity,
                            });
                        }
                    }
                    _ => {
                        active_field = None;
                    }
                }
            }
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }
    items
}

pub struct NewsWireClient {
    client: reqwest::Client,
}

impl Default for NewsWireClient {
    fn default() -> Self {
        Self::new()
    }
}

impl NewsWireClient {
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(10))
                .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) ArgusOSINT")
                .build()
                .unwrap_or_default(),
        }
    }

    /// BBC, Reuters ve Defense News açık RSS akışlarından haberleri çeker
    pub async fn fetch_latest_news(&self) -> anyhow::Result<Vec<OsintNews>> {
        let sources = [
            ("BBC WORLD", "https://feeds.bbci.co.uk/news/world/rss.xml"),
            ("DEFENSE NEWS", "https://www.defensenews.com/arc/outboundfeeds/rss/?outputType=xml"),
            ("AL JAZEERA", "https://www.aljazeera.com/xml/rss/all.xml"),
        ];

        let mut all_news = Vec::new();
        let mut any_ok = false;

        let client = &self.client;
        let fetches = join_all(sources.into_iter().map(|(source_name, url)| async move {
            if let Ok(resp) = client.get(url).send().await {
                if resp.status().is_success() {
                    if let Ok(xml_text) = crate::read_text_limited(resp, 4 * 1024 * 1024).await {
                        return Some((source_name, xml_text));
                    }
                }
            }
            None
        }))
        .await;

        for fetched in fetches.into_iter().flatten() {
            any_ok = true;
            all_news.extend(parse_rss_items(fetched.0, &fetched.1));
        }

        if !any_ok {
            anyhow::bail!("RSS haber kaynaklarina erisilemedi");
        }
        Ok(all_news)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_rss_entities_and_stable_ids() {
        let xml1 = r#"<rss><channel>
            <item>
                <title>US &amp; NATO Hold Maritime Drills</title>
                <link>https://example.org/nato-drills</link>
                <pubDate>Fri, 20 Nov 2026 12:00:00 GMT</pubDate>
            </item>
        </channel></rss>"#;
        let xml2 = r#"<rss><channel>
            <item>
                <title>New Breaking Story</title>
                <link>https://example.org/new-story</link>
                <pubDate>2026-11-20T13:00:00Z</pubDate>
            </item>
            <item>
                <title>US &amp; NATO Hold Maritime Drills</title>
                <link>https://example.org/nato-drills</link>
                <pubDate>Fri, 20 Nov 2026 12:00:00 GMT</pubDate>
            </item>
        </channel></rss>"#;

        let r1 = parse_rss_items("BBC WORLD", xml1);
        let r2 = parse_rss_items("BBC WORLD", xml2);
        assert_eq!(r1.len(), 1);
        assert_eq!(r1[0].title, "US & NATO Hold Maritime Drills");
        assert_eq!(r2.len(), 2);
        // Eski haberin kimliği üstüne yeni haber eklenince değişmemeli
        assert_eq!(r1[0].id, r2[1].id);
        assert_ne!(r2[0].id, r2[1].id);
    }
}
