//! Faz 1 (Gotham Terminal): OpenSanctions & ABD Hazine OFAC SDN Yaptırım / Gölge Filo Tarayıcısı
//! %100 Ücretsiz, Sıfır Anahtar. 24 saatlik yerel önbellek (~/.cache/argus-osint/sanctions_index.json)
//! kullanarak canlı AIS gemilerini ve ADS-B uçaklarını O(1) hızda yaptırım listeleriyle çapraz eşleştirir.

use argus_core::types::{SanctionMatch, TargetTrack};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const OPENSANCTIONS_SIMPLE_CSV: &str =
    "https://data.opensanctions.org/datasets/latest/sanctions/targets.simple.csv";
const OFAC_SDN_CSV: &str = "https://www.treasury.gov/ofac/downloads/sdn.csv";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SanctionRecord {
    pub id: String,
    pub schema: String, // "Vessel", "Aircraft", "Company", "Person"
    pub name: String,
    pub program: String,
    pub identifiers: Vec<String>, // IMO, MMSI, ICAO, tail numbers
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SanctionsIndex {
    pub records: Vec<SanctionRecord>,
    #[serde(skip)]
    by_ident: HashMap<String, usize>,
    #[serde(skip)]
    by_name: HashMap<String, usize>,
}

impl SanctionsIndex {
    pub fn cache_path() -> PathBuf {
        if let Ok(xdg) = std::env::var("XDG_CACHE_HOME") {
            let t = xdg.trim();
            if !t.is_empty() {
                return PathBuf::from(t)
                    .join("argus-osint")
                    .join("sanctions_index.json");
            }
        }
        if let Ok(home) = std::env::var("HOME") {
            let t = home.trim();
            if !t.is_empty() {
                return PathBuf::from(t).join(".cache/argus-osint/sanctions_index.json");
            }
        }
        PathBuf::from("sanctions_index.json")
    }

    pub fn rebuild_lookup(&mut self) {
        self.by_ident.clear();
        self.by_name.clear();
        for (idx, r) in self.records.iter().enumerate() {
            let norm = normalize_name(&r.name);
            if norm.len() >= 5 {
                self.by_name.entry(norm).or_insert(idx);
            }
            for id in &r.identifiers {
                let clean = clean_ident(id);
                if clean.len() >= 6 {
                    self.by_ident.entry(clean).or_insert(idx);
                }
            }
        }
    }

    pub fn load_fresh_cache(max_age_secs: u64) -> Option<Self> {
        let path = Self::cache_path();
        let meta = fs::metadata(&path).ok()?;
        let modified = meta.modified().ok()?;
        let age = SystemTime::now().duration_since(modified).ok()?;
        if age.as_secs() > max_age_secs {
            return None;
        }
        let raw = fs::read_to_string(&path).ok()?;
        let mut idx: Self = serde_json::from_str(&raw).ok()?;
        if idx.records.is_empty() {
            return None;
        }
        idx.rebuild_lookup();
        Some(idx)
    }

    pub fn save_cache_to(&self, path: &Path) -> anyhow::Result<()> {
        if let Some(p) = path.parent() {
            if !p.as_os_str().is_empty() {
                fs::create_dir_all(p)?;
            }
        }
        let data = serde_json::to_string(&self.records)?;
        let wrapper = format!("{{\"records\":{}}}", data);
        fs::write(path, wrapper)?;
        Ok(())
    }

    /// Canlı bir hava veya deniz hedefini yaptırım indeksinde O(1) hızda arar.
    pub fn match_track(&self, track: &TargetTrack) -> Option<SanctionMatch> {
        let tid = clean_ident(&track.id);
        if tid.len() >= 6 {
            if let Some(&idx) = self.by_ident.get(&tid) {
                let r = &self.records[idx];
                return Some(SanctionMatch {
                    target_id: track.id.clone(),
                    target_callsign: track.callsign.clone(),
                    sanction_id: r.id.clone(),
                    entity_name: r.name.clone(),
                    program: r.program.clone(),
                    match_reason: format!("Kimlik eslesmesi ({})", track.id),
                });
            }
        }
        let cs = normalize_name(&track.callsign);
        if cs.len() >= 5 {
            if let Some(&idx) = self.by_name.get(&cs) {
                let r = &self.records[idx];
                return Some(SanctionMatch {
                    target_id: track.id.clone(),
                    target_callsign: track.callsign.clone(),
                    sanction_id: r.id.clone(),
                    entity_name: r.name.clone(),
                    program: r.program.clone(),
                    match_reason: format!("Isim/Cagri eslesmesi ({})", track.callsign),
                });
            }
        }
        None
    }

    /// Serbest metin (MCP `check_sanctions` için) arama
    pub fn search_query(&self, q: &str, limit: usize) -> Vec<SanctionRecord> {
        let norm = normalize_name(q);
        let ident = clean_ident(q);
        if norm.len() < 3 && ident.len() < 4 {
            return Vec::new();
        }
        self.records
            .iter()
            .filter(|r| {
                normalize_name(&r.name).contains(&norm)
                    || (!ident.is_empty()
                        && r.identifiers.iter().any(|id| clean_ident(id).contains(&ident)))
            })
            .take(limit)
            .cloned()
            .collect()
    }
}

pub async fn fetch_or_load_sanctions_index(client: &reqwest::Client) -> anyhow::Result<SanctionsIndex> {
    if let Some(cached) = SanctionsIndex::load_fresh_cache(24 * 3600) {
        return Ok(cached);
    }

    // 1. Birincil: OpenSanctions simple CSV (yalnızca Vessel + Aircraft kayıtları süzülür)
    let mut records = Vec::new();
    if let Ok(resp) = client
        .get(OPENSANCTIONS_SIMPLE_CSV)
        .timeout(Duration::from_secs(28))
        .send()
        .await
    {
        if resp.status().is_success() {
            if let Ok(raw) = crate::read_text_limited(resp, 45 * 1024 * 1024).await {
                records = parse_opensanctions_simple_csv(&raw);
            }
        }
    }

    // 2. Yedek: ABD Hazine Bakanlığı OFAC SDN CSV
    if records.is_empty() {
        let resp = client
            .get(OFAC_SDN_CSV)
            .timeout(Duration::from_secs(20))
            .send()
            .await?;
        if !resp.status().is_success() {
            anyhow::bail!("OFAC SDN HTTP {}", resp.status());
        }
        let raw = crate::read_text_limited(resp, 24 * 1024 * 1024).await?;
        records = parse_ofac_sdn_csv(&raw);
    }

    if records.is_empty() {
        anyhow::bail!("Yaptirim kaynaklarindan kayit alinamadi");
    }

    let mut idx = SanctionsIndex {
        records,
        ..Default::default()
    };
    idx.rebuild_lookup();
    let _ = idx.save_cache_to(&SanctionsIndex::cache_path());
    Ok(idx)
}

/// OpenSanctions `targets.simple.csv` (id,schema,name,aliases,birth_date,countries,addresses,identifiers,sanctions,phones,emails,dataset,...)
pub fn parse_opensanctions_simple_csv(raw: &str) -> Vec<SanctionRecord> {
    let mut out = Vec::new();
    for (line_idx, line) in raw.lines().enumerate() {
        if line_idx == 0 || line.trim().is_empty() {
            continue;
        }
        let cols = split_csv_line(line);
        if cols.len() < 9 {
            continue;
        }
        let schema = cols[1].trim();
        if !matches!(schema, "Vessel" | "Aircraft") {
            continue;
        }
        let id = cols[0].trim().to_string();
        let name = cols[2].trim().to_string();
        if name.is_empty() {
            continue;
        }
        let mut identifiers: Vec<String> = cols[7]
            .split(';')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        // Aliases içindeki olası MMSI/IMO/Tail değerlerini de ekle
        for al in cols[3].split(';').map(str::trim).filter(|s| !s.is_empty()) {
            if al.len() >= 6 && al.len() <= 14 && al.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
                identifiers.push(al.to_string());
            }
        }
        let program = if !cols[8].trim().is_empty() {
            cols[8].trim().chars().take(40).collect()
        } else {
            "OPENSANCTIONS".to_string()
        };
        out.push(SanctionRecord {
            id,
            schema: schema.to_string(),
            name,
            program,
            identifiers,
        });
        if out.len() >= 12000 {
            break;
        }
    }
    out
}

