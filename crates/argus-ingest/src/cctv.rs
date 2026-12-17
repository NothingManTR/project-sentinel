//! Sentinel v4 — Anahtarsız Multi-Continent Açık Trafik/Şehir CCTV Kamera Kataloğu & Anlık Görüntü İndirici
//! TfL London JamCam + Singapore LTA + Finland Digitraffic + Austin TX + Hong Kong TD (0-Anahtar).

use crate::{read_bytes_limited, read_text_limited};
use anyhow::Result;
use argus_core::types::CctvCamera;
use futures_util::future::join_all;
use reqwest::Client;
use serde_json::Value;
use std::collections::{HashSet, VecDeque};
use std::time::Duration;

const AUSTIN_PLACEHOLDER_LEN: usize = 12_805;
const AUSTIN_PLACEHOLDER_FNV1A: u64 = 0x932d_2e61_cde4_454c;

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

pub fn is_austin_unavailable_placeholder(bytes: &[u8]) -> bool {
    bytes.len() == AUSTIN_PLACEHOLDER_LEN && fnv1a_64(bytes) == AUSTIN_PLACEHOLDER_FNV1A
}

fn valid_coords(lat: f64, lon: f64) -> bool {
    lat.is_finite()
        && lon.is_finite()
        && (-90.0..=90.0).contains(&lat)
        && (-180.0..=180.0).contains(&lon)
}

/// TfL London JamCam API yanıtından açık trafik kameralarını ayrıştırır (sıfır-anahtar).
pub fn parse_tfl_jamcams_json(val: &Value, limit: usize) -> Vec<CctvCamera> {
    let mut out = Vec::new();
    if limit == 0 {
        return out;
    }
    let Some(arr) = val.as_array() else {
        return out;
    };
    for item in arr {
        if out.len() >= limit {
            break;
        }
        let id = item.get("id").and_then(|v| v.as_str()).unwrap_or("");
        let name = item
            .get("commonName")
            .and_then(|v| v.as_str())
            .unwrap_or("TfL Cam");
        let Some(lat) = item.get("lat").and_then(|v| v.as_f64()) else {
            continue;
        };
        let Some(lon) = item.get("lon").and_then(|v| v.as_f64()) else {
            continue;
        };
        if !valid_coords(lat, lon) {
            continue;
        }
        let props = item.get("additionalProperties").and_then(|v| v.as_array());
        let img_url = props.and_then(|arr| {
            arr.iter()
                .find(|p| p.get("key").and_then(|k| k.as_str()) == Some("imageUrl"))
                .and_then(|p| p.get("value").and_then(|v| v.as_str()))
        });
        let available = props
            .and_then(|arr| {
                arr.iter()
                    .find(|p| p.get("key").and_then(|k| k.as_str()) == Some("available"))
                    .and_then(|p| p.get("value").and_then(|v| v.as_str()))
            })
            .unwrap_or("true");
        if available == "false" {
            continue;
        }
        let Some(url) = img_url else {
            continue;
        };
        out.push(CctvCamera {
            id: format!("TFL:{}", id),
            name: name.to_string(),
            region: "London, Europe".to_string(),
            source: "TfL JamCam".to_string(),
            lat,
            lon,
            snapshot_url: url.to_string(),
        });
    }
    out
}

/// Singapore LTA Traffic Images API (`items[0].cameras[]`) yanıtını ayrıştırır (sıfır-anahtar).
pub fn parse_sg_lta_json(val: &Value, limit: usize) -> Vec<CctvCamera> {
    let mut out = Vec::new();
    if limit == 0 {
        return out;
    }
    let Some(cameras) = val
        .get("items")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.first())
        .and_then(|item| item.get("cameras"))
        .and_then(|v| v.as_array())
    else {
        return out;
    };
    for cam in cameras {
        if out.len() >= limit {
            break;
        }
        let cam_id = cam
            .get("camera_id")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .unwrap_or("");
        if cam_id.is_empty() {
            continue;
        }
        let Some(loc) = cam.get("location") else {
            continue;
        };
        let Some(lat) = loc.get("latitude").and_then(|v| v.as_f64()) else {
            continue;
        };
        let Some(lon) = loc.get("longitude").and_then(|v| v.as_f64()) else {
            continue;
        };
        if !valid_coords(lat, lon) {
            continue;
        }
        let Some(image) = cam
            .get("image")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|u| u.starts_with("https://") || u.starts_with("http://"))
        else {
            continue;
        };
        out.push(CctvCamera {
            id: format!("SG:{}", cam_id),
            name: format!("Singapore LTA Cam {}", cam_id),
            region: "Singapore, Asia-Pacific".to_string(),
            source: "SG LTA".to_string(),
            lat,
            lon,
            snapshot_url: image.to_string(),
        });
    }
    out
}

