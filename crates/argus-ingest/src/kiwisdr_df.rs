//! SENTINEL v2: Çoklu-Alıcı KiwiSDR Sinyal Konum Kestirme (DF / RSSI Üçgenleme)
//! Coğrafi olarak dağılmış 3 aktif KiwiSDR alıcısını eşzamanlı sorgulayarak
//! hedef frekansta canlı SNR/RSSI ağırlıklı tahmini kaynak konumu ve güven yarıçapı hesaplar.

use anyhow::Result;
use argus_core::types::{DfTriangulationFix, SdrNodeInfo};
use chrono::Utc;
use futures_util::future::join_all;
use std::time::Duration;

fn haversine_km(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let r = 6371.0_f64;
    let dlat = (lat2 - lat1).to_radians();
    let dlon = (lon2 - lon1).to_radians();
    let a = (dlat / 2.0).sin().powi(2)
        + lat1.to_radians().cos() * lat2.to_radians().cos() * (dlon / 2.0).sin().powi(2);
    2.0 * r * a.sqrt().asin()
}

/// Geçerli koordinata sahip aktif KiwiSDR alıcıları arasından coğrafi olarak en dağınık `max_n` düğümü seçer.
pub fn select_diverse_nodes(nodes: &[SdrNodeInfo], max_n: usize) -> Vec<SdrNodeInfo> {
    let mut candidates: Vec<SdrNodeInfo> = nodes
        .iter()
        .filter(|n| {
            matches!((n.lat, n.lon), (Some(la), Some(lo)) if la.is_finite() && lo.is_finite() && !(la.abs() < 0.01 && lo.abs() < 0.01))
                && n.users < n.users_max.max(1)
        })
        .cloned()
        .collect();
    if candidates.is_empty() || max_n == 0 {
        return Vec::new();
    }
    candidates.sort_by_key(|a| std::cmp::Reverse(a.snr));

    let mut chosen = vec![candidates.remove(0)];
    while chosen.len() < max_n && !candidates.is_empty() {
        let mut best_idx = 0usize;
        let mut best_min_dist = -1.0_f64;
        for (i, c) in candidates.iter().enumerate() {
            let (clat, clon) = (c.lat.unwrap_or(0.0), c.lon.unwrap_or(0.0));
            let min_d = chosen
                .iter()
                .map(|x| haversine_km(clat, clon, x.lat.unwrap_or(0.0), x.lon.unwrap_or(0.0)))
                .fold(f64::MAX, f64::min);
            if min_d > best_min_dist {
                best_min_dist = min_d;
                best_idx = i;
            }
        }
        chosen.push(candidates.remove(best_idx));
    }
    chosen
}

/// Alıcıların canlı SNR/RSSI ölçümlerinden ağırlıklı coğrafi merkez ve belirsizlik yarıçapı (km) üretir.
pub fn compute_weighted_df_fix(
    freq_khz: f64,
    mode: &str,
    readings: Vec<(String, f64, f64, f32)>,
) -> Result<DfTriangulationFix> {
    if readings.is_empty() {
        anyhow::bail!("DF kestirme icin erisilebilir alici olcumu yok");
    }

    let min_snr = readings
        .iter()
        .map(|r| r.3)
        .fold(f32::INFINITY, f32::min);
    let mut w_sum = 0.0_f64;
    let mut x_sum = 0.0_f64;
    let mut y_sum = 0.0_f64;
    let mut z_sum = 0.0_f64;

    for &(_, lat, lon, snr) in &readings {
        // SNR farkı üstel ağırlık (her +6 dB yaklaşık 2x güç ağırlığı)
        let rel_db = (snr - min_snr).clamp(0.0, 36.0) as f64;
        let w = 10.0_f64.powf(rel_db / 12.0);
        let lat_r = lat.to_radians();
        let lon_r = lon.to_radians();
        x_sum += w * lat_r.cos() * lon_r.cos();
        y_sum += w * lat_r.cos() * lon_r.sin();
        z_sum += w * lat_r.sin();
        w_sum += w;
    }

    let x = x_sum / w_sum.max(1e-9);
    let y = y_sum / w_sum.max(1e-9);
    let z = z_sum / w_sum.max(1e-9);
    let est_lat = z.atan2((x * x + y * y).sqrt()).to_degrees();
    let est_lon = y.atan2(x).to_degrees();

    let mut weighted_var = 0.0_f64;
    for &(_, lat, lon, snr) in &readings {
        let rel_db = (snr - min_snr).clamp(0.0, 36.0) as f64;
        let w = 10.0_f64.powf(rel_db / 12.0);
        let d = haversine_km(est_lat, est_lon, lat, lon);
        weighted_var += w * d;
    }
    let avg_spread = weighted_var / w_sum.max(1e-9);
    let radius_km = (avg_spread * 0.45).clamp(45.0, 1800.0);

    Ok(DfTriangulationFix {
        frequency_khz: freq_khz,
        mode: mode.to_uppercase(),
        est_lat,
        est_lon,
        radius_km,
        receivers: readings,
        timestamp: Utc::now(),
    })
}

