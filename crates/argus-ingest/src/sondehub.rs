//! S-2: SondeHub v2 — Canlı Stratosferik Meteoroloji & Yakın-Uzay Balon Ağı (0-35 km)
//! %100 Ücretsiz, Sıfır Anahtar (`https://api.v2.sondehub.org/sondes`)

use argus_core::types::StratBalloon;
use chrono::Utc;
use serde_json::Value;
use std::time::Duration;

pub struct SondeHubClient {
    http: reqwest::Client,
}

impl Default for SondeHubClient {
    fn default() -> Self {
        Self::new()
    }
}

impl SondeHubClient {
    pub fn new() -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(16))
            .user_agent("ProjectSentinel-OSINT/1.0")
            .build()
            .unwrap_or_default();
        Self { http }
    }

    pub async fn fetch_live_balloons(&self) -> anyhow::Result<Vec<StratBalloon>> {
        let mut balloons = Vec::new();
        let mut any_ok = false;
        // Son 2 saatteki aktif radyosonde balonları + amatör yüksek irtifa balonları (paralel)
        let url = "https://api.v2.sondehub.org/sondes?last=7200";
        let hab_url = "https://api.v2.sondehub.org/amateur/telemetry?last=10800";
        let (sonde_res, hab_res) =
            tokio::join!(self.http.get(url).send(), self.http.get(hab_url).send());

        if let Ok(resp) = sonde_res {
            if resp.status().is_success() {
                if let Ok(bytes) = crate::read_bytes_limited(resp, 8 * 1024 * 1024).await {
                    if let Ok(json) = serde_json::from_slice::<Value>(&bytes) {
                        any_ok = true;
                        parse_sondehub_map(&json, false, &mut balloons);
                    }
                }
            }
        }

        if let Ok(resp) = hab_res {
            if resp.status().is_success() {
                if let Ok(bytes) = crate::read_bytes_limited(resp, 8 * 1024 * 1024).await {
                    if let Ok(json) = serde_json::from_slice::<Value>(&bytes) {
                        any_ok = true;
                        parse_sondehub_map(&json, true, &mut balloons);
                    }
                }
            }
        }

        if !any_ok {
            anyhow::bail!("SondeHub v2 API yanit vermedi");
        }

        // En yüksek irtifalı / en taze 250 balonu tut
        balloons.sort_by(|a, b| {
            b.alt_m
                .partial_cmp(&a.alt_m)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        balloons.truncate(250);
        Ok(balloons)
    }
}

pub fn parse_sondehub_map(json: &Value, is_amateur: bool, out: &mut Vec<StratBalloon>) {
    let Some(obj) = json.as_object() else {
        return;
    };
    let now = Utc::now();
    for (serial, entry) in obj {
        // Amateur telemetry bazen nested { callsign: { timestamp: { ... } } } döner
        let rec = if entry.get("lat").is_some() {
            entry
        } else if let Some(inner_map) = entry.as_object() {
            match inner_map.iter().max_by_key(|(k, _)| *k).map(|(_, v)| v) {
                Some(v) => v,
                None => continue,
            }
        } else {
            continue;
        };

        let Some(lat) = rec["lat"].as_f64() else { continue };
        let Some(lon) = rec["lon"].as_f64() else { continue };
        if !lat.is_finite()
            || !lon.is_finite()
            || lat.abs() > 90.0
            || lon.abs() > 180.0
            || (lat.abs() < 0.001 && lon.abs() < 0.001)
        {
            continue;
        }
        let alt_m = rec["alt"].as_f64().filter(|v| v.is_finite()).unwrap_or(0.0);
        let climb_mps = rec["vel_v"].as_f64().unwrap_or(0.0);
        let speed_mps = rec["vel_h"].as_f64().unwrap_or(0.0);
        let heading_deg = rec["heading"].as_f64().unwrap_or(0.0);
        let model = rec["type"]
            .as_str()
            .or_else(|| rec["subtype"].as_str())
            .unwrap_or(if is_amateur { "HAB" } else { "RS41" })
            .to_string();
        let freq_mhz = rec["frequency"].as_f64().or_else(|| rec["tx_frequency"].as_f64());
        let temp_c = rec["temp"].as_f64();

        out.push(StratBalloon {
            serial: serial.clone(),
            model,
            lat,
            lon,
            alt_m,
            climb_mps,
            speed_mps,
            heading_deg,
            freq_mhz,
            temp_c,
            is_amateur,
            updated_at: now,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_sondehub_payload() {
        let sample = serde_json::json!({
            "V2540123": {
                "lat": 41.25,
                "lon": 29.10,
                "alt": 24850.0,
                "vel_v": 5.2,
                "vel_h": 18.4,
                "heading": 115.0,
                "type": "RS41-SGP",
                "frequency": 403.5,
                "temp": -54.3
            }
        });
        let mut out = Vec::new();
        parse_sondehub_map(&sample, false, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].serial, "V2540123");
        assert!((out[0].alt_m - 24850.0).abs() < 0.1);
        assert_eq!(out[0].freq_mhz, Some(403.5));
    }
}