/// Finland Digitraffic Weathercam GeoJSON (`features[]`) yanıtını ayrıştırır (sıfır-anahtar).
pub fn parse_digitraffic_fi_json(val: &Value, limit: usize) -> Vec<CctvCamera> {
    let mut out = Vec::new();
    if limit == 0 {
        return out;
    }
    let Some(features) = val.get("features").and_then(|v| v.as_array()) else {
        return out;
    };
    for feat in features {
        if out.len() >= limit {
            break;
        }
        let Some(props) = feat.get("properties") else {
            continue;
        };
        if let Some(status) = props.get("collectionStatus").and_then(|v| v.as_str()) {
            if status != "GATHERING" {
                continue;
            }
        }
        let Some(coords) = feat
            .get("geometry")
            .and_then(|g| g.get("coordinates"))
            .and_then(|c| c.as_array())
        else {
            continue;
        };
        if coords.len() < 2 {
            continue;
        }
        let Some(lon) = coords[0].as_f64() else {
            continue;
        };
        let Some(lat) = coords[1].as_f64() else {
            continue;
        };
        if !valid_coords(lat, lon) {
            continue;
        }
        let Some(presets) = props.get("presets").and_then(|v| v.as_array()) else {
            continue;
        };
        let preset_id = presets
            .iter()
            .find(|p| p.get("inCollection").and_then(|b| b.as_bool()) != Some(false))
            .and_then(|p| p.get("id").and_then(|v| v.as_str()))
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let Some(pid) = preset_id else {
            continue;
        };
        let name = props
            .get("name")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(pid);
        out.push(CctvCamera {
            id: format!("FI:{}", pid),
            name: name.to_string(),
            region: "Finland, Europe".to_string(),
            source: "Digitraffic FI".to_string(),
            lat,
            lon,
            snapshot_url: format!("https://weathercam.digitraffic.fi/{}.jpg", pid),
        });
    }
    out
}

/// Austin TX Mobility Open Data JSON yanıtını ayrıştırır (sıfır-anahtar).
pub fn parse_austin_tx_json(val: &Value, limit: usize) -> Vec<CctvCamera> {
    let mut out = Vec::new();
    if limit == 0 {
        return out;
    }
    let Some(arr) = val.as_array() else {
        return out;
    };
    for item in arr {
        if out.len() >= limit {
            break;
        }
        if let Some(status) = item.get("camera_status").and_then(|v| v.as_str()) {
            if status != "TURNED_ON" {
                continue;
            }
        }
        let cam_id = item
            .get("camera_id")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .unwrap_or("");
        if cam_id.is_empty() {
            continue;
        }
        let Some(coords) = item
            .get("location")
            .and_then(|l| l.get("coordinates"))
            .and_then(|c| c.as_array())
        else {
            continue;
        };
        if coords.len() < 2 {
            continue;
        }
        let Some(lon) = coords[0].as_f64() else {
            continue;
        };
        let Some(lat) = coords[1].as_f64() else {
            continue;
        };
        if !valid_coords(lat, lon) {
            continue;
        }
        let Some(url) = item
            .get("screenshot_address")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|u| u.starts_with("https://") || u.starts_with("http://"))
        else {
            continue;
        };
        let name = item
            .get("location_name")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Austin Traffic Cam");
        out.push(CctvCamera {
            id: format!("ATX:{}", cam_id),
            name: name.to_string(),
            region: "Austin, North America".to_string(),
            source: "Austin TX".to_string(),
            lat,
            lon,
            snapshot_url: url.to_string(),
        });
    }
    out
}

