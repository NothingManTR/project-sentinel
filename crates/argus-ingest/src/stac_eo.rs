//! Wave 1 (Sentinel v5): Sentinel-2 L2A STAC EO Uydu Görüntüsü Arama & Önizleme İndirici (0-Anahtar)
//! Endpoint: POST https://earth-search.aws.element84.com/v1/search

use argus_core::types::StacSceneItem;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Arc;
use std::time::Duration;

const STAC_SEARCH_URL: &str = "https://earth-search.aws.element84.com/v1/search";
const MAX_SEARCH_BYTES: usize = 2 * 1024 * 1024;
const MAX_THUMBNAIL_BYTES: usize = 4 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StacSceneData {
    pub id: String,
    pub datetime: String,
    pub cloud_cover: f64,
    pub sun_azimuth: Option<f64>,
    pub sun_elevation: Option<f64>,
    pub platform: String,
    pub bbox: [f64; 4], // [min_lon, min_lat, max_lon, max_lat]
    pub polygon: Vec<(f64, f64)>, // (lon, lat)
    pub thumbnail_url: Option<String>,
    pub thumbnail_bytes: Option<Vec<u8>>,
}

impl StacSceneData {
    pub fn into_scene_item(self) -> StacSceneItem {
        StacSceneItem {
            id: self.id,
            collection: "sentinel-2-l2a".to_string(),
            datetime: self.datetime,
            cloud_cover_pct: self.cloud_cover,
            sun_azimuth_deg: self.sun_azimuth,
            bbox: self.bbox,
            thumbnail_url: self.thumbnail_url,
            thumbnail_bytes: self.thumbnail_bytes.map(Arc::new),
        }
    }
}

pub fn build_stac_search_body(
    center_lat: f64,
    center_lon: f64,
    half_span_deg: f64,
    max_cloud_pct: f64,
    limit: usize,
) -> Value {
    let span = half_span_deg.clamp(0.05, 10.0);
    let min_lon = (center_lon - span).clamp(-180.0, 180.0);
    let max_lon = (center_lon + span).clamp(-180.0, 180.0);
    let min_lat = (center_lat - span).clamp(-85.0, 85.0);
    let max_lat = (center_lat + span).clamp(-85.0, 85.0);
    let cloud_lt = max_cloud_pct.clamp(1.0, 100.0);
    let lim = limit.clamp(1, 50);

    serde_json::json!({
        "collections": ["sentinel-2-l2a"],
        "bbox": [min_lon, min_lat, max_lon, max_lat],
        "limit": lim,
        "query": {
            "eo:cloud_cover": { "lt": cloud_lt }
        },
        "sortby": [
            { "field": "properties.eo:cloud_cover", "direction": "asc" },
            { "field": "properties.datetime", "direction": "desc" }
        ]
    })
}

fn extract_polygon_from_feature(feat: &Value, bbox: [f64; 4]) -> Vec<(f64, f64)> {
    let geom = &feat["geometry"];
    let gtype = geom["type"].as_str().unwrap_or("");
    let ring_val = if gtype == "Polygon" {
        geom["coordinates"].as_array().and_then(|rings| rings.first())
    } else if gtype == "MultiPolygon" {
        geom["coordinates"]
            .as_array()
            .and_then(|polys| polys.first())
            .and_then(|poly| poly.as_array())
            .and_then(|rings| rings.first())
    } else {
        None
    };

    if let Some(pts) = ring_val.and_then(|v| v.as_array()) {
        let mut out = Vec::with_capacity(pts.len());
        for p in pts {
            if let Some(arr) = p.as_array() {
                if let (Some(lon), Some(lat)) = (
                    arr.first().and_then(|x| x.as_f64()),
                    arr.get(1).and_then(|x| x.as_f64()),
                ) {
                    if lon.is_finite()
                        && lat.is_finite()
                        && (-180.0..=180.0).contains(&lon)
                        && (-90.0..=90.0).contains(&lat)
                    {
                        out.push((lon, lat));
                    }
                }
            }
        }
        if out.len() >= 3 {
            return out;
        }
    }

    // BBox fallback dikdörtgeni
    vec![
        (bbox[0], bbox[1]),
        (bbox[2], bbox[1]),
        (bbox[2], bbox[3]),
        (bbox[0], bbox[3]),
        (bbox[0], bbox[1]),
    ]
}

