//! Faz 2 (Gotham Terminal): Çoklu-Alan Ülke İstikrarsızlık Endeksi (CII — Country Instability Index)
//! WorldMonitor yaklaşımından uyarlanmıştır: 7 canlı akışı (Çatışma + Askeri Hava/Deniz + OONI Sansür
//! + IODA BGP Kesinti + GNSS Parazit + Termal/Yangın + OSINT Haber) 32 stratejik ülke için 0–100 bandında birleştirir.

use crate::geo::haversine_km;
use crate::state::AppState;
use crate::types::ThreatSeverity;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CiiBand {
    Stable,
    Elevated,
    High,
    Critical,
}

impl CiiBand {
    pub fn from_score(score: u8) -> Self {
        match score {
            75..=100 => CiiBand::Critical,
            50..=74 => CiiBand::High,
            25..=49 => CiiBand::Elevated,
            _ => CiiBand::Stable,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            CiiBand::Critical => "KRITIK",
            CiiBand::High => "YUKSEK",
            CiiBand::Elevated => "ARTMIS",
            CiiBand::Stable => "NORMAL",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CountryCii {
    pub iso2: String,
    pub name: String,
    pub lat: f64,
    pub lon: f64,
    pub score: u8,       // 0..=100
    pub delta: i16,      // Önceki hesaplamaya göre değişim
    pub band: CiiBand,
    pub conflict_pts: u8,
    pub military_pts: u8,
    pub cyber_cens_pts: u8,
    pub gnss_thermal_pts: u8,
    pub news_pts: u8,
    pub driver_summary: String,
}

struct StrategicCountry {
    iso2: &'static str,
    name: &'static str,
    keywords: &'static [&'static str],
    lat: f64,
    lon: f64,
    radius_km: f64,
}

const STRATEGIC_COUNTRIES: &[StrategicCountry] = &[
    StrategicCountry { iso2: "TR", name: "Turkiye", keywords: &["TURKEY", "TURKIYE", "ANKARA", "ISTANBUL"], lat: 39.0, lon: 35.2, radius_km: 580.0 },
    StrategicCountry { iso2: "UA", name: "Ukrayna", keywords: &["UKRAINE", "KYIV", "KIEV", "DONBAS", "ODESSA", "KHARKIV"], lat: 49.0, lon: 31.5, radius_km: 520.0 },
    StrategicCountry { iso2: "RU", name: "Rusya", keywords: &["RUSSIA", "MOSCOW", "KREMLIN", "BELGOROD", "CRIMEA"], lat: 55.7, lon: 37.6, radius_km: 750.0 },
    StrategicCountry { iso2: "IL", name: "Israil", keywords: &["ISRAEL", "TEL AVIV", "GAZA", "IDF", "JERUSALEM"], lat: 31.8, lon: 34.8, radius_km: 240.0 },
    StrategicCountry { iso2: "IR", name: "Iran", keywords: &["IRAN", "TEHRAN", "IRGC", "ISFAHAN", "HORMUZ"], lat: 32.5, lon: 53.5, radius_km: 650.0 },
    StrategicCountry { iso2: "SY", name: "Suriye", keywords: &["SYRIA", "DAMASCUS", "ALEPPO", "IDLIB"], lat: 35.0, lon: 38.5, radius_km: 340.0 },
    StrategicCountry { iso2: "LB", name: "Lubnan", keywords: &["LEBANON", "BEIRUT", "HEZBOLLAH"], lat: 33.9, lon: 35.8, radius_km: 160.0 },
    StrategicCountry { iso2: "IQ", name: "Irak", keywords: &["IRAQ", "BAGHDAD", "ERBIL", "BASRA"], lat: 33.2, lon: 43.7, radius_km: 420.0 },
    StrategicCountry { iso2: "YE", name: "Yemen", keywords: &["YEMEN", "HOUTHI", "SANAA", "ADEN", "RED SEA"], lat: 15.5, lon: 45.5, radius_km: 420.0 },
    StrategicCountry { iso2: "SA", name: "S. Arabistan", keywords: &["SAUDI", "RIYADH", "JEDDAH"], lat: 24.5, lon: 45.0, radius_km: 650.0 },
    StrategicCountry { iso2: "EG", name: "Misir", keywords: &["EGYPT", "CAIRO", "SUEZ", "SINAI"], lat: 27.5, lon: 30.8, radius_km: 520.0 },
    StrategicCountry { iso2: "GR", name: "Yunanistan", keywords: &["GREECE", "ATHENS", "AEGEAN", "CRETE"], lat: 38.5, lon: 23.7, radius_km: 340.0 },
    StrategicCountry { iso2: "CY", name: "Kibris", keywords: &["CYPRUS", "NICOSIA", "AKROTIRI"], lat: 35.1, lon: 33.4, radius_km: 180.0 },
    StrategicCountry { iso2: "SD", name: "Sudan", keywords: &["SUDAN", "KHARTOUM", "DARFUR", "RSF"], lat: 15.6, lon: 32.5, radius_km: 600.0 },
    StrategicCountry { iso2: "LY", name: "Libya", keywords: &["LIBYA", "TRIPOLI", "BENGHAZI"], lat: 29.0, lon: 17.5, radius_km: 550.0 },
    StrategicCountry { iso2: "AZ", name: "Azerbaycan", keywords: &["AZERBAIJAN", "BAKU"], lat: 40.4, lon: 47.6, radius_km: 260.0 },
    StrategicCountry { iso2: "AM", name: "Ermenistan", keywords: &["ARMENIA", "YEREVAN"], lat: 40.2, lon: 44.5, radius_km: 180.0 },
    StrategicCountry { iso2: "GE", name: "Gurcistan", keywords: &["GEORGIA", "TBILISI"], lat: 42.1, lon: 43.4, radius_km: 220.0 },
    StrategicCountry { iso2: "PL", name: "Polonya", keywords: &["POLAND", "WARSAW", "RZESZOW"], lat: 52.1, lon: 19.4, radius_km: 380.0 },
    StrategicCountry { iso2: "RO", name: "Romanya", keywords: &["ROMANIA", "BUCHAREST", "CONSTANTA"], lat: 45.9, lon: 25.0, radius_km: 320.0 },
    StrategicCountry { iso2: "TW", name: "Tayvan", keywords: &["TAIWAN", "TAIPEI", "PLA"], lat: 23.7, lon: 121.0, radius_km: 280.0 },
    StrategicCountry { iso2: "CN", name: "Cin", keywords: &["CHINA", "BEIJING", "SOUTH CHINA SEA"], lat: 35.0, lon: 112.0, radius_km: 900.0 },
    StrategicCountry { iso2: "KP", name: "Kuzey Kore", keywords: &["NORTH KOREA", "PYONGYANG", "DPRK"], lat: 40.0, lon: 127.0, radius_km: 320.0 },
    StrategicCountry { iso2: "KR", name: "Guney Kore", keywords: &["SOUTH KOREA", "SEOUL"], lat: 36.5, lon: 127.8, radius_km: 280.0 },
    StrategicCountry { iso2: "JP", name: "Japonya", keywords: &["JAPAN", "TOKYO", "OKINAWA"], lat: 36.2, lon: 138.2, radius_km: 580.0 },
    StrategicCountry { iso2: "PK", name: "Pakistan", keywords: &["PAKISTAN", "ISLAMABAD", "KARACHI"], lat: 30.4, lon: 69.3, radius_km: 560.0 },
    StrategicCountry { iso2: "IN", name: "Hindistan", keywords: &["INDIA", "NEW DELHI", "KASHMIR"], lat: 23.5, lon: 78.9, radius_km: 850.0 },
    StrategicCountry { iso2: "MM", name: "Myanmar", keywords: &["MYANMAR", "BURMA", "YANGON"], lat: 20.5, lon: 96.2, radius_km: 480.0 },
    StrategicCountry { iso2: "VE", name: "Venezuela", keywords: &["VENEZUELA", "CARACAS"], lat: 8.0, lon: -66.0, radius_km: 480.0 },
    StrategicCountry { iso2: "US", name: "ABD", keywords: &["UNITED STATES", "PENTAGON", "WASHINGTON", "CENTCOM"], lat: 39.0, lon: -96.0, radius_km: 1200.0 },
    StrategicCountry { iso2: "GB", name: "Birlesik Kr.", keywords: &["UNITED KINGDOM", "LONDON", "RAF"], lat: 54.0, lon: -2.0, radius_km: 450.0 },
    StrategicCountry { iso2: "DE", name: "Almanya", keywords: &["GERMANY", "BERLIN", "RAMSTEIN"], lat: 51.2, lon: 10.4, radius_km: 380.0 },
];

pub fn compute_cii_rankings(state: &AppState) -> Vec<CountryCii> {
    let prev_scores: HashMap<&str, u8> = state
        .cii_rankings
        .iter()
        .map(|c| (c.iso2.as_str(), c.score))
        .collect();

    let mut out = Vec::with_capacity(STRATEGIC_COUNTRIES.len());

    for c in STRATEGIC_COUNTRIES {
        // 1. Çatışma (GDELT / ACLED + EVI) — max 28 puan
        let mut conflict_hits = 0usize;
        for ev in state.acled_events.iter() {
            let up = ev.country.to_uppercase();
            if c.keywords.iter().any(|k| up.contains(k))
                || haversine_km(c.lat, c.lon, ev.lat, ev.lon) <= c.radius_km
            {
                conflict_hits += 1;
            }
        }
        let evi_bonus = state
            .escalation_metrics
            .iter()
            .find(|m| {
                m.country_code.eq_ignore_ascii_case(c.iso2)
                    || c.keywords
                        .iter()
                        .any(|k| m.country_name.to_uppercase().contains(k))
            })
            .map(|m| (m.evi_score / 4).min(14) as usize)
            .unwrap_or(0);
        let conflict_pts = ((conflict_hits * 7).min(18) + evi_bonus).min(28) as u8;

        // 2. Askeri Hava/Deniz Yoğunluğu — max 20 puan
        let mut mil_count = 0usize;
        for t in state.air_targets.iter().chain(state.sea_targets.iter()) {
            if t.is_military && haversine_km(c.lat, c.lon, t.geo.lat, t.geo.lon) <= c.radius_km {
                mil_count += 1;
            }
        }
        let military_pts = (mil_count * 3).min(20) as u8;

        // 3. OONI Sansür + IODA BGP Kesinti — max 18 puan
        let ooni_hits = state
            .censorship_events
            .iter()
            .filter(|e| e.country_code.eq_ignore_ascii_case(c.iso2))
            .count();
        let ioda_hits = state
            .cyber_incidents
            .iter()
            .filter(|inc| {
                let up = format!("{} {}", inc.title, inc.target).to_uppercase();
                c.keywords.iter().any(|k| up.contains(k))
            })
            .count();
        let cyber_cens_pts = ((ooni_hits * 4).min(10) + (ioda_hits * 4).min(8)).min(18) as u8;

        // 4. GNSS Parazit + GPS-JAM + Termal Yangın — max 22 puan
        let gnss_hits = state
            .gnss_grid
            .iter()
            .filter(|g| haversine_km(c.lat, c.lon, g.lat, g.lon) <= c.radius_km)
            .map(|g| g.severity as usize)
            .sum::<usize>()
            + state
                .gps_jamming_zones
                .iter()
                .filter(|(lat, lon, _, _)| haversine_km(c.lat, c.lon, *lat, *lon) <= c.radius_km)
                .count()
                * 3;
        let fire_hits = state
            .firms_fires
            .iter()
            .filter(|f| f.brightness >= 340.0 && haversine_km(c.lat, c.lon, f.lat, f.lon) <= c.radius_km)
            .count();
        let gnss_thermal_pts = ((gnss_hits * 3).min(12) + (fire_hits / 2).min(10)).min(22) as u8;

        // 5. OSINT Haber Şiddeti — max 12 puan
        let mut news_score = 0usize;
        for n in state.news.iter() {
            let up = n.title.to_uppercase();
            if c.keywords.iter().any(|k| up.contains(k)) {
                news_score += match n.severity {
                    ThreatSeverity::Emergency | ThreatSeverity::Critical => 4,
                    ThreatSeverity::Warning => 2,
                    _ => 1,
                };
            }
        }
        let news_pts = news_score.min(12) as u8;

        let score = (conflict_pts as u16
            + military_pts as u16
            + cyber_cens_pts as u16
            + gnss_thermal_pts as u16
            + news_pts as u16)
            .min(100) as u8;
        let prev = prev_scores.get(c.iso2).copied().unwrap_or(score);
        let delta = (score as i16) - (prev as i16);

        let mut drivers = Vec::new();
        if conflict_pts >= 8 {
            drivers.push(format!("CTS:{}", conflict_pts));
        }
        if military_pts >= 6 {
            drivers.push(format!("ASK:{}", military_pts));
        }
        if cyber_cens_pts >= 4 {
            drivers.push(format!("SBR:{}", cyber_cens_pts));
        }
        if gnss_thermal_pts >= 4 {
            drivers.push(format!("JAM/TRM:{}", gnss_thermal_pts));
        }
        if news_pts >= 4 {
            drivers.push(format!("HBR:{}", news_pts));
        }
        let driver_summary = if drivers.is_empty() {
            "Sakin / temel seviye".to_string()
        } else {
            drivers.join(" + ")
        };

        out.push(CountryCii {
            iso2: c.iso2.to_string(),
            name: c.name.to_string(),
            lat: c.lat,
            lon: c.lon,
            score,
            delta,
            band: CiiBand::from_score(score),
            conflict_pts,
            military_pts,
            cyber_cens_pts,
            gnss_thermal_pts,
            news_pts,
            driver_summary,
        });
    }

    out.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.name.cmp(&b.name)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AppConfig;
    use crate::types::{AcledEvent, CensorshipEvent, Domain, GeoPoint, TargetTrack};
    use chrono::Utc;

    #[test]
    fn test_multi_domain_cii_scoring_and_bands() {
        let mut st = AppState::new(AppConfig::default());
        for i in 0..4 {
            st.acled_events.push(AcledEvent {
                event_id: format!("ev-{}", i),
                event_date: "2026-12-03".into(),
                country: "Ukraine".into(),
                location: "Donbas".into(),
                event_type: "Battles".into(),
                sub_event_type: "Armed clash".into(),
                actor1: "A".into(),
                actor2: Some("B".into()),
                fatalities: 2,
                lat: 48.5,
                lon: 37.5,
                notes: "clash".into(),
            });
        }
        for i in 0..5 {
            st.upsert_target(TargetTrack {
                id: format!("mil{}", i),
                callsign: format!("FORTE{}", i),
                domain: Domain::Air,
                geo: GeoPoint::new(48.8, 31.4, Some(12000.0)),
                alt_geom: None,
                speed_kts: Some(400.0),
                heading_deg: Some(90.0),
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
            });
        }
        st.censorship_events.push(CensorshipEvent {
            country_code: "UA".into(),
            target: "Web".into(),
            test_name: "web_connectivity".into(),
            anomaly_count: 10,
            confirmed_blocked: true,
            measured_at: "2026-12-03".into(),
        });

        let ranks = compute_cii_rankings(&st);
        let ua = ranks.iter().find(|r| r.iso2 == "UA").expect("UA in CII");
        assert!(ua.score >= 30, "expected elevated/high CII for UA, got {}", ua.score);
        assert!(ua.conflict_pts > 0 && ua.military_pts > 0 && ua.cyber_cens_pts > 0);
        assert_ne!(ua.band, CiiBand::Stable);
    }
}
