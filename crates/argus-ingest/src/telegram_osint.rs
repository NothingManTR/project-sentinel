//! Sentinel v3 — Anahtarsız Public Telegram OSINT & Çok Dilli Geoparser
//! (OSIRIS `src/lib/telegram.ts` + Crucix `apis/sources/telegram.mjs` esinli)
//! Bot API veya MTProto gerektirmeden `https://t.me/s/<channel>` sunucu-tarafı HTML önizlemesini
//! dengeli `<div>` taramasıyla ayrıştırır, alıntı (`js-message_reply_text`) / asıl metin (`js-message_text`)
//! ayrımını korur ve EN + TR + Kiril + Arapça yer sözlüğüyle haritaya jeokodlar.

use crate::read_text_limited;
use anyhow::Result;
use argus_core::types::TelegramOsintPost;
use futures_util::future::join_all;
use reqwest::Client;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Semaphore;

pub const DEFAULT_TELEGRAM_CHANNELS: &[&str] = &[
    "osinttechnical",
    "clashreport",
    "warmonitors",
    "intelcrab",
    "wartranslated",
    "savunmasanayist",
    "gdhdefence",
    "m5dergi",
    "ClashReportTR",
    "trmilitarynews",
    "DeepStateUA",
    "noelreports",
    "rybar",
    "intelslava",
    "GeoConfirmed",
    "DDGeopolitics",
    "Faytuks",
    "Middle_East_Spectator",
    "BellumActaNews",
    "CIG_telegram",
    "OSINTdefender",
    "auroraintel",
    "sentdefender",
    "militarysummary",
    "ukraine_now",
    "airplusnews",
    "FlightEmergency",
    "theaviationist",
    "maritime_executive",
    "bellingcat",
    "globaldefensecorp",
    "liveuamap",
    "israelradar_com",
    "IranIntl_En",
    "SouthChinaSeaMonitor",
    "TaiwanDefense",
];