fn parse_bbox(val: &Value) -> Option<[f64; 4]> {
    let arr = val.as_array()?;
    if arr.len() == 4 {
        let b = [
            arr[0].as_f64()?,
            arr[1].as_f64()?,
            arr[2].as_f64()?,
            arr[3].as_f64()?,
        ];
        if b.iter().all(|v| v.is_finite()) {
            return Some(b);
        }
    } else if arr.len() >= 6 {
        let b = [
            arr[0].as_f64()?,
            arr[1].as_f64()?,
            arr[3].as_f64()?,
            arr[4].as_f64()?,
        ];
        if b.iter().all(|v| v.is_finite()) {
            return Some(b);
        }
    }
    None
}

pub fn parse_stac_search_json(raw: &str) -> anyhow::Result<Vec<StacSceneData>> {
    let v: Value = serde_json::from_str(raw)?;
    let features = v["features"]
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("STAC yanitinda 'features' dizisi yok"))?;

    let mut scenes = Vec::with_capacity(features.len());
    for feat in features {
        let id = feat["id"].as_str().unwrap_or("").trim().to_string();
        if id.is_empty() {
            continue;
        }
        let props = &feat["properties"];
        let datetime = props["datetime"].as_str().unwrap_or("").trim().to_string();
        let cloud_cover = props["eo:cloud_cover"]
            .as_f64()
            .filter(|c| c.is_finite())
            .unwrap_or(100.0);
        let sun_azimuth = props["view:sun_azimuth"].as_f64().filter(|a| a.is_finite());
        let sun_elevation = props["view:sun_elevation"]
            .as_f64()
            .filter(|e| e.is_finite());
        let platform = props["platform"]
            .as_str()
            .unwrap_or("sentinel-2")
            .trim()
            .to_string();

        let bbox = parse_bbox(&feat["bbox"]).unwrap_or([0.0, 0.0, 0.0, 0.0]);
        let polygon = extract_polygon_from_feature(feat, bbox);

        let assets = &feat["assets"];
        let thumbnail_url = assets["thumbnail"]["href"]
            .as_str()
            .or_else(|| assets["rendered_preview"]["href"].as_str())
            .or_else(|| assets["overview"]["href"].as_str())
            .map(str::trim)
            .filter(|u| !u.is_empty())
            .map(str::to_string);

        scenes.push(StacSceneData {
            id,
            datetime,
            cloud_cover,
            sun_azimuth,
            sun_elevation,
            platform,
            bbox,
            polygon,
            thumbnail_url,
            thumbnail_bytes: None,
        });
    }

    scenes.sort_by(|a, b| {
        a.cloud_cover
            .total_cmp(&b.cloud_cover)
            .then_with(|| b.datetime.cmp(&a.datetime))
    });

    Ok(scenes)
}

pub async fn fetch_stac_scenes(
    client: &Client,
    center_lat: f64,
    center_lon: f64,
    half_span_deg: f64,
    max_cloud_pct: f64,
    limit: usize,
) -> anyhow::Result<Vec<StacSceneData>> {
    if !center_lat.is_finite() || !center_lon.is_finite() {
        anyhow::bail!("Gecersiz STAC merkez koordinati");
    }
    let body = build_stac_search_body(center_lat, center_lon, half_span_deg, max_cloud_pct, limit);
    let resp = client
        .post(STAC_SEARCH_URL)
        .timeout(Duration::from_secs(12))
        .header("Accept", "application/geo+json")
        .json(&body)
        .send()
        .await?;
    if !resp.status().is_success() {
        anyhow::bail!("Element84 STAC HTTP {}", resp.status());
    }
    let text = crate::read_text_limited(resp, MAX_SEARCH_BYTES).await?;
    parse_stac_search_json(&text)
}

pub async fn fetch_stac_scene_items(
    client: &Client,
    center_lat: f64,
    center_lon: f64,
    half_span_deg: f64,
    max_cloud_pct: f64,
    limit: usize,
) -> anyhow::Result<Vec<StacSceneItem>> {
    let mut scenes =
        fetch_stac_scenes(client, center_lat, center_lon, half_span_deg, max_cloud_pct, limit)
            .await?;
    // İlk birkaç sahnenin küçük önizleme JPEG'ini paralel çek (hızlı ve sınırlı)
    let thumb_urls: Vec<Option<String>> = scenes
        .iter()
        .take(4)
        .map(|s| s.thumbnail_url.clone())
        .collect();
    let mut thumbs = Vec::with_capacity(thumb_urls.len());
    for url_opt in thumb_urls {
        let bytes = match url_opt {
            Some(ref u) => fetch_stac_thumbnail_bytes(client, u).await.ok(),
            None => None,
        };
        thumbs.push(bytes);
    }
    for (scene, bytes) in scenes.iter_mut().zip(thumbs) {
        scene.thumbnail_bytes = bytes;
    }
    Ok(scenes
        .into_iter()
        .map(StacSceneData::into_scene_item)
        .collect())
}