/// Farklı kıta ve kaynak kovalarını sıra-döngülü (round-robin) harmanlar ve yinelenen ID'leri eler.
pub fn interleave_cameras_round_robin(buckets: Vec<Vec<CctvCamera>>) -> Vec<CctvCamera> {
    let mut queues: Vec<VecDeque<CctvCamera>> = buckets
        .into_iter()
        .filter(|b| !b.is_empty())
        .map(VecDeque::from)
        .collect();
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    loop {
        let mut progressed = false;
        for q in &mut queues {
            while let Some(cam) = q.pop_front() {
                if seen.insert(cam.id.clone()) {
                    out.push(cam);
                    progressed = true;
                    break;
                }
            }
        }
        if !progressed {
            break;
        }
    }
    out
}

/// Global yedek açık ITS trafik kamerası referans noktaları (sıfır-anahtar, canlı doğrulanmış JPEG URL'leri).
pub fn fallback_public_cameras() -> Vec<CctvCamera> {
    let hk_cams = vec![
        CctvCamera {
            id: "HK:K107F".into(),
            name: "Cross Harbour Tunnel Kowloon Side".into(),
            region: "Hong Kong, Asia-Pacific".into(),
            source: "HK TD".into(),
            lat: 22.3035,
            lon: 114.1807,
            snapshot_url: "https://tdcctv.data.one.gov.hk/K107F.JPG".into(),
        },
        CctvCamera {
            id: "HK:K101F".into(),
            name: "Salisbury Road / Nathan Road".into(),
            region: "Hong Kong, Asia-Pacific".into(),
            source: "HK TD".into(),
            lat: 22.2946,
            lon: 114.1726,
            snapshot_url: "https://tdcctv.data.one.gov.hk/K101F.JPG".into(),
        },
        CctvCamera {
            id: "HK:H110F".into(),
            name: "Connaught Road Central".into(),
            region: "Hong Kong, Asia-Pacific".into(),
            source: "HK TD".into(),
            lat: 22.2871,
            lon: 114.1531,
            snapshot_url: "https://tdcctv.data.one.gov.hk/H110F.JPG".into(),
        },
        CctvCamera {
            id: "HK:H429F".into(),
            name: "Aberdeen Praya Road".into(),
            region: "Hong Kong, Asia-Pacific".into(),
            source: "HK TD".into(),
            lat: 22.2485,
            lon: 114.1505,
            snapshot_url: "https://tdcctv.data.one.gov.hk/H429F.JPG".into(),
        },
        CctvCamera {
            id: "HK:H210F".into(),
            name: "Aberdeen Tunnel Wan Chai Side".into(),
            region: "Hong Kong, Asia-Pacific".into(),
            source: "HK TD".into(),
            lat: 22.2747,
            lon: 114.1794,
            snapshot_url: "https://tdcctv.data.one.gov.hk/H210F.JPG".into(),
        },
        CctvCamera {
            id: "HK:K111F".into(),
            name: "Waterloo Road / Ferry Street".into(),
            region: "Hong Kong, Asia-Pacific".into(),
            source: "HK TD".into(),
            lat: 22.3122,
            lon: 114.1669,
            snapshot_url: "https://tdcctv.data.one.gov.hk/K111F.JPG".into(),
        },
    ];
    let austin_cams = vec![
        CctvCamera {
            id: "ATX:233".into(),
            name: "FM 969 Rd / Decker Ln".into(),
            region: "Austin, North America".into(),
            source: "Austin TX".into(),
            lat: 30.2768,
            lon: -97.6373,
            snapshot_url: "https://cctv.austinmobility.io/image/233.jpg".into(),
        },
        CctvCamera {
            id: "ATX:237".into(),
            name: "Anderson Ln / Northcrest Blvd".into(),
            region: "Austin, North America".into(),
            source: "Austin TX".into(),
            lat: 30.3437,
            lon: -97.7054,
            snapshot_url: "https://cctv.austinmobility.io/image/237.jpg".into(),
        },
        CctvCamera {
            id: "ATX:239".into(),
            name: "35th St / Exposition Blvd".into(),
            region: "Austin, North America".into(),
            source: "Austin TX".into(),
            lat: 30.3105,
            lon: -97.7627,
            snapshot_url: "https://cctv.austinmobility.io/image/239.jpg".into(),
        },
        CctvCamera {
            id: "ATX:245".into(),
            name: "Lamar Blvd / Lamar Square Dr".into(),
            region: "Austin, North America".into(),
            source: "Austin TX".into(),
            lat: 30.2542,
            lon: -97.7626,
            snapshot_url: "https://cctv.austinmobility.io/image/245.jpg".into(),
        },
    ];
    let tfl_cams = vec![
        CctvCamera {
            id: "TFL:00001.07450".into(),
            name: "Westminster Bridge / Parliament Sq".into(),
            region: "London, Europe".into(),
            source: "TfL JamCam".into(),
            lat: 51.5008,
            lon: -0.1246,
            snapshot_url: "https://s3-eu-west-1.amazonaws.com/jamcams.tfl.gov.uk/00001.07450.jpg"
                .into(),
        },
        CctvCamera {
            id: "TFL:00001.06602".into(),
            name: "Tower Bridge Approach".into(),
            region: "London, Europe".into(),
            source: "TfL JamCam".into(),
            lat: 51.5055,
            lon: -0.0754,
            snapshot_url: "https://s3-eu-west-1.amazonaws.com/jamcams.tfl.gov.uk/00001.06602.jpg"
                .into(),
        },
    ];
    interleave_cameras_round_robin(vec![hk_cams, austin_cams, tfl_cams])
}

