//! Wave 1 (Sentinel v5): Open-Meteo Yüzey/Jetstream Rüzgar Izgarası, Deniz Akıntısı/Dalga & RainViewer Radar (0-Anahtar)
//! Endpoints:
//! - https://api.open-meteo.com/v1/forecast?...
//! - https://marine-api.open-meteo.com/v1/marine?...
//! - https://api.rainviewer.com/public/weather-maps.json

use argus_core::types::{MarineGridSample, RainViewerFrame, WindGridSample};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;

const OPEN_METEO_WIND_URL: &str = "https://api.open-meteo.com/v1/forecast";
const OPEN_METEO_MARINE_URL: &str = "https://marine-api.open-meteo.com/v1/marine";
const RAINVIEWER_INDEX_URL: &str = "https://api.rainviewer.com/public/weather-maps.json";
const MAX_WEATHER_BYTES: usize = 3 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WindGridData {
    pub lat: f64,
    pub lon: f64,
    pub speed_10m_kts: f64,
    pub dir_10m_deg: f64,
    pub speed_250hpa_kts: Option<f64>,
    pub dir_250hpa_deg: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarineGridData {
    pub lat: f64,
    pub lon: f64,
    pub wave_height_m: Option<f64>,
    pub wave_direction_deg: Option<f64>,
    pub current_velocity_ms: Option<f64>,
    pub current_direction_deg: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RainViewerFrameData {
    pub host: String,
    pub path: String,
    pub time: i64,
    pub is_nowcast: bool,
}

pub fn build_wind_grid_coords(aoi_lat: f64, aoi_lon: f64) -> Vec<(f64, f64)> {
    // Stratejik küresel/bölgesel kaba ızgara + AOI çevresi (toplam <= 42 nokta)
    let mut pts: Vec<(f64, f64)> = vec![
        (60.0, 25.0),   // Baltik / Finlandiya Körfezi
        (55.0, 15.0),   // Güney Baltık
        (51.5, 0.0),    // Manş / Batı Avrupa
        (45.0, 12.0),   // Kuzey İtalya / Adriyatik
        (41.0, 29.0),   // İstanbul / Karadeniz Batı
        (44.0, 34.0),   // Kırım / Karadeniz
        (36.0, 14.0),   // Orta Akdeniz
        (35.0, 33.0),   // Doğu Akdeniz / Kıbrıs
        (30.0, 32.5),   // Süveyş
        (26.5, 56.3),   // Hürmüz
        (13.0, 43.3),   // Bab el-Mandeb
        (25.0, 45.0),   // Arap Yarımadası
        (35.7, 51.4),   // Tahran / İran Platosu
        (55.8, 37.6),   // Moskova
        (48.5, 35.0),   // Dnipro / Ukrayna
        (40.7, -74.0),  // Kuzey Atlantik Batı
        (50.0, -30.0),  // Kuzey Atlantik Orta
        (35.7, 139.7),  // Tokyo / Pasifik Batı
        (24.0, 121.0),  // Tayvan Boğazı
        (1.3, 103.8),   // Malakka / Singapur
        (37.5, -122.4), // Pasifik Doğu
        (-33.9, 18.4),  // Ümit Burnu
        (-23.5, -46.6), // Güney Atlantik
        (-33.9, 151.2), // Tasman
    ];

    if aoi_lat.is_finite() && aoi_lon.is_finite() {
        for dlat in [-4.0_f64, 0.0, 4.0] {
            for dlon in [-4.0_f64, 0.0, 4.0] {
                let lat = (aoi_lat + dlat).clamp(-80.0, 80.0);
                let lon = ((aoi_lon + dlon + 180.0).rem_euclid(360.0)) - 180.0;
                if !pts.iter().any(|(a, b)| (a - lat).abs() < 1.5 && (b - lon).abs() < 1.5) {
                    pts.push((lat, lon));
                }
            }
        }
    }
    pts.truncate(42);
    pts
}

pub fn build_marine_grid_coords(aoi_lat: f64, aoi_lon: f64) -> Vec<(f64, f64)> {
    let mut pts: Vec<(f64, f64)> = vec![
        (60.0, 25.5),  // Finlandiya Körfezi
        (58.5, 20.5),  // Orta Baltık
        (55.0, 14.5),  // Güney Baltık / Bornholm
        (57.5, 10.5),  // Skagerrak / Kattegat
        (51.0, 1.5),   // Dover Boğazı / Manş
        (36.0, -5.5),  // Cebelitarık
        (36.5, 15.0),  // Orta Akdeniz
        (35.0, 26.0),  // Doğu Akdeniz / Girit
        (34.5, 34.0),  // Levanten Havzası
        (43.2, 31.0),  // Batı Karadeniz
        (43.5, 37.5),  // Doğu Karadeniz
        (31.5, 32.3),  // Port Said / Süveyş Kuzey
        (20.0, 38.5),  // Kızıldeniz Orta
        (12.6, 43.3),  // Bab el-Mandeb
        (26.5, 56.3),  // Hürmüz Boğazı
        (14.0, 65.0),  // Umman Denizi
        (1.2, 103.8),  // Malakka / Singapur Boğazı
        (15.0, 115.0), // Güney Çin Denizi
        (24.0, 119.5), // Tayvan Boğazı
        (35.0, 130.0), // Kore Boğazı
        (48.0, -25.0), // Kuzey Atlantik
        (25.0, -75.0), // Batı Atlantik / Bahamalar
        (-34.8, 18.2), // Ümit Burnu Açıkları
    ];

    if aoi_lat.is_finite() && aoi_lon.is_finite() {
        let lat = aoi_lat.clamp(-75.0, 75.0);
        let lon = aoi_lon.clamp(-180.0, 180.0);
        if !pts.iter().any(|(a, b)| (a - lat).abs() < 1.5 && (b - lon).abs() < 1.5) {
            pts.push((lat, lon));
        }
    }
    pts.truncate(30);
    pts
}

fn to_knots(val: f64, unit: &str) -> f64 {
    match unit.trim().to_ascii_lowercase().as_str() {
        "kn" | "kts" | "knots" => val,
        "m/s" | "mp/s" => val * 1.943844,
        "mph" | "mp/h" => val * 0.868976,
        _ => val * 0.539957, // Open-Meteo varsayılanı: km/h
    }
}

fn find_matching_hour_idx(times: &[Value], current_time: Option<&str>) -> usize {
    if let Some(cur) = current_time {
        let prefix = cur.get(..13).unwrap_or(cur); // "YYYY-MM-DDTHH"
        if let Some(idx) = times
            .iter()
            .position(|t| t.as_str().is_some_and(|s| s.starts_with(prefix)))
        {
            return idx;
        }
    }
    0
}

pub fn parse_open_meteo_wind_json(raw: &str) -> anyhow::Result<Vec<WindGridData>> {
    let v: Value = serde_json::from_str(raw)?;
    let items: Vec<&Value> = if let Some(arr) = v.as_array() {
        arr.iter().collect()
    } else if v.is_object() {
        vec![&v]
    } else {
        anyhow::bail!("Open-Meteo ruzgar yaniti gecersiz JSON");
    };

    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let (Some(lat), Some(lon)) = (item["latitude"].as_f64(), item["longitude"].as_f64())
        else {
            continue;
        };
        if !lat.is_finite() || !lon.is_finite() || lat.abs() > 90.0 || lon.abs() > 180.0 {
            continue;
        }
        let unit_10m = item["current_units"]["wind_speed_10m"]
            .as_str()
            .unwrap_or("km/h");
        let unit_250 = item["hourly_units"]["wind_speed_250hPa"]
            .as_str()
            .unwrap_or(unit_10m);

        let cur = &item["current"];
        let Some(spd_10m_raw) = cur["wind_speed_10m"].as_f64().filter(|f| f.is_finite()) else {
            continue;
        };
        let Some(dir_10m) = cur["wind_direction_10m"].as_f64().filter(|f| f.is_finite()) else {
            continue;
        };

        let cur_time = cur["time"].as_str();
        let hourly = &item["hourly"];
        let (speed_250hpa_kts, dir_250hpa_deg) = if let Some(times) = hourly["time"].as_array() {
            let idx = find_matching_hour_idx(times, cur_time);
            let s250 = hourly["wind_speed_250hPa"]
                .as_array()
                .and_then(|a| a.get(idx).or_else(|| a.first()))
                .and_then(|x| x.as_f64())
                .filter(|f| f.is_finite())
                .map(|s| to_knots(s, unit_250));
            let d250 = hourly["wind_direction_250hPa"]
                .as_array()
                .and_then(|a| a.get(idx).or_else(|| a.first()))
                .and_then(|x| x.as_f64())
                .filter(|f| f.is_finite())
                .map(|d| d.rem_euclid(360.0));
            (s250, d250)
        } else {
            (None, None)
        };

        out.push(WindGridData {
            lat,
            lon,
            speed_10m_kts: to_knots(spd_10m_raw, unit_10m),
            dir_10m_deg: dir_10m.rem_euclid(360.0),
            speed_250hpa_kts,
            dir_250hpa_deg,
        });
    }

    Ok(out)
}

pub fn parse_open_meteo_marine_json(raw: &str) -> anyhow::Result<Vec<MarineGridData>> {
    let v: Value = serde_json::from_str(raw)?;
    let items: Vec<&Value> = if let Some(arr) = v.as_array() {
        arr.iter().collect()
    } else if v.is_object() {
        vec![&v]
    } else {
        anyhow::bail!("Open-Meteo deniz yaniti gecersiz JSON");
    };

    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let (Some(lat), Some(lon)) = (item["latitude"].as_f64(), item["longitude"].as_f64())
        else {
            continue;
        };
        if !lat.is_finite() || !lon.is_finite() || lat.abs() > 90.0 || lon.abs() > 180.0 {
            continue;
        }
        let cur = &item["current"];
        let wave_height_m = cur["wave_height"].as_f64().filter(|f| f.is_finite());
        let wave_direction_deg = cur["wave_direction"]
            .as_f64()
            .filter(|f| f.is_finite())
            .map(|d| d.rem_euclid(360.0));
        let cur_vel_unit = item["current_units"]["ocean_current_velocity"]
            .as_str()
            .unwrap_or("m/s");
        let current_velocity_ms = cur["ocean_current_velocity"]
            .as_f64()
            .filter(|f| f.is_finite())
            .map(|v| match cur_vel_unit.trim().to_ascii_lowercase().as_str() {
                "km/h" => v / 3.6,
                "kn" | "kts" => v / 1.943844,
                _ => v,
            });
        let current_direction_deg = cur["ocean_current_direction"]
            .as_f64()
            .filter(|f| f.is_finite())
            .map(|d| d.rem_euclid(360.0));

        // Kara koordinatlarında hem dalga hem akıntı null döner -> atla
        if wave_height_m.is_none() && current_velocity_ms.is_none() {
            continue;
        }

        out.push(MarineGridData {
            lat,
            lon,
            wave_height_m,
            wave_direction_deg,
            current_velocity_ms,
            current_direction_deg,
        });
    }

    Ok(out)
}

