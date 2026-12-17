//! Wave 1 (Sentinel v5): Küresel WSPR HF Yayılım Noktaları (ClickHouse `db1.wspr.live`, 0-Anahtar)
//! Endpoint: https://db1.wspr.live/?query=... (FORMAT JSONCompact)

use argus_core::types::WsprSpot;
use chrono::{DateTime, NaiveDateTime, Utc};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;

const WSPR_LIVE_BASE: &str = "https://db1.wspr.live/";
const MAX_WSPR_BYTES: usize = 2 * 1024 * 1024;
pub const DEFAULT_WSPR_LIMIT: usize = 160;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WsprSpotData {
    pub time: String,
    pub tx_sign: String,
    pub tx_lat: f64,
    pub tx_lon: f64,
    pub rx_sign: String,
    pub rx_lat: f64,
    pub rx_lon: f64,
    pub frequency_hz: u64,
    pub band: String,
    pub snr_db: i32,
    pub distance_km: u32,
}

pub fn build_wspr_query(minutes_back: u32, limit: usize) -> String {
    let mins = minutes_back.clamp(5, 120);
    let lim = limit.clamp(10, 500);
    format!(
        "SELECT time, tx_sign, tx_lat, tx_lon, rx_sign, rx_lat, rx_lon, frequency, snr, distance \
         FROM wspr.rx \
         WHERE time > subtractMinutes(now(), {}) \
         ORDER BY time DESC \
         LIMIT {} \
         FORMAT JSONCompact",
        mins, lim
    )
}

pub fn freq_hz_to_band(freq_hz: u64) -> &'static str {
    let khz = freq_hz as f64 / 1000.0;
    if khz < 500.0 {
        "630m/LF"
    } else if khz < 2200.0 {
        "160m"
    } else if khz < 4200.0 {
        "80m"
    } else if khz < 6000.0 {
        "60m"
    } else if khz < 8000.0 {
        "40m"
    } else if khz < 11000.0 {
        "30m"
    } else if khz < 15000.0 {
        "20m"
    } else if khz < 19000.0 {
        "17m"
    } else if khz < 22000.0 {
        "15m"
    } else if khz < 26000.0 {
        "12m"
    } else if khz < 30000.0 {
        "10m"
    } else if khz < 60000.0 {
        "6m"
    } else {
        "VHF+"
    }
}

fn val_as_f64(v: &Value) -> Option<f64> {
    v.as_f64()
        .or_else(|| v.as_i64().map(|i| i as f64))
        .or_else(|| v.as_u64().map(|u| u as f64))
        .or_else(|| v.as_str().and_then(|s| s.trim().parse::<f64>().ok()))
        .filter(|f| f.is_finite())
}

fn val_as_i64(v: &Value) -> Option<i64> {
    v.as_i64()
        .or_else(|| v.as_u64().and_then(|u| i64::try_from(u).ok()))
        .or_else(|| v.as_f64().filter(|f| f.is_finite()).map(|f| f.round() as i64))
        .or_else(|| v.as_str().and_then(|s| s.trim().parse::<i64>().ok()))
}

fn val_as_u64(v: &Value) -> Option<u64> {
    v.as_u64()
        .or_else(|| v.as_i64().filter(|&i| i >= 0).map(|i| i as u64))
        .or_else(|| {
            v.as_f64()
                .filter(|f| f.is_finite() && *f >= 0.0)
                .map(|f| f.round() as u64)
        })
        .or_else(|| v.as_str().and_then(|s| s.trim().parse::<u64>().ok()))
}

fn valid_coords(lat: f64, lon: f64) -> bool {
    lat.is_finite()
        && lon.is_finite()
        && !(lat == 0.0 && lon == 0.0)
        && (-90.0..=90.0).contains(&lat)
        && (-180.0..=180.0).contains(&lon)
}