async fn fetch_json_value(client: &Client, url: &str, digitraffic_headers: bool) -> Option<Value> {
    let mut req = client.get(url);
    if digitraffic_headers {
        req = req
            .header("Digitraffic-User", "ProjectSentinel/3.0")
            .header("Accept", "application/json")
            .header("Accept-Encoding", "gzip");
    }
    let resp = req.send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let txt = read_text_limited(resp, 2_500_000).await.ok()?;
    serde_json::from_str::<Value>(&txt).ok()
}

async fn filter_live_austin_cameras(client: &Client, candidates: Vec<CctvCamera>) -> Vec<CctvCamera> {
    let probes = candidates.into_iter().map(|cam| async move {
        let resp = tokio::time::timeout(
            Duration::from_secs(4),
            client.head(&cam.snapshot_url).send(),
        )
        .await
        .ok()?
        .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let len = resp.content_length()?;
        if len == AUSTIN_PLACEHOLDER_LEN as u64 || len < 20_000 {
            return None;
        }
        Some(cam)
    });
    join_all(probes).await.into_iter().flatten().take(12).collect()
}

/// Açık trafik CCTV kamerası kataloğunu çeker (TfL + SG LTA + Digitraffic FI + Austin TX + HK TD, sıra-döngülü harman).
pub async fn fetch_public_cctv_catalog() -> Vec<CctvCamera> {
    let client = Client::builder()
        .user_agent("ProjectSentinel/3.0")
        .timeout(Duration::from_secs(10))
        .build()
        .unwrap_or_default();

    let (tfl_val, sg_val, fi_val, austin_val) = tokio::join!(
        fetch_json_value(&client, "https://api.tfl.gov.uk/Place/Type/JamCam", false),
        fetch_json_value(
            &client,
            "https://api.data.gov.sg/v1/transport/traffic-images",
            false
        ),
        fetch_json_value(
            &client,
            "https://tie.digitraffic.fi/api/weathercam/v1/stations",
            true
        ),
        fetch_json_value(
            &client,
            "https://data.austintexas.gov/resource/b4k4-adkb.json?$limit=36",
            false
        ),
    );

    let fallbacks = fallback_public_cameras();
    let hk_cams: Vec<CctvCamera> = fallbacks
        .iter()
        .filter(|c| c.source == "HK TD")
        .cloned()
        .collect();

    let mut tfl_cams = tfl_val
        .as_ref()
        .map(|v| parse_tfl_jamcams_json(v, 12))
        .unwrap_or_default();
    if tfl_cams.is_empty() {
        tfl_cams = fallbacks
            .iter()
            .filter(|c| c.source == "TfL JamCam")
            .cloned()
            .collect();
    }

    let sg_cams = sg_val
        .as_ref()
        .map(|v| parse_sg_lta_json(v, 16))
        .unwrap_or_default();

    let fi_cams = fi_val
        .as_ref()
        .map(|v| parse_digitraffic_fi_json(v, 16))
        .unwrap_or_default();

    let austin_candidates = austin_val
        .as_ref()
        .map(|v| parse_austin_tx_json(v, 24))
        .unwrap_or_default();
    let mut austin_cams = if austin_candidates.is_empty() {
        Vec::new()
    } else {
        filter_live_austin_cameras(&client, austin_candidates).await
    };
    if austin_cams.is_empty() {
        austin_cams = fallbacks
            .iter()
            .filter(|c| c.source == "Austin TX")
            .cloned()
            .collect();
    }

    interleave_cameras_round_robin(vec![sg_cams, fi_cams, austin_cams, hk_cams, tfl_cams])
}