/// Stratejik yer sözlüğü: (anahtar_küçük_harf, görünen_ad, iso2, lat, lon)
const GAZETTEER: &[(&str, &str, &str, f64, f64)] = &[
    ("kyiv", "Kyiv", "UA", 50.4501, 30.5234),
    ("kiev", "Kyiv", "UA", 50.4501, 30.5234),
    ("киев", "Kyiv", "UA", 50.4501, 30.5234),
    ("kharkiv", "Kharkiv", "UA", 49.9935, 36.2304),
    ("харьков", "Kharkiv", "UA", 49.9935, 36.2304),
    ("odesa", "Odesa", "UA", 46.4825, 30.7233),
    ("odessa", "Odesa", "UA", 46.4825, 30.7233),
    ("одесс", "Odesa", "UA", 46.4825, 30.7233),
    ("sevastopol", "Sevastopol", "UA", 44.6166, 33.5254),
    ("севастопол", "Sevastopol", "UA", 44.6166, 33.5254),
    ("crimea", "Crimea", "UA", 45.3453, 34.4997),
    ("крым", "Crimea", "UA", 45.3453, 34.4997),
    ("donetsk", "Donetsk", "UA", 48.0159, 37.8029),
    ("донецк", "Donetsk", "UA", 48.0159, 37.8029),
    ("zaporizhzhia", "Zaporizhzhia", "UA", 47.8388, 35.1396),
    ("belgorod", "Belgorod", "RU", 50.5997, 36.5983),
    ("белгород", "Belgorod", "RU", 50.5997, 36.5983),
    ("kursk", "Kursk", "RU", 51.7373, 36.1873),
    ("курск", "Kursk", "RU", 51.7373, 36.1873),
    ("moscow", "Moscow", "RU", 55.7558, 37.6173),
    ("москв", "Moscow", "RU", 55.7558, 37.6173),
    ("novorossiysk", "Novorossiysk", "RU", 44.7235, 37.7687),
    ("black sea", "Black Sea", "UA", 43.4, 34.2),
    ("karadeniz", "Black Sea", "TR", 43.2, 34.5),
    ("istanbul", "Istanbul", "TR", 41.0082, 28.9784),
    ("ankara", "Ankara", "TR", 39.9334, 32.8597),
    ("incirlik", "Incirlik AB", "TR", 37.0021, 35.4259),
    ("bosphorus", "Bosphorus", "TR", 41.12, 29.08),
    ("gaza", "Gaza", "IL", 31.5017, 34.4668),
    ("غزة", "Gaza", "IL", 31.5017, 34.4668),
    ("tel aviv", "Tel Aviv", "IL", 32.0853, 34.7818),
    ("haifa", "Haifa", "IL", 32.7940, 34.9896),
    ("jerusalem", "Jerusalem", "IL", 31.7683, 35.2137),
    ("beirut", "Beirut", "LB", 33.8938, 35.5018),
    ("بيروت", "Beirut", "LB", 33.8938, 35.5018),
    ("damascus", "Damascus", "SY", 33.5138, 36.2765),
    ("دمشق", "Damascus", "SY", 33.5138, 36.2765),
    ("aleppo", "Aleppo", "SY", 36.2021, 37.1343),
    ("tartus", "Tartus", "SY", 34.8890, 35.8866),
    ("tehran", "Tehran", "IR", 35.6892, 51.3890),
    ("طهران", "Tehran", "IR", 35.6892, 51.3890),
    ("isfahan", "Isfahan", "IR", 32.6546, 51.6680),
    ("bandar abbas", "Bandar Abbas", "IR", 27.1832, 56.2666),
    ("hormuz", "Strait of Hormuz", "IR", 26.5667, 56.2500),
    ("hürmüz", "Strait of Hormuz", "IR", 26.5667, 56.2500),
    ("baghdad", "Baghdad", "IQ", 33.3152, 44.3661),
    ("erbil", "Erbil", "IQ", 36.1911, 44.0092),
    ("sanaa", "Sanaa", "YE", 15.3694, 44.1910),
    ("hodeidah", "Hodeidah", "YE", 14.7978, 42.9545),
    ("red sea", "Red Sea", "YE", 18.0, 40.0),
    ("kızıldeniz", "Red Sea", "YE", 18.0, 40.0),
    ("bab el-mandeb", "Bab el-Mandeb", "YE", 12.5833, 43.3333),
    ("suez", "Suez Canal", "EG", 30.5852, 32.2654),
    ("riyadh", "Riyadh", "SA", 24.7136, 46.6753),
    ("taipei", "Taipei", "TW", 25.0330, 121.5654),
    ("taiwan", "Taiwan Strait", "TW", 24.2, 119.8),
    ("south china sea", "South China Sea", "CN", 12.0, 114.0),
    ("beijing", "Beijing", "CN", 39.9042, 116.4074),
    ("pyongyang", "Pyongyang", "KP", 39.0392, 125.7625),
    ("seoul", "Seoul", "KR", 37.5665, 126.9780),
    ("khartoum", "Khartoum", "SD", 15.5007, 32.5599),
    ("kaliningrad", "Kaliningrad", "RU", 54.7104, 20.4522),
    ("baltic", "Baltic Sea", "PL", 56.0, 19.0),
    ("cyprus", "Cyprus", "CY", 35.1264, 33.4299),
    ("akrotiri", "RAF Akrotiri", "CY", 34.5904, 32.9879),
    ("eastern med", "Eastern Med", "CY", 34.8, 33.2),
];

/// Verilen metni çok dilli sözlükle tarayıp en güçlü yer eşleşmesini döner.
pub fn geoparse_text(text: &str) -> Option<(String, String, f64, f64)> {
    let low = text.to_lowercase();
    for &(needle, display, cc, lat, lon) in GAZETTEER {
        if low.contains(needle) {
            return Some((display.to_string(), cc.to_string(), lat, lon));
        }
    }
    None
}