pub fn parse_wspr_json_compact(raw: &str, max_spots: usize) -> anyhow::Result<Vec<WsprSpotData>> {
    let v: Value = serde_json::from_str(raw)?;
    let rows = v["data"]
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("WSPR JSONCompact yanitinda 'data' dizisi yok"))?;

    let mut out = Vec::with_capacity(rows.len().min(max_spots));
    for row in rows {
        if out.len() >= max_spots {
            break;
        }
        let Some(cols) = row.as_array() else {
            continue;
        };
        if cols.len() < 10 {
            continue;
        }
        let time = cols[0].as_str().unwrap_or("").trim().to_string();
        let tx_sign = cols[1].as_str().unwrap_or("").trim().to_string();
        let Some(tx_lat) = val_as_f64(&cols[2]) else { continue };
        let Some(tx_lon) = val_as_f64(&cols[3]) else { continue };
        let rx_sign = cols[4].as_str().unwrap_or("").trim().to_string();
        let Some(rx_lat) = val_as_f64(&cols[5]) else { continue };
        let Some(rx_lon) = val_as_f64(&cols[6]) else { continue };
        let Some(frequency_hz) = val_as_u64(&cols[7]) else { continue };
        let snr_db = val_as_i64(&cols[8]).unwrap_or(0).clamp(-60, 60) as i32;
        let distance_km = val_as_u64(&cols[9]).unwrap_or(0).min(25_000) as u32;

        if tx_sign.is_empty()
            || rx_sign.is_empty()
            || !valid_coords(tx_lat, tx_lon)
            || !valid_coords(rx_lat, rx_lon)
            || frequency_hz == 0
        {
            continue;
        }

        out.push(WsprSpotData {
            time,
            tx_sign,
            tx_lat,
            tx_lon,
            rx_sign,
            rx_lat,
            rx_lon,
            frequency_hz,
            band: freq_hz_to_band(frequency_hz).to_string(),
            snr_db,
            distance_km,
        });
    }

    Ok(out)
}

fn parse_wspr_timestamp(raw: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(raw)
        .map(|dt| dt.with_timezone(&Utc))
        .or_else(|_| {
            NaiveDateTime::parse_from_str(raw, "%Y-%m-%d %H:%M:%S").map(|ndt| ndt.and_utc())
        })
        .unwrap_or_else(|_| Utc::now())
}

impl WsprSpotData {
    pub fn into_wspr_spot(self) -> WsprSpot {
        WsprSpot {
            timestamp: parse_wspr_timestamp(&self.time),
            tx_sign: self.tx_sign,
            tx_lat: self.tx_lat,
            tx_lon: self.tx_lon,
            rx_sign: self.rx_sign,
            rx_lat: self.rx_lat,
            rx_lon: self.rx_lon,
            freq_mhz: self.frequency_hz as f64 / 1_000_000.0,
            snr_db: self.snr_db,
            distance_km: self.distance_km as f64,
        }
    }
}

pub async fn fetch_wspr_spots(
    client: &Client,
    minutes_back: u32,
    limit: usize,
) -> anyhow::Result<Vec<WsprSpot>> {
    let sql = build_wspr_query(minutes_back, limit);
    let resp = client
        .get(WSPR_LIVE_BASE)
        .query(&[("query", sql.as_str())])
        .timeout(Duration::from_secs(14))
        .send()
        .await?;
    if !resp.status().is_success() {
        anyhow::bail!("WSPR Live HTTP {}", resp.status());
    }
    let text = crate::read_text_limited(resp, MAX_WSPR_BYTES).await?;
    let parsed = parse_wspr_json_compact(&text, limit)?;
    Ok(parsed.into_iter().map(WsprSpotData::into_wspr_spot).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_wspr_json_compact_handles_numbers_and_quoted_ints() {
        let sample = r#"{
            "meta": [
                {"name": "time", "type": "DateTime"},
                {"name": "tx_sign", "type": "String"},
                {"name": "tx_lat", "type": "Float32"},
                {"name": "tx_lon", "type": "Float32"},
                {"name": "rx_sign", "type": "String"},
                {"name": "rx_lat", "type": "Float32"},
                {"name": "rx_lon", "type": "Float32"},
                {"name": "frequency", "type": "UInt64"},
                {"name": "snr", "type": "Int8"},
                {"name": "distance", "type": "UInt16"}
            ],
            "data": [
                ["2026-12-09 19:42:00", "W1AW", 41.714, -72.727, "G4ABC", 51.507, -0.127, "14097100", -14, 5340],
                ["2026-12-09 19:40:00", "TA1DX", "41.01", "28.97", "DL3XYZ", 48.13, 11.58, 7040100, "-8", "1520"],
                ["2026-12-09 19:38:00", "", 0.0, 0.0, "BAD", 0.0, 0.0, 14097100, 0, 0]
            ],
            "rows": 3
        }"#;

        let spots = parse_wspr_json_compact(sample, 100).expect("wspr parse");
        assert_eq!(spots.len(), 2);
        assert_eq!(spots[0].tx_sign, "W1AW");
        assert_eq!(spots[0].rx_sign, "G4ABC");
        assert_eq!(spots[0].frequency_hz, 14_097_100);
        assert_eq!(spots[0].band, "20m");
        assert_eq!(spots[0].snr_db, -14);
        assert_eq!(spots[0].distance_km, 5340);

        assert_eq!(spots[1].tx_sign, "TA1DX");
        assert_eq!(spots[1].band, "40m");
        assert_eq!(spots[1].snr_db, -8);
        assert_eq!(spots[1].distance_km, 1520);
    }
}
