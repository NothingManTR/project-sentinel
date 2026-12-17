//! Wave 1 (Sentinel v5): Finlandiya Digitraffic Marine AIS Canlı Deniz Trafiği (0-Anahtar)
//! Endpoint: https://meri.digitraffic.fi/api/ais/v1/locations?from=0
//! Baltık Denizi & Finlandiya Körfezi deniz hedeflerini `TargetTrack` olarak besler.

use argus_core::types::{Domain, GeoPoint, TargetTrack};
use chrono::Utc;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;

const DIGITRAFFIC_AIS_URL: &str = "https://meri.digitraffic.fi/api/ais/v1/locations?from=0";
const DIGITRAFFIC_USER: &str = "ArgusOSINT/1.0";
const MAX_AIS_PAYLOAD_BYTES: usize = 16 * 1024 * 1024;
pub const DEFAULT_DIGITRAFFIC_MAX_VESSELS: usize = 1200;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DigitrafficVessel {
    pub mmsi: String,
    pub lat: f64,
    pub lon: f64,
    pub sog_kts: Option<f64>,
    pub cog_deg: Option<f64>,
    pub heading_deg: Option<f64>,
    pub nav_stat: Option<u64>,
    pub timestamp_ms: Option<i64>,
    pub in_baltic_core: bool,
}

fn is_baltic_or_gulf_of_finland(lat: f64, lon: f64) -> bool {
    (53.0..=66.5).contains(&lat) && (9.0..=31.0).contains(&lon)
}

pub fn country_from_mmsi(mmsi: &str) -> &'static str {
    let mid = mmsi.get(0..3).unwrap_or("");
    match mid {
        "230" => "Finlandiya",
        "265" | "266" => "İsveç",
        "276" => "Estonya",
        "275" => "Letonya",
        "277" => "Litvanya",
        "261" => "Polonya",
        "211" | "218" => "Almanya",
        "219" | "220" => "Danimarka",
        "257" | "258" | "259" => "Norveç",
        "273" => "Rusya Federasyonu",
        "271" => "Türkiye",
        "232" | "233" | "234" | "235" => "Birleşik Krallık",
        "244" | "245" | "246" => "Hollanda",
        "205" => "Belçika",
        "226" | "227" | "228" => "Fransa",
        "248" | "249" | "256" => "Malta",
        "210" | "209" | "212" => "Kıbrıs",
        "636" => "Liberya",
        "351" | "352" | "353" | "354" | "355" | "356" | "357" => "Panama",
        "538" => "Marshall Adaları",
        "304" | "305" => "Antigua ve Barbuda",
        _ => "Uluslararası Bayrak",
    }
}

pub fn parse_digitraffic_geojson(raw: &str, max_vessels: usize) -> anyhow::Result<Vec<DigitrafficVessel>> {
    if max_vessels == 0 {
        return Ok(Vec::new());
    }
    let v: Value = serde_json::from_str(raw)?;
    let features = v["features"]
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("Digitraffic AIS GeoJSON 'features' dizisi bulunamadi"))?;

    let mut baltic_moving = Vec::new();
    let mut baltic_other = Vec::new();
    let mut external = Vec::new();

    for feat in features {
        let props = &feat["properties"];
        let mmsi_num = feat["mmsi"]
            .as_u64()
            .or_else(|| props["mmsi"].as_u64())
            .or_else(|| feat["id"].as_u64());
        let mmsi = match mmsi_num {
            Some(n) if n > 0 => n.to_string(),
            _ => match feat["mmsi"]
                .as_str()
                .or_else(|| props["mmsi"].as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                Some(s) => s.to_string(),
                None => continue,
            },
        };

        let Some(coords) = feat["geometry"]["coordinates"].as_array() else {
            continue;
        };
        let (Some(lon), Some(lat)) = (
            coords.first().and_then(|x| x.as_f64()),
            coords.get(1).and_then(|x| x.as_f64()),
        ) else {
            continue;
        };
        if !lat.is_finite()
            || !lon.is_finite()
            || (lat == 0.0 && lon == 0.0)
            || !(-85.0..=85.0).contains(&lat)
            || !(-180.0..=180.0).contains(&lon)
        {
            continue;
        }

        // ITU-R M.1371: SOG 102.3 & COG 360.0 & Heading 511 "bilinmiyor" sentinel değerleridir
        let sog_kts = props["sog"]
            .as_f64()
            .filter(|&s| s.is_finite() && (0.0..102.25).contains(&s));
        let cog_deg = props["cog"]
            .as_f64()
            .filter(|&c| c.is_finite() && (0.0..360.0).contains(&c));
        let heading_deg = props["heading"]
            .as_f64()
            .filter(|&h| h.is_finite() && (0.0..360.0).contains(&h));
        let nav_stat = props["navStat"].as_u64();
        let timestamp_ms = props["timestampExternal"].as_i64();
        let in_baltic_core = is_baltic_or_gulf_of_finland(lat, lon);

        let vessel = DigitrafficVessel {
            mmsi,
            lat,
            lon,
            sog_kts,
            cog_deg,
            heading_deg,
            nav_stat,
            timestamp_ms,
            in_baltic_core,
        };

        if in_baltic_core {
            if sog_kts.is_some_and(|s| s >= 0.5) {
                baltic_moving.push(vessel);
            } else {
                baltic_other.push(vessel);
            }
        } else {
            external.push(vessel);
        }
    }

    let mut out = Vec::with_capacity(max_vessels.min(baltic_moving.len() + baltic_other.len() + external.len()));
    for v in baltic_moving
        .into_iter()
        .chain(baltic_other)
        .chain(external)
    {
        if out.len() >= max_vessels {
            break;
        }
        out.push(v);
    }
    Ok(out)
}

