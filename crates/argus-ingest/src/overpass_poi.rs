//! SENTINEL v2: OpenStreetMap Overpass Taktik Tesis (POI) Tarayıcısı (0-Key)
//! Harita merkezi çevresindeki askeri tesis, havaalanı/helipad, radar, enerji santrali ve limanları çeker.
//! Önemli: Overpass `406 Not Acceptable` hatasını önlemek için `User-Agent` ve `Accept: application/json` başlıkları zorunludur.

use anyhow::Result;
use argus_core::ontology::{EntityKind, LinkKind, TacticalOntology};
use argus_core::types::TacticalPoi;
use serde_json::Value;
use std::time::Duration;

const OVERPASS_ENDPOINTS: &[&str] = &[
    "https://overpass-api.de/api/interpreter",
    "https://overpass.kumi.systems/api/interpreter",
];

pub fn parse_overpass_elements_json(raw: &str) -> Result<Vec<TacticalPoi>> {
    let val: Value = serde_json::from_str(raw)?;
    let Some(elements) = val.get("elements").and_then(|v| v.as_array()) else {
        return Ok(Vec::new());
    };

    let mut out = Vec::new();
    for el in elements {
        let lat = el
            .get("lat")
            .and_then(|v| v.as_f64())
            .or_else(|| el.pointer("/center/lat").and_then(|v| v.as_f64()));
        let lon = el
            .get("lon")
            .and_then(|v| v.as_f64())
            .or_else(|| el.pointer("/center/lon").and_then(|v| v.as_f64()));
        let (Some(lat), Some(lon)) = (lat, lon) else {
            continue;
        };
        if !lat.is_finite() || !lon.is_finite() {
            continue;
        }
        let tags = el.get("tags").and_then(|v| v.as_object());
        let get_tag = |k: &str| -> Option<&str> {
            tags.and_then(|m| m.get(k)).and_then(|v| v.as_str())
        };

        let category = if get_tag("military").is_some() {
            "MILITARY"
        } else if get_tag("man_made") == Some("radar_station") {
            "RADAR"
        } else if get_tag("aeroway").is_some() {
            "AIRFIELD"
        } else if get_tag("power").is_some() {
            "POWER"
        } else if get_tag("harbour").is_some() || get_tag("industrial") == Some("port") {
            "PORT"
        } else {
            "INFRA"
        };

        let id = format!(
            "osm:{}:{}",
            el.get("type").and_then(|v| v.as_str()).unwrap_or("n"),
            el.get("id").and_then(|v| v.as_i64()).unwrap_or(0)
        );
        let name = get_tag("name")
            .or_else(|| get_tag("name:en"))
            .or_else(|| get_tag("operator"))
            .or_else(|| get_tag("icao"))
            .unwrap_or(category)
            .to_string();

        let mut summary_parts = Vec::new();
        for key in ["military", "aeroway", "power", "man_made", "harbour", "operator", "icao"] {
            if let Some(v) = get_tag(key) {
                summary_parts.push(format!("{}={}", key, v));
            }
        }

        out.push(TacticalPoi {
            id,
            name,
            category: category.to_string(),
            lat,
            lon,
            tags_summary: summary_parts.join(" "),
        });
        if out.len() >= 80 {
            break;
        }
    }
    Ok(out)
}

/// Belirtilen merkez koordinat çevresinde `radius_m` yarıçapında taktik OSM POI taraması yapar.
pub async fn scan_tactical_pois(lat: f64, lon: f64, radius_m: u32) -> Result<Vec<TacticalPoi>> {
    let r = radius_m.clamp(2_000, 60_000);
    let ql = format!(
        "[out:json][timeout:12];(\
         nwr[\"military\"](around:{r},{lat:.5},{lon:.5});\
         nwr[\"aeroway\"~\"aerodrome|helipad\"](around:{r},{lat:.5},{lon:.5});\
         nwr[\"man_made\"=\"radar_station\"](around:{r},{lat:.5},{lon:.5});\
         nwr[\"power\"~\"plant|substation\"](around:{r},{lat:.5},{lon:.5});\
         nwr[\"harbour\"](around:{r},{lat:.5},{lon:.5});\
         );out center 80;"
    );

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(14))
        .user_agent("ProjectSentinel-OSINT/2.0 (https://github.com/argus-osint)")
        .build()?;

    let mut last_err = String::new();
    for ep in OVERPASS_ENDPOINTS {
        let res = client
            .post(*ep)
            .header("Accept", "application/json")
            .form(&[("data", ql.as_str())])
            .send()
            .await;
        match res {
            Ok(resp) if resp.status().is_success() => {
                let text = crate::read_text_limited(resp, 4 * 1024 * 1024).await?;
                return parse_overpass_elements_json(&text);
            }
            Ok(resp) => {
                last_err = format!("{} -> HTTP {}", ep, resp.status());
            }
            Err(e) => {
                last_err = format!("{} -> {}", ep, e);
            }
        }
    }
    anyhow::bail!("OSM Overpass tarama basarisiz: {}", last_err)
}

/// Bulunan taktik POI tesislerini Ontoloji grafiğine (`EntityKind::TacticalPoi`) enjekte eder.
pub fn inject_pois_into_ontology(
    pois: &[TacticalPoi],
    ontology: &mut TacticalOntology,
    linked_entity_id: Option<&str>,
) {
    for p in pois.iter().take(40) {
        let node_id = format!("poi:{}", p.id);
        let is_priority = matches!(p.category.as_str(), "MILITARY" | "RADAR" | "AIRFIELD");
        ontology.upsert_node(
            &node_id,
            EntityKind::TacticalPoi,
            &p.name,
            format!("[{}] {}", p.category, p.tags_summary),
            Some((p.lat, p.lon)),
            is_priority,
            "OSM-Overpass",
            0.80,
        );
        if let Some(eid) = linked_entity_id {
            ontology.upsert_link(
                eid,
                &node_id,
                LinkKind::LocatedNearPoi,
                format!("Taktik tesis yakininda ({})", p.category),
                "OSM-Overpass",
                0.78,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_overpass_elements_json() {
        let sample = r#"{
            "elements": [
                {
                    "type": "way",
                    "id": 12345,
                    "center": { "lat": 37.0021, "lon": 35.4259 },
                    "tags": { "name": "Incirlik Air Base", "military": "airfield", "icao": "LTAG" }
                },
                {
                    "type": "node",
                    "id": 999,
                    "lat": 37.05,
                    "lon": 35.45,
                    "tags": { "name": "Adana Substation", "power": "substation" }
                }
            ]
        }"#;
        let pois = parse_overpass_elements_json(sample).expect("parse overpass");
        assert_eq!(pois.len(), 2);
        assert_eq!(pois[0].category, "MILITARY");
        assert_eq!(pois[0].name, "Incirlik Air Base");
        assert_eq!(pois[1].category, "POWER");
    }
}
