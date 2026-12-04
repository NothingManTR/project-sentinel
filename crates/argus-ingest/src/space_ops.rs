//! S-4: Uzay Operasyonları — Launch Library 2 (Küresel Roket Fırlatmaları) + NASA DSN Now (70m Derin Uzay Çanakları)
//! %100 Ücretsiz, Sıfır Anahtar.

use argus_core::types::{DsnDishLink, RocketLaunch};
use serde_json::Value;
use std::time::Duration;

pub struct SpaceOpsClient {
    http: reqwest::Client,
}

impl Default for SpaceOpsClient {
    fn default() -> Self {
        Self::new()
    }
}

impl SpaceOpsClient {
    pub fn new() -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(16))
            .user_agent("ProjectSentinel-OSINT/1.0")
            .build()
            .unwrap_or_default();
        Self { http }
    }

    pub async fn fetch_upcoming_launches(&self) -> anyhow::Result<Vec<RocketLaunch>> {
        let url = "https://ll.thespacedevs.com/2.3.0/launches/upcoming/?limit=18&mode=detailed";
        let resp = self.http.get(url).send().await?;
        if !resp.status().is_success() {
            anyhow::bail!("LaunchLibrary2 HTTP {}", resp.status());
        }
        let json: Value = resp.json().await?;
        let arr = json["results"].as_array().cloned().unwrap_or_default();
        let mut out = Vec::new();
        for item in arr {
            let pad = &item["pad"];
            let lat = pad["latitude"]
                .as_f64()
                .or_else(|| pad["latitude"].as_str().and_then(|s| s.parse().ok()))
                .unwrap_or(0.0);
            let lon = pad["longitude"]
                .as_f64()
                .or_else(|| pad["longitude"].as_str().and_then(|s| s.parse().ok()))
                .unwrap_or(0.0);
            out.push(RocketLaunch {
                id: item["id"].as_str().unwrap_or("-").to_string(),
                name: item["name"].as_str().unwrap_or("Launch").to_string(),
                provider: item["launch_service_provider"]["name"]
                    .as_str()
                    .unwrap_or("-")
                    .to_string(),
                pad_name: pad["name"].as_str().unwrap_or("-").to_string(),
                location: pad["location"]["name"].as_str().unwrap_or("-").to_string(),
                lat,
                lon,
                net_utc: item["net"].as_str().unwrap_or("-").to_string(),
                status: item["status"]["abbrev"].as_str().unwrap_or("TBD").to_string(),
                orbit: item["mission"]["orbit"]["abbrev"]
                    .as_str()
                    .unwrap_or("LEO")
                    .to_string(),
            });
        }
        Ok(out)
    }

    pub async fn fetch_nasa_dsn_now(&self) -> anyhow::Result<Vec<DsnDishLink>> {
        let url = "https://eyes.nasa.gov/dsn/data/dsn.xml";
        let resp = self.http.get(url).send().await?;
        if !resp.status().is_success() {
            anyhow::bail!("NASA DSN HTTP {}", resp.status());
        }
        let xml = crate::read_text_limited(resp, 4 * 1024 * 1024).await?;
        Ok(parse_dsn_xml(&xml))
    }
}

/// NASA DSN Now XML yanıtından aktif çanak-uzay aracı linklerini hafifçe ayrıştırır
pub fn parse_dsn_xml(xml: &str) -> Vec<DsnDishLink> {
    let mut out = Vec::new();
    let mut current_site = "DSN".to_string();
    let mut current_dish = String::new();
    let mut current_band = String::new();
    let mut current_rate = 0.0f64;
    let mut current_power = 0.0f64;
    let mut have_active_signal = false;

    for raw_tag in xml.split('<') {
        let tag = raw_tag.trim();
        if tag.starts_with("station ") {
            current_dish.clear();
            have_active_signal = false;
            if let Some(name) = extract_attr(tag, "friendlyName") {
                current_site = name;
            }
        } else if tag.starts_with("/dish") {
            current_dish.clear();
            have_active_signal = false;
        } else if tag.starts_with("dish ") {
            current_dish = extract_attr(tag, "name").unwrap_or_default();
            current_band.clear();
            current_rate = 0.0;
            current_power = 0.0;
            have_active_signal = false;
        } else if tag.starts_with("downSignal ") {
            let is_inactive = extract_attr(tag, "active").as_deref() == Some("false")
                || extract_attr(tag, "signalType").as_deref() == Some("none");
            if is_inactive && have_active_signal {
                continue;
            }
            if !is_inactive {
                have_active_signal = true;
            }
            if let Some(b) = extract_attr(tag, "band").filter(|s| !s.is_empty()) {
                current_band = b;
            }
            if let Some(r) = extract_attr(tag, "dataRate")
                .and_then(|v| v.parse::<f64>().ok())
                .filter(|v| v.is_finite() && *v >= 0.0)
            {
                current_rate = r / 1000.0; // bps -> kbps
            }
            if let Some(p) = extract_attr(tag, "power")
                .and_then(|v| v.parse::<f64>().ok())
                .filter(|v| v.is_finite())
            {
                current_power = p;
            }
        } else if tag.starts_with("target ") && !current_dish.is_empty() {
            if let Some(sc) = extract_attr(tag, "name").filter(|s| !s.is_empty()) {
                let rtt = extract_attr(tag, "rtlt")
                    .and_then(|v| v.parse::<f64>().ok())
                    .filter(|v| v.is_finite() && *v >= 0.0)
                    .unwrap_or(0.0);
                out.push(DsnDishLink {
                    site: current_site.clone(),
                    dish: current_dish.clone(),
                    spacecraft: sc,
                    signal_band: if current_band.is_empty() {
                        "X".to_string()
                    } else {
                        current_band.clone()
                    },
                    down_rate_kbps: current_rate,
                    power_dbm: current_power,
                    rtt_secs: rtt,
                });
            }
        }
    }
    out
}

fn extract_attr(tag: &str, attr: &str) -> Option<String> {
    let needle = format!("{}=\"", attr);
    let mut search_from = 0usize;
    while let Some(rel) = tag[search_from..].find(&needle) {
        let idx = search_from + rel;
        // Önceki karakter boşluk olmalı ki başka bir öznitelik adının son ekiyle çakışmasın
        let boundary_ok = idx == 0
            || tag.as_bytes()[idx - 1].is_ascii_whitespace();
        if boundary_ok {
            let rest = &tag[idx + needle.len()..];
            let end = rest.find('"')?;
            return Some(rest[..end].to_string());
        }
        search_from = idx + needle.len();
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_nasa_dsn_xml() {
        let xml = r#"<dsn>
            <station name="mdscc" friendlyName="Madrid"/>
            <dish name="DSS63">
                <downSignal active="true" signalType="data" band="X" dataRate="250000" power="-145.2"/>
                <downSignal active="false" signalType="none" band="" dataRate="0" power="0"/>
                <target name="VGR1" rtlt="165420.5"/>
            </dish>
        </dsn>"#;
        let links = parse_dsn_xml(xml);
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].site, "Madrid");
        assert_eq!(links[0].dish, "DSS63");
        assert_eq!(links[0].spacecraft, "VGR1");
        assert!((links[0].down_rate_kbps - 250.0).abs() < 0.1);
        assert!((links[0].power_dbm - (-145.2)).abs() < 0.1);
    }
}