/// ABD Hazine Bakanlığı `sdn.csv` (ent_num, SDN_Name, SDN_Type, Program, Title, Call_Sign, Vess_type, Tonnage, GRT, Vess_flag, Vess_owner, Remarks)
pub fn parse_ofac_sdn_csv(raw: &str) -> Vec<SanctionRecord> {
    let mut out = Vec::new();
    for line in raw.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let cols = split_csv_line(line);
        if cols.len() < 12 {
            continue;
        }
        let sdn_type = cols[2].trim().to_lowercase();
        let schema = if sdn_type.contains("vessel") {
            "Vessel"
        } else if sdn_type.contains("aircraft") {
            "Aircraft"
        } else {
            continue;
        };
        let id = format!("OFAC-{}", cols[0].trim());
        let name = cols[1].trim().to_string();
        let program = format!("OFAC-{}", cols[3].trim());
        let mut identifiers = Vec::new();
        let call_sign = cols[5].trim();
        if !call_sign.is_empty() && call_sign != "-0-" {
            identifiers.push(call_sign.to_string());
        }
        // Remarks içinden IMO / MMSI / Tail ayıkla
        for tok in cols[11].split([';', ' ', '.']) {
            let clean = clean_ident(tok);
            if clean.len() >= 7 && clean.len() <= 10 && clean.chars().all(|c| c.is_ascii_digit()) {
                identifiers.push(clean);
            }
        }
        out.push(SanctionRecord {
            id,
            schema: schema.to_string(),
            name,
            program,
            identifiers,
        });
    }
    out
}

