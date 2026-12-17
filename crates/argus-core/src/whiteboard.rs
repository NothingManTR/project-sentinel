//! Taktik Çizim Tahtası (Whiteboard), Geofence İhlal Motoru ve GeoJSON / KML Sahne Yöneticisi

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum DrawTool {
    #[default]
    Pin,
    Route,
    Geofence,
}

impl DrawTool {
    pub fn next(self) -> Self {
        match self {
            DrawTool::Pin => DrawTool::Route,
            DrawTool::Route => DrawTool::Geofence,
            DrawTool::Geofence => DrawTool::Pin,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            DrawTool::Pin => "IGNE (PIN)",
            DrawTool::Route => "ROTA CIZGISI",
            DrawTool::Geofence => "GEOFENCE POLIGON",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AnnotationKind {
    Pin,
    Route,
    Polygon,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MapAnnotation {
    pub id: String,
    pub name: String,
    pub kind: AnnotationKind,
    /// (lon, lat) koordinatları
    pub points: Vec<(f64, f64)>,
    /// Renk kodu: "yellow", "red", "cyan", "green", "magenta"
    pub color: String,
    /// Poligon ise içine giren hedefler için alarm üretir
    #[serde(default)]
    pub geofence_alert: bool,
    /// Yalnızca askeri hedeflerde tetikle
    #[serde(default = "default_true")]
    pub mil_only: bool,
    pub created_at: DateTime<Utc>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WhiteboardState {
    pub active: bool,
    pub tool: DrawTool,
    pub draft_points: Vec<(f64, f64)>,
    pub annotations: Vec<MapAnnotation>,
}

impl WhiteboardState {
    pub fn default_scene_path() -> PathBuf {
        if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
            let trimmed = xdg.trim();
            if !trimmed.is_empty() {
                return PathBuf::from(trimmed)
                    .join("argus-osint")
                    .join("scenes")
                    .join("default_scene.json");
            }
        }
        if let Ok(home) = std::env::var("HOME") {
            let trimmed = home.trim();
            if !trimmed.is_empty() {
                return PathBuf::from(trimmed)
                    .join(".config")
                    .join("argus-osint")
                    .join("scenes")
                    .join("default_scene.json");
            }
        }
        PathBuf::from("default_scene.json")
    }

    pub fn add_draft_point(&mut self, lon: f64, lat: f64) -> Option<MapAnnotation> {
        if !lon.is_finite() || !lat.is_finite() {
            return None;
        }
        if self.tool == DrawTool::Pin {
            let idx = self.annotations.len() + 1;
            let ann = MapAnnotation {
                id: format!("PIN-{}-{}", idx, Utc::now().timestamp() % 10000),
                name: format!("PIN-{}", idx),
                kind: AnnotationKind::Pin,
                points: vec![(lon, lat)],
                color: "yellow".to_string(),
                geofence_alert: false,
                mil_only: false,
                created_at: Utc::now(),
            };
            self.annotations.push(ann.clone());
            return Some(ann);
        }
        self.draft_points.push((lon, lat));
        None
    }

    pub fn finish_draft(&mut self, custom_name: Option<String>) -> Option<MapAnnotation> {
        let min_pts = match self.tool {
            DrawTool::Pin => 1,
            DrawTool::Route => 2,
            DrawTool::Geofence => 3,
        };
        if self.draft_points.len() < min_pts {
            return None;
        }
        let mut pts = std::mem::take(&mut self.draft_points);
        let idx = self.annotations.len() + 1;
        let (kind, color, geofence, default_name) = match self.tool {
            DrawTool::Pin => (AnnotationKind::Pin, "yellow", false, format!("PIN-{}", idx)),
            DrawTool::Route => (AnnotationKind::Route, "cyan", false, format!("ROTA-{}", idx)),
            DrawTool::Geofence => {
                if pts.first() != pts.last() {
                    if let Some(&first) = pts.first() {
                        pts.push(first);
                    }
                }
                (AnnotationKind::Polygon, "red", true, format!("GEOFENCE-{}", idx))
            }
        };
        let ann = MapAnnotation {
            id: format!("ANN-{}-{}", idx, Utc::now().timestamp() % 10000),
            name: custom_name
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(default_name),
            kind,
            points: pts,
            color: color.to_string(),
            geofence_alert: geofence,
            mil_only: true,
            created_at: Utc::now(),
        };
        self.annotations.push(ann.clone());
        Some(ann)
    }

    pub fn clear_last(&mut self) -> bool {
        if !self.draft_points.is_empty() {
            self.draft_points.pop();
            return true;
        }
        self.annotations.pop().is_some()
    }

    pub fn save_scene(&self) -> anyhow::Result<PathBuf> {
        let path = Self::default_scene_path();
        self.save_scene_to(&path)?;
        Ok(path)
    }

    pub fn save_scene_to(&self, path: &Path) -> anyhow::Result<()> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        let payload = serde_json::to_string_pretty(&self.annotations)?;
        fs::write(path, payload)?;
        Ok(())
    }

    pub fn load_scene(&mut self) -> bool {
        let path = Self::default_scene_path();
        self.load_scene_from(&path)
    }

    pub fn load_scene_from(&mut self, path: &Path) -> bool {
        let Ok(raw) = fs::read_to_string(path) else {
            return false;
        };
        let Ok(list) = serde_json::from_str::<Vec<MapAnnotation>>(&raw) else {
            return false;
        };
        self.annotations = list;
        true
    }

    /// RFC 7946 GeoJSON dışa aktarımı (QGIS / Google Earth / harici araç uyumlu)
    pub fn to_geojson_string(&self) -> String {
        let features: Vec<serde_json::Value> = self
            .annotations
            .iter()
            .filter(|a| !a.points.is_empty())
            .map(|a| {
                let geom = match a.kind {
                    AnnotationKind::Pin => serde_json::json!({
                        "type": "Point",
                        "coordinates": [a.points[0].0, a.points[0].1]
                    }),
                    AnnotationKind::Route => serde_json::json!({
                        "type": "LineString",
                        "coordinates": a.points.iter().map(|(lon, lat)| [*lon, *lat]).collect::<Vec<_>>()
                    }),
                    AnnotationKind::Polygon => {
                        let mut ring: Vec<[f64; 2]> =
                            a.points.iter().map(|(lon, lat)| [*lon, *lat]).collect();
                        if ring.first() != ring.last() {
                            if let Some(&f) = ring.first() {
                                ring.push(f);
                            }
                        }
                        serde_json::json!({
                            "type": "Polygon",
                            "coordinates": [ring]
                        })
                    }
                };
                serde_json::json!({
                    "type": "Feature",
                    "properties": {
                        "id": a.id,
                        "name": a.name,
                        "color": a.color,
                        "geofence_alert": a.geofence_alert,
                        "mil_only": a.mil_only,
                        "created_at": a.created_at.to_rfc3339()
                    },
                    "geometry": geom
                })
            })
            .collect();
        serde_json::to_string_pretty(&serde_json::json!({
            "type": "FeatureCollection",
            "features": features
        }))
        .unwrap_or_else(|_| "{\"type\":\"FeatureCollection\",\"features\":[]}".to_string())
    }

    /// Google Earth / ATAK uyumlu KML dışa aktarımı
    pub fn to_kml_string(&self) -> String {
        let mut out = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<kml xmlns=\"http://www.opengis.net/kml/2.2\">\n<Document>\n<name>Project Sentinel Tactical Scene</name>\n",
        );
        for a in &self.annotations {
            if a.points.is_empty() {
                continue;
            }
            let safe_name = a
                .name
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;");
            out.push_str(&format!("<Placemark><name>{}</name>", safe_name));
            match a.kind {
                AnnotationKind::Pin => {
                    out.push_str(&format!(
                        "<Point><coordinates>{:.5},{:.5},0</coordinates></Point>",
                        a.points[0].0, a.points[0].1
                    ));
                }
                AnnotationKind::Route => {
                    let coords: Vec<String> = a
                        .points
                        .iter()
                        .map(|(lon, lat)| format!("{:.5},{:.5},0", lon, lat))
                        .collect();
                    out.push_str(&format!(
                        "<LineString><coordinates>{}</coordinates></LineString>",
                        coords.join(" ")
                    ));
                }
                AnnotationKind::Polygon => {
                    let coords: Vec<String> = a
                        .points
                        .iter()
                        .map(|(lon, lat)| format!("{:.5},{:.5},0", lon, lat))
                        .collect();
                    out.push_str(&format!(
                        "<Polygon><outerBoundaryIs><LinearRing><coordinates>{}</coordinates></LinearRing></outerBoundaryIs></Polygon>",
                        coords.join(" ")
                    ));
                }
            }
            out.push_str("</Placemark>\n");
        }
        out.push_str("</Document>\n</kml>\n");
        out
    }

    pub fn export_geojson_and_kml(&self, dir: &Path) -> anyhow::Result<(PathBuf, PathBuf)> {
        fs::create_dir_all(dir)?;
        let ts = Utc::now().format("%Y%m%d_%H%M%S");
        let geo_path = dir.join(format!("sentinel_scene_{}.geojson", ts));
        let kml_path = dir.join(format!("sentinel_scene_{}.kml", ts));
        fs::write(&geo_path, self.to_geojson_string())?;
        fs::write(&kml_path, self.to_kml_string())?;
        Ok((geo_path, kml_path))
    }
}

/// Sentinel v3 (OSIRIS Save-an-Area AOI Export esinli):
/// Çizili poligon içindeki (veya poligon yoksa harita merkezinden 250 km yarıçap içindeki)
/// tüm canlı hedefleri (Uçak, Gemi, Termal Küme, Telegram OSINT, CCTV, Overpass POI) RFC 7946 GeoJSON olarak dışa aktarır.
pub fn export_aoi_geojson_with_targets(
    state: &crate::state::AppState,
    dir: &Path,
) -> anyhow::Result<(PathBuf, usize)> {
    fs::create_dir_all(dir)?;
    let active_poly: Option<&MapAnnotation> = state
        .whiteboard
        .annotations
        .iter()
        .rev()
        .find(|a| a.kind == AnnotationKind::Polygon && a.points.len() >= 3);

    let in_aoi = |lat: f64, lon: f64| -> bool {
        if !lat.is_finite() || !lon.is_finite() {
            return false;
        }
        if let Some(poly) = active_poly {
            point_in_polygon(lon, lat, &poly.points)
        } else {
            crate::geo::haversine_km(state.map_center_lat, state.map_center_lon, lat, lon) <= 250.0
        }
    };

    let mut features: Vec<serde_json::Value> = Vec::new();
    let mut entity_count = 0usize;

    if let Some(poly) = active_poly {
        let mut ring: Vec<[f64; 2]> = poly.points.iter().map(|(lo, la)| [*lo, *la]).collect();
        if ring.first() != ring.last() {
            if let Some(first) = ring.first().copied() {
                ring.push(first);
            }
        }
        features.push(serde_json::json!({
            "type": "Feature",
            "properties": { "layer": "AOI", "name": poly.name, "id": poly.id },
            "geometry": { "type": "Polygon", "coordinates": [ring] }
        }));
    }

    for t in state.air_targets.iter() {
        if in_aoi(t.geo.lat, t.geo.lon) {
            entity_count += 1;
            features.push(serde_json::json!({
                "type": "Feature",
                "properties": {
                    "layer": "AIR",
                    "id": t.id,
                    "callsign": t.callsign,
                    "is_military": t.is_military,
                    "alt_m": t.geo.alt_m,
                    "speed_kts": t.speed_kts
                },
                "geometry": { "type": "Point", "coordinates": [t.geo.lon, t.geo.lat] }
            }));
        }
    }
    for t in state.sea_targets.iter() {
        if in_aoi(t.geo.lat, t.geo.lon) {
            entity_count += 1;
            features.push(serde_json::json!({
                "type": "Feature",
                "properties": { "layer": "SEA", "id": t.id, "callsign": t.callsign, "is_military": t.is_military },
                "geometry": { "type": "Point", "coordinates": [t.geo.lon, t.geo.lat] }
            }));
        }
    }
    for tc in &state.thermal_clusters {
        if in_aoi(tc.lat, tc.lon) {
            entity_count += 1;
            features.push(serde_json::json!({
                "type": "Feature",
                "properties": { "layer": "THERMAL", "id": tc.id, "frp_mw": tc.total_frp_mw, "context": tc.context.label() },
                "geometry": { "type": "Point", "coordinates": [tc.lon, tc.lat] }
            }));
        }
    }
    for tg in state.telegram_posts.iter() {
        if let (Some(la), Some(lo)) = (tg.lat, tg.lon) {
            if in_aoi(la, lo) {
                entity_count += 1;
                features.push(serde_json::json!({
                    "type": "Feature",
                    "properties": { "layer": "TELEGRAM", "channel": tg.channel, "headline": tg.headline, "url": tg.url },
                    "geometry": { "type": "Point", "coordinates": [lo, la] }
                }));
            }
        }
    }
    for cam in &state.cctv_cameras {
        if in_aoi(cam.lat, cam.lon) {
            entity_count += 1;
            features.push(serde_json::json!({
                "type": "Feature",
                "properties": { "layer": "CCTV", "id": cam.id, "name": cam.name, "snapshot_url": cam.snapshot_url },
                "geometry": { "type": "Point", "coordinates": [cam.lon, cam.lat] }
            }));
        }
    }
    for poi in &state.tactical_pois {
        if in_aoi(poi.lat, poi.lon) {
            entity_count += 1;
            features.push(serde_json::json!({
                "type": "Feature",
                "properties": { "layer": "POI", "name": poi.name, "category": poi.category },
                "geometry": { "type": "Point", "coordinates": [poi.lon, poi.lat] }
            }));
        }
    }

    let ts = Utc::now().format("%Y%m%d_%H%M%S");
    let path = dir.join(format!("aoi_{}.geojson", ts));
    let payload = serde_json::json!({
        "type": "FeatureCollection",
        "properties": {
            "exported_at": Utc::now().to_rfc3339(),
            "entity_count": entity_count,
            "aoi_name": active_poly.map(|p| p.name.as_str()).unwrap_or("250km-Center-Radius")
        },
        "features": features
    });
    fs::write(&path, serde_json::to_string_pretty(&payload)?)?;
    Ok((path, entity_count))
}

/// Işın atma (ray-casting) algoritması ile (lon, lat) noktasının çokgen içinde olup olmadığını test eder.
pub fn point_in_polygon(lon: f64, lat: f64, polygon: &[(f64, f64)]) -> bool {
    if polygon.len() < 3 || !lon.is_finite() || !lat.is_finite() {
        return false;
    }
    let mut inside = false;
    let n = polygon.len();
    let mut j = n - 1;
    for i in 0..n {
        let (xi, yi) = polygon[i];
        let (xj, yj) = polygon[j];
        if !xi.is_finite() || !yi.is_finite() || !xj.is_finite() || !yj.is_finite() {
            j = i;
            continue;
        }
        // Tarih değiştirme çizgisi yakınında boylamı test noktasına göre normalize et
        let dxi = ((xi - lon + 540.0).rem_euclid(360.0)) - 180.0;
        let dxj = ((xj - lon + 540.0).rem_euclid(360.0)) - 180.0;
        let intersects = ((yi > lat) != (yj > lat))
            && (0.0 < (dxj - dxi) * (lat - yi) / ((yj - yi) + 1e-12) + dxi);
        if intersects {
            inside = !inside;
        }
        j = i;
    }
    inside
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_point_in_polygon_and_exports() {
        let mut wb = WhiteboardState {
            active: true,
            tool: DrawTool::Geofence,
            ..Default::default()
        };
        wb.add_draft_point(28.0, 40.0);
        wb.add_draft_point(30.0, 40.0);
        wb.add_draft_point(30.0, 42.0);
        wb.add_draft_point(28.0, 42.0);
        let ann = wb.finish_draft(Some("MARMARA-GF".to_string())).expect("polygon");
        assert!(ann.geofence_alert);
        assert!(point_in_polygon(29.0, 41.0, &ann.points));
        assert!(!point_in_polygon(32.0, 39.0, &ann.points));

        let gj = wb.to_geojson_string();
        assert!(gj.contains("\"Polygon\""));

        let mut st = crate::state::AppState::new(crate::config::AppConfig::default());
        st.whiteboard = wb.clone();
        st.cctv_cameras.push(crate::types::CctvCamera {
            id: "CAM-IST".into(),
            name: "Bosphorus Cam".into(),
            region: "TR".into(),
            source: "Test".into(),
            lat: 41.05,
            lon: 29.02,
            snapshot_url: "https://example.org/cam.jpg".into(),
        });
        let tmp = std::env::temp_dir().join(format!(
            "argus_aoi_test_{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(1)
        ));
        let (path, cnt) = export_aoi_geojson_with_targets(&st, &tmp).expect("aoi export");
        assert_eq!(cnt, 1);
        let raw = fs::read_to_string(&path).expect("read geojson");
        assert!(raw.contains("Bosphorus Cam"));
        let _ = fs::remove_dir_all(&tmp);
        assert!(gj.contains("MARMARA-GF"));
        let kml = wb.to_kml_string();
        assert!(kml.contains("<LinearRing>"));
    }
}