pub fn parse_rainviewer_json(raw: &str) -> anyhow::Result<Vec<RainViewerFrameData>> {
    let v: Value = serde_json::from_str(raw)?;
    let host = v["host"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| anyhow::anyhow!("RainViewer yanitinda 'host' yok"))?
        .trim_end_matches('/')
        .to_string();

    let mut frames = Vec::new();
    for (arr_key, is_nowcast) in [("past", false), ("nowcast", true)] {
        if let Some(arr) = v["radar"][arr_key].as_array() {
            for item in arr {
                let Some(time) = item["time"].as_i64() else { continue };
                let Some(path) = item["path"].as_str().map(str::trim).filter(|s| !s.is_empty())
                else {
                    continue;
                };
                frames.push(RainViewerFrameData {
                    host: host.clone(),
                    path: path.to_string(),
                    time,
                    is_nowcast,
                });
            }
        }
    }

    frames.sort_by_key(|f| f.time);
    Ok(frames)
}

fn format_coord_list(coords: &[(f64, f64)]) -> (String, String) {
    let lats: Vec<String> = coords.iter().map(|(la, _)| format!("{:.2}", la)).collect();
    let lons: Vec<String> = coords.iter().map(|(_, lo)| format!("{:.2}", lo)).collect();
    (lats.join(","), lons.join(","))
}