fn split_csv_line(line: &str) -> Vec<String> {
    let mut cols = Vec::with_capacity(14);
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '"' {
            if in_quotes && chars.peek() == Some(&'"') {
                cur.push('"');
                chars.next();
            } else {
                in_quotes = !in_quotes;
            }
        } else if c == ',' && !in_quotes {
            cols.push(std::mem::take(&mut cur));
        } else {
            cur.push(c);
        }
    }
    cols.push(cur);
    cols
}

fn normalize_name(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

fn clean_ident(s: &str) -> String {
    let up = s.trim().to_uppercase();
    let stripped = up
        .strip_prefix("IMO")
        .or_else(|| up.strip_prefix("MMSI"))
        .unwrap_or(&up);
    stripped
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use argus_core::types::{Domain, GeoPoint};
    use chrono::Utc;

    #[test]
    fn test_parse_opensanctions_and_ofac_vessel_aircraft_matching() {
        let os_csv = "id,schema,name,aliases,birth_date,countries,addresses,identifiers,sanctions,phones,emails,dataset\n\
                      os-1,Vessel,\"SHADOW STAR\",\"\",,ru,,\"IMO9234567;273999111\",\"OFAC SDN\",,,sanctions\n\
                      os-2,Person,\"JOHN DOE\",\"\",,us,,\"\",\"OFAC\",,,sanctions\n";
        let recs = parse_opensanctions_simple_csv(os_csv);
        assert_eq!(recs.len(), 1);
        let mut idx = SanctionsIndex {
            records: recs,
            ..Default::default()
        };
        idx.rebuild_lookup();

        let track = TargetTrack {
            id: "273999111".into(),
            callsign: "UNKNOWN".into(),
            domain: Domain::Sea,
            geo: GeoPoint::new(41.1, 29.0, None),
            alt_geom: None,
            speed_kts: Some(10.0),
            heading_deg: Some(180.0),
            vertical_rate_fpm: None,
            squawk: None,
            is_military: false,
            operator_country: None,
            operator_branch: None,
            airframe_or_vessel_class: None,
            origin: None,
            destination: None,
            vessel_type: None,
            info: String::new(),
            last_seen: Utc::now(),
        };
        let m = idx.match_track(&track).expect("MMSI should match");
        assert_eq!(m.entity_name, "SHADOW STAR");

        let ofac_csv = "12345,\"DARK EAGLE\",\"vessel\",\"RUSSIA-EO14024\",\"-0-\",\"UB123\",\"Tanker\",\"-0-\",\"-0-\",\"RU\",\"-0-\",\"Vessel Registration Identification IMO 9876543; MMSI 273111222.\"";
        let ofac_recs = parse_ofac_sdn_csv(ofac_csv);
        assert_eq!(ofac_recs.len(), 1);
        assert!(ofac_recs[0].identifiers.iter().any(|i| i == "273111222"));
    }
}
