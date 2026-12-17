use argus_core::types::{AuroraPoint, DrapPoint, SolarWeather};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::Value;

const DRAP_GLOBAL_URL: &str = "https://services.swpc.noaa.gov/text/drap_global_frequencies.txt";
const OVATION_AURORA_URL: &str = "https://services.swpc.noaa.gov/json/ovation_aurora_latest.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DrapPointData {
    pub lat: f64,
    pub lon: f64,
    pub freq_mhz: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuroraPointData {
    pub lat: f64,
    pub lon: f64,
    pub aurora_pct: u8,
}

pub struct NoaaSpaceClient {
    client: reqwest::Client,
}

impl Default for NoaaSpaceClient {
    fn default() -> Self {
        Self::new()
    }
}

impl NoaaSpaceClient {
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(8))
                .build()
                .unwrap_or_default(),
        }
    }

    /// NOAA SWPC Planetary K-Index ve GOES X-Ray Flare akışını canlı sorgular
    pub async fn fetch_space_weather(&self) -> anyhow::Result<SolarWeather> {
        let kp_url = "https://services.swpc.noaa.gov/products/noaa-planetary-k-index.json";
        let xray_url = "https://services.swpc.noaa.gov/json/goes/primary/xray-flares-latest.json";

        let (kp_res, xray_res) = tokio::join!(self.client.get(kp_url).send(), self.client.get(xray_url).send());

        let resp = kp_res?;
        if !resp.status().is_success() {
            anyhow::bail!("NOAA SWPC HTTP {}", resp.status());
        }

        let json: serde_json::Value = resp.json().await?;
        let kp = parse_latest_kp(&json)
            .ok_or_else(|| anyhow::anyhow!("NOAA SWPC Kp degeri ayristirilamadi"))?;

        // Gerçek GOES X-Ray Flare sınıfını çek
        let mut flare_class = "N/A".to_string();
        if let Ok(x_resp) = xray_res {
            if x_resp.status().is_success() {
                if let Ok(x_json) = x_resp.json::<serde_json::Value>().await {
                    if let Some(first) = x_json.as_array().and_then(|a| a.first()) {
                        let curr = first["current_class"].as_str().unwrap_or("");
                        let max_c = first["max_class"].as_str().unwrap_or("");
                        if !curr.is_empty() && !max_c.is_empty() {
                            flare_class = format!("{} (Max:{})", curr, max_c);
                        } else if !curr.is_empty() {
                            flare_class = curr.to_string();
                        }
                    }
                }
            }
        }

        let storm_level = if kp >= 9.0 {
            "G5 (ASIRI FIRTINA)".to_string()
        } else if kp >= 8.0 {
            "G4 (SIDDETLI FIRTINA)".to_string()
        } else if kp >= 7.0 {
            "G3 (GUCLU FIRTINA)".to_string()
        } else if kp >= 6.0 {
            "G2 (ORTA FIRTINA)".to_string()
        } else if kp >= 5.0 {
            "G1 (KUCUK FIRTINA)".to_string()
        } else {
            "G0 (SAKIN/NORMAL)".to_string()
        };

        Ok(SolarWeather {
            kp_index: kp,
            flare_class,
            storm_level,
            updated: Utc::now(),
        })
    }

    /// NOAA SWPC D-RAP (D Region Absorption Prediction) küresel HF soğurma ızgarasını çeker
    pub async fn fetch_drap_grid(&self) -> anyhow::Result<Vec<DrapPoint>> {
        let resp = self.client.get(DRAP_GLOBAL_URL).send().await?;
        if !resp.status().is_success() {
            anyhow::bail!("NOAA D-RAP HTTP {}", resp.status());
        }
        let text = crate::read_text_limited(resp, 2 * 1024 * 1024).await?;
        Ok(parse_drap_grid_text(&text, 2500)
            .into_iter()
            .map(|p| DrapPoint {
                lat: p.lat,
                lon: p.lon,
                absorption_mhz: p.freq_mhz,
            })
            .collect())
    }

    /// NOAA SWPC Ovation Aurora olasılık ızgarasını çeker (aurora >= 5)
    pub async fn fetch_ovation_aurora(&self) -> anyhow::Result<Vec<AuroraPoint>> {
        let resp = self.client.get(OVATION_AURORA_URL).send().await?;
        if !resp.status().is_success() {
            anyhow::bail!("NOAA Ovation Aurora HTTP {}", resp.status());
        }
        let text = crate::read_text_limited(resp, 4 * 1024 * 1024).await?;
        let parsed = parse_ovation_aurora_json(&text, 5, 3000)?;
        Ok(parsed
            .into_iter()
            .map(|p| AuroraPoint {
                lat: p.lat,
                lon: p.lon,
                probability: p.aurora_pct,
            })
            .collect())
    }
}

