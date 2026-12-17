//! Faz 2 (Gotham Terminal): Palantir Gotham Pattern-of-Life (PoL) & Co-Traveler Konvoy Motoru
//! Stratejik askeri üslerin saatlik sorti temel çizgilerini (Z-score sapma) ve birlikte hareket eden
//! askeri hedef çiftlerini (Co-Traveler / Convoy) yerel olarak öğrenir.

use crate::geo::haversine_km;
use crate::types::{Domain, TargetTrack};
use chrono::{DateTime, Timelike, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BaseHourStat {
    pub samples: u32,
    pub mean: f64,
    pub m2: f64, // Welford online variance accumulator
}

impl BaseHourStat {
    pub fn update_and_zscore(&mut self, value: f64) -> Option<f64> {
        let z = if self.samples >= 5 {
            let var = (self.m2 / (self.samples.saturating_sub(1) as f64)).max(0.25);
            let sd = var.sqrt();
            Some((value - self.mean) / sd)
        } else {
            None
        };
        self.samples = self.samples.saturating_add(1);
        let delta = value - self.mean;
        self.mean += delta / (self.samples as f64);
        let delta2 = value - self.mean;
        self.m2 += delta * delta2;
        z
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoTravelerPair {
    pub id_a: String,
    pub callsign_a: String,
    pub id_b: String,
    pub callsign_b: String,
    pub domain: Domain,
    pub dist_km: f64,
    pub streak: u32,
    pub last_seen: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TemporalStreamKind {
    MilitaryFlights,
    Vessels,
    AisGaps,
    SatelliteFires,
    NewsVelocity,
    TelegramBursts,
}

impl TemporalStreamKind {
    pub fn key(&self) -> &'static str {
        match self {
            TemporalStreamKind::MilitaryFlights => "military_flights",
            TemporalStreamKind::Vessels => "vessels",
            TemporalStreamKind::AisGaps => "ais_gaps",
            TemporalStreamKind::SatelliteFires => "satellite_fires",
            TemporalStreamKind::NewsVelocity => "news_velocity",
            TemporalStreamKind::TelegramBursts => "telegram_bursts",
        }
    }

    pub fn label(&self) -> &'static str {
        use crate::i18n::t;
        match self {
            TemporalStreamKind::MilitaryFlights => t("Askeri Ucuslar", "Military Flights"),
            TemporalStreamKind::Vessels => t("Deniz Trafigi", "Vessels"),
            TemporalStreamKind::AisGaps => t("AIS Karartma", "AIS Gaps"),
            TemporalStreamKind::SatelliteFires => t("Uydu Yanginlari", "Satellite Fires"),
            TemporalStreamKind::NewsVelocity => t("Haber Hizi", "News Velocity"),
            TemporalStreamKind::TelegramBursts => t("Telegram Patlamasi", "Telegram Bursts"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TemporalSeverity {
    Medium,
    High,
    Critical,
}

impl TemporalSeverity {
    pub fn as_str(&self) -> &'static str {
        match self {
            TemporalSeverity::Medium => "MEDIUM",
            TemporalSeverity::High => "HIGH",
            TemporalSeverity::Critical => "CRITICAL",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TemporalAnomaly {
    pub stream: TemporalStreamKind,
    pub region: String,
    pub current_count: f64,
    pub expected_mean: f64,
    pub z_score: f64,
    pub severity: TemporalSeverity,
    pub message: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PolState {
    /// Key: "BASE_CODE:HH" (UTC saati)
    pub base_hourly: HashMap<String, BaseHourStat>,
    /// Sentinel v3: 6-akışlı bölgesel temel çizgi deposu ("stream:REGION:HH")
    #[serde(default)]
    pub stream_baselines: HashMap<String, BaseHourStat>,
    /// Key: sıralı (min_id, max_id) -> ardışık birlikte seyir sayacı
    #[serde(skip)]
    pub pair_streaks: HashMap<(String, String), u32>,
    /// Doğrulanmış (streak >= 3) Co-Traveler çiftleri
    #[serde(skip)]
    pub active_cotravelers: Vec<CoTravelerPair>,
    /// Son tespit edilen Z-score üs sorti sıçramaları: (base_code, base_name, cur_count, mean, zscore)
    #[serde(skip)]
    pub active_surges: Vec<(String, String, usize, f64, f64)>,
    /// Son tespit edilen 6-akışlı bölgesel Z-skor anomalileri
    #[serde(skip)]
    pub active_temporal_anomalies: Vec<TemporalAnomaly>,
}

impl PolState {
    pub fn default_path() -> PathBuf {
        if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
            let t = xdg.trim();
            if !t.is_empty() {
                return PathBuf::from(t).join("argus-osint").join("pol_baseline.json");
            }
        }
        if let Ok(home) = std::env::var("HOME") {
            let t = home.trim();
            if !t.is_empty() {
                return PathBuf::from(t)
                    .join(".local/share/argus-osint/pol_baseline.json");
            }
        }
        PathBuf::from("pol_baseline.json")
    }

    pub fn load_default(&mut self) -> bool {
        let path = Self::default_path();
        let Ok(raw) = fs::read_to_string(&path) else {
            return false;
        };
        let Ok(map) = serde_json::from_str::<HashMap<String, BaseHourStat>>(&raw) else {
            return false;
        };
        self.base_hourly = map;
        true
    }

    pub fn save_to(&self, path: &Path) -> anyhow::Result<()> {
        if let Some(p) = path.parent() {
            if !p.as_os_str().is_empty() {
                fs::create_dir_all(p)?;
            }
        }
        let data = serde_json::to_string(&self.base_hourly)?;
        fs::write(path, data)?;
        Ok(())
    }

    /// Askeri üs çevresindeki aktif askeri uçak sayısını saatlik temel çizgiye göre değerlendirir.
    pub fn evaluate_base_surges(
        &mut self,
        bases: &[(String, String, f64, f64)], // (code, name, lat, lon)
        mil_air: &[&TargetTrack],
        now: DateTime<Utc>,
    ) -> Vec<(String, String, usize, f64, f64)> {
        let hr = now.hour();
        let mut surges = Vec::new();
        for (code, name, blat, blon) in bases {
            let count = mil_air
                .iter()
                .filter(|t| haversine_km(*blat, *blon, t.geo.lat, t.geo.lon) <= 65.0)
                .count();
            let key = format!("{}:{:02}", code, hr);
            let stat = self.base_hourly.entry(key).or_default();
            let prev_mean = stat.mean;
            if let Some(z) = stat.update_and_zscore(count as f64) {
                if count >= 4 && z >= 2.5 {
                    surges.push((code.clone(), name.clone(), count, prev_mean, z));
                }
            }
        }
        self.active_surges = surges.clone();
        surges
    }

    /// Birbirine < 25 km, benzer rota (< 20°) ve hızda seyreden askeri çiftleri (Co-Traveler) tespit eder.
    pub fn evaluate_cotravelers(
        &mut self,
        mil_tracks: &[&TargetTrack],
        now: DateTime<Utc>,
    ) -> Vec<CoTravelerPair> {
        let mut seen_this_tick: HashMap<(String, String), (&TargetTrack, &TargetTrack, f64)> =
            HashMap::new();
        let capped = &mil_tracks[..mil_tracks.len().min(140)];
        for i in 0..capped.len() {
            let a = capped[i];
            let (Some(hdg_a), Some(spd_a)) = (a.heading_deg, a.speed_kts) else {
                continue;
            };
            if spd_a < 8.0 {
                continue;
            }
            for b in capped.iter().skip(i + 1) {
                if a.domain != b.domain {
                    continue;
                }
                let (Some(hdg_b), Some(spd_b)) = (b.heading_deg, b.speed_kts) else {
                    continue;
                };
                if spd_b < 8.0 {
                    continue;
                }
                let mut dhdg = (hdg_a - hdg_b).abs() % 360.0;
                if dhdg > 180.0 {
                    dhdg = 360.0 - dhdg;
                }
                if dhdg > 20.0 {
                    continue;
                }
                let spd_ratio = (spd_a - spd_b).abs() / spd_a.max(spd_b).max(1.0);
                if spd_ratio > 0.25 {
                    continue;
                }
                let max_dist = if a.domain == Domain::Air { 25.0 } else { 15.0 };
                let dist = haversine_km(a.geo.lat, a.geo.lon, b.geo.lat, b.geo.lon);
                if dist <= max_dist {
                    let key = if a.id < b.id {
                        (a.id.clone(), b.id.clone())
                    } else {
                        (b.id.clone(), a.id.clone())
                    };
                    seen_this_tick.insert(key, (a, b, dist));
                }
            }
        }

        self.pair_streaks.retain(|k, _| seen_this_tick.contains_key(k));
        let mut active = Vec::new();
        for (key, (a, b, dist)) in seen_this_tick {
            let entry = self.pair_streaks.entry(key).or_insert(0);
            *entry = entry.saturating_add(1);
            if *entry >= 3 {
                active.push(CoTravelerPair {
                    id_a: a.id.clone(),
                    callsign_a: a.callsign.clone(),
                    id_b: b.id.clone(),
                    callsign_b: b.callsign.clone(),
                    domain: a.domain,
                    dist_km: dist,
                    streak: *entry,
                    last_seen: now,
                });
            }
        }
        active.sort_by_key(|x| std::cmp::Reverse(x.streak));
        active.truncate(24);
        self.active_cotravelers = active.clone();
        active
    }

    /// Sentinel v3 (WorldMonitor `temporal-baseline.ts` esinli): 6 istihbarat akışını bölgesel/küresel
    /// saatlik Welford Z-skoru ile değerlendirir (`Z >= 2.0 HIGH`, `Z >= 3.0 CRITICAL`).
    pub fn evaluate_temporal_anomalies(
        &mut self,
        observations: &[(TemporalStreamKind, String, f64)],
        now: DateTime<Utc>,
    ) -> Vec<TemporalAnomaly> {
        let hr = now.hour();
        let mut anomalies = Vec::new();
        for (stream, region, val) in observations {
            if !val.is_finite() || *val < 0.0 {
                continue;
            }
            let key = format!("{}:{}:{:02}", stream.key(), region, hr);
            let stat = self.stream_baselines.entry(key).or_default();
            let prev_mean = stat.mean;
            if let Some(z) = stat.update_and_zscore(*val) {
                let min_jump = (*val - prev_mean) >= 2.0 && *val >= prev_mean * 1.25;
                if z >= 1.75 && *val >= 3.0 && min_jump {
                    let severity = if z >= 3.0 {
                        TemporalSeverity::Critical
                    } else if z >= 2.0 {
                        TemporalSeverity::High
                    } else {
                        TemporalSeverity::Medium
                    };
                    let msg = format!(
                        "{} [{}]: {:.0} (exp {:.1}, Z={:.2})",
                        stream.label(),
                        region,
                        val,
                        prev_mean,
                        z
                    );
                    anomalies.push(TemporalAnomaly {
                        stream: *stream,
                        region: region.clone(),
                        current_count: *val,
                        expected_mean: (prev_mean * 10.0).round() / 10.0,
                        z_score: (z * 100.0).round() / 100.0,
                        severity,
                        message: msg,
                    });
                }
            }
        }
        anomalies.sort_by(|a, b| {
            b.z_score
                .partial_cmp(&a.z_score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        anomalies.truncate(16);
        self.active_temporal_anomalies = anomalies.clone();
        anomalies
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::GeoPoint;

    fn mk_mil(id: &str, lat: f64, lon: f64, hdg: f64, spd: f64) -> TargetTrack {
        TargetTrack {
            id: id.into(),
            callsign: id.to_uppercase(),
            domain: Domain::Air,
            geo: GeoPoint::new(lat, lon, Some(9000.0)),
            alt_geom: None,
            speed_kts: Some(spd),
            heading_deg: Some(hdg),
            vertical_rate_fpm: None,
            squawk: None,
            is_military: true,
            operator_country: None,
            operator_branch: None,
            airframe_or_vessel_class: None,
            origin: None,
            destination: None,
            vessel_type: None,
            info: String::new(),
            last_seen: Utc::now(),
        }
    }

    #[test]
    fn test_base_surge_zscore_and_cotraveler_detection() {
        let mut pol = PolState::default();
        let now = Utc::now();
        let bases = vec![("INC".into(), "Incirlik AB".into(), 37.0, 35.42)];

        // Train baseline with 1 aircraft for 6 ticks
        let t1 = mk_mil("m1", 37.05, 35.45, 90.0, 420.0);
        for _ in 0..6 {
            pol.evaluate_base_surges(&bases, &[&t1], now);
        }
        // Surge with 6 aircraft nearby
        let surge_fleet: Vec<TargetTrack> = (0..6)
            .map(|i| mk_mil(&format!("s{}", i), 37.02 + i as f64 * 0.01, 35.43, 90.0, 420.0))
            .collect();
        let refs: Vec<&TargetTrack> = surge_fleet.iter().collect();
        let surges = pol.evaluate_base_surges(&bases, &refs, now);
        assert_eq!(surges.len(), 1);
        assert!(surges[0].4 >= 2.5);

        // Co-traveler requires 3 consecutive ticks
        let a = mk_mil("wing1", 40.0, 29.0, 120.0, 450.0);
        let b = mk_mil("wing2", 40.05, 29.05, 125.0, 445.0);
        assert!(pol.evaluate_cotravelers(&[&a, &b], now).is_empty());
        assert!(pol.evaluate_cotravelers(&[&a, &b], now).is_empty());
        let pairs = pol.evaluate_cotravelers(&[&a, &b], now);
        assert_eq!(pairs.len(), 1);
        assert_eq!(pairs[0].streak, 3);
    }

    #[test]
    fn test_temporal_six_stream_baseline_zscore() {
        let mut pol = PolState::default();
        let now = Utc::now();
        for _ in 0..6 {
            let _ = pol.evaluate_temporal_anomalies(
                &[
                    (TemporalStreamKind::TelegramBursts, "GLOBAL".into(), 2.0),
                    (TemporalStreamKind::SatelliteFires, "EASTMED".into(), 10.0),
                ],
                now,
            );
        }
        let anom = pol.evaluate_temporal_anomalies(
            &[
                (TemporalStreamKind::TelegramBursts, "GLOBAL".into(), 18.0),
                (TemporalStreamKind::SatelliteFires, "EASTMED".into(), 11.0),
            ],
            now,
        );
        assert_eq!(anom.len(), 1);
        assert_eq!(anom[0].stream, TemporalStreamKind::TelegramBursts);
        assert_eq!(anom[0].severity, TemporalSeverity::Critical);
        assert!(anom[0].z_score >= 3.0);
    }
}
