//! Sentinel v3 — Termal Eskalasyon Kümeleme Motoru (WorldMonitor `thermal-escalation.ts` esinli)
//! Ham NASA FIRMS sıcak noktalarını 25 km yarıçapında kümelendirir; toplam FRP, gece tespit oranı,
//! temel çizgi Z-skoru ve bağlam sınıflandırması (`conflict_adjacent`, `energy_adjacent`, `industrial` vb.) üretir.

use crate::geo::haversine_km;
use crate::types::{AcledEvent, FirmsFire};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThermalStatus {
    Normal,
    Elevated,
    Spike,
    Persistent,
}

impl ThermalStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            ThermalStatus::Normal => "NORMAL",
            ThermalStatus::Elevated => "ELEVATED",
            ThermalStatus::Spike => "SPIKE",
            ThermalStatus::Persistent => "PERSISTENT",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThermalContext {
    Wildland,
    UrbanEdge,
    Industrial,
    EnergyAdjacent,
    ConflictAdjacent,
    LogisticsAdjacent,
    Mixed,
}

impl ThermalContext {
    pub fn label(&self) -> &'static str {
        use crate::i18n::t;
        match self {
            ThermalContext::Wildland => t("KIRSAL", "WILDLAND"),
            ThermalContext::UrbanEdge => t("KENT-KENARI", "URBAN-EDGE"),
            ThermalContext::Industrial => t("SANAYI", "INDUSTRIAL"),
            ThermalContext::EnergyAdjacent => t("ENERJI-YAKINI", "ENERGY-ADJ"),
            ThermalContext::ConflictAdjacent => t("CATISMA-YAKINI", "CONFLICT-ADJ"),
            ThermalContext::LogisticsAdjacent => t("LOJISTIK-YAKINI", "LOGISTICS-ADJ"),
            ThermalContext::Mixed => t("KARMA", "MIXED"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThermalEscalationCluster {
    pub id: String,
    pub region_label: String,
    pub lat: f64,
    pub lon: f64,
    pub observation_count: usize,
    pub max_brightness: f64,
    pub avg_brightness: f64,
    /// Tahmini veya ölçülen toplam Fire Radiative Power (MW)
    pub total_frp_mw: f64,
    /// Gece (18:00-05:59 UTC / yerel yaklaşım) tespit oranı (0.0..=1.0)
    pub night_detection_share: f64,
    /// Beklenen küme yoğunluğuna göre Z-skor
    pub z_score: f64,
    pub status: ThermalStatus,
    pub context: ThermalContext,
    pub nearby_assets: Vec<String>,
    pub strategic_high: bool,
}

/// FIRMS parlaklık sıcaklığından (Kelvin) yaklaşık FRP (MW) kestirimi yapar.
fn estimate_frp_mw(brightness_k: f64) -> f64 {
    let excess = (brightness_k - 300.0).max(1.0);
    (excess * excess * 0.045).clamp(2.0, 2500.0)
}

fn is_night_acq(acq_time: &str) -> bool {
    let digits: String = acq_time.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() >= 2 {
        if let Ok(hh) = digits[..2].parse::<u32>() {
            return !(6..18).contains(&hh);
        }
    }
    false
}

/// Ham FIRMS noktalarını 25 km'lik stratejik kümelere ayırır ve bağlam analizi yapar.
/// `strategic_points`: (label, kind_hint: "ENERGY"|"MILITARY"|"LOGISTICS"|"INDUSTRIAL", lat, lon)
pub fn compute_thermal_clusters(
    fires: &[FirmsFire],
    acled: &[AcledEvent],
    strategic_points: &[(String, String, f64, f64)],
    max_clusters: usize,
) -> Vec<ThermalEscalationCluster> {
    if fires.is_empty() {
        return Vec::new();
    }

    // 1. Greedy 25 km mekansal kümeleme (yüksek parlaklıklı tohumlardan başlayarak)
    let mut indices: Vec<usize> = (0..fires.len()).collect();
    indices.sort_by(|&a, &b| {
        fires[b]
            .brightness
            .partial_cmp(&fires[a].brightness)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let mut assigned = vec![false; fires.len()];
    let mut raw_groups: Vec<Vec<usize>> = Vec::new();
    let cluster_radius_km = 25.0;

    for idx in indices {
        if assigned[idx] {
            continue;
        }
        let seed = &fires[idx];
        if !seed.lat.is_finite() || !seed.lon.is_finite() {
            continue;
        }
        assigned[idx] = true;
        let mut group = vec![idx];
        for (j, f) in fires.iter().enumerate() {
            if assigned[j] || !f.lat.is_finite() || !f.lon.is_finite() {
                continue;
            }
            if haversine_km(seed.lat, seed.lon, f.lat, f.lon) <= cluster_radius_km {
                assigned[j] = true;
                group.push(j);
            }
        }
        raw_groups.push(group);
    }

    // Küme büyüklük ortalaması & std sapması (global baseline Z-skor)
    let mean_sz = raw_groups.iter().map(|g| g.len() as f64).sum::<f64>() / raw_groups.len().max(1) as f64;
    let var_sz = (raw_groups
        .iter()
        .map(|g| {
            let d = g.len() as f64 - mean_sz;
            d * d
        })
        .sum::<f64>()
        / raw_groups.len().max(1) as f64)
        .max(1.5);
    let sd_sz = var_sz.sqrt();

    let mut clusters = Vec::new();
    for (ci, grp) in raw_groups.into_iter().enumerate() {
        let count = grp.len();
        let mut lat_sum = 0.0;
        let mut lon_sum = 0.0;
        let mut max_b = 0.0_f64;
        let mut sum_b = 0.0_f64;
        let mut total_frp = 0.0_f64;
        let mut night_cnt = 0usize;
        let mut dates = std::collections::HashSet::new();

        for &idx in &grp {
            let f = &fires[idx];
            lat_sum += f.lat;
            lon_sum += f.lon;
            max_b = max_b.max(f.brightness);
            sum_b += f.brightness;
            total_frp += estimate_frp_mw(f.brightness);
            if is_night_acq(&f.acq_time) {
                night_cnt += 1;
            }
            if !f.acq_date.is_empty() {
                dates.insert(f.acq_date.as_str());
            }
        }

        let clat = lat_sum / count as f64;
        let clon = lon_sum / count as f64;
        let avg_b = sum_b / count as f64;
        let night_share = night_cnt as f64 / count as f64;
        let z_score = ((count as f64 - mean_sz) / sd_sz).max(0.0);

        // Bağlam tespiti
        let mut nearby_assets = Vec::new();
        let mut conflict_hits = 0usize;
        for ev in acled {
            if haversine_km(clat, clon, ev.lat, ev.lon) <= 45.0 {
                conflict_hits += 1;
                if nearby_assets.len() < 3 {
                    nearby_assets.push(format!("ACLED:{}", ev.location));
                }
            }
        }

        let mut energy_hit = false;
        let mut logistics_hit = false;
        let mut industrial_hit = false;
        for (lbl, kind, plat, plon) in strategic_points {
            if haversine_km(clat, clon, *plat, *plon) <= 35.0 {
                let ku = kind.to_uppercase();
                if ku.contains("ENERGY") || ku.contains("OIL") || ku.contains("POWER") || ku.contains("REFIN") {
                    energy_hit = true;
                } else if ku.contains("PORT") || ku.contains("AIRPORT") || ku.contains("BASE") || ku.contains("LOG") {
                    logistics_hit = true;
                } else {
                    industrial_hit = true;
                }
                if nearby_assets.len() < 4 {
                    nearby_assets.push(lbl.clone());
                }
            }
        }

        let context = if conflict_hits > 0 && (energy_hit || logistics_hit) {
            ThermalContext::Mixed
        } else if conflict_hits > 0 {
            ThermalContext::ConflictAdjacent
        } else if energy_hit {
            ThermalContext::EnergyAdjacent
        } else if logistics_hit {
            ThermalContext::LogisticsAdjacent
        } else if industrial_hit {
            ThermalContext::Industrial
        } else if night_share >= 0.65 && max_b >= 345.0 {
            ThermalContext::UrbanEdge
        } else {
            ThermalContext::Wildland
        };

        let status = if dates.len() >= 2 && count >= 4 {
            ThermalStatus::Persistent
        } else if z_score >= 2.0 || total_frp >= 350.0 || max_b >= 370.0 {
            ThermalStatus::Spike
        } else if count >= 3 || max_b >= 340.0 {
            ThermalStatus::Elevated
        } else {
            ThermalStatus::Normal
        };

        let strategic_high = matches!(
            context,
            ThermalContext::ConflictAdjacent | ThermalContext::EnergyAdjacent | ThermalContext::Mixed
        ) || matches!(status, ThermalStatus::Spike | ThermalStatus::Persistent);

        let region_label = nearby_assets
            .first()
            .cloned()
            .unwrap_or_else(|| format!("{:.2}N, {:.2}E", clat, clon));

        clusters.push(ThermalEscalationCluster {
            id: format!("THM-{:03}", ci + 1),
            region_label,
            lat: clat,
            lon: clon,
            observation_count: count,
            max_brightness: max_b,
            avg_brightness: avg_b,
            total_frp_mw: (total_frp * 10.0).round() / 10.0,
            night_detection_share: (night_share * 100.0).round() / 100.0,
            z_score: (z_score * 100.0).round() / 100.0,
            status,
            context,
            nearby_assets,
            strategic_high,
        });
    }

    clusters.sort_by(|a, b| {
        b.strategic_high
            .cmp(&a.strategic_high)
            .then_with(|| {
                b.total_frp_mw
                    .partial_cmp(&a.total_frp_mw)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    });
    clusters.truncate(max_clusters.max(1));
    clusters
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_thermal_clustering_and_conflict_context() {
        let fires = vec![
            FirmsFire {
                lat: 47.10,
                lon: 37.55,
                brightness: 375.0,
                confidence: "high".into(),
                acq_date: "2026-12-07".into(),
                acq_time: "2215".into(),
                satellite: "NOAA-20".into(),
            },
            FirmsFire {
                lat: 47.12,
                lon: 37.58,
                brightness: 362.0,
                confidence: "high".into(),
                acq_date: "2026-12-08".into(),
                acq_time: "0110".into(),
                satellite: "NOAA-20".into(),
            },
            FirmsFire {
                lat: 47.11,
                lon: 37.56,
                brightness: 358.0,
                confidence: "nominal".into(),
                acq_date: "2026-12-08".into(),
                acq_time: "0230".into(),
                satellite: "SUOMI".into(),
            },
            FirmsFire {
                lat: 47.09,
                lon: 37.57,
                brightness: 350.0,
                confidence: "high".into(),
                acq_date: "2026-12-07".into(),
                acq_time: "2340".into(),
                satellite: "NOAA-20".into(),
            },
        ];
        let acled = vec![AcledEvent {
            event_id: "AC1".into(),
            event_date: "2026-12-08".into(),
            event_type: "Explosions/Remote violence".into(),
            sub_event_type: "Shelling".into(),
            actor1: "Forces".into(),
            actor2: None,
            location: "Mariupol Sector".into(),
            country: "Ukraine".into(),
            lat: 47.15,
            lon: 37.60,
            fatalities: 2,
            notes: String::new(),
        }];

        let out = compute_thermal_clusters(&fires, &acled, &[], 10);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].observation_count, 4);
        assert_eq!(out[0].context, ThermalContext::ConflictAdjacent);
        assert_eq!(out[0].status, ThermalStatus::Persistent);
        assert!(out[0].night_detection_share >= 0.99);
        assert!(out[0].strategic_high);
    }
}
