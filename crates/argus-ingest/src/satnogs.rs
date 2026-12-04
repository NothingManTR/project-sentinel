//! SENTINEL v2: SatNOGS DB Canlı Uydu Verici / Transponder Veritabanı (0-Key)
//! Kaynak: https://db.satnogs.org/api/transmitters/?format=json
//! 24 saat yerel önbellek: `~/.cache/argus-osint/satnogs_tx.json`

use anyhow::Result;
use argus_core::types::SatnogsTransmitter;
use serde::Deserialize;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

const SATNOGS_TX_URL: &str = "https://db.satnogs.org/api/transmitters/?format=json";
const MAX_CACHE_AGE_SECS: u64 = 24 * 3600;

#[derive(Debug, Deserialize)]
struct RawSatnogsTx {
    uuid: Option<String>,
    norad_cat_id: Option<u32>,
    description: Option<String>,
    mode: Option<String>,
    downlink_low: Option<f64>,
    uplink_low: Option<f64>,
    baud: Option<f64>,
    alive: Option<bool>,
    status: Option<String>,
}

pub fn cache_path() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_CACHE_HOME") {
        let t = xdg.trim();
        if !t.is_empty() {
            return PathBuf::from(t).join("argus-osint/satnogs_tx.json");
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        let t = home.trim();
        if !t.is_empty() {
            return PathBuf::from(t).join(".cache/argus-osint/satnogs_tx.json");
        }
    }
    PathBuf::from("satnogs_tx.json")
}

pub fn parse_transmitters_json(raw: &[u8]) -> Result<HashMap<u32, Vec<SatnogsTransmitter>>> {
    let items: Vec<RawSatnogsTx> = serde_json::from_slice(raw)?;
    let mut map: HashMap<u32, Vec<SatnogsTransmitter>> = HashMap::new();

    for it in items {
        let Some(norad) = it.norad_cat_id else {
            continue;
        };
        let alive = it.alive.unwrap_or(false)
            && it
                .status
                .as_deref()
                .map(|s| s.eq_ignore_ascii_case("active"))
                .unwrap_or(true);
        if !alive {
            continue;
        }
        let downlink_mhz = it
            .downlink_low
            .filter(|f| *f > 0.0)
            .map(|hz| hz / 1_000_000.0);
        let uplink_mhz = it
            .uplink_low
            .filter(|f| *f > 0.0)
            .map(|hz| hz / 1_000_000.0);
        if downlink_mhz.is_none() && uplink_mhz.is_none() {
            continue;
        }
        let entry = map.entry(norad).or_default();
        if entry.len() >= 10 {
            continue;
        }
        entry.push(SatnogsTransmitter {
            uuid: it.uuid.unwrap_or_default(),
            norad_cat_id: norad,
            description: it
                .description
                .unwrap_or_else(|| "Transponder".to_string()),
            mode: it.mode.unwrap_or_else(|| "FM".to_string()),
            downlink_mhz,
            uplink_mhz,
            baud: it.baud,
            alive,
        });
    }

    Ok(map)
}

fn load_fresh_cache() -> Option<HashMap<u32, Vec<SatnogsTransmitter>>> {
    let p = cache_path();
    let meta = fs::metadata(&p).ok()?;
    let modified = meta.modified().ok()?;
    let age = SystemTime::now().duration_since(modified).ok()?;
    if age.as_secs() > MAX_CACHE_AGE_SECS {
        return None;
    }
    let bytes = fs::read(&p).ok()?;
    serde_json::from_slice(&bytes).ok()
}

fn save_cache(map: &HashMap<u32, Vec<SatnogsTransmitter>>) {
    let p = cache_path();
    if let Some(parent) = p.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(bytes) = serde_json::to_vec(map) {
        let _ = fs::write(&p, bytes);
    }
}

/// SatNOGS canlı uydu verici kataloğunu çeker (24 saat disk önbellekli).
pub async fn fetch_satnogs_transmitters(
    force_refresh: bool,
) -> Result<HashMap<u32, Vec<SatnogsTransmitter>>> {
    if !force_refresh {
        if let Some(cached) = load_fresh_cache() {
            if !cached.is_empty() {
                return Ok(cached);
            }
        }
    }

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .user_agent("ProjectSentinel-OSINT/2.0")
        .build()?;
    let resp = client.get(SATNOGS_TX_URL).send().await?;
    if !resp.status().is_success() {
        anyhow::bail!("SatNOGS HTTP {}", resp.status());
    }
    let bytes = crate::read_bytes_limited(resp, 16 * 1024 * 1024).await?;
    let parsed = parse_transmitters_json(&bytes)?;
    if !parsed.is_empty() {
        save_cache(&parsed);
    }
    Ok(parsed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_satnogs_transmitters_json() {
        let sample = br#"[
            {
                "uuid": "tx-1",
                "norad_cat_id": 25544,
                "description": "ISS Cross Band FM Voice Repeater",
                "mode": "FM",
                "downlink_low": 437800000.0,
                "uplink_low": 145990000.0,
                "baud": null,
                "alive": true,
                "status": "active"
            },
            {
                "uuid": "tx-dead",
                "norad_cat_id": 25544,
                "description": "Dead Beacon",
                "mode": "CW",
                "downlink_low": 145825000.0,
                "alive": false,
                "status": "inactive"
            }
        ]"#;
        let map = parse_transmitters_json(sample).expect("parse satnogs");
        let iss = map.get(&25544).expect("ISS entries");
        assert_eq!(iss.len(), 1);
        assert_eq!(iss[0].mode, "FM");
        assert!((iss[0].downlink_mhz.unwrap() - 437.8).abs() < 1e-4);
    }
}
