//! SENTINEL v2 İstihbarat Analiz Standartları (Tradecraft):
//! - NATO Admiralty Code (STANAG 2511 / A1–F6) kaynak güvenilirlik ve bilgi doğruluk puanlaması
//! - CIA / Richards Heuer ACH (Analysis of Competing Hypotheses — Çelişen Hipotezler Matrisi)
//! - ICD 203 Words of Estimative Probability (WEP) & resmi istihbarat değerlendirme raporu üretici
//! - Bellingcat SunCalc Güneş & Gölge Kronolokasyon matematiği

use chrono::{DateTime, Datelike, NaiveDate, TimeZone, Timelike, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

// =========================================================================
// 1. NATO ADMIRALTY CODE (A1–F6)
// =========================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SourceReliability {
    A, // Tamamen güvenilir (doğrudan sensör / resmi radar)
    B, // Genellikle güvenilir (kurumsal/devlet veri akışı)
    C, // Makul derecede güvenilir (teyitli açık kaynak)
    D, // Genellikle güvenilmez
    E, // Güvenilmez
    F, // Değerlendirilemiyor
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum InfoCredibility {
    N1, // Bağımsız kaynaklarla teyitli
    N2, // Muhtemelen doğru
    N3, // Muhtemel / olası
    N4, // Şüpheli
    N5, // Olası değil
    N6, // Doğruluğu değerlendirilemiyor
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AdmiraltyGrade {
    pub source: SourceReliability,
    pub info: InfoCredibility,
}

impl Default for AdmiraltyGrade {
    fn default() -> Self {
        Self {
            source: SourceReliability::C,
            info: InfoCredibility::N3,
        }
    }
}

impl AdmiraltyGrade {
    pub const fn new(source: SourceReliability, info: InfoCredibility) -> Self {
        Self { source, info }
    }

    pub fn code(self) -> &'static str {
        match (self.source, self.info) {
            (SourceReliability::A, InfoCredibility::N1) => "A1",
            (SourceReliability::A, InfoCredibility::N2) => "A2",
            (SourceReliability::A, InfoCredibility::N3) => "A3",
            (SourceReliability::A, InfoCredibility::N4) => "A4",
            (SourceReliability::A, InfoCredibility::N5) => "A5",
            (SourceReliability::A, InfoCredibility::N6) => "A6",
            (SourceReliability::B, InfoCredibility::N1) => "B1",
            (SourceReliability::B, InfoCredibility::N2) => "B2",
            (SourceReliability::B, InfoCredibility::N3) => "B3",
            (SourceReliability::B, InfoCredibility::N4) => "B4",
            (SourceReliability::B, InfoCredibility::N5) => "B5",
            (SourceReliability::B, InfoCredibility::N6) => "B6",
            (SourceReliability::C, InfoCredibility::N1) => "C1",
            (SourceReliability::C, InfoCredibility::N2) => "C2",
            (SourceReliability::C, InfoCredibility::N3) => "C3",
            (SourceReliability::C, InfoCredibility::N4) => "C4",
            (SourceReliability::C, InfoCredibility::N5) => "C5",
            (SourceReliability::C, InfoCredibility::N6) => "C6",
            (SourceReliability::D, InfoCredibility::N1) => "D1",
            (SourceReliability::D, InfoCredibility::N2) => "D2",
            (SourceReliability::D, InfoCredibility::N3) => "D3",
            (SourceReliability::D, InfoCredibility::N4) => "D4",
            (SourceReliability::D, InfoCredibility::N5) => "D5",
            (SourceReliability::D, InfoCredibility::N6) => "D6",
            (SourceReliability::E, InfoCredibility::N1) => "E1",
            (SourceReliability::E, InfoCredibility::N2) => "E2",
            (SourceReliability::E, InfoCredibility::N3) => "E3",
            (SourceReliability::E, InfoCredibility::N4) => "E4",
            (SourceReliability::E, InfoCredibility::N5) => "E5",
            (SourceReliability::E, InfoCredibility::N6) => "E6",
            (SourceReliability::F, InfoCredibility::N1) => "F1",
            (SourceReliability::F, InfoCredibility::N2) => "F2",
            (SourceReliability::F, InfoCredibility::N3) => "F3",
            (SourceReliability::F, InfoCredibility::N4) => "F4",
            (SourceReliability::F, InfoCredibility::N5) => "F5",
            (SourceReliability::F, InfoCredibility::N6) => "F6",
        }
    }

    pub fn cycle_source(self) -> Self {
        let next = match self.source {
            SourceReliability::A => SourceReliability::B,
            SourceReliability::B => SourceReliability::C,
            SourceReliability::C => SourceReliability::D,
            SourceReliability::D => SourceReliability::E,
            SourceReliability::E => SourceReliability::F,
            SourceReliability::F => SourceReliability::A,
        };
        Self { source: next, ..self }
    }

    pub fn cycle_info(self) -> Self {
        let next = match self.info {
            InfoCredibility::N1 => InfoCredibility::N2,
            InfoCredibility::N2 => InfoCredibility::N3,
            InfoCredibility::N3 => InfoCredibility::N4,
            InfoCredibility::N4 => InfoCredibility::N5,
            InfoCredibility::N5 => InfoCredibility::N6,
            InfoCredibility::N6 => InfoCredibility::N1,
        };
        Self { info: next, ..self }
    }

    /// Kanıt ağırlığı (0.15..=1.0): A1=1.0, B2=0.82, C3=0.62, F6=0.20
    pub fn weight(self) -> f32 {
        let s = match self.source {
            SourceReliability::A => 1.0,
            SourceReliability::B => 0.85,
            SourceReliability::C => 0.70,
            SourceReliability::D => 0.45,
            SourceReliability::E => 0.25,
            SourceReliability::F => 0.35,
        };
        let i = match self.info {
            InfoCredibility::N1 => 1.0,
            InfoCredibility::N2 => 0.85,
            InfoCredibility::N3 => 0.65,
            InfoCredibility::N4 => 0.40,
            InfoCredibility::N5 => 0.20,
            InfoCredibility::N6 => 0.35,
        };
        ((s + i) * 0.5_f32).clamp(0.15, 1.0)
    }

    /// Kaynak adına göre otomatik varsayılan Admiralty derecesi atar.
    pub fn for_source_tag(source: &str) -> Self {
        let u = source.to_uppercase();
        if u.contains("ADS-B")
            || u.contains("AIS")
            || u.contains("USGS")
            || u.contains("KANDILLI")
            || u.contains("CELESTRAK")
            || u.contains("NOAA")
            || u.contains("METAR")
            || u.contains("LOCAL-SDR")
            || u.contains("OFAC")
            || u.contains("GLEIF")
        {
            Self::new(SourceReliability::A, InfoCredibility::N1)
        } else if u.contains("CISA")
            || u.contains("IODA")
            || u.contains("RIPE")
            || u.contains("FIRMS")
            || u.contains("NOTAM")
            || u.contains("OPENSANCTIONS")
            || u.contains("SATNOGS")
            || u.contains("YAPTIRIM")
            || u.contains("POL")
        {
            Self::new(SourceReliability::B, InfoCredibility::N1)
        } else if u.contains("GDELT")
            || u.contains("ACLED")
            || u.contains("OONI")
            || u.contains("EAM")
            || u.contains("DEEPSTATE")
            || u.contains("PIVOT")
            || u.contains("OSM")
        {
            Self::new(SourceReliability::B, InfoCredibility::N2)
        } else if u.contains("RSS") || u.contains("REUTERS") || u.contains("BBC") || u.contains("OSINT") {
            Self::new(SourceReliability::C, InfoCredibility::N3)
        } else {
            Self::new(SourceReliability::F, InfoCredibility::N6)
        }
    }
}

// =========================================================================
// 2. ACH (ANALYSIS OF COMPETING HYPOTHESES) & ICD 203 WEP
// =========================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AchRating {
    StrongSupport, // ++
    Support,       // +
    Neutral,       // 0
    Inconsistent,  // -
    StrongRefute,  // --
}

