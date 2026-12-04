//! War Monitor Özel İstihbarat Akışları:
//! - W-1: Canlı Çatışma Cephe Hattı Poligonları (DeepStateMap açık GeoJSON aynası)
//! - W-3: Polymarket Jeopolitik Risk & Kriz Olasılıkları (Gamma API - Sıfır Anahtar)
//! - W-4: OONI Küresel İnternet Sansürü / Uygulama Engelleme Ölçümleri (Sıfır Anahtar)

use argus_core::types::{CensorshipEvent, FrontlineZone, GeoMarketOdds};
use serde_json::Value;
use std::time::Duration;

pub struct WarMonitorClient {
    http: reqwest::Client,
}

impl Default for WarMonitorClient {
    fn default() -> Self {
        Self::new()
    }
}

impl WarMonitorClient {
    pub fn new() -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .user_agent("ProjectSentinel-OSINT/1.0")
            .build()
            .unwrap_or_default();
        Self { http }
    }

    /// W-3: Polymarket Gamma API'den aktif jeopolitik/savaş/boğaz kriz olasılıklarını çeker (%100 ücretsiz, sıfır anahtar)
    pub async fn fetch_polymarket_geopolitics(&self) -> anyhow::Result<Vec<GeoMarketOdds>> {
        let url = "https://gamma-api.polymarket.com/events?tag_slug=geopolitics&active=true&closed=false&limit=24&order=volume24hr&ascending=false";
        let resp = self.http.get(url).send().await?;
        if !resp.status().is_success() {
            anyhow::bail!("Polymarket HTTP {}", resp.status());
        }
        let json: Value = resp.json().await?;
        Ok(parse_polymarket_events(&json))
    }

    /// W-4: OONI API üzerinden kritik bölgelerdeki anlık internet sansürü/anomali ölçümlerini çeker (%100 ücretsiz)
    pub async fn fetch_ooni_censorship(&self) -> anyhow::Result<Vec<CensorshipEvent>> {
        let url = "https://api.ooni.io/api/v1/measurements?anomaly=true&limit=40&order_by=measurement_start_time&order=desc";
        let resp = self.http.get(url).send().await?;
        if !resp.status().is_success() {
            anyhow::bail!("OONI API HTTP {}", resp.status());
        }
        let json: Value = resp.json().await?;
        Ok(parse_ooni_measurements(&json))
    }

    /// W-1: Canlı DeepStateMap API + açık GeoJSON aynasından güncel cephe poligonlarını çeker (sıfır anahtar)
    pub async fn fetch_frontline_geojson(&self) -> anyhow::Result<Vec<FrontlineZone>> {
        let urls = [
            "https://deepstatemap.live/api/history/last",
            "https://raw.githubusercontent.com/cyterat/deepstate-map-data/main/data/latest.geojson",
            "https://raw.githubusercontent.com/cyterat/deepstate-map-data/master/data/latest.geojson",
        ];
        for url in urls {
            if let Ok(resp) = self.http.get(url).send().await {
                if resp.status().is_success() {
                    if let Ok(bytes) = crate::read_bytes_limited(resp, 16 * 1024 * 1024).await {
                        if let Ok(json) = serde_json::from_slice::<Value>(&bytes) {
                            let geo = json.get("map").unwrap_or(&json);
                            let zones = parse_frontline_geojson(geo);
                            if !zones.is_empty() {
                                return Ok(zones);
                            }
                        }
                    }
                }
            }
        }
        anyhow::bail!("DeepStateMap GeoJSON aynasi su an ulasilamiyor")
    }
}