/// Tek bir CCTV kamerasının canlı JPEG anlık görüntüsünü güvenli 2 MB sınırı ile indirir.
pub async fn fetch_cctv_snapshot_bytes(url: &str) -> Result<Vec<u8>> {
    let clean = url.trim();
    if !clean.starts_with("https://") && !clean.starts_with("http://") {
        anyhow::bail!("Gecersiz CCTV URL");
    }
    let client = Client::builder()
        .user_agent("ProjectSentinel/3.0")
        .timeout(Duration::from_secs(10))
        .build()?;
    let resp = client.get(clean).send().await?;
    if !resp.status().is_success() {
        anyhow::bail!("CCTV snapshot HTTP {}", resp.status());
    }
    let bytes = read_bytes_limited(resp, 2_000_000).await?;
    if is_austin_unavailable_placeholder(&bytes) {
        anyhow::bail!("Austin CCTV image unavailable placeholder");
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_tfl_jamcams_json() {
        let sample = serde_json::json!([
            {
                "id": "JamCams_00001.07450",
                "commonName": "Parliament Sq",
                "lat": 51.5008,
                "lon": -0.1246,
                "additionalProperties": [
                    { "key": "available", "value": "true" },
                    { "key": "imageUrl", "value": "https://example.org/cam1.jpg" }
                ]
            },
            {
                "id": "JamCams_OFFLINE",
                "commonName": "Offline Cam",
                "lat": 51.51,
                "lon": -0.12,
                "additionalProperties": [
                    { "key": "available", "value": "false" },
                    { "key": "imageUrl", "value": "https://example.org/cam2.jpg" }
                ]
            }
        ]);
        let cams = parse_tfl_jamcams_json(&sample, 10);
        assert_eq!(cams.len(), 1);
        assert_eq!(cams[0].name, "Parliament Sq");
        assert_eq!(cams[0].region, "London, Europe");
        assert_eq!(cams[0].snapshot_url, "https://example.org/cam1.jpg");
    }

    #[test]
    fn test_parse_sg_lta_json() {
        let sample = serde_json::json!({
            "items": [{
                "timestamp": "2026-12-10T00:36:09+08:00",
                "cameras": [
                    {
                        "camera_id": "2701",
                        "location": { "latitude": 1.44702, "longitude": 103.77165 },
                        "image": "https://images.data.gov.sg/api/traffic-images/2701.jpg"
                    },
                    {
                        "camera_id": "2702",
                        "location": { "latitude": 1.3521, "longitude": 103.8198 },
                        "image": "https://images.data.gov.sg/api/traffic-images/2702.jpg"
                    }
                ]
            }]
        });
        let cams = parse_sg_lta_json(&sample, 16);
        assert_eq!(cams.len(), 2);
        assert_eq!(cams[0].id, "SG:2701");
        assert_eq!(cams[0].region, "Singapore, Asia-Pacific");
        assert_eq!(cams[0].source, "SG LTA");
        assert!((cams[0].lat - 1.44702).abs() < 1e-5);
        assert!((cams[0].lon - 103.77165).abs() < 1e-5);
        assert_eq!(
            cams[0].snapshot_url,
            "https://images.data.gov.sg/api/traffic-images/2701.jpg"
        );
    }

    #[test]
    fn test_parse_digitraffic_fi_json() {
        let sample = serde_json::json!({
            "type": "FeatureCollection",
            "features": [
                {
                    "type": "Feature",
                    "geometry": { "type": "Point", "coordinates": [23.99616, 60.05374, 0.0] },
                    "properties": {
                        "id": "C01503",
                        "name": "kt51_Inkoo",
                        "collectionStatus": "GATHERING",
                        "presets": [
                            { "id": "C0150301", "inCollection": true }
                        ]
                    }
                },
                {
                    "type": "Feature",
                    "geometry": { "type": "Point", "coordinates": [24.0, 61.0, 0.0] },
                    "properties": {
                        "id": "C99999",
                        "name": "offline_cam",
                        "collectionStatus": "REMOVED",
                        "presets": [
                            { "id": "C9999901", "inCollection": false }
                        ]
                    }
                }
            ]
        });
        let cams = parse_digitraffic_fi_json(&sample, 16);
        assert_eq!(cams.len(), 1);
        assert_eq!(cams[0].id, "FI:C0150301");
        assert_eq!(cams[0].name, "kt51_Inkoo");
        assert_eq!(cams[0].region, "Finland, Europe");
        assert_eq!(cams[0].source, "Digitraffic FI");
        assert!((cams[0].lat - 60.05374).abs() < 1e-5);
        assert!((cams[0].lon - 23.99616).abs() < 1e-5);
        assert_eq!(
            cams[0].snapshot_url,
            "https://weathercam.digitraffic.fi/C0150301.jpg"
        );
    }

    #[test]
    fn test_parse_austin_tx_json() {
        let sample = serde_json::json!([
            {
                "camera_id": "229",
                "location_name": " BEN WHITE BLVD / LAMAR BLVD ",
                "camera_status": "TURNED_ON",
                "screenshot_address": "https://cctv.austinmobility.io/image/229.jpg",
                "location": { "type": "Point", "coordinates": [-97.796661, 30.233683] }
            },
            {
                "camera_id": "230",
                "location_name": "OFFLINE CAM",
                "camera_status": "DISABLED",
                "screenshot_address": "https://cctv.austinmobility.io/image/230.jpg",
                "location": { "type": "Point", "coordinates": [-97.75, 30.25] }
            }
        ]);
        let cams = parse_austin_tx_json(&sample, 12);
        assert_eq!(cams.len(), 1);
        assert_eq!(cams[0].id, "ATX:229");
        assert_eq!(cams[0].name, "BEN WHITE BLVD / LAMAR BLVD");
        assert_eq!(cams[0].region, "Austin, North America");
        assert_eq!(cams[0].source, "Austin TX");
    }

    #[test]
    fn test_interleave_cameras_round_robin() {
        let mk = |id: &str, region: &str, source: &str| CctvCamera {
            id: id.to_string(),
            name: id.to_string(),
            region: region.to_string(),
            source: source.to_string(),
            lat: 0.0,
            lon: 0.0,
            snapshot_url: "https://example.org/a.jpg".to_string(),
        };
        let mixed = interleave_cameras_round_robin(vec![
            vec![
                mk("SG:1", "Singapore, Asia-Pacific", "SG LTA"),
                mk("SG:2", "Singapore, Asia-Pacific", "SG LTA"),
            ],
            vec![mk("FI:1", "Finland, Europe", "Digitraffic FI")],
            vec![mk("ATX:1", "Austin, North America", "Austin TX")],
        ]);
        assert_eq!(mixed.len(), 4);
        assert_eq!(mixed[0].id, "SG:1");
        assert_eq!(mixed[1].id, "FI:1");
        assert_eq!(mixed[2].id, "ATX:1");
        assert_eq!(mixed[3].id, "SG:2");
    }

    #[test]
    fn test_fallback_austin_cameras_exclude_unavailable_ids() {
        let fbs = fallback_public_cameras();
        assert!(!fbs.iter().any(|c| c.id == "ATX:229" || c.id == "ATX:232"));
        assert!(fbs.iter().any(|c| c.id == "ATX:233"));
        assert!(!is_austin_unavailable_placeholder(b"not-placeholder"));
    }
}
