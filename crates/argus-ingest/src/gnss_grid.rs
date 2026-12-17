//! Faz 3: Gerçek Zamanlı GNSS Bütünlük Izgarası (`adsb.lol` NIC / NACp telemetri agregasyonu)
//! %100 Ücretsiz, Sıfır Anahtar. 1°x1° hücrelerde düşük navigasyon bütünlüğü (NIC < 7 veya NACp < 8)
//! bildiren uçak oranını hesaplayarak gerçek GPS/GNSS bozma (jamming) yoğunluk haritası üretir.

use argus_core::state::AppState;
use argus_core::types::{Domain, GeoPoint, GnssGridCell, TargetTrack};
use chrono::Utc;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdsbTelemetrySample {
    pub hex: String,
    pub callsign: String,
    pub lat: f64,
    pub lon: f64,
    pub alt_baro_ft: Option<f64>,
    pub alt_geom_ft: Option<f64>,
    pub nic: Option<u64>,
    pub nac_p: Option<u64>,
    pub gs_kts: Option<f64>,
}

pub async fn fetch_gnss_integrity_grid(
    client: &Client,
    center_lat: f64,
    center_lon: f64,
) -> anyhow::Result<Vec<GnssGridCell>> {
    let (cells, _) = fetch_gnss_grid_and_telemetry(client, center_lat, center_lon).await?;
    Ok(cells)
}

pub async fn fetch_gnss_grid_and_telemetry(
    client: &Client,
    center_lat: f64,
    center_lon: f64,
) -> anyhow::Result<(Vec<GnssGridCell>, Vec<AdsbTelemetrySample>)> {
    // 250 NM yarıçaplı merkez + Doğu Akdeniz/Karadeniz sıcak noktaları + küresel askeri
    // Birincil: opendata.adsb.fi (hızlı ve kararlı), yedek: api.adsb.lol
    let primary_urls = [
        format!(
            "https://opendata.adsb.fi/api/v2/lat/{:.2}/lon/{:.2}/dist/250",
            center_lat, center_lon
        ),
        "https://opendata.adsb.fi/api/v2/lat/35.50/lon/34.50/dist/250".to_string(),
        "https://opendata.adsb.fi/api/v2/lat/44.50/lon/34.00/dist/250".to_string(),
        "https://opendata.adsb.fi/api/v2/mil".to_string(),
    ];
    let fallback_urls = [
        format!(
            "https://api.adsb.lol/v2/point/{:.2}/{:.2}/250",
            center_lat, center_lon
        ),
        "https://api.adsb.lol/v2/point/35.50/34.50/250".to_string(),
        "https://api.adsb.lol/v2/point/44.50/34.00/250".to_string(),
        "https://api.adsb.lol/v2/mil".to_string(),
    ];

    let fetch_one = |url: String| async move {
        let resp = client
            .get(&url)
            .timeout(Duration::from_secs(7))
            .send()
            .await
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        crate::read_text_limited(resp, 6 * 1024 * 1024).await.ok()
    };

    let (r0, r1, r2, r3) = tokio::join!(
        fetch_one(primary_urls[0].clone()),
        fetch_one(primary_urls[1].clone()),
        fetch_one(primary_urls[2].clone()),
        fetch_one(primary_urls[3].clone()),
    );

    let mut cells: HashMap<(i32, i32), (u32, u32)> = HashMap::new();
    let mut telemetry: Vec<AdsbTelemetrySample> = Vec::new();
    let mut any_ok = false;
    for raw in [r0, r1, r2, r3].into_iter().flatten() {
        accumulate_adsb_telemetry(&raw, &mut cells, &mut telemetry);
        any_ok = true;
    }

    if !any_ok {
        let (f0, f1, f2, f3) = tokio::join!(
            fetch_one(fallback_urls[0].clone()),
            fetch_one(fallback_urls[1].clone()),
            fetch_one(fallback_urls[2].clone()),
            fetch_one(fallback_urls[3].clone()),
        );
        for raw in [f0, f1, f2, f3].into_iter().flatten() {
            accumulate_adsb_telemetry(&raw, &mut cells, &mut telemetry);
            any_ok = true;
        }
    }

    if !any_ok {
        anyhow::bail!("GNSS butunluk kaynaklarina (adsb.fi / adsb.lol) ulasilamadi");
    }

    Ok((finalize_gnss_cells(cells), telemetry))
}

pub fn accumulate_adsblol_nic(raw: &str, cells: &mut HashMap<(i32, i32), (u32, u32)>) {
    let mut unused = Vec::new();
    accumulate_adsb_telemetry(raw, cells, &mut unused);
}