pub fn parse_polymarket_events(json: &Value) -> Vec<GeoMarketOdds> {
    let Some(events) = json.as_array() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for ev in events {
        let Some(markets) = ev["markets"].as_array() else {
            continue;
        };
        // Her olayın en yüksek hacimli / ana pazarını al
        let best = markets.iter().max_by(|a, b| {
            let va = a["volumeNum"]
                .as_f64()
                .or_else(|| a["volume"].as_str().and_then(|s| s.parse().ok()))
                .unwrap_or(0.0);
            let vb = b["volumeNum"]
                .as_f64()
                .or_else(|| b["volume"].as_str().and_then(|s| s.parse().ok()))
                .unwrap_or(0.0);
            va.partial_cmp(&vb).unwrap_or(std::cmp::Ordering::Equal)
        });
        let Some(m) = best else { continue };
        let question = m["question"]
            .as_str()
            .or_else(|| ev["title"].as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        if question.is_empty() {
            continue;
        }
        let yes_prob = parse_yes_probability(m).unwrap_or(0.0) * 100.0;
        let vol = m["volumeNum"]
            .as_f64()
            .or_else(|| m["volume"].as_str().and_then(|s| s.parse().ok()))
            .or_else(|| ev["volume"].as_f64())
            .unwrap_or(0.0);
        let chg = m["oneDayPriceChange"].as_f64().unwrap_or(0.0) * 100.0;
        out.push(GeoMarketOdds {
            id: m["id"].as_str().unwrap_or("-").to_string(),
            question,
            yes_prob_pct: yes_prob.clamp(0.0, 100.0),
            volume_usd: vol,
            change_24h_pct: chg,
            end_date: m["endDate"]
                .as_str()
                .unwrap_or("-")
                .chars()
                .take(10)
                .collect(),
        });
        if out.len() >= 18 {
            break;
        }
    }
    out
}

fn parse_yes_probability(market: &Value) -> Option<f64> {
    if let Some(arr) = market["outcomePrices"].as_array() {
        return arr
            .first()
            .and_then(|v| v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok())));
    }
    if let Some(raw_str) = market["outcomePrices"].as_str() {
        if let Ok(parsed) = serde_json::from_str::<Vec<Value>>(raw_str) {
            return parsed
                .first()
                .and_then(|v| v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok())));
        }
    }
    None
}

pub fn parse_ooni_measurements(json: &Value) -> Vec<CensorshipEvent> {
    let Some(arr) = json["results"].as_array() else {
        return Vec::new();
    };
    let mut grouped: std::collections::BTreeMap<(String, String), CensorshipEvent> =
        std::collections::BTreeMap::new();
    for item in arr {
        let cc = item["probe_cc"].as_str().unwrap_or("??").to_uppercase();
        let test = item["test_name"].as_str().unwrap_or("web_connectivity");
        let input = item["input"].as_str().unwrap_or("");
        let target = if test.contains("telegram") || input.contains("telegram") {
            "Telegram".to_string()
        } else if test.contains("whatsapp") || input.contains("whatsapp") {
            "WhatsApp".to_string()
        } else if test.contains("signal") || input.contains("signal") {
            "Signal".to_string()
        } else if input.contains("twitter") || input.contains("x.com") {
            "Twitter/X".to_string()
        } else if !input.is_empty() {
            input
                .trim_start_matches("https://")
                .trim_start_matches("http://")
                .split('/')
                .next()
                .unwrap_or(test)
                .chars()
                .take(24)
                .collect()
        } else {
            test.to_string()
        };
        let confirmed = item["confirmed"].as_bool().unwrap_or(false);
        let ts = item["measurement_start_time"]
            .as_str()
            .unwrap_or("-")
            .to_string();

        let key = (cc.clone(), target.clone());
        let entry = grouped.entry(key).or_insert_with(|| CensorshipEvent {
            country_code: cc,
            target,
            test_name: test.to_string(),
            anomaly_count: 0,
            confirmed_blocked: false,
            measured_at: ts,
        });
        entry.anomaly_count += 1;
        if confirmed {
            entry.confirmed_blocked = true;
        }
    }
    let mut list: Vec<CensorshipEvent> = grouped.into_values().collect();
    list.sort_by(|a, b| {
        b.confirmed_blocked
            .cmp(&a.confirmed_blocked)
            .then_with(|| b.anomaly_count.cmp(&a.anomaly_count))
    });
    list.truncate(24);
    list
}

