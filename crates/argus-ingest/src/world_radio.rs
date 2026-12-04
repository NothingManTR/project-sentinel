//! Faz 3: Dünya Radyosu Canlı Yayın Akışı (Radio Browser API — %100 Ücretsiz, Sıfır Anahtar)
//! Harita merkezine veya seçili ülkeye yakın coğrafi konumlu FM / Haber radyo istasyonlarını çeker.

use argus_core::types::WorldRadioStation;
use reqwest::Client;
use serde_json::Value;
use std::time::Duration;

const RADIO_BROWSER_MIRRORS: &[&str] = &[
    "https://de1.api.radio-browser.info/json/stations/search",
    "https://nl1.api.radio-browser.info/json/stations/search",
    "https://at1.api.radio-browser.info/json/stations/search",
];

pub async fn fetch_world_radios(
    client: &Client,
    center_lat: f64,
    center_lon: f64,
) -> anyhow::Result<Vec<WorldRadioStation>> {
    // 1) Coğrafi konumlu popüler haber/FM istasyonlarını çek (sıfır anahtar)
    let mut last_err = None;
    for base in RADIO_BROWSER_MIRRORS {
        let url = format!(
            "{}?has_geo_info=true&hidebroken=true&order=clickcount&reverse=true&limit=180",
            base
        );
        match client
            .get(&url)
            .timeout(Duration::from_secs(12))
            .header("User-Agent", "ProjectSentinel-OSINT/1.0")
            .send()
            .await
        {
            Ok(resp) if resp.status().is_success() => {
                let text = crate::read_text_limited(resp, 4 * 1024 * 1024).await?;
                let mut stations = parse_radio_browser_json(&text);
                if !stations.is_empty() {
                    // Harita merkezine yakın olanları öne sırala
                    stations.sort_by(|a, b| {
                        let da = argus_core::geo::haversine_km(center_lat, center_lon, a.lat, a.lon);
                        let db = argus_core::geo::haversine_km(center_lat, center_lon, b.lat, b.lon);
                        da.total_cmp(&db)
                    });
                    stations.truncate(90);
                    return Ok(stations);
                }
            }
            Ok(resp) => {
                last_err = Some(anyhow::anyhow!("HTTP {}", resp.status()));
            }
            Err(e) => {
                last_err = Some(e.into());
            }
        }
    }
    Err(last_err.unwrap_or_else(|| anyhow::anyhow!("Radio Browser ulasilamadi")))
}

pub fn parse_radio_browser_json(raw: &str) -> Vec<WorldRadioStation> {
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(raw) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(items.len().min(180));
    for item in items {
        let lat = item.get("geo_lat").and_then(|v| v.as_f64());
        let lon = item.get("geo_long").and_then(|v| v.as_f64());
        let (Some(lat), Some(lon)) = (lat, lon) else {
            continue;
        };
        if !lat.is_finite()
            || !lon.is_finite()
            || !(-90.0..=90.0).contains(&lat)
            || !(-180.0..=180.0).contains(&lon)
            || (lat.abs() < 0.001 && lon.abs() < 0.001)
        {
            continue;
        }
        let stream_url = item
            .get("url_resolved")
            .and_then(|v| v.as_str())
            .filter(|s| s.starts_with("http://") || s.starts_with("https://"))
            .or_else(|| {
                item.get("url")
                    .and_then(|v| v.as_str())
                    .filter(|s| s.starts_with("http://") || s.starts_with("https://"))
            });
        let Some(stream_url) = stream_url else {
            continue;
        };
        let name = item
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("RADYO")
            .trim();
        if name.is_empty() {
            continue;
        }
        let uuid = item
            .get("stationuuid")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let cc = item
            .get("countrycode")
            .and_then(|v| v.as_str())
            .unwrap_or("--")
            .to_uppercase();
        let tags = item
            .get("tags")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .chars()
            .take(40)
            .collect::<String>();
        let codec = item
            .get("codec")
            .and_then(|v| v.as_str())
            .unwrap_or("MP3")
            .to_uppercase();
        let bitrate = item.get("bitrate").and_then(|v| v.as_u64()).unwrap_or(128) as u32;
        out.push(WorldRadioStation {
            uuid,
            name: name.chars().take(36).collect(),
            country_code: cc,
            tags,
            stream_url: stream_url.to_string(),
            bitrate,
            codec,
            lat,
            lon,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_radio_browser_json() {
        let sample = r#"[
            {"stationuuid":"1","name":"TRT Haber FM","countrycode":"TR","tags":"news,talk","url_resolved":"https://example.org/trt.mp3","bitrate":128,"codec":"MP3","geo_lat":41.02,"geo_long":28.97},
            {"stationuuid":"2","name":"BadCoords","url_resolved":"https://example.org/x.mp3","geo_lat":0.0,"geo_long":0.0},
            {"stationuuid":"3","name":"NoUrl","geo_lat":40.0,"geo_long":29.0}
        ]"#;
        let list = parse_radio_browser_json(sample);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "TRT Haber FM");
        assert_eq!(list[0].country_code, "TR");
        assert_eq!(list[0].bitrate, 128);
    }
}
