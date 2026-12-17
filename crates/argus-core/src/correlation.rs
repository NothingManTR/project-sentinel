//! Sentinel v3 — Çoklu-Katman Yakınsama / Korelasyon Motoru (WorldMonitor `correlation-engine/engine.ts` esinli)
//! Mekansal yakınlık (SpatialProximity), Ülke (CountryCode) ve Varlık (EntityKey) modlarında
//! farklı istihbarat alanlarından (Hava, Deniz, Termal, GNSS, Çatışma, Telegram, Siber) gelen sinyalleri
//! 0-100 puanlı ve trend takipli (Escalating/Stable/Deescalating) Yakınsama Kartlarına (ConvergenceCard) dönüştürür.

use crate::geo::haversine_km;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClusterMode {
    SpatialProximity,
    Country,
    Entity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConvergenceTrend {
    Escalating,
    Stable,
    Deescalating,
}

impl ConvergenceTrend {
    pub fn symbol(&self) -> &'static str {
        match self {
            ConvergenceTrend::Escalating => "▲",
            ConvergenceTrend::Stable => "►",
            ConvergenceTrend::Deescalating => "▼",
        }
    }

    pub fn label(&self) -> &'static str {
        use crate::i18n::t;
        match self {
            ConvergenceTrend::Escalating => t("ARTIS", "RISING"),
            ConvergenceTrend::Stable => t("STABIL", "STABLE"),
            ConvergenceTrend::Deescalating => t("DUSUS", "EASING"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignalEvidence {
    /// "MIL-AIR", "NAVAL", "THERMAL", "GNSS-JAM", "CONFLICT", "TELEGRAM", "CYBER", "SEISMIC"
    pub domain: String,
    pub label: String,
    /// Sinyal şiddeti (0.0..=1.0)
    pub weight: f64,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    pub country_code: Option<String>,
    pub entity_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConvergenceCard {
    pub id: String,
    pub mode: ClusterMode,
    pub title: String,
    pub score: u8,
    pub prev_score: Option<u8>,
    pub trend: ConvergenceTrend,
    pub domains: Vec<String>,
    pub signal_count: usize,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    pub country_code: Option<String>,
    pub evidence_summary: Vec<String>,
    pub computed_at: DateTime<Utc>,
}

/// Mekansal + Ülke bazlı çoklu-alan yakınsama kartlarını hesaplar ve önceki döngüyle trend karşılaştırır.
pub fn compute_convergence_cards(
    signals: &[SignalEvidence],
    previous_cards: &[ConvergenceCard],
    spatial_radius_km: f64,
    min_score: u8,
    max_cards: usize,
) -> Vec<ConvergenceCard> {
    if signals.len() < 2 {
        return Vec::new();
    }

    let prev_map: HashMap<&str, u8> = previous_cards
        .iter()
        .map(|c| (c.id.as_str(), c.score))
        .collect();

    let mut cards: Vec<ConvergenceCard> = Vec::new();

    // 1. Mekansal Yakınsama (SpatialProximity) — en az 2 farklı domain gerektirir
    let geo_signals: Vec<&SignalEvidence> = signals
        .iter()
        .filter(|s| s.lat.is_some_and(f64::is_finite) && s.lon.is_some_and(f64::is_finite))
        .collect();
    let mut visited = vec![false; geo_signals.len()];

    for i in 0..geo_signals.len() {
        if visited[i] {
            continue;
        }
        let s0 = geo_signals[i];
        let (lat0, lon0) = (s0.lat.unwrap_or(0.0), s0.lon.unwrap_or(0.0));
        visited[i] = true;
        let mut group = vec![s0];

        for j in (i + 1)..geo_signals.len() {
            if visited[j] {
                continue;
            }
            let sj = geo_signals[j];
            let (latj, lonj) = (sj.lat.unwrap_or(0.0), sj.lon.unwrap_or(0.0));
            if haversine_km(lat0, lon0, latj, lonj) <= spatial_radius_km {
                visited[j] = true;
                group.push(sj);
            }
        }

        if let Some(card) = build_card_from_group(&group, ClusterMode::SpatialProximity, None, &prev_map) {
            if card.score >= min_score {
                cards.push(card);
            }
        }
    }

    // 2. Ülke Bazlı Yakınsama (Country) — koordinatı olmayan (siber/haber/piyasa) sinyalleri de yakalar
    let mut by_country: HashMap<String, Vec<&SignalEvidence>> = HashMap::new();
    for s in signals {
        if let Some(ref cc) = s.country_code {
            let code = cc.trim().to_uppercase();
            if code.len() == 2 {
                by_country.entry(code).or_default().push(s);
            }
        }
    }
    for (cc, grp) in by_country {
        if let Some(card) = build_card_from_group(&grp, ClusterMode::Country, Some(cc), &prev_map) {
            if card.score >= min_score {
                // Aynı ülkede zaten yüksek skorlu mekansal kart yoksa veya daha yüksekse ekle
                let dup_same_cc = cards.iter().any(|c| {
                    c.country_code.as_deref() == card.country_code.as_deref()
                        && c.score >= card.score
                });
                if !dup_same_cc {
                    cards.push(card);
                }
            }
        }
    }

    // 3. Varlık Bazlı Yakınsama (Entity)
    let mut by_entity: HashMap<String, Vec<&SignalEvidence>> = HashMap::new();
    for s in signals {
        if let Some(ref ek) = s.entity_key {
            let norm = ek.trim().to_uppercase();
            if norm.len() >= 3 {
                by_entity.entry(norm).or_default().push(s);
            }
        }
    }
    for (ek, grp) in by_entity {
        if let Some(mut card) = build_card_from_group(&grp, ClusterMode::Entity, None, &prev_map) {
            card.id = format!("ENT:{}", ek);
            card.title = format!("ENTITY {} ({} INT)", ek, card.domains.len());
            if card.score >= min_score {
                cards.push(card);
            }
        }
    }

    cards.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| b.domains.len().cmp(&a.domains.len()))
            .then_with(|| b.signal_count.cmp(&a.signal_count))
    });
    cards.truncate(max_cards.max(1));
    cards
}

fn build_card_from_group(
    group: &[&SignalEvidence],
    mode: ClusterMode,
    explicit_cc: Option<String>,
    prev_map: &HashMap<&str, u8>,
) -> Option<ConvergenceCard> {
    if group.len() < 2 {
        return None;
    }

    let mut dom_set: HashSet<&str> = HashSet::new();
    let mut weight_sum = 0.0_f64;
    let mut lat_sum = 0.0_f64;
    let mut lon_sum = 0.0_f64;
    let mut geo_n = 0usize;
    let mut cc_counts: HashMap<&str, usize> = HashMap::new();
    let mut evidence_summary = Vec::new();

    for s in group {
        dom_set.insert(s.domain.as_str());
        weight_sum += s.weight.clamp(0.1, 1.0);
        if let (Some(la), Some(lo)) = (s.lat, s.lon) {
            if la.is_finite() && lo.is_finite() {
                lat_sum += la;
                lon_sum += lo;
                geo_n += 1;
            }
        }
        if let Some(ref cc) = s.country_code {
            *cc_counts.entry(cc.as_str()).or_insert(0) += 1;
        }
        if evidence_summary.len() < 5 {
            evidence_summary.push(format!("[{}] {}", s.domain, s.label));
        }
    }

    // Gerçek çapraz-alan yakınsaması için en az 2 farklı domain zorunlu
    if dom_set.len() < 2 {
        return None;
    }

    let mut domains: Vec<String> = dom_set.into_iter().map(String::from).collect();
    domains.sort();

    // Skor formülü (0..=100):
    // - Alan çeşitliliği: her benzersiz domain +18 puan (max 5 domain -> 90 baz potansiyel)
    // - Ağırlık yoğunluğu: toplam ağırlık * 9 (log-benzeri doygunluk)
    let diversity_pts = (domains.len() as f64) * 18.0;
    let density_pts = (weight_sum.min(6.0) * 8.5) + ((group.len().saturating_sub(2) as f64).min(6.0) * 2.5);
    let score = (diversity_pts + density_pts).round().clamp(0.0, 100.0) as u8;

    let (lat, lon) = if geo_n > 0 {
        (Some(lat_sum / geo_n as f64), Some(lon_sum / geo_n as f64))
    } else {
        (None, None)
    };

    let country_code = explicit_cc.or_else(|| {
        cc_counts
            .into_iter()
            .max_by_key(|(_, c)| *c)
            .map(|(k, _)| k.to_string())
    });

    let id = match mode {
        ClusterMode::SpatialProximity => format!(
            "GEO:{:.1},{:.1}",
            lat.unwrap_or(0.0),
            lon.unwrap_or(0.0)
        ),
        ClusterMode::Country => format!("CC:{}", country_code.as_deref().unwrap_or("XX")),
        ClusterMode::Entity => "ENT:GEN".to_string(),
    };

    let prev_score = prev_map.get(id.as_str()).copied();
    let trend = match prev_score {
        Some(ps) if score >= ps.saturating_add(5) => ConvergenceTrend::Escalating,
        Some(ps) if ps >= score.saturating_add(5) => ConvergenceTrend::Deescalating,
        None if score >= 70 => ConvergenceTrend::Escalating,
        _ => ConvergenceTrend::Stable,
    };

    let title = match (&country_code, lat, lon) {
        (Some(cc), _, _) => format!("{} // {}", cc, domains.join(" + ")),
        (None, Some(la), Some(lo)) => format!("{:.2}N {:.2}E // {}", la, lo, domains.join(" + ")),
        _ => domains.join(" + "),
    };

    Some(ConvergenceCard {
        id,
        mode,
        title,
        score,
        prev_score,
        trend,
        domains,
        signal_count: group.len(),
        lat,
        lon,
        country_code,
        evidence_summary,
        computed_at: Utc::now(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_spatial_convergence_scoring_and_trend() {
        let signals = vec![
            SignalEvidence {
                domain: "MIL-AIR".into(),
                label: "FORTE11 ISR Orbit".into(),
                weight: 0.9,
                lat: Some(44.5),
                lon: Some(33.5),
                country_code: Some("UA".into()),
                entity_key: None,
            },
            SignalEvidence {
                domain: "GNSS-JAM".into(),
                label: "Black Sea EW Zone".into(),
                weight: 0.85,
                lat: Some(44.6),
                lon: Some(33.7),
                country_code: Some("UA".into()),
                entity_key: None,
            },
            SignalEvidence {
                domain: "THERMAL".into(),
                label: "Sevastopol Thermal Spike".into(),
                weight: 0.95,
                lat: Some(44.58),
                lon: Some(33.52),
                country_code: Some("UA".into()),
                entity_key: None,
            },
            SignalEvidence {
                domain: "TELEGRAM".into(),
                label: "BREAKING: Air defense active".into(),
                weight: 0.8,
                lat: Some(44.61),
                lon: Some(33.53),
                country_code: Some("UA".into()),
                entity_key: None,
            },
        ];

        let cards = compute_convergence_cards(&signals, &[], 150.0, 45, 10);
        assert!(!cards.is_empty());
        let top = &cards[0];
        assert!(top.score >= 85, "4-domain convergence should score >= 85, got {}", top.score);
        assert_eq!(top.domains.len(), 4);
        assert_eq!(top.trend, ConvergenceTrend::Escalating);

        // Tekrar aynı sinyallerle çalıştırıldığında skor aynı kalıp trend Stable olmalı
        let cards2 = compute_convergence_cards(&signals, &cards, 150.0, 45, 10);
        assert_eq!(cards2[0].trend, ConvergenceTrend::Stable);
    }
}