pub fn accumulate_adsb_telemetry(
    raw: &str,
    cells: &mut HashMap<(i32, i32), (u32, u32)>,
    telemetry: &mut Vec<AdsbTelemetrySample>,
) {
    let Ok(v) = serde_json::from_str::<Value>(raw) else {
        return;
    };
    let Some(ac_list) = v
        .get("ac")
        .or_else(|| v.get("aircraft"))
        .and_then(|a| a.as_array())
    else {
        return;
    };
    for ac in ac_list {
        let (Some(lat), Some(lon)) = (
            ac.get("lat").and_then(|x| x.as_f64()),
            ac.get("lon").and_then(|x| x.as_f64()),
        ) else {
            continue;
        };
        if !lat.is_finite()
            || !lon.is_finite()
            || !(-85.0..=85.0).contains(&lat)
            || !(-180.0..=180.0).contains(&lon)
        {
            continue;
        }
        let nic = ac.get("nic").and_then(|x| x.as_u64());
        let nac_p = ac.get("nac_p").and_then(|x| x.as_u64());
        let alt_baro_ft = ac
            .get("alt_baro")
            .and_then(|x| x.as_f64())
            .or_else(|| (ac.get("alt_baro").and_then(|x| x.as_str()) == Some("ground")).then_some(0.0))
            .filter(|f| f.is_finite());
        let alt_geom_ft = ac
            .get("alt_geom")
            .and_then(|x| x.as_f64())
            .filter(|f| f.is_finite());
        let gs_kts = ac
            .get("gs")
            .and_then(|x| x.as_f64())
            .filter(|f| f.is_finite() && *f >= 0.0);
        let hex = ac
            .get("hex")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .trim()
            .to_lowercase();
        let flight = ac
            .get("flight")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        let callsign = if flight.is_empty() { hex.clone() } else { flight };

        if !hex.is_empty() && telemetry.len() < 8000 {
            telemetry.push(AdsbTelemetrySample {
                hex,
                callsign,
                lat,
                lon,
                alt_baro_ft,
                alt_geom_ft,
                nic,
                nac_p,
                gs_kts,
            });
        }

        if nic.is_none() && nac_p.is_none() {
            continue;
        }
        let degraded = nic.map(|n| n < 7).unwrap_or(false) || nac_p.map(|n| n < 8).unwrap_or(false);
        let key = (lat.floor() as i32, lon.floor() as i32);
        let entry = cells.entry(key).or_insert((0, 0));
        entry.0 = entry.0.saturating_add(1);
        if degraded {
            entry.1 = entry.1.saturating_add(1);
        }
    }
}

/// GNSS ızgara akışından ayrıştırılan `alt_geom`, `alt_baro`, `nic`, `nac_p`, `gs` telemetrisini
/// `TargetTrack` izlerine ve `AppState.forensics` spoofing denetimine besler.
pub fn feed_telemetry_to_forensics(state: &mut AppState, telemetry: &[AdsbTelemetrySample]) {
    let now = Utc::now();
    let mut tracks = Vec::with_capacity(telemetry.len().min(2000));
    for s in telemetry.iter().take(2000) {
        let alt_baro_m = s.alt_baro_ft.map(|ft| ft * 0.3048);
        let alt_geom_m = s.alt_geom_ft.map(|ft| ft * 0.3048);
        let alt_m = alt_baro_m.or(alt_geom_m);
        let low_nav = s.nic.is_some_and(|n| n < 5) || s.nac_p.is_some_and(|n| n < 5);
        let mut info = format!("GNSS-TELEM | FL{:.0}", s.alt_baro_ft.unwrap_or(0.0) / 100.0);
        if low_nav {
            info.push_str(" | [EW:GPS-JAM]");
        }
        if let (Some(b), Some(g)) = (alt_baro_m, alt_geom_m) {
            if (g - b).abs() > 450.0 {
                info.push_str(" [ALT-SPOOF]");
            }
        }
        tracks.push(TargetTrack {
            id: s.hex.clone(),
            callsign: s.callsign.clone(),
            domain: Domain::Air,
            geo: GeoPoint::new(s.lat, s.lon, alt_m),
            alt_geom: alt_geom_m,
            speed_kts: s.gs_kts,
            heading_deg: None,
            vertical_rate_fpm: None,
            squawk: None,
            is_military: false,
            operator_country: None,
            operator_branch: None,
            airframe_or_vessel_class: None,
            origin: None,
            destination: None,
            vessel_type: None,
            info,
            last_seen: now,
        });
    }
    if !tracks.is_empty() {
        for tr in &tracks {
            state.forensics.record_track_sample(tr);
        }
        let mut all_tracks: Vec<TargetTrack> = state.targets.iter().cloned().collect();
        // Taze GNSS telemetri alt_geom değerleriyle mevcut izleri zenginleştir veya ekle
        let mut idx_by_id: HashMap<String, usize> = all_tracks
            .iter()
            .enumerate()
            .map(|(i, t)| (t.id.clone(), i))
            .collect();
        for tr in tracks {
            if let Some(&idx) = idx_by_id.get(&tr.id) {
                if tr.alt_geom.is_some() {
                    all_tracks[idx].alt_geom = tr.alt_geom;
                }
                if tr.geo.alt_m.is_some() && all_tracks[idx].geo.alt_m.is_none() {
                    all_tracks[idx].geo.alt_m = tr.geo.alt_m;
                }
            } else {
                idx_by_id.insert(tr.id.clone(), all_tracks.len());
                all_tracks.push(tr);
            }
        }
        let gnss_grid = state.gnss_grid.clone();
        let dark_ships = state.dark_ships.clone();
        let marine_grid = state.marine_grid.clone();
        state
            .forensics
            .analyze(&all_tracks, &gnss_grid, &dark_ships, &marine_grid);
    } else {
        state.run_forensics();
    }
}

