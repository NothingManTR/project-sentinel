//! Sentinel v3 — Sweep Delta & Eskalasyon Motoru (Crucix `lib/delta/engine.mjs` esinli)
//! Periyodik tarama döngüleri arasındaki sayısal ve nitel farkları hesaplar, gürültü eşiklerini uygular,
//! SHA-256 semantik tekilleştirme (dedup) ile tekrarlı uyarıları süzer ve FLASH/PRIORITY/ROUTINE kademesi atar.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum AlertTier {
    Routine,
    Priority,
    Flash,
}

impl AlertTier {
    pub fn as_str(&self) -> &'static str {
        match self {
            AlertTier::Routine => "ROUTINE",
            AlertTier::Priority => "PRIORITY",
            AlertTier::Flash => "FLASH",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThreatVelocity {
    Escalating,
    Stable,
    Deescalating,
}

impl ThreatVelocity {
    pub fn label(&self) -> &'static str {
        use crate::i18n::t;
        match self {
            ThreatVelocity::Escalating => t("YUKSELIYOR", "ESCALATING"),
            ThreatVelocity::Stable => t("STABIL", "STABLE"),
            ThreatVelocity::Deescalating => t("AZALIYOR", "DE-ESCALATING"),
        }
    }

    pub fn arrow(&self) -> &'static str {
        match self {
            ThreatVelocity::Escalating => "▲",
            ThreatVelocity::Stable => "►",
            ThreatVelocity::Deescalating => "▼",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeltaSeverity {
    Moderate,
    High,
    Critical,
}

impl DeltaSeverity {
    pub fn as_str(&self) -> &'static str {
        match self {
            DeltaSeverity::Moderate => "MODERATE",
            DeltaSeverity::High => "HIGH",
            DeltaSeverity::Critical => "CRITICAL",
        }
    }
}

/// Bir tarama döngüsünün (sweep) özet sayısal ve olaysal anlık görüntüsü.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SweepSnapshot {
    pub ts_utc: i64,
    /// Yüzdesel değişimi izlenen makro / piyasa / endeks metrikleri (vix, brent, wti, gold, btc, natgas, top_cii)
    pub numeric_metrics: HashMap<String, f64>,
    /// Mutlak eşikli taktik sayaçlar (mil_air, vessels, thermal_total, acled_events, acled_fatalities, urgent_telegram, news_count, sources_ok, gnss_cells)
    pub count_metrics: HashMap<String, i64>,
    /// Acil OSINT/Telegram mesajlarının (stable_key, başlık/özet) listesi
    pub urgent_items: Vec<(String, String)>,
}

/// Gürültü bastırma eşikleri (Crucix Delta Engine v2 kalibrasyonu).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeltaThresholds {
    /// Metrik adı -> minimum yüzde değişim eşiği
    pub numeric_pct: HashMap<String, f64>,
    /// Metrik adı -> minimum mutlak fark eşiği
    pub count_abs: HashMap<String, i64>,
}