pub async fn fetch_stac_thumbnail_bytes(client: &Client, url: &str) -> anyhow::Result<Vec<u8>> {
    let trimmed = url.trim();
    if !(trimmed.starts_with("https://") || trimmed.starts_with("http://")) {
        anyhow::bail!("Gecersiz STAC onizleme URL");
    }
    let resp = client
        .get(trimmed)
        .timeout(Duration::from_secs(12))
        .send()
        .await?;
    if !resp.status().is_success() {
        anyhow::bail!("STAC thumbnail HTTP {}", resp.status());
    }
    let bytes = crate::read_bytes_limited(resp, MAX_THUMBNAIL_BYTES).await?;
    if bytes.is_empty() {
        anyhow::bail!("STAC thumbnail bos yanit");
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_stac_search_body_clamps_bbox() {
        let body = build_stac_search_body(41.01, 28.97, 0.5, 35.0, 10);
        assert_eq!(body["collections"][0], "sentinel-2-l2a");
        assert_eq!(body["limit"], 10);
        assert_eq!(body["query"]["eo:cloud_cover"]["lt"], 35.0);
        assert_eq!(body["bbox"][0], 28.47);
        assert_eq!(body["bbox"][1], 40.51);
        assert_eq!(body["bbox"][2], 29.47);
        assert_eq!(body["bbox"][3], 41.51);
    }

    #[test]
    fn test_parse_stac_search_json_extracts_fields_and_sorts_by_cloud() {
        let sample = r#"{
            "type": "FeatureCollection",
            "features": [
                {
                    "id": "S2A_35TPF_20261205_0_L2A",
                    "bbox": [28.1, 40.2, 29.3, 41.2],
                    "geometry": {
                        "type": "Polygon",
                        "coordinates": [[[28.1, 40.2], [29.3, 40.2], [29.3, 41.2], [28.1, 41.2], [28.1, 40.2]]]
                    },
                    "properties": {
                        "datetime": "2026-12-05T09:10:21Z",
                        "eo:cloud_cover": 22.4,
                        "view:sun_azimuth": 161.3,
                        "view:sun_elevation": 26.8,
                        "platform": "sentinel-2a"
                    },
                    "assets": {
                        "thumbnail": { "href": "https://earth-search.example/thumb1.jpg" }
                    }
                },
                {
                    "id": "S2B_35TPF_20261208_0_L2A",
                    "bbox": [28.2, 40.3, 29.2, 41.1],
                    "geometry": null,
                    "properties": {
                        "datetime": "2026-12-08T09:10:21Z",
                        "eo:cloud_cover": 4.1,
                        "view:sun_azimuth": 163.9,
                        "platform": "sentinel-2b"
                    },
                    "assets": {
                        "rendered_preview": { "href": "https://earth-search.example/preview2.jpg" }
                    }
                }
            ]
        }"#;

        let scenes = parse_stac_search_json(sample).expect("stac parse");
        assert_eq!(scenes.len(), 2);
        // En az bulutlu sahne ilk sirada olmali
        assert_eq!(scenes[0].id, "S2B_35TPF_20261208_0_L2A");
        assert!((scenes[0].cloud_cover - 4.1).abs() < 1e-6);
        assert_eq!(scenes[0].sun_azimuth, Some(163.9));
        assert_eq!(
            scenes[0].thumbnail_url.as_deref(),
            Some("https://earth-search.example/preview2.jpg")
        );
        // Geometry null ise bbox poligonu uretilmeli
        assert_eq!(scenes[0].polygon.len(), 5);

        assert_eq!(scenes[1].id, "S2A_35TPF_20261205_0_L2A");
        assert_eq!(scenes[1].polygon.len(), 5);
        assert_eq!(
            scenes[1].thumbnail_url.as_deref(),
            Some("https://earth-search.example/thumb1.jpg")
        );
    }
}
