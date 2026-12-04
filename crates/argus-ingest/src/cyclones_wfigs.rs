//! Faz 3: NOAA NHC Aktif Kasırga/Siklon İzleri + WFIGS/NIFC Büyük Yangın Çevre Poligonları
//! %100 Ücretsiz, Sıfır Anahtar.

use argus_core::types::{CycloneTrack, FirePerimeter};
use reqwest::Client;
use serde_json::Value;
use std::time::Duration;

const NHC_CURRENT_STORMS_URL: &str = "https://www.nhc.noaa.gov/CurrentStorms.json";
const WFIGS_PERIMETERS_URL: &str = "https://services3.arcgis.com/T4QMspbfLg3qTGWY/arcgis/rest/services/WFIGS_Interagency_Perimeters_Current/FeatureServer/0/query?where=poly_GISAcres%3E100&outFields=poly_IncidentName,poly_GISAcres,attr_PercentContained,OBJECTID&outSR=4326&maxAllowableOffset=0.01&f=geojson&resultRecordCount=35";

pub async fn fetch_cyclones_and_fire_perimeters(
    client: &Client,
) -> anyhow::Result<(Vec<CycloneTrack>, Vec<FirePerimeter>)> {
    let (cyc_res, fire_res) = tokio::join!(
        fetch_nhc_cyclones(client),
        fetch_wfigs_perimeters(client),
    );
    let cyclones = cyc_res.unwrap_or_default();
    let perimeters = fire_res.unwrap_or_default();
    Ok((cyclones, perimeters))
}

async fn fetch_nhc_cyclones(client: &Client) -> anyhow::Result<Vec<CycloneTrack>> {
    let resp = client
        .get(NHC_CURRENT_STORMS_URL)
        .timeout(Duration::from_secs(12))
        .send()
        .await?;
    if !resp.status().is_success() {
        anyhow::bail!("NHC HTTP {}", resp.status());
    }
    let raw = crate::read_text_limited(resp, 2 * 1024 * 1024).await?;
    Ok(parse_nhc_storms_json(&raw))
}

async fn fetch_wfigs_perimeters(client: &Client) -> anyhow::Result<Vec<FirePerimeter>> {
    let resp = client
        .get(WFIGS_PERIMETERS_URL)
        .timeout(Duration::from_secs(14))
        .send()
        .await?;
    if !resp.status().is_success() {
        anyhow::bail!("WFIGS HTTP {}", resp.status());
    }
    let raw = crate::read_text_limited(resp, 6 * 1024 * 1024).await?;
    Ok(parse_wfigs_geojson(&raw))
}