impl Default for DeltaThresholds {
    fn default() -> Self {
        let mut numeric_pct = HashMap::new();
        numeric_pct.insert("vix".to_string(), 5.0);
        numeric_pct.insert("brent".to_string(), 3.0);
        numeric_pct.insert("wti".to_string(), 3.0);
        numeric_pct.insert("natgas".to_string(), 5.0);
        numeric_pct.insert("gold".to_string(), 2.0);
        numeric_pct.insert("silver".to_string(), 3.0);
        numeric_pct.insert("btc".to_string(), 4.0);
        numeric_pct.insert("top_cii".to_string(), 8.0);

        let mut count_abs = HashMap::new();
        count_abs.insert("mil_air".to_string(), 10);
        count_abs.insert("vessels".to_string(), 15);
        count_abs.insert("thermal_total".to_string(), 50);
        count_abs.insert("acled_events".to_string(), 5);
        count_abs.insert("acled_fatalities".to_string(), 10);
        count_abs.insert("urgent_telegram".to_string(), 2);
        count_abs.insert("news_count".to_string(), 5);
        count_abs.insert("sources_ok".to_string(), 1);
        count_abs.insert("gnss_cells".to_string(), 3);

        Self {
            numeric_pct,
            count_abs,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeltaChange {
    pub key: String,
    pub label: String,
    pub from_val: f64,
    pub to_val: f64,
    pub delta_val: f64,
    pub pct_change: f64,
    pub escalated: bool,
    pub severity: DeltaSeverity,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SweepDeltaReport {
    pub computed_at: DateTime<Utc>,
    pub velocity: ThreatVelocity,
    pub tier: AlertTier,
    pub escalated: Vec<DeltaChange>,
    pub deescalated: Vec<DeltaChange>,
    /// Önceki turlarda görülmemiş semantik olarak benzersiz yeni acil OSINT/Telegram sinyalleri
    pub new_urgent_signals: Vec<String>,
    pub unchanged_count: usize,
    pub critical_changes: usize,
}

/// Metni saat, sayı ve noktalama işaretlerinden arındırarak deterministik 12-hex SHA-256 semantik özet üretir.
pub fn semantic_content_hash(text: &str) -> String {
    let mut normalized = String::with_capacity(text.len().min(128));
    let mut prev_space = true;
    let mut prev_digit = false;

    for ch in text.chars() {
        let lower = ch.to_lowercase().next().unwrap_or(ch);
        if lower.is_ascii_digit() {
            if !prev_digit {
                normalized.push('N');
                prev_digit = true;
                prev_space = false;
            }
        } else if lower.is_alphanumeric() {
            normalized.push(lower);
            prev_digit = false;
            prev_space = false;
        } else if !prev_space {
            normalized.push(' ');
            prev_space = true;
            prev_digit = false;
        }
        if normalized.len() >= 100 {
            break;
        }
    }
    let trimmed = normalized.trim();
    let mut hasher = Sha256::new();
    hasher.update(trimmed.as_bytes());
    let digest = hasher.finalize();
    let mut out = String::with_capacity(12);
    for b in &digest[..6] {
        out.push_str(&format!("{:02x}", b));
    }
    out
}

pub fn metric_label(key: &str) -> &'static str {
    use crate::i18n::t;
    match key {
        "vix" => "VIX",
        "brent" => t("Brent Petrol", "Brent Crude"),
        "wti" => t("WTI Petrol", "WTI Crude"),
        "natgas" => t("Dogalgaz", "Natural Gas"),
        "gold" => t("Altin", "Gold"),
        "silver" => t("Gumus", "Silver"),
        "btc" => "Bitcoin",
        "top_cii" => t("Tepe CII Riski", "Peak CII Risk"),
        "mil_air" => t("Askeri Hava", "Military Air"),
        "vessels" => t("Deniz Hedefi", "Vessels"),
        "thermal_total" => t("Termal Tespit", "Thermal Detections"),
        "acled_events" => t("Catisma Olayi", "Conflict Events"),
        "acled_fatalities" => t("Catisma Kaybi", "Conflict Fatalities"),
        "urgent_telegram" => t("Acil Telegram", "Urgent Telegram"),
        "news_count" => t("Haber Akisi", "News Flow"),
        "sources_ok" => t("Aktif Kaynak", "Sources OK"),
        "gnss_cells" => t("GNSS Karistirma", "GNSS Jamming"),
        _ => "Metric",
    }
}

fn is_risk_key(key: &str) -> bool {
    matches!(
        key,
        "vix" | "brent" | "top_cii" | "mil_air" | "thermal_total" | "acled_events" | "urgent_telegram" | "gnss_cells"
    )
}

/// İki tarama anlık görüntüsü arasındaki farkı hesaplar ve önceki özet havuzuyla semantik dedup yapar.
pub fn compute_sweep_delta(
    current: &SweepSnapshot,
    previous: &SweepSnapshot,
    thresholds: &DeltaThresholds,
    prior_seen_hashes: &HashSet<String>,
) -> SweepDeltaReport {
    let mut escalated = Vec::new();
    let mut deescalated = Vec::new();
    let mut unchanged_count = 0usize;
    let mut critical_changes = 0usize;
    let mut risk_score_net: i32 = 0;

    // 1. Yüzdesel sayısal metrikler
    for (key, &curr_val) in &current.numeric_metrics {
        let Some(&prev_val) = previous.numeric_metrics.get(key) else {
            continue;
        };
        if !curr_val.is_finite() || !prev_val.is_finite() || prev_val.abs() < 1e-9 {
            continue;
        }
        let threshold = thresholds.numeric_pct.get(key).copied().unwrap_or(5.0);
        let pct = ((curr_val - prev_val) / prev_val.abs()) * 100.0;
        if pct.abs() >= threshold {
            let severity = if pct.abs() >= threshold * 3.0 {
                DeltaSeverity::Critical
            } else if pct.abs() >= threshold * 2.0 {
                DeltaSeverity::High
            } else {
                DeltaSeverity::Moderate
            };
            if severity == DeltaSeverity::Critical || pct.abs() >= 10.0 {
                critical_changes += 1;
            }
            let is_up = pct > 0.0;
            if is_risk_key(key) {
                risk_score_net += if is_up { 2 } else { -1 };
            }
            let ch = DeltaChange {
                key: key.clone(),
                label: metric_label(key).to_string(),
                from_val: prev_val,
                to_val: curr_val,
                delta_val: curr_val - prev_val,
                pct_change: (pct * 100.0).round() / 100.0,
                escalated: is_up,
                severity,
            };
            if is_up {
                escalated.push(ch);
            } else {
                deescalated.push(ch);
            }
        } else {
            unchanged_count += 1;
        }
    }

    // 2. Mutlak eşikli sayaç metrikleri
    for (key, &curr_cnt) in &current.count_metrics {
        let Some(&prev_cnt) = previous.count_metrics.get(key) else {
            continue;
        };
        let diff = curr_cnt - prev_cnt;
        let threshold = thresholds.count_abs.get(key).copied().unwrap_or(1).max(1);
        if diff.abs() >= threshold {
            let pct = if prev_cnt > 0 {
                (diff as f64 / prev_cnt as f64) * 100.0
            } else if diff > 0 {
                100.0
            } else {
                0.0
            };
            let severity = if diff.abs() >= threshold * 5 {
                DeltaSeverity::Critical
            } else if diff.abs() >= threshold * 2 {
                DeltaSeverity::High
            } else {
                DeltaSeverity::Moderate
            };
            if severity == DeltaSeverity::Critical {
                critical_changes += 1;
            }
            // sources_ok için düşüş kötüdür (eskalasyon / servis kesintisi)
            let is_escalating = if key == "sources_ok" { diff < 0 } else { diff > 0 };
            if is_risk_key(key) {
                risk_score_net += if is_escalating { 2 } else { -1 };
            }
            let ch = DeltaChange {
                key: key.clone(),
                label: metric_label(key).to_string(),
                from_val: prev_cnt as f64,
                to_val: curr_cnt as f64,
                delta_val: diff as f64,
                pct_change: (pct * 10.0).round() / 10.0,
                escalated: is_escalating,
                severity,
            };
            if is_escalating {
                escalated.push(ch);
            } else {
                deescalated.push(ch);
            }
        } else {
            unchanged_count += 1;
        }
    }

    // 3. Semantik tekilleştirmeli yeni acil OSINT/Telegram sinyalleri
    let mut prev_keys: HashSet<String> = prior_seen_hashes.clone();
    for (id, body) in &previous.urgent_items {
        if !id.is_empty() {
            prev_keys.insert(format!("id:{}", id));
        }
        prev_keys.insert(format!("sem:{}", semantic_content_hash(body)));
    }

    let mut new_urgent_signals = Vec::new();
    let mut local_seen = HashSet::new();
    for (id, body) in &current.urgent_items {
        let id_k = format!("id:{}", id);
        let sem_k = format!("sem:{}", semantic_content_hash(body));
        if (!id.is_empty() && prev_keys.contains(&id_k))
            || prev_keys.contains(&sem_k)
            || local_seen.contains(&sem_k)
        {
            continue;
        }
        local_seen.insert(sem_k);
        new_urgent_signals.push(body.clone());
    }
    if new_urgent_signals.len() >= 2 {
        risk_score_net += 2;
    }

    // Önem sırasına göre sırala
    escalated.sort_by(|a, b| {
        b.pct_change
            .abs()
            .partial_cmp(&a.pct_change.abs())
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    deescalated.sort_by(|a, b| {
        b.pct_change
            .abs()
            .partial_cmp(&a.pct_change.abs())
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let velocity = if risk_score_net >= 2 || critical_changes >= 1 {
        ThreatVelocity::Escalating
    } else if risk_score_net <= -2 {
        ThreatVelocity::Deescalating
    } else {
        ThreatVelocity::Stable
    };

    let tier = if critical_changes >= 1 || new_urgent_signals.len() >= 4 {
        AlertTier::Flash
    } else if !escalated.is_empty() || !new_urgent_signals.is_empty() {
        AlertTier::Priority
    } else {
        AlertTier::Routine
    };

    SweepDeltaReport {
        computed_at: Utc::now(),
        velocity,
        tier,
        escalated,
        deescalated,
        new_urgent_signals,
        unchanged_count,
        critical_changes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_semantic_hash_ignores_numbers_and_timestamps() {
        let h1 = semantic_content_hash("14:32 BREAKING: 3 missiles launched near Sevastopol!");
        let h2 = semantic_content_hash("14:49 BREAKING: 5 missiles launched near Sevastopol");
        assert_eq!(h1, h2);
        assert_eq!(h1.len(), 12);

        let h3 = semantic_content_hash("Naval convoy departing Tartus port");
        assert_ne!(h1, h3);
    }

    #[test]
    fn test_sweep_delta_escalation_thresholds_and_dedup() {
        let mut prev = SweepSnapshot::default();
        prev.numeric_metrics.insert("vix".into(), 18.0);
        prev.numeric_metrics.insert("brent".into(), 78.0);
        prev.count_metrics.insert("mil_air".into(), 20);
        prev.count_metrics.insert("thermal_total".into(), 100);
        prev.urgent_items.push((
            "ch/100".into(),
            "12:00 BREAKING: Air raid sirens in Odesa".into(),
        ));

        let mut curr = SweepSnapshot::default();
        curr.numeric_metrics.insert("vix".into(), 21.6); // +20% -> critical!
        curr.numeric_metrics.insert("brent".into(), 78.5); // +0.6% -> unchanged (noise suppressed)
        curr.count_metrics.insert("mil_air".into(), 38); // +18 -> escalated (threshold 10)
        curr.count_metrics.insert("thermal_total".into(), 112); // +12 -> unchanged (threshold 50)
        // Semantik olarak tekrar eden mesaj -> elenmeli
        curr.urgent_items.push((
            "ch/101".into(),
            "12:15 BREAKING: Air raid sirens in Odesa!".into(),
        ));
        // Gerçekten yeni acil sinyal -> dahil edilmeli
        curr.urgent_items.push((
            "ch/102".into(),
            "BREAKING: GPS jamming reported across Eastern Med".into(),
        ));

        let report = compute_sweep_delta(&curr, &prev, &DeltaThresholds::default(), &HashSet::new());
        assert_eq!(report.velocity, ThreatVelocity::Escalating);
        assert_eq!(report.tier, AlertTier::Flash);
        assert_eq!(report.escalated.len(), 2);
        assert_eq!(report.unchanged_count, 2);
        assert_eq!(report.new_urgent_signals.len(), 1);
        assert!(report.new_urgent_signals[0].contains("GPS jamming"));
    }
}