pub async fn fetch_open_meteo_wind(
    client: &Client,
    aoi_lat: f64,
    aoi_lon: f64,
) -> anyhow::Result<Vec<WindGridSample>> {
    let coords = build_wind_grid_coords(aoi_lat, aoi_lon);
    let (lat_param, lon_param) = format_coord_list(&coords);
    let resp = client
        .get(OPEN_METEO_WIND_URL)
        .query(&[
            ("latitude", lat_param.as_str()),
            ("longitude", lon_param.as_str()),
            ("current", "wind_speed_10m,wind_direction_10m"),
            ("hourly", "wind_speed_250hPa,wind_direction_250hPa"),
            ("forecast_days", "1"),
        ])
        .timeout(Duration::from_secs(12))
        .send()
        .await?;
    if !resp.status().is_success() {
        anyhow::bail!("Open-Meteo Wind HTTP {}", resp.status());
    }
    let text = crate::read_text_limited(resp, MAX_WEATHER_BYTES).await?;
    let parsed = parse_open_meteo_wind_json(&text)?;
    Ok(parsed
        .into_iter()
        .map(|w| WindGridSample {
            lat: w.lat,
            lon: w.lon,
            speed_10m_kts: w.speed_10m_kts,
            dir_10m_deg: w.dir_10m_deg,
            speed_250hpa_kts: w.speed_250hpa_kts.unwrap_or(0.0),
            dir_250hpa_deg: w.dir_250hpa_deg.unwrap_or(0.0),
        })
        .collect())
}