fn decode_html_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'&' {
            if let Some(semi) = s[i..].find(';') {
                if semi <= 12 {
                    let body = &s[i + 1..i + semi];
                    let decoded = match body {
                        "amp" => Some("&".to_string()),
                        "lt" => Some("<".to_string()),
                        "gt" => Some(">".to_string()),
                        "quot" => Some("\"".to_string()),
                        "apos" | "#39" => Some("'".to_string()),
                        "nbsp" => Some(" ".to_string()),
                        "ndash" => Some("-".to_string()),
                        "mdash" => Some("—".to_string()),
                        "hellip" => Some("...".to_string()),
                        _ if body.starts_with("#x") || body.starts_with("#X") => {
                            u32::from_str_radix(&body[2..], 16)
                                .ok()
                                .and_then(char::from_u32)
                                .map(|c| c.to_string())
                        }
                        _ if body.starts_with('#') => body[1..]
                            .parse::<u32>()
                            .ok()
                            .and_then(char::from_u32)
                            .map(|c| c.to_string()),
                        _ => None,
                    };
                    if let Some(d) = decoded {
                        out.push_str(&d);
                        i += semi + 1;
                        continue;
                    }
                }
            }
        }
        let ch = s[i..].chars().next().unwrap_or(' ');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn strip_html_tags(html: &str) -> String {
    let mut with_nl = String::with_capacity(html.len());
    let mut in_tag = false;
    let mut tag_buf = String::new();
    for ch in html.chars() {
        if ch == '<' {
            in_tag = true;
            tag_buf.clear();
        } else if ch == '>' && in_tag {
            in_tag = false;
            let tl = tag_buf.to_lowercase();
            if tl.starts_with("br") || tl.starts_with("/p") || tl.starts_with("/div") {
                with_nl.push('\n');
            }
        } else if in_tag {
            if tag_buf.len() < 16 {
                tag_buf.push(ch);
            }
        } else {
            with_nl.push(ch);
        }
    }
    let decoded = decode_html_entities(&with_nl);
    decoded
        .lines()
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// `open_at` konumunda başlayan `<div ...>` etiketinin dengeli iç HTML'ini döndürür.
fn extract_balanced_div_inner(html: &str, open_at: usize) -> Option<&str> {
    let gt = html[open_at..].find('>')? + open_at;
    let mut pos = gt + 1;
    let mut depth = 1usize;
    let bytes = html.as_bytes();
    while pos < bytes.len() {
        let Some(rel_lt) = html[pos..].find('<') else {
            break;
        };
        let tag_start = pos + rel_lt;
        let tb = &bytes[tag_start..];
        if tb.get(1..4).is_some_and(|b| b.eq_ignore_ascii_case(b"div"))
            && tb
                .get(4)
                .is_some_and(|b| b.is_ascii_whitespace() || *b == b'>' || *b == b'/')
        {
            depth += 1;
        } else if tb
            .get(1..5)
            .is_some_and(|b| b.eq_ignore_ascii_case(b"/div"))
            && tb
                .get(5)
                .is_none_or(|b| b.is_ascii_whitespace() || *b == b'>')
        {
            depth -= 1;
            if depth == 0 {
                return Some(&html[gt + 1..tag_start]);
            }
        }
        pos = tag_start + 1;
    }
    None
}

fn find_attr_value<'a>(fragment: &'a str, attr: &str) -> Option<&'a str> {
    let needle = format!("{}=\"", attr);
    let start = fragment.find(&needle)? + needle.len();
    let end = fragment[start..].find('"')? + start;
    Some(&fragment[start..end])
}

fn parse_views(raw: &str) -> Option<u64> {
    let s = raw.trim().to_uppercase();
    if let Some(num) = s.strip_suffix('K') {
        return num.trim().parse::<f64>().ok().map(|v| (v * 1_000.0) as u64);
    }
    if let Some(num) = s.strip_suffix('M') {
        return num
            .trim()
            .parse::<f64>()
            .ok()
            .map(|v| (v * 1_000_000.0) as u64);
    }
    s.parse::<u64>().ok()
}

fn detect_breaking(text: &str) -> bool {
    let low = text.to_lowercase();
    let prefixes = [
        "breaking",
        "urgent",
        "just in",
        "flash",
        "срочно",
        "молния",
        "son dakika",
        "acil",
        "عاجل",
    ];
    prefixes.iter().any(|p| low.contains(p))
}

