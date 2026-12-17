//! Faz 3 (Gotham Terminal): Palantir AIP-Tarzı Deklaratif Playbook Kural Motoru
//! ve OpenCTI / CIA ACH Vaka Dosyası (Case Manager) Yöneticisi.

use crate::geo::haversine_km;
use crate::ontology::TacticalOntology;
use crate::types::{Domain, TargetTrack};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaybookRule {
    pub name: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// "air", "sea", "any"
    #[serde(default = "default_any")]
    pub domain: String,
    #[serde(default)]
    pub military_only: bool,
    #[serde(default)]
    pub sanctioned_only: bool,
    pub max_alt_ft: Option<f64>,
    pub near_lat: Option<f64>,
    pub near_lon: Option<f64>,
    pub radius_km: Option<f64>,
    #[serde(default)]
    pub actions: Vec<String>, // "flash_alert", "add_to_case", "webhook"
}

fn default_true() -> bool {
    true
}
fn default_any() -> String {
    "any".to_string()
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PlaybookConfig {
    #[serde(default)]
    pub rule: Vec<PlaybookRule>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaseEvidence {
    pub timestamp: DateTime<Utc>,
    pub kind: String, // "TARGET", "ALERT", "PIVOT", "NOTE"
    pub entity_id: Option<String>,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaseRecord {
    pub id: String,
    pub title: String,
    pub hypothesis: String,
    pub created_at: DateTime<Utc>,
    pub items: Vec<CaseEvidence>,
}

impl Default for CaseRecord {
    fn default() -> Self {
        Self {
            id: format!("CASE-{}-01", Utc::now().format("%Y%m%d")),
            title: "Aktif Operasyon Dosyasi".to_string(),
            hypothesis: "Coklu-sensor bulgulari izleniyor".to_string(),
            created_at: Utc::now(),
            items: Vec::new(),
        }
    }
}

impl CaseRecord {
    pub fn add_evidence(
        &mut self,
        kind: impl Into<String>,
        entity_id: Option<String>,
        summary: impl Into<String>,
    ) {
        let sum = summary.into();
        if self.items.iter().any(|e| e.summary == sum) {
            return;
        }
        self.items.push(CaseEvidence {
            timestamp: Utc::now(),
            kind: kind.into(),
            entity_id,
            summary: sum,
        });
        if self.items.len() > 200 {
            self.items.remove(0);
        }
    }

    pub fn export_case_bundle(
        &self,
        ontology: &TacticalOntology,
        dir: &Path,
    ) -> anyhow::Result<(PathBuf, PathBuf)> {
        fs::create_dir_all(dir)?;
        let stamp = Utc::now().format("%Y%m%d_%H%M%S");
        let md_path = dir.join(format!("{}_{}.md", self.id.to_lowercase(), stamp));
        let stix_path = dir.join(format!("{}_{}.stix.json", self.id.to_lowercase(), stamp));

        let mut md = format!(
            "# {} — {}\n\n- **Olusturma (UTC):** {}\n- **Hipotez (ACH):** {}\n- **Kanit Sayisi:** {}\n\n## Kanitlar & Bulgular\n\n",
            self.id,
            self.title,
            self.created_at.format("%Y-%m-%d %H:%M:%S UTC"),
            self.hypothesis,
            self.items.len()
        );
        for item in &self.items {
            md.push_str(&format!(
                "- `[{}]` **{}** {} — {}\n",
                item.timestamp.format("%H:%M:%S UTC"),
                item.kind,
                item.entity_id
                    .as_deref()
                    .map(|id| format!("(`{}`)", id))
                    .unwrap_or_default(),
                item.summary
            ));
        }
        fs::write(&md_path, md)?;
        let stix = ontology.to_stix_2_1_json(None);
        fs::write(&stix_path, stix)?;
        Ok((md_path, stix_path))
    }
}

pub fn default_playbooks_path() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        let t = xdg.trim();
        if !t.is_empty() {
            return PathBuf::from(t).join("argus-osint").join("playbooks.toml");
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        let t = home.trim();
        if !t.is_empty() {
            return PathBuf::from(t).join(".config/argus-osint/playbooks.toml");
        }
    }
    PathBuf::from("playbooks.toml")
}

pub fn load_or_default_playbooks() -> Vec<PlaybookRule> {
    let path = default_playbooks_path();
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(cfg) = toml::from_str::<PlaybookConfig>(&raw) {
            if !cfg.rule.is_empty() {
                return cfg.rule;
            }
        }
    }
    vec![
        PlaybookRule {
            name: "Yaptirimli Gemi Bogaz Gecisi".to_string(),
            enabled: true,
            domain: "sea".to_string(),
            military_only: false,
            sanctioned_only: true,
            max_alt_ft: None,
            near_lat: Some(41.12),
            near_lon: Some(29.07),
            radius_km: Some(120.0),
            actions: vec!["flash_alert".into(), "add_to_case".into()],
        },
        PlaybookRule {
            name: "Alcak Irtifa Askeri Yaklasim (Incirlik)".to_string(),
            enabled: true,
            domain: "air".to_string(),
            military_only: true,
            sanctioned_only: false,
            max_alt_ft: Some(12000.0),
            near_lat: Some(37.0021),
            near_lon: Some(35.4259),
            radius_km: Some(150.0),
            actions: vec!["add_to_case".into()],
        },
    ]
}

pub fn match_playbook_rule(
    rule: &PlaybookRule,
    track: &TargetTrack,
    sanctioned_ids: &HashSet<String>,
) -> bool {
    if !rule.enabled {
        return false;
    }
    match rule.domain.to_lowercase().as_str() {
        "air" if track.domain != Domain::Air => return false,
        "sea" if track.domain != Domain::Sea => return false,
        _ => {}
    }
    if rule.military_only && !track.is_military {
        return false;
    }
    if rule.sanctioned_only && !sanctioned_ids.contains(&track.id) {
        return false;
    }
    if let Some(max_ft) = rule.max_alt_ft {
        let Some(alt_m) = track.geo.alt_m else {
            return false;
        };
        if alt_m * 3.28084 > max_ft {
            return false;
        }
    }
    if let (Some(lat), Some(lon), Some(r_km)) = (rule.near_lat, rule.near_lon, rule.radius_km) {
        if haversine_km(lat, lon, track.geo.lat, track.geo.lon) > r_km {
            return false;
        }
    }
    true
}

pub fn save_playbooks(rules: &[PlaybookRule]) -> anyhow::Result<()> {
    let path = default_playbooks_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let cfg = PlaybookConfig {
        rule: rules.to_vec(),
    };
    let toml_str = toml::to_string_pretty(&cfg)?;
    fs::write(path, toml_str)?;
    Ok(())
}

/// Stateful Playbook CRUD & evaluation engine.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PlaybookEngine {
    pub rules: Vec<PlaybookRule>,
}