pub async fn fetch_open_meteo_marine(
    client: &Client,
    aoi_lat: f64,
    aoi_lon: f64,
) -> anyhow::Result<Vec<MarineGridSample>> {
    let coords = build_marine_grid_coords(aoi_lat, aoi_lon);
    let (lat_param, lon_param) = format_coord_list(&coords);
    let resp = client
        .get(OPEN_METEO_MARINE_URL)
        .query(&[
            ("latitude", lat_param.as_str()),
            ("longitude", lon_param.as_str()),
            (
                "current",
                "wave_height,wave_direction,ocean_current_velocity,ocean_current_direction",
            ),
        ])
        .timeout(Duration::from_secs(12))
        .send()
        .await?;
    if !resp.status().is_success() {
        anyhow::bail!("Open-Meteo Marine HTTP {}", resp.status());
    }
    let text = crate::read_text_limited(resp, MAX_WEATHER_BYTES).await?;
    let parsed = parse_open_meteo_marine_json(&text)?;
    Ok(parsed
        .into_iter()
        .map(|m| MarineGridSample {
            lat: m.lat,
            lon: m.lon,
            wave_height_m: m.wave_height_m.unwrap_or(0.0),
            wave_dir_deg: m.wave_direction_deg.unwrap_or(0.0),
            current_speed_kts: m.current_velocity_ms.unwrap_or(0.0) * 1.943844,
            current_dir_deg: m.current_direction_deg.unwrap_or(0.0),
        })
        .collect())
}

pub async fn fetch_rainviewer_frames(client: &Client) -> anyhow::Result<Vec<RainViewerFrame>> {
    let resp = client
        .get(RAINVIEWER_INDEX_URL)
        .timeout(Duration::from_secs(10))
        .send()
        .await?;
    if !resp.status().is_success() {
        anyhow::bail!("RainViewer HTTP {}", resp.status());
    }
    let text = crate::read_text_limited(resp, 512 * 1024).await?;
    let parsed = parse_rainviewer_json(&text)?;
    Ok(parsed
        .into_iter()
        .map(|f| RainViewerFrame {
            time_unix: f.time,
            host: f.host,
            path: f.path,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_open_meteo_wind_batch_and_single() {
        let batch = r#"[
            {
                "latitude": 41.0,
                "longitude": 29.0,
                "current_units": {"wind_speed_10m": "km/h"},
                "current": {"time": "2026-12-09T19:00", "wind_speed_10m": 18.52, "wind_direction_10m": 225.0},
                "hourly_units": {"wind_speed_250hPa": "km/h"},
                "hourly": {
                    "time": ["2026-12-09T18:00", "2026-12-09T19:00"],
                    "wind_speed_250hPa": [90.0, 185.2],
                    "wind_direction_250hPa": [260.0, 275.0]
                }
            }
        ]"#;
        let pts = parse_open_meteo_wind_json(batch).expect("wind batch");
        assert_eq!(pts.len(), 1);
        assert!((pts[0].speed_10m_kts - 10.0).abs() < 0.1);
        assert_eq!(pts[0].dir_10m_deg, 225.0);
        assert!((pts[0].speed_250hpa_kts.unwrap() - 100.0).abs() < 0.2);
        assert_eq!(pts[0].dir_250hpa_deg, Some(275.0));
    }

    #[test]
    fn test_parse_open_meteo_marine_filters_land_nulls() {
        let sample = r#"[
            {
                "latitude": 60.0,
                "longitude": 25.5,
                "current": {
                    "wave_height": 1.35,
                    "wave_direction": 210.0,
                    "ocean_current_velocity": 0.42,
                    "ocean_current_direction": 85.0
                }
            },
            {
                "latitude": 39.9,
                "longitude": 32.8,
                "current": {
                    "wave_height": null,
                    "wave_direction": null,
                    "ocean_current_velocity": null,
                    "ocean_current_direction": null
                }
            }
        ]"#;
        let marine = parse_open_meteo_marine_json(sample).expect("marine parse");
        assert_eq!(marine.len(), 1);
        assert_eq!(marine[0].wave_height_m, Some(1.35));
        assert_eq!(marine[0].current_velocity_ms, Some(0.42));
        assert_eq!(marine[0].current_direction_deg, Some(85.0));
    }

    #[test]
    fn test_parse_rainviewer_json_extracts_host_and_frames() {
        let sample = r#"{
            "version": "2.0",
            "host": "https://tilecache.rainviewer.com",
            "radar": {
                "past": [
                    {"time": 1733769000, "path": "/v2/radar/1733769000"},
                    {"time": 1733769600, "path": "/v2/radar/1733769600"}
                ],
                "nowcast": [
                    {"time": 1733770200, "path": "/v2/radar/1733770200"}
                ]
            }
        }"#;
        let frames = parse_rainviewer_json(sample).expect("rainviewer parse");
        assert_eq!(frames.len(), 3);
        assert_eq!(frames[0].host, "https://tilecache.rainviewer.com");
        assert_eq!(frames[0].path, "/v2/radar/1733769000");
        assert!(!frames[0].is_nowcast);
        assert!(frames[2].is_nowcast);
    }
}