/// `https://t.me/s/<channel>` HTML sayfasından Telegram gönderilerini güvenli şekilde ayrıştırır.
/// - Gerçek `datetime` olmayan gönderiler düşürülür (back-dating yapılmaz).
/// - Alıntı (`js-message_reply_text`) asla gönderinin kendi metni sayılmaz.
pub fn parse_telegram_channel_html(channel: &str, html: &str) -> Vec<TelegramOsintPost> {
    let mut posts = Vec::new();
    let marker = "tgme_widget_message_wrap";
    let mut search_from = 0usize;

    while let Some(rel) = html[search_from..].find(marker) {
        let mpos = search_from + rel;
        let next_pos = html[mpos + marker.len()..]
            .find(marker)
            .map(|off| mpos + marker.len() + off)
            .unwrap_or(html.len());
        let block = &html[mpos..next_pos];
        search_from = next_pos;

        // 1. data-post="channel/12345"
        let Some(data_post) = find_attr_value(block, "data-post") else {
            continue;
        };
        if !data_post.contains('/') {
            continue;
        }

        // 2. Gerçek ISO timestamp (<time datetime="...">) zorunlu
        let Some(time_idx) = block.find("<time ") else {
            continue;
        };
        let Some(published_at) = find_attr_value(&block[time_idx..], "datetime") else {
            continue;
        };
        if published_at.len() < 10 {
            continue;
        }

        // 3. Yalnızca asıl mesaj gövdesi (`js-message_text`), `js-message_reply_text` HARİÇ!
        let mut text = String::new();
        let mut scan = 0usize;
        while let Some(trel) = block[scan..].find("js-message_text") {
            let abs = scan + trel;
            // Geriye doğru en yakın `<div` açılışını bul (ASCII '>' sınırında güvenli dilim)
            if let Some(div_open) = block[..abs].rfind("<div") {
                let tag_end = block[div_open..]
                    .find('>')
                    .map(|off| div_open + off + 1)
                    .unwrap_or(abs + "js-message_text".len());
                let tag_header = &block[div_open..tag_end];
                if !tag_header.contains("js-message_reply_text") {
                    if let Some(inner) = extract_balanced_div_inner(block, div_open) {
                        let cleaned = strip_html_tags(inner);
                        if !cleaned.is_empty() {
                            text = cleaned;
                            break;
                        }
                    }
                }
            }
            scan = abs + 15;
        }
        if text.is_empty() {
            continue;
        }

        // 4. Views (<span class="tgme_widget_message_views">12.4K</span>)
        let views = block.find("tgme_widget_message_views").and_then(|vi| {
            let gt = block[vi..].find('>')? + vi + 1;
            let end = block[gt..].find('<')? + gt;
            parse_views(&block[gt..end])
        });

        let headline = text
            .lines()
            .next()
            .unwrap_or(&text)
            .chars()
            .take(140)
            .collect::<String>();
        let is_breaking = detect_breaking(&text);
        let geo = geoparse_text(&text);

        posts.push(TelegramOsintPost {
            id: data_post.to_string(),
            channel: channel.to_string(),
            url: format!("https://t.me/{}", data_post),
            published_at: published_at.to_string(),
            headline,
            text,
            is_breaking,
            views,
            lat: geo.as_ref().map(|g| g.2),
            lon: geo.as_ref().map(|g| g.3),
            country_code: geo.as_ref().map(|g| g.1.clone()),
            location_name: geo.as_ref().map(|g| g.0.clone()),
        });
    }

    posts.reverse(); // En yeni gönderi en üstte
    posts
}

pub struct TelegramOsintClient {
    http: Client,
}

impl Default for TelegramOsintClient {
    fn default() -> Self {
        Self::new()
    }
}

impl TelegramOsintClient {
    pub fn new() -> Self {
        let http = Client::builder()
            .user_agent("Mozilla/5.0 (X11; Linux x86_64) ProjectSentinel/3.0")
            .timeout(Duration::from_secs(5))
            .build()
            .unwrap_or_else(|_| Client::new());
        Self { http }
    }

    pub async fn fetch_channel(&self, channel: &str) -> Result<Vec<TelegramOsintPost>> {
        let clean = channel.trim().trim_start_matches('@');
        if clean.is_empty()
            || !clean
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_')
        {
            anyhow::bail!("Gecersiz Telegram kanal adi: {}", channel);
        }
        let url = format!("https://t.me/s/{}", clean);
        let resp = self
            .http
            .get(&url)
            .timeout(Duration::from_secs(5))
            .send()
            .await?;
        if !resp.status().is_success() {
            anyhow::bail!("Telegram {} HTTP {}", clean, resp.status());
        }
        let html = read_text_limited(resp, 1_500_000).await?;
        Ok(parse_telegram_channel_html(clean, &html))
    }