impl PlaybookEngine {
    pub fn new() -> Self {
        Self {
            rules: load_or_default_playbooks(),
        }
    }

    pub fn from_rules(rules: Vec<PlaybookRule>) -> Self {
        Self { rules }
    }

    pub fn upsert_playbook(&mut self, rule: PlaybookRule) {
        if let Some(existing) = self
            .rules
            .iter_mut()
            .find(|r| r.name.eq_ignore_ascii_case(&rule.name))
        {
            *existing = rule;
        } else {
            self.rules.push(rule);
        }
    }

    pub fn delete_playbook(&mut self, name: &str) -> bool {
        let before = self.rules.len();
        self.rules.retain(|r| !r.name.eq_ignore_ascii_case(name));
        self.rules.len() != before
    }

    pub fn toggle_playbook(&mut self, name: &str) -> bool {
        if let Some(rule) = self
            .rules
            .iter_mut()
            .find(|r| r.name.eq_ignore_ascii_case(name))
        {
            rule.enabled = !rule.enabled;
            true
        } else {
            false
        }
    }

    pub fn evaluate(
        &self,
        track: &TargetTrack,
        sanctioned_ids: &HashSet<String>,
    ) -> Vec<&PlaybookRule> {
        self.rules
            .iter()
            .filter(|r| match_playbook_rule(r, track, sanctioned_ids))
            .collect()
    }

    pub fn save(&self) -> anyhow::Result<()> {
        save_playbooks(&self.rules)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::GeoPoint;

    #[test]
    fn test_playbook_rule_matching_and_case_export() {
        let rules = load_or_default_playbooks();
        assert!(!rules.is_empty());

        let vessel = TargetTrack {
            id: "273999111".into(),
            callsign: "SHADOW VESSEL".into(),
            domain: Domain::Sea,
            geo: GeoPoint::new(41.15, 29.08, None),
            alt_geom: None,
            speed_kts: Some(11.0),
            heading_deg: Some(180.0),
            vertical_rate_fpm: None,
            squawk: None,
            is_military: false,
            operator_country: None,
            operator_branch: None,
            airframe_or_vessel_class: None,
            origin: None,
            destination: None,
            vessel_type: Some("Tanker".into()),
            info: String::new(),
            last_seen: Utc::now(),
        };
        let mut sanc = HashSet::new();
        sanc.insert("273999111".to_string());
        assert!(match_playbook_rule(&rules[0], &vessel, &sanc));

        let mut case = CaseRecord::default();
        case.add_evidence("TARGET", Some("273999111".into()), "Sanctioned tanker near Bosphorus");
        assert_eq!(case.items.len(), 1);

        let mut engine = PlaybookEngine::from_rules(rules);
        let init_len = engine.rules.len();
        engine.upsert_playbook(PlaybookRule {
            name: "Test Rule".into(),
            enabled: true,
            domain: "air".into(),
            military_only: true,
            sanctioned_only: false,
            max_alt_ft: None,
            near_lat: None,
            near_lon: None,
            radius_km: None,
            actions: vec!["flash_alert".into()],
        });
        assert_eq!(engine.rules.len(), init_len + 1);
        assert!(engine.toggle_playbook("test rule"));
        assert!(!engine.rules.last().unwrap().enabled);
        assert!(engine.delete_playbook("test rule"));
        assert_eq!(engine.rules.len(), init_len);
    }
}