pub fn vessel_to_target_track(v: DigitrafficVessel) -> TargetTrack {
    let country = country_from_mmsi(&v.mmsi);
    let heading_deg = v.cog_deg.or(v.heading_deg);
    let anchored = matches!(v.nav_stat, Some(1) | Some(5));
    let theater = if v.in_baltic_core {
        "Baltık / Finlandiya Körfezi"
    } else {
        "Kuzey Denizi / Nordik"
    };
    let mut info = format!(
        "MMSI: {} | Rota: {:.1}° | SOG: {:.1}kt | {} | {}",
        v.mmsi,
        heading_deg.unwrap_or(0.0),
        v.sog_kts.unwrap_or(0.0),
        country,
        theater
    );
    if anchored {
        info.push_str(" [DEMIRLI]");
    }
    TargetTrack {
        id: v.mmsi.clone(),
        callsign: format!("MMSI:{}", v.mmsi),
        domain: Domain::Sea,
        geo: GeoPoint::new(v.lat, v.lon, Some(0.0)),
        alt_geom: None,
        speed_kts: v.sog_kts,
        heading_deg,
        vertical_rate_fpm: None,
        squawk: None,
        is_military: false,
        operator_country: Some(country.to_string()),
        operator_branch: None,
        airframe_or_vessel_class: None,
        origin: Some(if v.in_baltic_core {
            "BALTIC".to_string()
        } else {
            "NORDIC".to_string()
        }),
        destination: None,
        vessel_type: Some("Ticari Gemi (Digitraffic AIS)".to_string()),
        info,
        last_seen: Utc::now(),
    }
}

pub async fn fetch_digitraffic_vessels(
    client: &Client,
    max_vessels: usize,
) -> anyhow::Result<Vec<DigitrafficVessel>> {
    let resp = client
        .get(DIGITRAFFIC_AIS_URL)
        .timeout(Duration::from_secs(18))
        .header("Accept", "application/geo+json")
        .header("Accept-Encoding", "gzip")
        .header("Digitraffic-User", DIGITRAFFIC_USER)
        .send()
        .await?;
    if !resp.status().is_success() {
        anyhow::bail!("Digitraffic AIS HTTP {}", resp.status());
    }
    let text = crate::read_text_limited(resp, MAX_AIS_PAYLOAD_BYTES).await?;
    parse_digitraffic_geojson(&text, max_vessels)
}

pub async fn fetch_digitraffic_ais_tracks(
    client: &Client,
    max_vessels: usize,
) -> anyhow::Result<Vec<TargetTrack>> {
    let vessels = fetch_digitraffic_vessels(client, max_vessels).await?;
    Ok(vessels.into_iter().map(vessel_to_target_track).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_digitraffic_geojson_and_baltic_priority() {
        let sample = r#"{
            "type": "FeatureCollection",
            "dataUpdatedTime": "2026-12-09T19:45:00Z",
            "features": [
                {
                    "mmsi": 244000111,
                    "type": "Feature",
                    "geometry": { "type": "Point", "coordinates": [4.1, 52.0] },
                    "properties": { "mmsi": 244000111, "sog": 14.2, "cog": 90.0, "heading": 91, "navStat": 0 }
                },
                {
                    "mmsi": 230992580,
                    "type": "Feature",
                    "geometry": { "type": "Point", "coordinates": [24.95, 60.15] },
                    "properties": { "mmsi": 230992580, "sog": 0.1, "cog": 360.0, "heading": 511, "navStat": 5 }
                },
                {
                    "mmsi": 276123456,
                    "type": "Feature",
                    "geometry": { "type": "Point", "coordinates": [24.75, 59.45] },
                    "properties": { "mmsi": 276123456, "sog": 16.5, "cog": 15.0, "heading": 14, "navStat": 0, "timestampExternal": 1733773800000 }
                },
                {
                    "mmsi": 999000000,
                    "type": "Feature",
                    "geometry": { "type": "Point", "coordinates": [0.0, 0.0] },
                    "properties": { "mmsi": 999000000, "sog": 5.0 }
                }
            ]
        }"#;

        let vessels = parse_digitraffic_geojson(sample, 2).expect("digitraffic parse");
        // Kapasite=2: Baltik hareketli (276123456) ve Baltik demirli (230992580) oncelikli alinmali
        assert_eq!(vessels.len(), 2);
        assert_eq!(vessels[0].mmsi, "276123456");
        assert!(vessels[0].in_baltic_core);
        assert_eq!(vessels[0].sog_kts, Some(16.5));
        assert_eq!(vessels[0].cog_deg, Some(15.0));
        assert_eq!(vessels[0].heading_deg, Some(14.0));

        assert_eq!(vessels[1].mmsi, "230992580");
        // Sentinel degerler (cog 360, heading 511) None olarak filtrelenmeli
        assert_eq!(vessels[1].cog_deg, None);
        assert_eq!(vessels[1].heading_deg, None);
        assert_eq!(vessels[1].nav_stat, Some(5));
        assert_eq!(country_from_mmsi(&vessels[1].mmsi), "Finlandiya");
    }
}