    pub async fn fetch_channels(&self, channels: &[String]) -> Vec<TelegramOsintPost> {
        let sem = Arc::new(Semaphore::new(6));
        let futs = channels.iter().map(|ch| {
            let sem = Arc::clone(&sem);
            let ch = ch.as_str();
            async move {
                let Ok(_permit) = sem.acquire().await else {
                    return Vec::new();
                };
                match tokio::time::timeout(Duration::from_secs(5), self.fetch_channel(ch)).await {
                    Ok(Ok(mut posts)) => {
                        posts.truncate(12);
                        posts
                    }
                    _ => Vec::new(),
                }
            }
        });
        let results = join_all(futs).await;
        let mut all: Vec<TelegramOsintPost> = results.into_iter().flatten().collect();
        all.sort_by(|a, b| b.published_at.cmp(&a.published_at));
        all.truncate(220);
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_telegram_parser_reply_isolation_album_and_geoparser() {
        let html = r#"
        <div class="tgme_widget_message_wrap">
          <div class="tgme_widget_message" data-post="osinttechnical/9001">
            <div class="tgme_widget_message_reply">
              <div class="tgme_widget_message_text js-message_reply_text">Quoted parent in Moscow</div>
            </div>
            <div class="tgme_widget_message_text js-message_text">BREAKING: Air defense engaged over <b>Sevastopol</b><br/><div>Nested album caption &amp; update</div></div>
            <span class="tgme_widget_message_views">42.5K</span>
            <time datetime="2026-12-07T21:15:00+00:00"></time>
          </div>
        </div>
        <div class="tgme_widget_message_wrap">
          <div class="tgme_widget_message" data-post="osinttechnical/9002">
            <div class="tgme_widget_message_text js-message_text">No timestamp post should be dropped</div>
          </div>
        </div>
        "#;

        let posts = parse_telegram_channel_html("osinttechnical", html);
        assert_eq!(posts.len(), 1);
        let p = &posts[0];
        assert_eq!(p.id, "osinttechnical/9001");
        assert!(p.is_breaking);
        assert!(p.text.contains("Sevastopol"));
        assert!(p.text.contains("Nested album caption & update"));
        assert!(!p.text.contains("Quoted parent"), "reply text must never leak into post body");
        assert_eq!(p.views, Some(42_500));
        assert_eq!(p.country_code.as_deref(), Some("UA"));
        assert_eq!(p.location_name.as_deref(), Some("Sevastopol"));
    }

    #[test]
    fn test_multilingual_geoparse() {
        let ru = geoparse_text("СРОЧНО: ПВО работает в Белгороде").expect("RU geo");
        assert_eq!(ru.1, "RU");
        let ar = geoparse_text("عاجل: غارة جوية في بيروت").expect("AR geo");
        assert_eq!(ar.1, "LB");
    }

    #[test]
    fn test_telegram_parser_handles_multibyte_emoji_tags_without_panic() {
        let html = r##"
        <div class="tgme_widget_message_wrap">
          <div class="tgme_widget_message" data-post="clashreport/777">
            <div class="tgme_widget_message_text js-message_text"><i class="emoji"><b>⚡</b></i><a href="#">⚡</a>BREAKING: Strike near <b>⚡Kyiv</b></div>
            <time datetime="2026-12-08T00:10:00+00:00"></time>
          </div>
        </div>
        "##;
        let posts = parse_telegram_channel_html("clashreport", html);
        assert_eq!(posts.len(), 1);
        assert!(posts[0].is_breaking);
        assert_eq!(posts[0].country_code.as_deref(), Some("UA"));
    }

    #[test]
    fn test_default_telegram_channels_expanded() {
        assert!(
            DEFAULT_TELEGRAM_CHANNELS.len() >= 30,
            "expected >= 30 default channels, got {}",
            DEFAULT_TELEGRAM_CHANNELS.len()
        );
        let unique: std::collections::HashSet<&str> =
            DEFAULT_TELEGRAM_CHANNELS.iter().copied().collect();
        assert_eq!(
            unique.len(),
            DEFAULT_TELEGRAM_CHANNELS.len(),
            "DEFAULT_TELEGRAM_CHANNELS must not contain duplicates"
        );
        assert!(unique.len() >= 30);
    }
}