impl AchRating {
    pub fn symbol(self) -> &'static str {
        match self {
            AchRating::StrongSupport => " ++ ",
            AchRating::Support => "  + ",
            AchRating::Neutral => "  · ",
            AchRating::Inconsistent => "  - ",
            AchRating::StrongRefute => " -- ",
        }
    }

    pub fn next(self) -> Self {
        match self {
            AchRating::Neutral => AchRating::Support,
            AchRating::Support => AchRating::StrongSupport,
            AchRating::StrongSupport => AchRating::Inconsistent,
            AchRating::Inconsistent => AchRating::StrongRefute,
            AchRating::StrongRefute => AchRating::Neutral,
        }
    }

    /// Richards Heuer ACH kuralı: Hipotezler desteklenerek değil, TUTARSIZLIK (çürütme) puanıyla elenir.
    pub fn inconsistency_penalty(self) -> f32 {
        match self {
            AchRating::StrongRefute => 2.0,
            AchRating::Inconsistent => 1.0,
            _ => 0.0,
        }
    }

    pub fn support_bonus(self) -> f32 {
        match self {
            AchRating::StrongSupport => 1.5,
            AchRating::Support => 0.75,
            _ => 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WepLikelihood {
    AlmostCertain, // %95-99
    VeryLikely,    // %80-95
    Likely,        // %55-80
    RoughlyEven,   // %45-55
    Unlikely,      // %20-45
    VeryUnlikely,  // %5-20
    AlmostNoChance, // %1-5
}

impl WepLikelihood {
    pub fn label_tr(self) -> &'static str {
        use crate::i18n::t;
        match self {
            WepLikelihood::AlmostCertain => t("NEREDEYSE KESIN (%95-99)", "ALMOST CERTAIN (95-99%)"),
            WepLikelihood::VeryLikely => t("COK OLASI (%80-95)", "VERY LIKELY (80-95%)"),
            WepLikelihood::Likely => t("OLASI (%55-80)", "LIKELY (55-80%)"),
            WepLikelihood::RoughlyEven => t("ESIT OLASILIK (%45-55)", "ROUGHLY EVEN (45-55%)"),
            WepLikelihood::Unlikely => t("DUSUK OLASILIK (%20-45)", "UNLIKELY (20-45%)"),
            WepLikelihood::VeryUnlikely => t("COK DUSUK OLASILIK (%5-20)", "VERY UNLIKELY (5-20%)"),
            WepLikelihood::AlmostNoChance => t("NEREDEYSE IMKANSIZ (%1-5)", "ALMOST NO CHANCE (1-5%)"),
        }
    }

    pub fn from_inconsistency(penalty: f32, evidence_count: usize) -> Self {
        if evidence_count == 0 {
            return WepLikelihood::RoughlyEven;
        }
        let ratio = penalty / (evidence_count as f32).max(1.0);
        if ratio <= 0.05 {
            WepLikelihood::VeryLikely
        } else if ratio <= 0.30 {
            WepLikelihood::Likely
        } else if ratio <= 0.65 {
            WepLikelihood::RoughlyEven
        } else if ratio <= 1.15 {
            WepLikelihood::Unlikely
        } else {
            WepLikelihood::VeryUnlikely
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AchHypothesis {
    pub id: String,
    pub short_code: String, // "H1", "H2"...
    pub title: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AchEvidence {
    pub id: String,
    pub timestamp: DateTime<Utc>,
    pub source: String,
    pub grade: AdmiraltyGrade,
    pub entity_id: Option<String>,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AchCase {
    pub id: String,
    pub title: String,
    pub created_at: DateTime<Utc>,
    pub hypotheses: Vec<AchHypothesis>,
    pub evidence: Vec<AchEvidence>,
    /// Key: (evidence_idx, hypothesis_idx) -> AchRating
    pub scores: HashMap<(usize, usize), AchRating>,
}

impl Default for AchCase {
    fn default() -> Self {
        Self {
            id: format!("CASE-{}-01", Utc::now().format("%Y%m%d")),
            title: "Ana Operasyon Analiz Masasi".to_string(),
            created_at: Utc::now(),
            hypotheses: vec![
                AchHypothesis {
                    id: "H1".into(),
                    short_code: "H1".into(),
                    title: "Planli Tatbikat / Rutin Hareket".into(),
                },
                AchHypothesis {
                    id: "H2".into(),
                    short_code: "H2".into(),
                    title: "Istihbarat / Kesif Hazirligi".into(),
                },
                AchHypothesis {
                    id: "H3".into(),
                    short_code: "H3".into(),
                    title: "Yaptirim Delme / Gizli Operasyon".into(),
                },
            ],
            evidence: Vec::new(),
            scores: HashMap::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct HypothesisScoreSummary {
    pub hypothesis_idx: usize,
    pub inconsistency: f32,
    pub support: f32,
    pub likelihood: WepLikelihood,
}

impl AchCase {
    pub fn add_evidence(
        &mut self,
        source: impl Into<String>,
        grade: AdmiraltyGrade,
        entity_id: Option<String>,
        summary: impl Into<String>,
    ) {
        let sum = summary.into();
        if self.evidence.iter().any(|e| e.summary == sum) {
            return;
        }
        let idx = self.evidence.len() + 1;
        self.evidence.push(AchEvidence {
            id: format!("E{}", idx),
            timestamp: Utc::now(),
            source: source.into(),
            grade,
            entity_id,
            summary: sum,
        });
    }

    pub fn rating_at(&self, ev_idx: usize, hyp_idx: usize) -> AchRating {
        self.scores
            .get(&(ev_idx, hyp_idx))
            .copied()
            .unwrap_or(AchRating::Neutral)
    }

    pub fn cycle_rating(&mut self, ev_idx: usize, hyp_idx: usize) {
        if ev_idx >= self.evidence.len() || hyp_idx >= self.hypotheses.len() {
            return;
        }
        let next = self.rating_at(ev_idx, hyp_idx).next();
        self.scores.insert((ev_idx, hyp_idx), next);
    }

    /// Her hipotez için ağırlıklı Tutarsızlık Puanı ve ICD 203 WEP olasılığını hesaplar.
    pub fn evaluate_hypotheses(&self) -> Vec<HypothesisScoreSummary> {
        let mut out = Vec::with_capacity(self.hypotheses.len());
        for h_idx in 0..self.hypotheses.len() {
            let mut inc = 0.0f32;
            let mut sup = 0.0f32;
            for (e_idx, ev) in self.evidence.iter().enumerate() {
                let w = ev.grade.weight();
                let r = self.rating_at(e_idx, h_idx);
                inc += r.inconsistency_penalty() * w;
                sup += r.support_bonus() * w;
            }
            let likelihood = WepLikelihood::from_inconsistency(inc, self.evidence.len());
            out.push(HypothesisScoreSummary {
                hypothesis_idx: h_idx,
                inconsistency: inc,
                support: sup,
                likelihood,
            });
        }
        out
    }

    /// En az çürütülen (en düşük tutarsızlık puanlı) önde gelen hipotez indeksini döndürür.
    pub fn leading_hypothesis_idx(&self) -> Option<usize> {
        self.evaluate_hypotheses()
            .into_iter()
            .min_by(|a, b| {
                a.inconsistency
                    .total_cmp(&b.inconsistency)
                    .then_with(|| b.support.total_cmp(&a.support))
            })
            .map(|s| s.hypothesis_idx)
    }

    /// ICD 203 standardında resmi istihbarat değerlendirme raporu üretir.
    pub fn render_icd203_markdown(&self) -> String {
        let evals = self.evaluate_hypotheses();
        let leader = self.leading_hypothesis_idx();
        let mut md = format!(
            "# ICD 203 ISTIHBARAT DEGERLENDIRME RAPORU — {}\n\n\
             - **Vaka Adi:** {}\n\
             - **Tarih (UTC):** {}\n\
             - **Kanit Sayisi:** {}\n\n\
             ## 1. Yonetici Yargisi (Key Judgments & WEP)\n\n",
            self.id,
            self.title,
            Utc::now().format("%Y-%m-%d %H:%M UTC"),
            self.evidence.len()
        );
        if let Some(li) = leader {
            if let (Some(h), Some(ev)) = (self.hypotheses.get(li), evals.get(li)) {
                md.push_str(&format!(
                    "- **One Cikan Hipotez ({}):** {} — Degerlendirme: **{}** (Tutarsizlik: {:.2}, Destek: {:.2})\n\n",
                    h.short_code,
                    h.title,
                    ev.likelihood.label_tr(),
                    ev.inconsistency,
                    ev.support
                ));
            }
        }
        md.push_str("## 2. Celisen Hipotezler Matrisi (ACH)\n\n| Kanit | Admiralty | Kaynak | ");
        for h in &self.hypotheses {
            md.push_str(&format!("{} | ", h.short_code));
        }
        md.push_str("\n| :--- | :---: | :--- | ");
        for _ in &self.hypotheses {
            md.push_str(":---: | ");
        }
        md.push('\n');
        for (ei, ev) in self.evidence.iter().enumerate() {
            md.push_str(&format!(
                "| {} ({}) | **{}** | {} | ",
                ev.id,
                ev.summary.replace('|', "/"),
                ev.grade.code(),
                ev.source
            ));
            for hi in 0..self.hypotheses.len() {
                md.push_str(&format!("`{}` | ", self.rating_at(ei, hi).symbol().trim()));
            }
            md.push('\n');
        }
        md.push_str("\n## 3. Alternatif Hipotez Degerlendirmeleri\n\n");
        for ev in &evals {
            if let Some(h) = self.hypotheses.get(ev.hypothesis_idx) {
                md.push_str(&format!(
                    "- **{} — {}:** {} (Tutarsizlik: `{:.2}` | Destek: `{:.2}`)\n",
                    h.short_code,
                    h.title,
                    ev.likelihood.label_tr(),
                    ev.inconsistency,
                    ev.support
                ));
            }
        }
        md
    }

    pub fn export_icd203_to_dir(&self, dir: &Path) -> anyhow::Result<PathBuf> {
        fs::create_dir_all(dir)?;
        let stamp = Utc::now().format("%Y%m%d_%H%M%S");
        let path = dir.join(format!("icd203_{}_{}.md", self.id.to_lowercase(), stamp));
        fs::write(&path, self.render_icd203_markdown())?;
        Ok(path)
    }
}

// =========================================================================
// 3. BELLINGCAT SUNCALC GÜNEŞ & GÖLGE KRONOLOKASYON MATEMATİĞİ
// =========================================================================

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct SolarPosition {
    pub elevation_deg: f64,
    pub azimuth_deg: f64, // Kuzeyden saat yönünde 0..360
    pub shadow_azimuth_deg: f64,
    pub shadow_ratio: Option<f64>, // Gölge uzunluğu / Nesne yüksekliği (yalnızca el > 0.5°)
}

/// NOAA/Meeus yaklaşımıyla verilen `(lat, lon, utc)` için güneş yüksekliği, azimutu ve gölge oranını hesaplar.
pub fn solar_position_utc(lat_deg: f64, lon_deg: f64, dt: DateTime<Utc>) -> SolarPosition {
    let doy = dt.ordinal() as f64;
    let frac_hr = dt.hour() as f64 + (dt.minute() as f64) / 60.0 + (dt.second() as f64) / 3600.0;
    let gamma = 2.0 * std::f64::consts::PI / 365.0 * (doy - 1.0 + (frac_hr - 12.0) / 24.0);

    let eqtime = 229.18
        * (0.000075
            + 0.001868 * gamma.cos()
            - 0.032077 * gamma.sin()
            - 0.014615 * (2.0 * gamma).cos()
            - 0.040849 * (2.0 * gamma).sin());
    let decl = 0.006918
        - 0.399912 * gamma.cos()
        + 0.070257 * gamma.sin()
        - 0.006758 * (2.0 * gamma).cos()
        + 0.000907 * (2.0 * gamma).sin()
        - 0.002697 * (3.0 * gamma).cos()
        + 0.00148 * (3.0 * gamma).sin();

    let true_solar_min = (frac_hr * 60.0 + eqtime + 4.0 * lon_deg).rem_euclid(1440.0);
    let ha_deg = true_solar_min / 4.0 - 180.0;
    let ha = ha_deg.to_radians();
    let lat = lat_deg.to_radians();

    let cos_zenith = (lat.sin() * decl.sin() + lat.cos() * decl.cos() * ha.cos()).clamp(-1.0, 1.0);
    let zenith = cos_zenith.acos();
    let el_deg = 90.0 - zenith.to_degrees();

    let sin_zen = zenith.sin().max(1e-6);
    let cos_az = ((lat.sin() * cos_zenith - decl.sin()) / (lat.cos().max(1e-6) * sin_zen)).clamp(-1.0, 1.0);
    let mut az_deg = cos_az.acos().to_degrees();
    if ha_deg > 0.0 {
        az_deg = (az_deg + 180.0) % 360.0;
    } else {
        az_deg = (540.0 - az_deg) % 360.0;
    }
    let shadow_az = (az_deg + 180.0) % 360.0;
    let shadow_ratio = if el_deg > 0.5 {
        Some(1.0 / el_deg.to_radians().tan())
    } else {
        None
    };

    SolarPosition {
        elevation_deg: el_deg,
        azimuth_deg: az_deg,
        shadow_azimuth_deg: shadow_az,
        shadow_ratio,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChronolocationMatch {
    pub utc_hhmm: String,
    pub elevation_deg: f64,
    pub shadow_azimuth_deg: f64,
    pub expected_shadow_m: f64,
    pub error_pct: f64,
}

/// Bir fotoğraf/videodaki nesne yüksekliği ve gölge uzunluğundan o gün içindeki olası UTC çekim saatlerini çözer.
pub fn chronolocate_by_shadow(
    lat_deg: f64,
    lon_deg: f64,
    date: NaiveDate,
    object_height_m: f64,
    measured_shadow_m: f64,
    measured_shadow_az_deg: Option<f64>,
) -> Vec<ChronolocationMatch> {
    if !object_height_m.is_finite()
        || !measured_shadow_m.is_finite()
        || object_height_m <= 0.05
        || measured_shadow_m <= 0.05
    {
        return Vec::new();
    }
    let mut candidates = Vec::new();
    for mins in (0..1440).step_by(5) {
        let Some(ndt) = date.and_hms_opt((mins / 60) as u32, (mins % 60) as u32, 0) else {
            continue;
        };
        let dt = Utc.from_utc_datetime(&ndt);
        let pos = solar_position_utc(lat_deg, lon_deg, dt);
        let Some(ratio) = pos.shadow_ratio else {
            continue;
        };
        let expected_m = object_height_m * ratio;
        let len_err_pct = ((expected_m - measured_shadow_m).abs() / measured_shadow_m) * 100.0;
        if len_err_pct > 12.0 {
            continue;
        }
        if let Some(target_az) = measured_shadow_az_deg {
            let mut daz = (pos.shadow_azimuth_deg - target_az).abs() % 360.0;
            if daz > 180.0 {
                daz = 360.0 - daz;
            }
            if daz > 18.0 {
                continue;
            }
        }
        candidates.push(ChronolocationMatch {
            utc_hhmm: format!("{:02}:{:02}Z", mins / 60, mins % 60),
            elevation_deg: pos.elevation_deg,
            shadow_azimuth_deg: pos.shadow_azimuth_deg,
            expected_shadow_m: expected_m,
            error_pct: len_err_pct,
        });
    }
    candidates.sort_by(|a, b| a.error_pct.total_cmp(&b.error_pct));
    candidates.truncate(8);
    candidates
}

/// Sentinel v3 (WorldMonitor `verify-claim.ts` esinli): Verilen bir haber/Telegram iddiasını
/// canlı fiziksel telemetriye (ADS-B, AIS, Termal kümeler, Deprem, ACLED, GNSS, Polymarket)
/// karşı çapraz doğrulayarak destekleyen/çelişen kanıtları ve önerilen NATO Admiralty notunu üretir.
pub fn verify_claim(
    state: &crate::state::AppState,
    claim: &str,
    location_hint: Option<&str>,
    explicit_lat_lon: Option<(f64, f64)>,
) -> crate::types::ClaimVerificationReport {
    use crate::geo::haversine_km;
    use crate::i18n::t;

    let coords = explicit_lat_lon.or_else(|| {
        location_hint
            .and_then(|loc| crate::analyst::resolve_keyless_place(state, loc))
            .map(|(la, lo, _, _)| (la, lo))
    });

    let mut supporting = Vec::new();
    let mut conflicting = Vec::new();
    let claim_low = claim.to_lowercase();

    if let Some((clat, clon)) = coords {
        let radius_km = 220.0;

        let mil_air: Vec<String> = state
            .air_targets
            .iter()
            .filter(|a| a.is_military && haversine_km(clat, clon, a.geo.lat, a.geo.lon) <= radius_km)
            .take(4)
            .map(|a| format!("ADS-B MIL: {}", a.callsign))
            .collect();
        if !mil_air.is_empty() {
            supporting.push(format!("{} ({})", mil_air.join(", "), mil_air.len()));
        } else if claim_low.contains("airstrike") || claim_low.contains("jet") || claim_low.contains("fighter") || claim_low.contains("uçak") {
            conflicting.push(t(
                "220 km yaricapta aktif askeri ADS-B transponderi gorulmedi (kapali olabilir).",
                "No active military ADS-B transponders within 220 km (may be dark).",
            ).to_string());
        }

        let naval_cnt = state
            .sea_targets
            .iter()
            .filter(|s| s.is_military && haversine_km(clat, clon, s.geo.lat, s.geo.lon) <= radius_km)
            .count();
        if naval_cnt > 0 {
            supporting.push(format!("AIS Naval: {} warships within 220 km", naval_cnt));
        }

        let therm_hits: Vec<String> = state
            .thermal_clusters
            .iter()
            .filter(|tc| haversine_km(clat, clon, tc.lat, tc.lon) <= 120.0)
            .take(3)
            .map(|tc| format!("FIRMS {} ({}x, {:.0}MW, {})", tc.id, tc.observation_count, tc.total_frp_mw, tc.context.label()))
            .collect();
        if !therm_hits.is_empty() {
            supporting.push(therm_hits.join(" | "));
        } else if claim_low.contains("fire") || claim_low.contains("explosion") || claim_low.contains("strike") || claim_low.contains("patlama") || claim_low.contains("yangın") {
            conflicting.push(t(
                "120 km icinde NASA FIRMS termal kume tespiti yok (bulut/uydu gecis gecikmesi olabilir).",
                "No NASA FIRMS thermal cluster within 120 km (possible cloud cover or pass lag).",
            ).to_string());
        }

        let eq_hits = state
            .earthquakes
            .iter()
            .filter(|e| haversine_km(clat, clon, e.lat, e.lon) <= 150.0)
            .count();
        if eq_hits > 0 {
            supporting.push(format!("Seismic: {} recent events within 150 km", eq_hits));
        }

        let acled_hits = state
            .acled_events
            .iter()
            .filter(|e| haversine_km(clat, clon, e.lat, e.lon) <= 150.0)
            .count();
        if acled_hits > 0 {
            supporting.push(format!("ACLED/GDELT: {} kinetic conflict events nearby", acled_hits));
        }

        let jam_hits = state
            .gps_jamming_zones
            .iter()
            .filter(|(la, lo, _, _)| haversine_km(clat, clon, *la, *lo) <= 250.0)
            .count();
        if jam_hits > 0 {
            supporting.push(format!("GNSS EW: {} jamming zones overlapping sector", jam_hits));
        }
    }

    // Bağımsız kaynak eşleşmesi (Telegram + Haber + Polymarket)
    let keywords: Vec<&str> = claim_low
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() >= 5)
        .take(5)
        .collect();
    if !keywords.is_empty() {
        let news_hits = state
            .news
            .iter()
            .filter(|n| {
                let nl = n.title.to_lowercase();
                keywords.iter().any(|k| nl.contains(k))
            })
            .count();
        if news_hits > 0 {
            supporting.push(format!("Wire News: {} matching agency headlines", news_hits));
        }
        let tg_hits = state
            .telegram_posts
            .iter()
            .filter(|p| {
                let pl = p.text.to_lowercase();
                keywords.iter().any(|k| pl.contains(k))
            })
            .count();
        if tg_hits >= 2 {
            supporting.push(format!("Telegram OSINT: {} independent channel posts", tg_hits));
        }
        for m in &state.geo_markets {
            let ml = m.question.to_lowercase();
            if keywords.iter().any(|k| ml.contains(k)) {
                supporting.push(format!(
                    "Polymarket: \"{}\" -> {:.0}% YES",
                    m.question.chars().take(48).collect::<String>(),
                    m.yes_prob_pct
                ));
                break;
            }
        }
    }

    let (admiralty, verdict) = match (supporting.len(), conflicting.len()) {
        (s, 0) if s >= 3 => (
            "A1",
            t("GUCLU FIZIKSEL DOGRULAMA (Coklu-INT teyitli)", "STRONGLY CORROBORATED (Multi-INT confirmed)"),
        ),
        (s, _) if s >= 2 => (
            "B2",
            t("KISMEN DOGRULANDI (Ikincil sensor teyidi mevcut)", "CORROBORATED (Secondary sensor support)"),
        ),
        (1, 0) => (
            "C3",
            t("TEK KAYNAK DESTEKLI (Ek teyit onerilir)", "SINGLE-SOURCE SUPPORT (Needs corroboration)"),
        ),
        (0, c) if c > 0 => (
            "D5",
            t("FIZIKSEL TELEMETRIYLE CELISIYOR / TEYITSIZ", "UNCORROBORATED / CONFLICTS WITH TELEMETRY"),
        ),
        _ => (
            "F6",
            t("DOGRULANAMADI (Yetersiz telemetri / konum verisi)", "CANNOT BE JUDGED (Insufficient telemetry)"),
        ),
    };

    crate::types::ClaimVerificationReport {
        claim: claim.to_string(),
        location_hint: location_hint.map(String::from),
        lat: coords.map(|c| c.0),
        lon: coords.map(|c| c.1),
        supporting_evidence: supporting,
        conflicting_evidence: conflicting,
        suggested_admiralty: admiralty.to_string(),
        verdict: verdict.to_string(),
        checked_at: Utc::now(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_admiralty_ach_inconsistency_and_icd203() {
        assert_eq!(AdmiraltyGrade::for_source_tag("ADS-B Hava").code(), "A1");
        assert_eq!(AdmiraltyGrade::for_source_tag("Telegram Unknown").code(), "F6");

        let mut case = AchCase::default();
        case.add_evidence(
            "ADS-B",
            AdmiraltyGrade::new(SourceReliability::A, InfoCredibility::N1),
            Some("ae0411".into()),
            "AAR tanker + 4 fighter package",
        );
        case.add_evidence(
            "OFAC",
            AdmiraltyGrade::new(SourceReliability::B, InfoCredibility::N1),
            Some("273999111".into()),
            "Sanctioned vessel AIS dark transit",
        );
        // Refute H1 (routine) on both evidence items; support H3 (sanction evasion)
        case.scores.insert((0, 0), AchRating::StrongRefute);
        case.scores.insert((1, 0), AchRating::StrongRefute);
        case.scores.insert((1, 2), AchRating::StrongSupport);

        assert_eq!(case.leading_hypothesis_idx(), Some(2));
        let md = case.render_icd203_markdown();
        assert!(md.contains("ICD 203"));
        assert!(md.contains("A1"));
        assert!(md.contains("H3"));
    }

    #[test]
    fn test_suncalc_solar_and_shadow_chronolocation() {
        let date = NaiveDate::from_ymd_opt(2026, 6, 21).expect("valid date");
        // Istanbul at solar noon (~10:05 UTC): high summer sun, short northward shadow
        let noon = Utc.from_utc_datetime(&date.and_hms_opt(10, 5, 0).expect("hms"));
        let pos = solar_position_utc(41.0082, 28.9784, noon);
        assert!(pos.elevation_deg > 68.0 && pos.elevation_deg < 76.0);
        let ratio = pos.shadow_ratio.expect("daylight shadow");
        let matches = chronolocate_by_shadow(41.0082, 28.9784, date, 10.0, 10.0 * ratio, None);
        assert!(!matches.is_empty());
        assert!(matches[0].error_pct < 5.0);
    }

    #[test]
    fn test_verify_claim_multi_int_corroboration() {
        let mut st = crate::state::AppState::new(crate::config::AppConfig::default());
        st.thermal_clusters.push(crate::thermal_escalation::ThermalEscalationCluster {
            id: "THM-001".into(),
            region_label: "Sevastopol".into(),
            lat: 44.61,
            lon: 33.52,
            observation_count: 5,
            max_brightness: 380.0,
            avg_brightness: 365.0,
            total_frp_mw: 420.0,
            night_detection_share: 1.0,
            z_score: 2.9,
            status: crate::thermal_escalation::ThermalStatus::Spike,
            context: crate::thermal_escalation::ThermalContext::ConflictAdjacent,
            nearby_assets: vec![],
            strategic_high: true,
        });
        st.gps_jamming_zones.push((44.6, 33.5, 80.0, "Black Sea EW".into()));
        st.news.push(crate::types::OsintNews {
            id: "n1".into(),
            title: "Explosions reported near Sevastopol naval facility".into(),
            source: "Reuters".into(),
            published: Utc::now(),
            category: "Conflict".into(),
            severity: crate::types::ThreatSeverity::Critical,
            link: String::new(),
        });

        let rep = verify_claim(
            &st,
            "Explosions and fire reported at Sevastopol port",
            Some("Sevastopol"),
            Some((44.61, 33.52)),
        );
        assert_eq!(rep.suggested_admiralty, "A1");
        assert!(rep.supporting_evidence.len() >= 3);
    }
}