async fn probe_single_receiver(
    client: &reqwest::Client,
    node: &SdrNodeInfo,
) -> Option<(String, f64, f64, f32)> {
    let (lat, lon) = (node.lat?, node.lon?);
    let url = format!("http://{}/status", node.host_port.trim());
    let resp = client.get(&url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let body = crate::read_text_limited(resp, 32 * 1024).await.ok()?;
    let mut live_snr = node.snr as f32;
    let mut offline = false;
    for line in body.lines() {
        if let Some(val) = line.strip_prefix("offline=") {
            if val.trim() == "yes" {
                offline = true;
            }
        } else if let Some(val) = line.strip_prefix("snr=") {
            if let Some(first) = val.split(',').next() {
                if let Ok(v) = first.trim().parse::<f32>() {
                    live_snr = v;
                }
            }
        }
    }
    if offline {
        return None;
    }
    Some((node.host_port.clone(), lat, lon, live_snr))
}

/// 3 aktif KiwiSDR düğümünü canlı `/status` telemetrisiyle eşzamanlı yoklar ve DF kestirme üretir.
pub async fn run_multi_kiwi_df(
    freq_khz: f64,
    mode: &str,
    nodes: &[SdrNodeInfo],
) -> Result<DfTriangulationFix> {
    let selected = select_diverse_nodes(nodes, 6);
    if selected.is_empty() {
        anyhow::bail!("Konum kestirme icin aktif KiwiSDR dugumu bulunamadi");
    }
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(4))
        .user_agent("ProjectSentinel-OSINT/2.0")
        .build()?;

    let futs = selected.iter().map(|n| probe_single_receiver(&client, n));
    let probed: Vec<(String, f64, f64, f32)> = join_all(futs)
        .await
        .into_iter()
        .flatten()
        .take(3)
        .collect();

    if probed.is_empty() {
        anyhow::bail!("Secili KiwiSDR dugumlerinden canli /status yaniti alinamadi");
    }
    compute_weighted_df_fix(freq_khz, mode, probed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_node(host: &str, lat: f64, lon: f64, snr: i32) -> SdrNodeInfo {
        SdrNodeInfo {
            name: host.into(),
            url: format!("http://{}", host),
            host_port: host.into(),
            location: "Test".into(),
            lat: Some(lat),
            lon: Some(lon),
            users: 1,
            users_max: 4,
            snr,
            grid: "KN41".into(),
        }
    }

    #[test]
    fn test_compute_weighted_df_fix_and_diverse_selection() {
        let nodes = vec![
            mk_node("rx-ist.local:8073", 41.0, 29.0, 28),
            mk_node("rx-ank.local:8073", 39.9, 32.8, 18),
            mk_node("rx-lon.local:8073", 51.5, -0.1, 22),
            mk_node("rx-ath.local:8073", 37.9, 23.7, 25),
        ];
        let picked = select_diverse_nodes(&nodes, 3);
        assert_eq!(picked.len(), 3);
        assert_eq!(picked[0].host_port, "rx-ist.local:8073");

        let fix = compute_weighted_df_fix(
            8992.0,
            "USB",
            vec![
                ("rx-ist".into(), 41.0, 29.0, 32.0),
                ("rx-ath".into(), 37.9, 23.7, 14.0),
                ("rx-ank".into(), 39.9, 32.8, 16.0),
            ],
        )
        .expect("df fix");
        // En güçlü sinyal İstanbul'da (32 dB), ağırlıklı merkez İstanbul'a yakın olmalı
        assert!((fix.est_lat - 41.0).abs() < 1.5);
        assert!((fix.est_lon - 29.0).abs() < 2.0);
        assert!(fix.radius_km >= 45.0 && fix.radius_km <= 1800.0);
    }
}