pub fn parse_nhc_storms_json(raw: &str) -> Vec<CycloneTrack> {
    let Ok(v) = serde_json::from_str::<Value>(raw) else {
        return Vec::new();
    };
    let Some(storms) = v.get("activeStorms").and_then(|a| a.as_array()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for s in storms {
        let lat = s.get("latitudeNumeric").and_then(|x| x.as_f64());
        let lon = s.get("longitudeNumeric").and_then(|x| x.as_f64());
        let (Some(lat), Some(lon)) = (lat, lon) else {
            continue;
        };
        if !lat.is_finite() || !lon.is_finite() {
            continue;
        }
        let id = s
            .get("id")
            .and_then(|x| x.as_str())
            .unwrap_or("STORM")
            .to_string();
        let name = s
            .get("name")
            .and_then(|x| x.as_str())
            .unwrap_or("CYCLONE")
            .to_string();
        let basin = s
            .get("binNumber")
            .and_then(|x| x.as_str())
            .unwrap_or("ATL")
            .to_string();
        let category = s
            .get("classification")
            .and_then(|x| x.as_str())
            .unwrap_or("TS")
            .to_string();
        let max_wind_kts = s
            .get("intensity")
            .and_then(|x| x.as_u64().or_else(|| x.as_str().and_then(|st| st.parse().ok())))
            .unwrap_or(35) as u16;
        // Basit hareket projeksiyonu (mevcut yön/hız varsa 24s-72s iz noktaları)
        let mut forecast_track = vec![(lon, lat)];
        if let (Some(dir), Some(spd)) = (
            s.get("movementDir").and_then(|x| x.as_f64()),
            s.get("movementSpeed").and_then(|x| x.as_f64()),
        ) {
            if dir.is_finite() && spd.is_finite() && spd > 0.5 && spd < 60.0 {
                for hrs in [12.0, 24.0, 48.0, 72.0] {
                    let dist_km = spd * 1.852 * hrs;
                    let (flat, flon) = argus_core::geo::dest_point(lat, lon, dir, dist_km);
                    forecast_track.push((flon, flat));
                }
            }
        }
        out.push(CycloneTrack {
            id,
            name,
            basin,
            category,
            max_wind_kts,
            lat,
            lon,
            forecast_track,
        });
    }
    out
}

pub fn parse_wfigs_geojson(raw: &str) -> Vec<FirePerimeter> {
    let Ok(v) = serde_json::from_str::<Value>(raw) else {
        return Vec::new();
    };
    let Some(feats) = v.get("features").and_then(|a| a.as_array()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (idx, f) in feats.iter().enumerate() {
        let props = f.get("properties");
        let name = props
            .and_then(|p| p.get("poly_IncidentName"))
            .and_then(|x| x.as_str())
            .unwrap_or("WFIGS FIRE")
            .trim()
            .to_string();
        let acres = props
            .and_then(|p| p.get("poly_GISAcres"))
            .and_then(|x| x.as_f64())
            .unwrap_or(0.0);
        let pct = props
            .and_then(|p| p.get("attr_PercentContained"))
            .and_then(|x| x.as_f64());
        let id = props
            .and_then(|p| p.get("OBJECTID"))
            .and_then(|x| x.as_i64())
            .map(|n| format!("WFIGS-{}", n))
            .unwrap_or_else(|| format!("WFIGS-{}", idx));

        let Some(geom) = f.get("geometry") else {
            continue;
        };
        let gtype = geom.get("type").and_then(|x| x.as_str()).unwrap_or("");
        let ring_opt = match gtype {
            "Polygon" => geom
                .get("coordinates")
                .and_then(|c| c.as_array())
                .and_then(|rings| rings.first())
                .and_then(|r| r.as_array()),
            "MultiPolygon" => geom
                .get("coordinates")
                .and_then(|c| c.as_array())
                .and_then(|polys| polys.first())
                .and_then(|p| p.as_array())
                .and_then(|rings| rings.first())
                .and_then(|r| r.as_array()),
            _ => None,
        };
        let Some(ring) = ring_opt else {
            continue;
        };
        let mut poly: Vec<(f64, f64)> = Vec::new();
        let step = (ring.len() / 24).max(1);
        for pt in ring.iter().step_by(step) {
            if let Some(arr) = pt.as_array() {
                if let (Some(lon), Some(lat)) = (
                    arr.first().and_then(|x| x.as_f64()),
                    arr.get(1).and_then(|x| x.as_f64()),
                ) {
                    if lat.is_finite() && lon.is_finite() {
                        poly.push((lon, lat));
                    }
                }
            }
        }
        if poly.len() < 3 {
            continue;
        }
        let n = poly.len() as f64;
        let center_lon = poly.iter().map(|p| p.0).sum::<f64>() / n;
        let center_lat = poly.iter().map(|p| p.1).sum::<f64>() / n;
        out.push(FirePerimeter {
            id,
            name,
            acres,
            percent_contained: pct,
            center_lat,
            center_lon,
            polygon: poly,
        });
    }
    out.truncate(35);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_nhc_and_wfigs() {
        let nhc = r#"{"activeStorms":[{"id":"al012026","name":"ALPHA","binNumber":"AT1","classification":"HU","intensity":95,"latitudeNumeric":24.5,"longitudeNumeric":-72.0,"movementDir":310,"movementSpeed":12}]}"#;
        let storms = parse_nhc_storms_json(nhc);
        assert_eq!(storms.len(), 1);
        assert_eq!(storms[0].name, "ALPHA");
        assert_eq!(storms[0].max_wind_kts, 95);
        assert!(storms[0].forecast_track.len() >= 4);

        let wfigs = r#"{"type":"FeatureCollection","features":[{"type":"Feature","properties":{"OBJECTID":7,"poly_IncidentName":"RIDGE FIRE","poly_GISAcres":4200.5,"attr_PercentContained":35.0},"geometry":{"type":"Polygon","coordinates":[[[-120.1,38.1],[-120.0,38.1],[-120.0,38.2],[-120.1,38.2],[-120.1,38.1]]]}}]}"#;
        let fires = parse_wfigs_geojson(wfigs);
        assert_eq!(fires.len(), 1);
        assert_eq!(fires[0].name, "RIDGE FIRE");
        assert!(fires[0].acres > 4000.0);
    }
}
