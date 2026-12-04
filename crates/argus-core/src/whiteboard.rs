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
        assert!(gj.contains("MARMARA-GF"));
        let kml = wb.to_kml_string();
        assert!(kml.contains("<LinearRing>"));
    }
}