/// NOAA SWPC `drap_global_frequencies.txt` metin ızgarasını ayrıştırır.
/// Önce pozitif soğurma (`freq_mhz > 0`) noktalarını korur, kapasite altında kalarak döner.
pub fn parse_drap_grid_text(raw: &str, max_points: usize) -> Vec<DrapPointData> {
    if max_points == 0 {
        return Vec::new();
    }
    let mut longitudes: Vec<f64> = Vec::new();
    let mut active_pts: Vec<DrapPointData> = Vec::new();

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if trimmed.chars().all(|c| c == '-' || c == '=' || c == '|') {
            continue;
        }

        if longitudes.is_empty() && !trimmed.contains('|') {
            let parsed_lons: Vec<f64> = trimmed
                .split_whitespace()
                .filter_map(|tok| tok.parse::<f64>().ok())
                .filter(|v| v.is_finite() && (-180.0..=180.0).contains(v))
                .collect();
            if parsed_lons.len() >= 8 {
                longitudes = parsed_lons;
                continue;
            }
        }

        let (lat_opt, vals_str) = if let Some((left, right)) = trimmed.split_once('|') {
            (left.trim().parse::<f64>().ok(), right)
        } else if !longitudes.is_empty() {
            let mut it = trimmed.splitn(2, char::is_whitespace);
            let lat_o = it.next().and_then(|s| s.trim().parse::<f64>().ok());
            let rest = it.next().unwrap_or("");
            (lat_o, rest)
        } else {
            continue;
        };

        let Some(lat) = lat_opt.filter(|v| v.is_finite() && (-90.0..=90.0).contains(v)) else {
            continue;
        };
        if longitudes.is_empty() {
            continue;
        }

        for (col_idx, tok) in vals_str.split_whitespace().enumerate() {
            let Some(&lon) = longitudes.get(col_idx) else {
                break;
            };
            let Ok(freq_mhz) = tok.parse::<f64>() else {
                continue;
            };
            if freq_mhz.is_finite() && freq_mhz > 0.05 {
                active_pts.push(DrapPointData { lat, lon, freq_mhz });
            }
        }
    }

    active_pts.sort_by(|a, b| b.freq_mhz.total_cmp(&a.freq_mhz));
    active_pts.truncate(max_points);
    active_pts
}

