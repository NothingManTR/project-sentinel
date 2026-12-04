//! Faz 3: Gerçek Zamanlı GNSS Bütünlük Izgarası (`adsb.lol` NIC / NACp telemetri agregasyonu)
//! %100 Ücretsiz, Sıfır Anahtar. 1°x1° hücrelerde düşük navigasyon bütünlüğü (NIC < 7 veya NACp < 8)
//! bildiren uçak oranını hesaplayarak gerçek GPS/GNSS bozma (jamming) yoğunluk haritası üretir.

use argus_core::types::GnssGridCell;
use reqwest::Client;
use serde_json::Value;
use std::collections::HashMap;
use std::time::Duration;

pub async fn fetch_gnss_integrity_grid(
    client: &Client,
    center_lat: f64,
    center_lon: f64,
) -> anyhow::Result<Vec<GnssGridCell>> {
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
    let mut any_ok = false;
    for raw in [r0, r1, r2, r3].into_iter().flatten() {
        accumulate_adsblol_nic(&raw, &mut cells);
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
            accumulate_adsblol_nic(&raw, &mut cells);
            any_ok = true;
        }
    }

    if !any_ok {
        anyhow::bail!("GNSS butunluk kaynaklarina (adsb.fi / adsb.lol) ulasilamadi");
    }

    Ok(finalize_gnss_cells(cells))
}

pub fn accumulate_adsblol_nic(raw: &str, cells: &mut HashMap<(i32, i32), (u32, u32)>) {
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
}