pub fn parse_frontline_geojson(json: &Value) -> Vec<FrontlineZone> {
    let Some(feats) = json["features"].as_array() else {
        return Vec::new();
    };
    let mut zones = Vec::new();
    for feat in feats {
        let props = &feat["properties"];
        let name = props["name"]
            .as_str()
            .unwrap_or("Cephe Bolgesi")
            .to_string();
        let fill = props["fill"].as_str().unwrap_or("").to_lowercase();
        let up = name.to_uppercase();
        let faction = if fill.contains("a52714")
            || fill.contains("880e4f")
            || up.contains("OCCUPIED")
            || up.contains("RUSSIA")
        {
            "OCCUPIED"
        } else if fill.contains("bcaaa4") || up.contains("CONTESTED") || up.contains("GRAY") {
            "CONTESTED"
        } else if fill.contains("0f9d58") || up.contains("LIBERATED") {
            "LIBERATED"
        } else {
            "OCCUPIED"
        };

        let geom = &feat["geometry"];
        let gtype = geom["type"].as_str().unwrap_or("");
        if gtype == "Polygon" {
            if let Some(ring) = geom["coordinates"]
                .as_array()
                .and_then(|rings| rings.first())
                .and_then(|r| r.as_array())
            {
                let pts = downsample_ring(ring, 80);
                if pts.len() >= 3 {
                    zones.push(FrontlineZone {
                        name: name.clone(),
                        faction: faction.to_string(),
                        polygon: pts,
                    });
                }
            }
        } else if gtype == "MultiPolygon" {
            if let Some(polys) = geom["coordinates"].as_array() {
                for poly in polys.iter().take(18) {
                    if let Some(ring) = poly
                        .as_array()
                        .and_then(|rings| rings.first())
                        .and_then(|r| r.as_array())
                    {
                        let pts = downsample_ring(ring, 60);
                        if pts.len() >= 3 {
                            zones.push(FrontlineZone {
                                name: name.clone(),
                                faction: faction.to_string(),
                                polygon: pts,
                            });
                        }
                    }
                }
            }
        }
        if zones.len() >= 48 {
            break;
        }
    }
    zones
}

fn downsample_ring(ring: &[Value], max_pts: usize) -> Vec<(f64, f64)> {
    if ring.is_empty() {
        return Vec::new();
    }
    let step = (ring.len() / max_pts.max(4)).max(1);
    let mut pts = Vec::with_capacity(max_pts + 2);
    for (idx, pt) in ring.iter().enumerate() {
        if idx % step != 0 && idx + 1 != ring.len() {
            continue;
        }
        if let Some(pair) = pt.as_array() {
            if pair.len() >= 2 {
                if let (Some(lon), Some(lat)) = (pair[0].as_f64(), pair[1].as_f64()) {
                    if lon.is_finite() && lat.is_finite() && lon.abs() <= 180.0 && lat.abs() <= 90.0 {
                        pts.push((lon, lat));
                    }
                }
            }
        }
    }
    pts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_polymarket_and_ooni_and_frontline() {
        let pm = serde_json::json!([{
            "title": "Strait of Hormuz closure?",
            "markets": [{
                "id": "m1",
                "question": "Will Iran close Strait of Hormuz in 2026?",
                "outcomePrices": "[\"0.23\", \"0.77\"]",
                "volumeNum": 1250000.0,
                "oneDayPriceChange": 0.045,
                "endDate": "2026-12-31T00:00:00Z"
            }]
        }]);
        let odds = parse_polymarket_events(&pm);
        assert_eq!(odds.len(), 1);
        assert!((odds[0].yes_prob_pct - 23.0).abs() < 0.1);
        assert!((odds[0].change_24h_pct - 4.5).abs() < 0.1);

        let ooni = serde_json::json!({
            "results": [
                {"probe_cc": "IR", "test_name": "telegram", "confirmed": true, "measurement_start_time": "2026-11-20T12:00:00Z"},
                {"probe_cc": "IR", "test_name": "telegram", "confirmed": false, "measurement_start_time": "2026-11-20T12:05:00Z"}
            ]
        });
        let cens = parse_ooni_measurements(&ooni);
        assert_eq!(cens.len(), 1);
        assert_eq!(cens[0].country_code, "IR");
        assert_eq!(cens[0].target, "Telegram");
        assert_eq!(cens[0].anomaly_count, 2);
        assert!(cens[0].confirmed_blocked);

        let geo = serde_json::json!({
            "type": "FeatureCollection",
            "features": [{
                "properties": {"name": "Donetsk Occupied", "fill": "#a52714"},
                "geometry": {
                    "type": "Polygon",
                    "coordinates": [[[37.5, 48.0], [38.0, 48.0], [38.0, 48.5], [37.5, 48.0]]]
                }
            }]
        });
        let zones = parse_frontline_geojson(&geo);
        assert_eq!(zones.len(), 1);
        assert_eq!(zones[0].faction, "OCCUPIED");
        assert_eq!(zones[0].polygon.len(), 4);
    }
}
