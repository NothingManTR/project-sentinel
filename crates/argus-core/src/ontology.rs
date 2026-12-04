//! Faz 1 (Gotham Terminal): Gömülü Taktik Ontoloji & Bilgi Grafiği
//! Palantir Foundry Ontology + OpenCTI STIX 2.1 + FollowTheMoney yaklaşımından uyarlanmıştır.
//! %100 saf Rust, harici veritabanı gerektirmez (bellek tavanı: 2500 düğüm / 6000 kenar).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};

const MAX_NODES: usize = 2500;
const MAX_LINKS: usize = 6000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EntityKind {
    Aircraft,
    Vessel,
    Satellite,
    MilitaryBase,
    InfraSite,
    ConflictEvent,
    CyberAsset,
    SanctionedEntity,
    Geofence,
    Country,
    Organization,
    TacticalPoi,
}

impl EntityKind {
    pub fn short_tag(self) -> &'static str {
        match self {
            EntityKind::Aircraft => "AIR",
            EntityKind::Vessel => "SEA",
            EntityKind::Satellite => "SAT",
            EntityKind::MilitaryBase => "BASE",
            EntityKind::InfraSite => "INFRA",
            EntityKind::ConflictEvent => "EVNT",
            EntityKind::CyberAsset => "CYBR",
            EntityKind::SanctionedEntity => "SANC",
            EntityKind::Geofence => "GEOF",
            EntityKind::Country => "CTRY",
            EntityKind::Organization => "ORG",
            EntityKind::TacticalPoi => "POI",
        }
    }

    pub fn stix_type(self) -> &'static str {
        match self {
            EntityKind::Aircraft | EntityKind::Vessel | EntityKind::Satellite => "infrastructure",
            EntityKind::MilitaryBase
            | EntityKind::InfraSite
            | EntityKind::Geofence
            | EntityKind::TacticalPoi => "location",
            EntityKind::ConflictEvent => "observed-data",
            EntityKind::CyberAsset => "indicator",
            EntityKind::SanctionedEntity => "threat-actor",
            EntityKind::Organization => "identity",
            EntityKind::Country => "location",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LinkKind {
    AarPairedWith,
    StsTransferredWith,
    DepartedNearBase,
    BreachedGeofence,
    SanctionedMatch,
    CoLocatedWith,
    CoTravelerWith,
    ResolvesTo,
    AttributedToCountry,
    OwnedBy,
    LocatedNearPoi,
}

impl LinkKind {
    pub fn label(self) -> &'static str {
        match self {
            LinkKind::AarPairedWith => "AAR-YAKIT",
            LinkKind::StsTransferredWith => "STS-TRANSFER",
            LinkKind::DepartedNearBase => "US-SORTI",
            LinkKind::BreachedGeofence => "GEOFENCE-IHLAL",
            LinkKind::SanctionedMatch => "YAPTIRIM-ESLESME",
            LinkKind::CoLocatedWith => "FUZYON-YAKIN",
            LinkKind::CoTravelerWith => "KONVOY-ESLIK",
            LinkKind::ResolvesTo => "SIBER-PIVOT",
            LinkKind::AttributedToCountry => "ULKE-BAGI",
            LinkKind::OwnedBy => "SAHIPLIK-LEI",
            LinkKind::LocatedNearPoi => "TESIS-YAKINI",
        }
    }

    pub fn stix_relationship(self) -> &'static str {
        match self {
            LinkKind::AarPairedWith => "communicates-with",
            LinkKind::StsTransferredWith => "related-to",
            LinkKind::DepartedNearBase => "located-at",
            LinkKind::BreachedGeofence => "targets",
            LinkKind::SanctionedMatch => "attributed-to",
            LinkKind::CoLocatedWith => "related-to",
            LinkKind::CoTravelerWith => "related-to",
            LinkKind::ResolvesTo => "resolves-to",
            LinkKind::AttributedToCountry => "located-at",
            LinkKind::OwnedBy => "attributed-to",
            LinkKind::LocatedNearPoi => "located-at",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Provenance {
    pub sources: Vec<String>,
    pub first_seen: DateTime<Utc>,
    pub last_seen: DateTime<Utc>,
    pub confidence: f32, // 0.0..=1.0
}

impl Provenance {
    pub fn new(source: impl Into<String>, confidence: f32) -> Self {
        let now = Utc::now();
        Self {
            sources: vec![source.into()],
            first_seen: now,
            last_seen: now,
            confidence: confidence.clamp(0.05, 1.0),
        }
    }

    pub fn merge(&mut self, source: &str, confidence: f32) {
        self.last_seen = Utc::now();
        if !self.sources.iter().any(|s| s == source) && self.sources.len() < 8 {
            self.sources.push(source.to_string());
        }
        self.confidence = self.confidence.max(confidence.clamp(0.05, 1.0));
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OntologyNode {
    pub id: String,
    pub kind: EntityKind,
    pub label: String,
    pub subtitle: String,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    pub priority: bool,
    pub provenance: Provenance,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OntologyLink {
    pub from_id: String,
    pub to_id: String,
    pub kind: LinkKind,
    pub note: String,
    pub provenance: Provenance,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EgoGraphSnapshot {
    pub center: Option<OntologyNode>,
    pub nodes: Vec<OntologyNode>,
    pub links: Vec<OntologyLink>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TacticalOntology {
    pub nodes: HashMap<String, OntologyNode>,
    pub links: Vec<OntologyLink>,
    #[serde(skip)]
    link_index: HashMap<(String, String, LinkKind), usize>,
}

impl TacticalOntology {
    #[allow(clippy::too_many_arguments)]
    pub fn upsert_node(
        &mut self,
        id: impl Into<String>,
        kind: EntityKind,
        label: impl Into<String>,
        subtitle: impl Into<String>,
        coords: Option<(f64, f64)>,
        priority: bool,
        source: &str,
        confidence: f32,
    ) {
        let id = id.into();
        if let Some(existing) = self.nodes.get_mut(&id) {
            let lbl = label.into();
            if !lbl.is_empty() {
                existing.label = lbl;
            }
            let sub = subtitle.into();
            if !sub.is_empty() {
                existing.subtitle = sub;
            }
            if let Some((lat, lon)) = coords {
                if lat.is_finite() && lon.is_finite() {
                    existing.lat = Some(lat);
                    existing.lon = Some(lon);
                }
            }
            existing.priority |= priority;
            existing.provenance.merge(source, confidence);
            return;
        }

        if self.nodes.len() >= MAX_NODES {
            self.prune_oldest_nodes(250);
        }

        let (lat, lon) = coords
            .filter(|(a, b)| a.is_finite() && b.is_finite())
            .map(|(a, b)| (Some(a), Some(b)))
            .unwrap_or((None, None));
        self.nodes.insert(
            id.clone(),
            OntologyNode {
                id,
                kind,
                label: label.into(),
                subtitle: subtitle.into(),
                lat,
                lon,
                priority,
                provenance: Provenance::new(source, confidence),
            },
        );
    }

    pub fn upsert_link(
        &mut self,
        from_id: impl Into<String>,
        to_id: impl Into<String>,
        kind: LinkKind,
        note: impl Into<String>,
        source: &str,
        confidence: f32,
    ) {
        let from_id = from_id.into();
        let to_id = to_id.into();
        if from_id == to_id || !self.nodes.contains_key(&from_id) || !self.nodes.contains_key(&to_id) {
            return;
        }
        let key = (from_id.clone(), to_id.clone(), kind);
        if let Some(&idx) = self.link_index.get(&key) {
            if let Some(link) = self.links.get_mut(idx) {
                let n = note.into();
                if !n.is_empty() {
                    link.note = n;
                }
                link.provenance.merge(source, confidence);
                return;
            }
        }
        if self.links.len() >= MAX_LINKS {
            self.prune_oldest_links(600);
        }
        let idx = self.links.len();
        self.links.push(OntologyLink {
            from_id,
            to_id,
            kind,
            note: note.into(),
            provenance: Provenance::new(source, confidence),
        });
        self.link_index.insert(key, idx);
    }

    pub fn degree_of(&self, id: &str) -> usize {
        self.links
            .iter()
            .filter(|l| l.from_id == id || l.to_id == id)
            .count()
    }

    pub fn links_for(&self, id: &str) -> Vec<&OntologyLink> {
        self.links
            .iter()
            .filter(|l| l.from_id == id || l.to_id == id)
            .collect()
    }

    /// Seçili düğümün 1 veya 2 sıçramalık (ego-graph) komşuluk alt-grafiğini çıkarır.
    pub fn ego_graph(&self, center_id: &str, max_hops: u8) -> EgoGraphSnapshot {
        let Some(center) = self.nodes.get(center_id).cloned() else {
            return EgoGraphSnapshot::default();
        };
        let hops = max_hops.clamp(1, 2);
        let mut visited: HashSet<String> = HashSet::new();
        let mut queue: VecDeque<(String, u8)> = VecDeque::new();
        visited.insert(center_id.to_string());
        queue.push_back((center_id.to_string(), 0));

        while let Some((cur, depth)) = queue.pop_front() {
            if depth >= hops || visited.len() >= 28 {
                continue;
            }
            for l in &self.links {
                let neighbor = if l.from_id == cur {
                    Some(&l.to_id)
                } else if l.to_id == cur {
                    Some(&l.from_id)
                } else {
                    None
                };
                if let Some(nb) = neighbor {
                    if visited.len() < 28 && visited.insert(nb.clone()) {
                        queue.push_back((nb.clone(), depth + 1));
                    }
                }
            }
        }

        let mut nodes: Vec<OntologyNode> = visited
            .iter()
            .filter_map(|id| self.nodes.get(id).cloned())
            .collect();
        nodes.sort_by(|a, b| {
            (b.id == center_id)
                .cmp(&(a.id == center_id))
                .then_with(|| b.priority.cmp(&a.priority))
                .then_with(|| a.label.cmp(&b.label))
        });

        let links: Vec<OntologyLink> = self
            .links
            .iter()
            .filter(|l| visited.contains(&l.from_id) && visited.contains(&l.to_id))
            .cloned()
            .collect();

        EgoGraphSnapshot {
            center: Some(center),
            nodes,
            links,
        }
    }

    /// Grafikte en çok bağlantıya sahip (hub) düğümün kimliğini döndürür.
    pub fn top_connected_node_id(&self) -> Option<String> {
        let mut deg: HashMap<&str, usize> = HashMap::new();
        for l in &self.links {
            *deg.entry(l.from_id.as_str()).or_insert(0) += 1;
            *deg.entry(l.to_id.as_str()).or_insert(0) += 1;
        }
        deg.into_iter()
            .max_by_key(|(id, count)| {
                let prio = self.nodes.get(*id).map(|n| usize::from(n.priority)).unwrap_or(0);
                (*count, prio)
            })
            .map(|(id, _)| id.to_string())
            .or_else(|| self.nodes.keys().next().cloned())
    }

    fn prune_oldest_nodes(&mut self, drop_count: usize) {
        let mut by_age: Vec<(String, DateTime<Utc>, bool)> = self
            .nodes
            .values()
            .map(|n| (n.id.clone(), n.provenance.last_seen, n.priority))
            .collect();
        by_age.sort_by(|a, b| a.2.cmp(&b.2).then_with(|| a.1.cmp(&b.1)));
        let removed: HashSet<String> = by_age
            .into_iter()
            .take(drop_count)
            .map(|(id, _, _)| id)
            .collect();
        for id in &removed {
            self.nodes.remove(id);
        }
        self.links
            .retain(|l| !removed.contains(&l.from_id) && !removed.contains(&l.to_id));
        self.rebuild_link_index();
    }

    fn prune_oldest_links(&mut self, drop_count: usize) {
        if drop_count >= self.links.len() {
            self.links.clear();
            self.link_index.clear();
            return;
        }
        self.links
            .sort_by_key(|a| std::cmp::Reverse(a.provenance.last_seen));
        let keep = self.links.len().saturating_sub(drop_count);
        self.links.truncate(keep);
        self.rebuild_link_index();
    }

    fn rebuild_link_index(&mut self) {
        self.link_index.clear();
        for (i, l) in self.links.iter().enumerate() {
            self.link_index
                .insert((l.from_id.clone(), l.to_id.clone(), l.kind), i);
        }
    }

    /// OpenCTI / MISP uyumlu STIX 2.1 Bundle JSON üretir.
    pub fn to_stix_2_1_json(&self, center_filter: Option<&str>) -> String {
        let (nodes, links): (Vec<OntologyNode>, Vec<OntologyLink>) = match center_filter {
            Some(cid) => {
                let ego = self.ego_graph(cid, 2);
                (ego.nodes, ego.links)
            }
            None => (
                self.nodes.values().take(300).cloned().collect(),
                self.links.iter().take(600).cloned().collect(),
            ),
        };

        let mut objects: Vec<serde_json::Value> = Vec::with_capacity(nodes.len() + links.len());
        let mut stix_ids: HashMap<String, String> = HashMap::new();

        for n in &nodes {
            let sid = format!("{}--{}", n.kind.stix_type(), deterministic_uuid(&n.id));
            stix_ids.insert(n.id.clone(), sid.clone());
            objects.push(serde_json::json!({
                "type": n.kind.stix_type(),
                "spec_version": "2.1",
                "id": sid,
                "created": n.provenance.first_seen.to_rfc3339(),
                "modified": n.provenance.last_seen.to_rfc3339(),
                "name": n.label,
                "description": n.subtitle,
                "confidence": (n.provenance.confidence * 100.0).round() as u32,
                "x_sentinel_id": n.id,
                "x_sentinel_kind": n.kind.short_tag(),
                "x_sentinel_sources": n.provenance.sources,
                "latitude": n.lat,
                "longitude": n.lon,
            }));
        }

        for l in &links {
            if let (Some(src), Some(dst)) = (stix_ids.get(&l.from_id), stix_ids.get(&l.to_id)) {
                let rel_key = format!("{}|{}|{:?}", l.from_id, l.to_id, l.kind);
                objects.push(serde_json::json!({
                    "type": "relationship",
                    "spec_version": "2.1",
                    "id": format!("relationship--{}", deterministic_uuid(&rel_key)),
                    "created": l.provenance.first_seen.to_rfc3339(),
                    "modified": l.provenance.last_seen.to_rfc3339(),
                    "relationship_type": l.kind.stix_relationship(),
                    "source_ref": src,
                    "target_ref": dst,
                    "description": l.note,
                    "confidence": (l.provenance.confidence * 100.0).round() as u32,
                    "x_sentinel_link_kind": l.kind.label(),
                }));
            }
        }

        serde_json::to_string_pretty(&serde_json::json!({
            "type": "bundle",
            "id": format!("bundle--{}", deterministic_uuid(&Utc::now().to_rfc3339())),
            "objects": objects
        }))
        .unwrap_or_else(|_| "{\"type\":\"bundle\",\"objects\":[]}".to_string())
    }

    /// Gephi / Maltego uyumlu GraphML XML üretir.
    pub fn to_graphml_xml(&self, center_filter: Option<&str>) -> String {
        let (nodes, links): (Vec<OntologyNode>, Vec<OntologyLink>) = match center_filter {
            Some(cid) => {
                let ego = self.ego_graph(cid, 2);
                (ego.nodes, ego.links)
            }
            None => (
                self.nodes.values().take(300).cloned().collect(),
                self.links.iter().take(600).cloned().collect(),
            ),
        };
        let esc = |s: &str| {
            s.replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;")
                .replace('"', "&quot;")
        };
        let mut out = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<graphml xmlns=\"http://graphml.graphdrawing.org/xmlns\">\n<key id=\"label\" for=\"node\" attr.name=\"label\" attr.type=\"string\"/>\n<key id=\"kind\" for=\"node\" attr.name=\"kind\" attr.type=\"string\"/>\n<key id=\"rel\" for=\"edge\" attr.name=\"relation\" attr.type=\"string\"/>\n<graph id=\"sentinel\" edgedefault=\"directed\">\n",
        );
        for n in &nodes {
            out.push_str(&format!(
                "  <node id=\"{}\"><data key=\"label\">{}</data><data key=\"kind\">{}</data></node>\n",
                esc(&n.id),
                esc(&n.label),
                n.kind.short_tag()
            ));
        }
        for (i, l) in links.iter().enumerate() {
            out.push_str(&format!(
                "  <edge id=\"e{}\" source=\"{}\" target=\"{}\"><data key=\"rel\">{}</data></edge>\n",
                i,
                esc(&l.from_id),
                esc(&l.to_id),
                esc(l.kind.label())
            ));
        }
        out.push_str("</graph>\n</graphml>\n");
        out
    }

    pub fn export_stix_and_graphml(
        &self,
        dir: &Path,
        center_filter: Option<&str>,
    ) -> anyhow::Result<(PathBuf, PathBuf)> {
        fs::create_dir_all(dir)?;
        let stamp = Utc::now().format("%Y%m%d_%H%M%S");
        let stix_path = dir.join(format!("ontology_{}.stix.json", stamp));
        let gml_path = dir.join(format!("ontology_{}.graphml", stamp));
        fs::write(&stix_path, self.to_stix_2_1_json(center_filter))?;
        fs::write(&gml_path, self.to_graphml_xml(center_filter))?;
        Ok((stix_path, gml_path))
    }
}

fn deterministic_uuid(input: &str) -> String {
    // FNV-1a 128-bit benzeri iki 64-bit özet -> geçerli UUID v4 biçimli deterministik kimlik
    let mut h1: u64 = 0xcbf2_9ce4_8422_2325;
    let mut h2: u64 = 0x8422_2325_cbf2_9ce4;
    for (i, b) in input.bytes().enumerate() {
        h1 ^= b as u64;
        h1 = h1.wrapping_mul(0x0000_0100_0000_01b3);
        h2 ^= (b as u64).wrapping_add(i as u64);
        h2 = h2.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!(
        "{:08x}-{:04x}-4{:03x}-8{:03x}-{:012x}",
        (h1 >> 32) as u32,
        ((h1 >> 16) & 0xffff) as u16,
        (h1 & 0x0fff) as u16,
        ((h2 >> 48) & 0x0fff) as u16,
        h2 & 0x0000_ffff_ffff_ffff
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ego_graph_provenance_and_stix_graphml_export() {
        let mut ont = TacticalOntology::default();
        ont.upsert_node(
            "air:ae0411",
            EntityKind::Aircraft,
            "FORTE11",
            "RQ-4B Global Hawk",
            Some((43.1, 32.5)),
            true,
            "ADS-B",
            0.9,
        );
        ont.upsert_node(
            "base:INC",
            EntityKind::MilitaryBase,
            "Incirlik AB",
            "TR/NATO Airbase",
            Some((37.0, 35.42)),
            true,
            "BaseCatalog",
            1.0,
        );
        ont.upsert_node(
            "sanc:OFAC-1",
            EntityKind::SanctionedEntity,
            "SHADOW TANKER",
            "OFAC SDN",
            None,
            true,
            "OpenSanctions",
            0.95,
        );
        ont.upsert_link(
            "air:ae0411",
            "base:INC",
            LinkKind::DepartedNearBase,
            "Sortie detected",
            "Fusion",
            0.85,
        );
        // Merge provenance on repeated upsert
        ont.upsert_node(
            "air:ae0411",
            EntityKind::Aircraft,
            "FORTE11",
            "RQ-4B",
            Some((43.2, 32.6)),
            true,
            "PoL",
            0.95,
        );
        assert_eq!(ont.nodes["air:ae0411"].provenance.sources.len(), 2);

        let ego = ont.ego_graph("air:ae0411", 1);
        assert_eq!(ego.nodes.len(), 2);
        assert_eq!(ego.links.len(), 1);

        let stix = ont.to_stix_2_1_json(Some("air:ae0411"));
        assert!(stix.contains("\"spec_version\": \"2.1\""));
        assert!(stix.contains("FORTE11"));
        assert!(stix.contains("relationship"));

        let gml = ont.to_graphml_xml(Some("air:ae0411"));
        assert!(gml.contains("<graphml"));
        assert!(gml.contains("US-SORTI"));
    }
}
