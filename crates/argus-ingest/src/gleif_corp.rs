//! SENTINEL v2: GLEIF LEI Küresel Kurumsal & Armatör Sahiplik Çözümleyici (0-Key)
//! Kaynak: https://api.gleif.org/api/v1/lei-records?filter[fulltext]=<q>&page[size]=8

use anyhow::Result;
use argus_core::ontology::{EntityKind, LinkKind, TacticalOntology};
use argus_core::types::GleifEntity;
use serde_json::Value;
use std::time::Duration;

const GLEIF_API_URL: &str = "https://api.gleif.org/api/v1/lei-records";

pub fn parse_gleif_json_api(raw: &str) -> Result<Vec<GleifEntity>> {
    let val: Value = serde_json::from_str(raw)?;
    let Some(data) = val.get("data").and_then(|v| v.as_array()) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for rec in data {
        let lei = rec
            .pointer("/attributes/lei")
            .or_else(|| rec.get("id"))
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string();
        if lei.is_empty() {
            continue;
        }
        let legal_name = rec
            .pointer("/attributes/entity/legalName/name")
            .and_then(|v| v.as_str())
            .unwrap_or("Bilinmeyen Kurulus")
            .to_string();
        let country = rec
            .pointer("/attributes/entity/legalAddress/country")
            .and_then(|v| v.as_str())
            .unwrap_or("-")
            .to_string();
        let city = rec
            .pointer("/attributes/entity/legalAddress/city")
            .and_then(|v| v.as_str())
            .unwrap_or("-")
            .to_string();
        let status = rec
            .pointer("/attributes/entity/status")
            .and_then(|v| v.as_str())
            .unwrap_or("ACTIVE")
            .to_string();
        let category = rec
            .pointer("/attributes/entity/category")
            .and_then(|v| v.as_str())
            .unwrap_or("GENERAL")
            .to_string();

        out.push(GleifEntity {
            lei,
            legal_name,
            country,
            city,
            status,
            category,
        });
    }
    Ok(out)
}

/// GLEIF LEI küresel şirket kayıt veritabanında tam metin kurumsal sahiplik araması yapar.
pub async fn lookup_gleif_entities(query: &str) -> Result<Vec<GleifEntity>> {
    let q = query.trim();
    if q.len() < 2 {
        anyhow::bail!("GLEIF LEI sorgusu icin en az 2 karakter gerekli");
    }
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .user_agent("ProjectSentinel-OSINT/2.0")
        .build()?;
    let resp = client
        .get(GLEIF_API_URL)
        .query(&[("filter[fulltext]", q), ("page[size]", "8")])
        .header("Accept", "application/vnd.api+json")
        .send()
        .await?;
    if !resp.status().is_success() {
        anyhow::bail!("GLEIF API HTTP {}", resp.status());
    }
    let body = crate::read_text_limited(resp, 1024 * 1024).await?;
    parse_gleif_json_api(&body)
}

/// Bulunan GLEIF LEI kuruluşlarını Ontoloji grafiğine (`EntityKind::Organization`, `LinkKind::OwnedBy`) bağlar.
pub fn inject_gleif_into_ontology(
    entities: &[GleifEntity],
    linked_entity_id: Option<&str>,
    ontology: &mut TacticalOntology,
) {
    for ent in entities {
        let org_id = format!("org:lei:{}", ent.lei);
        ontology.upsert_node(
            &org_id,
            EntityKind::Organization,
            &ent.legal_name,
            format!("LEI:{} │ {}, {} │ {}", ent.lei, ent.city, ent.country, ent.status),
            None,
            ent.status != "ACTIVE",
            "GLEIF-LEI",
            0.94,
        );
        if let Some(eid) = linked_entity_id {
            ontology.upsert_link(
                eid,
                &org_id,
                LinkKind::OwnedBy,
                format!("GLEIF LEI ({})", ent.country),
                "GLEIF-LEI",
                0.90,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_gleif_json_api() {
        let sample = r#"{
            "data": [
                {
                    "id": "253400EXAMPLE000001",
                    "attributes": {
                        "lei": "253400EXAMPLE000001",
                        "entity": {
                            "legalName": { "name": "PAO SOVCOMFLOT" },
                            "legalAddress": { "country": "RU", "city": "SAINT PETERSBURG" },
                            "status": "ACTIVE",
                            "category": "GENERAL"
                        }
                    }
                }
            ]
        }"#;
        let rows = parse_gleif_json_api(sample).expect("parse gleif");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].legal_name, "PAO SOVCOMFLOT");
        assert_eq!(rows[0].country, "RU");
        let mut onto = TacticalOntology::default();
        onto.upsert_node("sea:123", EntityKind::Vessel, "SCF TANKER", "Tanker", None, true, "AIS", 0.9);
        inject_gleif_into_ontology(&rows, Some("sea:123"), &mut onto);
        assert!(onto.nodes.contains_key("org:lei:253400EXAMPLE000001"));
        assert!(onto.links.iter().any(|l| l.kind == LinkKind::OwnedBy));
    }
}