/// NOAA SWPC `ovation_aurora_latest.json` verisini ayrıştırır (`[lon(0..359), lat, aurora]`).
pub fn parse_ovation_aurora_json(
    raw: &str,
    min_aurora: u8,
    max_points: usize,
) -> anyhow::Result<Vec<AuroraPointData>> {
    if max_points == 0 {
        return Ok(Vec::new());
    }
    let v: Value = serde_json::from_str(raw)?;
    let coords = v["coordinates"]
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("Ovation Aurora JSON 'coordinates' dizisi yok"))?;

    let mut pts = Vec::new();
    for entry in coords {
        let Some(arr) = entry.as_array() else {
            continue;
        };
        if arr.len() < 3 {
            continue;
        }
        let Some(raw_lon) = arr[0].as_f64().filter(|f| f.is_finite()) else {
            continue;
        };
        let Some(lat) = arr[1]
            .as_f64()
            .filter(|f| f.is_finite() && (-90.0..=90.0).contains(f))
        else {
            continue;
        };
        let aurora_u64 = arr[2]
            .as_u64()
            .or_else(|| arr[2].as_f64().filter(|f| f.is_finite() && *f >= 0.0).map(|f| f.round() as u64))
            .unwrap_or(0);
        let aurora_pct = aurora_u64.min(100) as u8;
        if aurora_pct < min_aurora {
            continue;
        }
        let lon = if raw_lon > 180.0 {
            raw_lon - 360.0
        } else {
            raw_lon
        };
        if !(-180.0..=180.0).contains(&lon) {
            continue;
        }
        pts.push(AuroraPointData {
            lat,
            lon,
            aurora_pct,
        });
    }

    pts.sort_by_key(|a| std::cmp::Reverse(a.aurora_pct));
    pts.truncate(max_points);
    Ok(pts)
}

fn parse_latest_kp(json: &serde_json::Value) -> Option<f64> {
    let arr = json.as_array()?;
    for row in arr.iter().rev() {
        let candidate = row
            .get(1)
            .or_else(|| row.get("Kp"))
            .or_else(|| row.get("kp_index"));
        if let Some(val) = candidate {
            let parsed = val
                .as_f64()
                .or_else(|| val.as_str().and_then(|s| s.trim().parse::<f64>().ok()));
            if let Some(kp) = parsed.filter(|v| v.is_finite() && (0.0..=9.5).contains(v)) {
                return Some(kp);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_latest_kp_formats_and_trailing_null() {
        let arr_fmt = serde_json::json!([
            ["time_tag", "Kp", "a_running", "station_count"],
            ["2026-11-20 12:00:00", "4.33", "32", "8"],
            ["2026-11-20 15:00:00", null, null, "0"]
        ]);
        assert_eq!(parse_latest_kp(&arr_fmt), Some(4.33));

        let obj_fmt = serde_json::json!([
            {"time_tag": "2026-11-20T15:00:00Z", "Kp": 5.67}
        ]);
        assert_eq!(parse_latest_kp(&obj_fmt), Some(5.67));
    }

    #[test]
    fn test_parse_drap_grid_text() {
        let sample = "\
# Product: Global D-RAP
# Valid at: 2026-12-09 19:50 UTC
       -178  -120   -60     0    60   120   150   178
----------------------------------------------------
  70 |  0.0   0.0   1.5  12.4   3.2   0.0   0.0   0.0
  35 |  0.0   0.0   0.0   0.0  18.6   5.1   0.0   0.0
";
        let pts = parse_drap_grid_text(sample, 100);
        assert_eq!(pts.len(), 5);
        assert_eq!(pts[0].lat, 35.0);
        assert_eq!(pts[0].lon, 60.0);
        assert!((pts[0].freq_mhz - 18.6).abs() < 1e-6);
        assert_eq!(pts[1].lat, 70.0);
        assert_eq!(pts[1].lon, 0.0);
        assert!((pts[1].freq_mhz - 12.4).abs() < 1e-6);
    }

    #[test]
    fn test_parse_ovation_aurora_json() {
        let sample = r#"{
            "Observation Time": "2026-12-09T19:45:00Z",
            "Forecast Time": "2026-12-09T20:25:00Z",
            "Data Format": "[Longitude, Latitude, Aurora]",
            "coordinates": [
                [0, 65, 0],
                [25, 68, 42],
                [350, 70, 78],
                [180, -72, 15]
            ]
        }"#;
        let pts = parse_ovation_aurora_json(sample, 5, 100).expect("aurora parse");
        assert_eq!(pts.len(), 3);
        assert_eq!(pts[0].aurora_pct, 78);
        assert_eq!(pts[0].lon, -10.0); // 350 -> -10
        assert_eq!(pts[0].lat, 70.0);
        assert_eq!(pts[1].aurora_pct, 42);
        assert_eq!(pts[1].lon, 25.0);
    }
}