pub fn finalize_gnss_cells(cells: HashMap<(i32, i32), (u32, u32)>) -> Vec<GnssGridCell> {
    let mut out = Vec::new();
    for ((lat_i, lon_i), (total, bad)) in cells {
        if total < 2 || bad == 0 {
            continue;
        }
        let pct = (bad as f32 / total as f32) * 100.0;
        if pct < 15.0 {
            continue;
        }
        let severity = if pct >= 55.0 && bad >= 3 {
            3
        } else if pct >= 30.0 {
            2
        } else {
            1
        };
        out.push(GnssGridCell {
            lat: lat_i as f64 + 0.5,
            lon: lon_i as f64 + 0.5,
            total_aircraft: total,
            degraded_aircraft: bad,
            degraded_pct: pct,
            severity,
        });
    }
    out.sort_by(|a, b| {
        b.severity
            .cmp(&a.severity)
            .then_with(|| b.degraded_pct.total_cmp(&a.degraded_pct))
    });
    out.truncate(80);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gnss_grid_aggregation() {
        let sample = r#"{"ac":[
            {"lat":35.2,"lon":34.3,"nic":0,"nac_p":0},
            {"lat":35.4,"lon":34.7,"nic":4,"nac_p":5},
            {"lat":35.8,"lon":34.1,"nic":2,"nac_p":2},
            {"lat":35.9,"lon":34.9,"nic":8,"nac_p":9},
            {"lat":41.1,"lon":29.1,"nic":8,"nac_p":10},
            {"lat":41.2,"lon":29.2,"nic":8,"nac_p":10}
        ]}"#;
        let mut cells = HashMap::new();
        accumulate_adsblol_nic(sample, &mut cells);
        let grid = finalize_gnss_cells(cells);
        assert_eq!(grid.len(), 1);
        assert_eq!(grid[0].severity, 3);
        assert_eq!(grid[0].degraded_aircraft, 3);
        assert_eq!(grid[0].total_aircraft, 4);
    }

    #[test]
    fn test_accumulate_adsb_telemetry_parses_alt_geom_baro_gs_nic_nacp() {
        let sample = r#"{"ac":[
            {"hex":"4b8111","flight":"THY1TK ","lat":41.05,"lon":28.95,"alt_baro":12000,"alt_geom":16500,"nic":2,"nac_p":3,"gs":445.5},
            {"hex":"ae0001","flight":"RCH22","lat":35.1,"lon":33.4,"alt_baro":"ground","alt_geom":120,"nic":9,"nac_p":10,"gs":12.0}
        ]}"#;
        let mut cells = HashMap::new();
        let mut telemetry = Vec::new();
        accumulate_adsb_telemetry(sample, &mut cells, &mut telemetry);
        assert_eq!(telemetry.len(), 2);
        assert_eq!(telemetry[0].hex, "4b8111");
        assert_eq!(telemetry[0].callsign, "THY1TK");
        assert_eq!(telemetry[0].alt_baro_ft, Some(12000.0));
        assert_eq!(telemetry[0].alt_geom_ft, Some(16500.0));
        assert_eq!(telemetry[0].nic, Some(2));
        assert_eq!(telemetry[0].nac_p, Some(3));
        assert_eq!(telemetry[0].gs_kts, Some(445.5));

        assert_eq!(telemetry[1].alt_baro_ft, Some(0.0));
        assert_eq!(telemetry[1].alt_geom_ft, Some(120.0));
    }

    #[test]
    fn test_feed_telemetry_to_forensics_detects_baro_geom_spoofing() {
        let mut state = AppState::new(argus_core::config::AppConfig::default());
        let samples = vec![AdsbTelemetrySample {
            hex: "4b8111".to_string(),
            callsign: "THY1TK".to_string(),
            lat: 41.05,
            lon: 28.95,
            alt_baro_ft: Some(10_000.0), // ~3048 m
            alt_geom_ft: Some(15_000.0), // ~4572 m -> diff ~1524 m > 450 m
            nic: Some(2),
            nac_p: Some(3),
            gs_kts: Some(445.0),
        }];
        feed_telemetry_to_forensics(&mut state, &samples);
        assert!(
            state
                .forensics
                .spoofing_incidents
                .iter()
                .any(|inc| inc.id == "SPOOF-ALT-4b8111"),
            "Expected BaroGeomMismatch spoofing incident for 4b8111"
        );
    }
}
