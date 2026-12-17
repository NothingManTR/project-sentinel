use crate::icons::{draw_micro_dart, draw_mil2525_marker, Affiliation};
use crate::map::aircraft_icons::{
    classify_aircraft, classify_aircraft_fields, classify_vessel, classify_vessel_fields,
    draw_aircraft_2d, draw_vessel_2d,
};
use crate::map::projection::MapProjection;
use crate::map::weather_flow::WeatherFlowSystem;
use crate::map::TacticalFilters;
use crate::theme::GuiPalette;
use crate::widgets::{glass_frame, PhotoTextureCache};
use argus_core::forensics::{SpoofKind, TrailSample};
use argus_core::geo::{dest_point, haversine_km, initial_bearing_deg};
use argus_core::state::AppState;
use argus_core::tradecraft::{solar_position_utc, ChronolocationMatch};
use argus_core::types::Domain;
use argus_core::whiteboard::AnnotationKind;
use argus_runtime::straits_geo::{
    ADALAR_BUYUKADA, ADALAR_HEYBELI, BOGAZ_ANADOLU_VE_IZMIT, BOGAZ_AVRUPA_VE_HALIC,
    CANAKKALE_ANADOLU, CANAKKALE_AVRUPA, TACTICAL_CITIES,
};
use argus_runtime::world_vectors::{
    is_land_bitmap, NE_10M_REGIONAL_COASTS, NE_50M_BORDERS, NE_50M_COASTLINES, NE_50M_LAKES,
};
use chrono::{Datelike, NaiveDate, TimeZone, Timelike, Utc};
use eframe::egui::epaint::Vertex;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Mesh, Painter, Pos2, Rect, RichText, Shape,
    Stroke, Vec2,
};
use std::collections::VecDeque;

/// Çizim sırasındaki harita üstü dinamik bağlam (WeatherFlow, DVR geçmişi, Gölge Kronolokasyonu)
pub struct MapOverlayCtx<'a> {
    pub weather_flow: &'a WeatherFlowSystem,
    pub hover_lat_lon: Option<(f64, f64)>,
    pub dvr_selected_history: &'a [(f64, f64)],
    pub chrono_anchor: Option<(f64, f64)>,
    pub chrono_tip: Option<(f64, f64)>,
    pub chrono_date: NaiveDate,
    pub chrono_matches: &'a [ChronolocationMatch],
    pub chrono_selected_idx: usize,
}

/// Harita tıklamasıyla veya imleçle seçilebilecek canlı varlık adayları
#[derive(Debug, Clone)]
pub struct PickCandidate {
    pub pos: Pos2,
    pub id: String,
    pub is_air: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CartoLod {
    Macro,    // zoom < 3.2
    Regional, // 3.2 <= zoom < 6.8
    Tactical, // zoom >= 6.8
}

impl CartoLod {
    #[inline]
    fn from_zoom(zoom: f64) -> Self {
        if zoom < 3.2 {
            Self::Macro
        } else if zoom < 6.8 {
            Self::Regional
        } else {
            Self::Tactical
        }
    }
}

/// 68x20px ekran-uzayı doluluk ızgarası + tam dikdörtgen çakışma önleyici
struct OccupancyGrid {
    bounds: Rect,
    cell_w: f32,
    cell_h: f32,
    cols: usize,
    rows: usize,
    cells: Vec<bool>,
    placed: Vec<Rect>,
}

impl OccupancyGrid {
    fn new(bounds: Rect, cell_w: f32, cell_h: f32) -> Self {
        let cols = ((bounds.width() / cell_w).ceil() as usize).clamp(1, 128);
        let rows = ((bounds.height() / cell_h).ceil() as usize).clamp(1, 128);
        Self {
            bounds,
            cell_w,
            cell_h,
            cols,
            rows,
            cells: vec![false; cols * rows],
            placed: Vec::with_capacity(64),
        }
    }

    fn try_claim(&mut self, rect: Rect, force: bool) -> bool {
        let safe = self.bounds.shrink2(Vec2::new(6.0, 6.0));
        if !force && !safe.contains_rect(rect) {
            return false;
        }
        let c0 = (((rect.left() - self.bounds.left()) / self.cell_w).floor() as isize)
            .clamp(0, self.cols as isize - 1) as usize;
        let c1 = (((rect.right() - self.bounds.left()) / self.cell_w).floor() as isize)
            .clamp(0, self.cols as isize - 1) as usize;
        let r0 = (((rect.top() - self.bounds.top()) / self.cell_h).floor() as isize)
            .clamp(0, self.rows as isize - 1) as usize;
        let r1 = (((rect.bottom() - self.bounds.top()) / self.cell_h).floor() as isize)
            .clamp(0, self.rows as isize - 1) as usize;

        if !force {
            for r in r0..=r1 {
                for c in c0..=c1 {
                    if self.cells[r * self.cols + c] {
                        return false;
                    }
                }
            }
            if self.placed.iter().any(|p| p.intersects(rect)) {
                return false;
            }
        }

        for r in r0..=r1 {
            for c in c0..=c1 {
                self.cells[r * self.cols + c] = true;
            }
        }
        self.placed.push(rect);
        true
    }
}

struct MacroCellGrid {
    origin: Pos2,
    cell_px: f32,
    cols: usize,
    rows: usize,
    cells: Vec<bool>,
    count: usize,
    cap: usize,
}

impl MacroCellGrid {
    fn new(bounds: Rect, cell_px: f32, cap: usize) -> Self {
        let cols = ((bounds.width() / cell_px).ceil() as usize).clamp(1, 512);
        let rows = ((bounds.height() / cell_px).ceil() as usize).clamp(1, 512);
        Self {
            origin: bounds.min,
            cell_px,
            cols,
            rows,
            cells: vec![false; cols * rows],
            count: 0,
            cap,
        }
    }

    #[inline]
    fn try_claim(&mut self, pos: Pos2) -> bool {
        if self.count >= self.cap {
            return false;
        }
        let c = ((pos.x - self.origin.x) / self.cell_px).floor() as isize;
        let r = ((pos.y - self.origin.y) / self.cell_px).floor() as isize;
        if c < 0 || r < 0 || (c as usize) >= self.cols || (r as usize) >= self.rows {
            return false;
        }
        let idx = (r as usize) * self.cols + (c as usize);
        if self.cells[idx] {
            return false;
        }
        self.cells[idx] = true;
        self.count += 1;
        true
    }
}

/// Natural Earth 1:50m / 1:10m + LAND_BITMAP + Boğazlar + Şehirler + Graticule GPU Vektör Tabanı
pub fn draw_vector_basemap(
    painter: &Painter,
    proj: &MapProjection,
    p: &GuiPalette,
    subtle_overlay: bool,
) {
    let (min_lon, max_lon, min_lat, max_lat) = proj.visible_bounds();

    // 0. Çevrimdışı Dolgulu LAND_BITMAP Kara Maskesi (Run-Length Birleştirilmiş GPU Mesh)
    if !subtle_overlay {
        draw_land_bitmap_mesh(painter, proj, min_lon, max_lon, min_lat, max_lat, p);
    }

    // 1. Graticule (Enlem/Boylam ağı — ince 0.6px #142234)
    if !subtle_overlay {
        let grid_col = Color32::from_rgba_unmultiplied(20, 34, 52, 125);
        let step = if proj.zoom >= 8.0 {
            5.0
        } else if proj.zoom >= 3.0 {
            15.0
        } else {
            30.0
        };
        let mut lon = -180.0;
        while lon <= 180.0 {
            let a = proj.lat_lon_to_screen(82.0, lon);
            let b = proj.lat_lon_to_screen(-82.0, lon);
            if a.x >= proj.rect.left() - 2.0 && a.x <= proj.rect.right() + 2.0 {
                painter.line_segment([a, b], Stroke::new(0.6, grid_col));
            }
            lon += step;
        }
        let mut lat = -60.0;
        while lat <= 80.0 {
            let a = proj.lat_lon_to_screen(lat, -179.9);
            let b = proj.lat_lon_to_screen(lat, 179.9);
            if a.y >= proj.rect.top() - 2.0 && a.y <= proj.rect.bottom() + 2.0 {
                painter.line_segment([a, b], Stroke::new(0.6, grid_col));
            }
            lat += step;
        }
    }

    let coast_col = if subtle_overlay {
        Color32::from_rgba_unmultiplied(56, 189, 248, 70)
    } else {
        Color32::from_rgb(38, 75, 104)
    };
    let border_col = if subtle_overlay {
        Color32::from_rgba_unmultiplied(p.border_dim.r(), p.border_dim.g(), p.border_dim.b(), 55)
    } else {
        Color32::from_rgba_unmultiplied(30, 44, 62, 165)
    };
    let lake_col = Color32::from_rgba_unmultiplied(38, 75, 104, 110);

    let min_deg = (0.35 / proj.zoom as f32).clamp(0.005, 0.4);
    draw_ne_dataset(
        painter,
        proj,
        NE_50M_COASTLINES,
        min_lon,
        max_lon,
        min_lat,
        max_lat,
        min_deg,
        Stroke::new(if subtle_overlay { 0.85 } else { 1.15 }, coast_col),
    );
    draw_ne_dataset(
        painter,
        proj,
        NE_50M_BORDERS,
        min_lon,
        max_lon,
        min_lat,
        max_lat,
        min_deg,
        Stroke::new(0.8, border_col),
    );
    if !subtle_overlay {
        draw_ne_dataset(
            painter,
            proj,
            NE_50M_LAKES,
            min_lon,
            max_lon,
            min_lat,
            max_lat,
            min_deg,
            Stroke::new(0.8, lake_col),
        );
    }
    if proj.zoom >= 2.2 {
        draw_ne_dataset(
            painter,
            proj,
            NE_10M_REGIONAL_COASTS,
            min_lon,
            max_lon,
            min_lat,
            max_lat,
            min_deg * 0.5,
            Stroke::new(1.0, coast_col),
        );
    }
    // Boğazlar & Marmara ultra-yüksek detay segmentleri
    if proj.zoom >= 4.0 {
        for seg in [
            BOGAZ_AVRUPA_VE_HALIC,
            BOGAZ_ANADOLU_VE_IZMIT,
            CANAKKALE_AVRUPA,
            CANAKKALE_ANADOLU,
            ADALAR_BUYUKADA,
            ADALAR_HEYBELI,
        ] {
            let pts: Vec<Pos2> = seg
                .iter()
                .map(|&(lon, lat)| proj.lat_lon_to_screen(lat, lon))
                .collect();
            if pts.len() >= 2 {
                painter.add(Shape::line(pts, Stroke::new(1.2, p.cyan)));
            }
        }
    }

    // Taktik Şehirler (çakışan etiketleri ayıkla)
    if !subtle_overlay || proj.zoom >= 2.0 {
        let mut city_labels: Vec<Rect> = Vec::with_capacity(32);
        for &(name, lon, lat, min_z) in TACTICAL_CITIES {
            if proj.zoom < min_z {
                continue;
            }
            let pt = proj.lat_lon_to_screen(lat, lon);
            if !proj.rect.contains(pt) {
                continue;
            }
            painter.circle_filled(pt, 2.0, p.fg_muted);
            if try_place_label_2d(&mut city_labels, Pos2::new(pt.x + 4.0, pt.y - 14.0), name, 10.0) {
                painter.text(
                    Pos2::new(pt.x + 4.0, pt.y - 3.0),
                    Align2::LEFT_BOTTOM,
                    name,
                    FontId::proportional(10.0),
                    p.fg_muted,
                );
            }
        }
    }
}

fn draw_land_bitmap_mesh(
    painter: &Painter,
    proj: &MapProjection,
    min_lon: f64,
    max_lon: f64,
    min_lat: f64,
    max_lat: f64,
    p: &GuiPalette,
) {
    let cell_step = if proj.zoom < 1.5 {
        4usize
    } else if proj.zoom < 4.0 {
        2usize
    } else {
        1usize
    };
    let step_deg = 0.5 * (cell_step as f64);

    let full_lon = (max_lon - min_lon) >= 340.0 || max_lon < min_lon;
    let lon_start = if full_lon {
        -180.0
    } else {
        (min_lon - 2.0).max(-180.0)
    };
    let lon_end = if full_lon {
        180.0
    } else {
        (max_lon + 2.0).min(180.0)
    };
    let lat_start = min_lat.clamp(-84.0, 84.0);
    let lat_end = max_lat.clamp(-84.0, 84.0);
    if lat_end <= lat_start || lon_end <= lon_start {
        return;
    }

    let land_col = Color32::from_rgb(
        p.bg_surface.r().saturating_add(4),
        p.bg_surface.g().saturating_add(5),
        p.bg_surface.b().saturating_add(8),
    );

    let mut mesh = Mesh::default();
    let max_run_deg = 16.0;
    let mut lat = (lat_start / step_deg).floor() * step_deg;
    while lat < lat_end {
        let lat_hi = (lat + step_deg).min(84.5);
        let lat_mid = (lat + lat_hi) * 0.5;
        let mut lon = (lon_start / step_deg).floor() * step_deg;

        while lon < lon_end {
            let lon_mid = lon + step_deg * 0.5;
            if is_land_bitmap(lon_mid.clamp(-179.9, 179.9), lat_mid) {
                let run_start = lon;
                let mut run_end = (lon + step_deg).min(lon_end);
                while run_end < lon_end && (run_end - run_start) < max_run_deg {
                    let next_mid = run_end + step_deg * 0.5;
                    if is_land_bitmap(next_mid.clamp(-179.9, 179.9), lat_mid) {
                        run_end = (run_end + step_deg).min(lon_end);
                    } else {
                        break;
                    }
                }
                let tl = proj.lat_lon_to_screen(lat_hi, run_start);
                let br = proj.lat_lon_to_screen(lat, run_end);
                if br.x > tl.x && br.y > tl.y && (br.x - tl.x) < proj.rect.width() * 0.85 {
                    let r = Rect::from_min_max(tl, br);
                    if r.intersects(proj.rect) {
                        let base = mesh.vertices.len() as u32;
                        mesh.vertices.push(Vertex {
                            pos: r.left_top(),
                            uv: egui::epaint::WHITE_UV,
                            color: land_col,
                        });
                        mesh.vertices.push(Vertex {
                            pos: r.right_top(),
                            uv: egui::epaint::WHITE_UV,
                            color: land_col,
                        });
                        mesh.vertices.push(Vertex {
                            pos: r.right_bottom(),
                            uv: egui::epaint::WHITE_UV,
                            color: land_col,
                        });
                        mesh.vertices.push(Vertex {
                            pos: r.left_bottom(),
                            uv: egui::epaint::WHITE_UV,
                            color: land_col,
                        });
                        mesh.indices
                            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
                    }
                }
                lon = run_end;
            } else {
                lon += step_deg;
            }
        }
        lat += step_deg;
    }

    if !mesh.vertices.is_empty() {
        painter.add(Shape::mesh(mesh));
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn draw_ne_dataset(
    painter: &Painter,
    proj: &MapProjection,
    dataset: &[(f32, f32, f32, f32, &[(f32, f32)])],
    min_lon: f64,
    max_lon: f64,
    min_lat: f64,
    max_lat: f64,
    min_seg_deg: f32,
    stroke: Stroke,
) {
    let wrap_all = (max_lon - min_lon) >= 340.0 || max_lon < min_lon;
    let xmin_f = min_lon as f32 - 2.0;
    let xmax_f = max_lon as f32 + 2.0;
    let ymin_f = min_lat as f32 - 2.0;
    let ymax_f = max_lat as f32 + 2.0;

    for &(bx1, by1, bx2, by2, pts) in dataset {
        if !wrap_all && (bx2 < xmin_f || bx1 > xmax_f || by2 < ymin_f || by1 > ymax_f) {
            continue;
        }
        if pts.len() < 2 {
            continue;
        }
        let mut poly: Vec<Pos2> = Vec::with_capacity(pts.len().min(64));
        let mut prev_deg = pts[0];
        let mut prev_px = proj.lat_lon_to_screen(prev_deg.1 as f64, prev_deg.0 as f64);
        poly.push(prev_px);

        let last_idx = pts.len() - 1;
        for (i, &cur) in pts.iter().enumerate().skip(1) {
            if i != last_idx
                && (cur.0 - prev_deg.0).abs() < min_seg_deg
                && (cur.1 - prev_deg.1).abs() < min_seg_deg
            {
                continue;
            }
            let cur_px = proj.lat_lon_to_screen(cur.1 as f64, cur.0 as f64);
            // Antimeridyen atlama koruması
            if (cur_px.x - prev_px.x).abs() > proj.rect.width() * 0.45 {
                if poly.len() >= 2 {
                    painter.add(Shape::line(std::mem::take(&mut poly), stroke));
                } else {
                    poly.clear();
                }
            }
            poly.push(cur_px);
            prev_deg = cur;
            prev_px = cur_px;
        }
        if poly.len() >= 2 {
            painter.add(Shape::line(poly, stroke));
        }
    }
}

/// 21 Taktik GEOINT Katmanı + 3-Kademeli Kartografik LOD + MIL-STD-2525D + v5 Terör/DEM/CBRN/Forensics/Space + DVR
pub fn draw_tactical_layers(
    painter: &Painter,
    proj: &MapProjection,
    st: &AppState,
    filters: &TacticalFilters,
    overlay: &MapOverlayCtx<'_>,
    p: &GuiPalette,
) -> Vec<PickCandidate> {
    let layers = st.geoint_layers;
    let layer_on = |bit: u32| (layers & (1u32 << bit)) != 0;
    let lod = CartoLod::from_zoom(proj.zoom);
    let (vis_min_lon, vis_max_lon, vis_min_lat, vis_max_lat) = proj.visible_bounds();
    let check_lon_bounds = (vis_max_lon - vis_min_lon) < 335.0;
    let half_lon_span = (vis_max_lon - vis_min_lon) * 0.5 + 2.0;
    let mut picks = Vec::with_capacity(512);
    let mut placed_labels: Vec<Rect> = Vec::with_capacity(96);
    let mut callout_grid = OccupancyGrid::new(proj.rect, 68.0, 20.0);
    let now = Utc::now();

    // Bit 12: Gece / Gündüz Terminatörü
    if layer_on(12) {
        draw_solar_terminator(painter, proj);
    }

    // SENTINEL v5: NOAA D-RAP HF Blackout & Ovation Aurora Oval (2D)
    if filters.show_space_wx {
        draw_space_wx_2d(painter, proj, st);
    }

    // SENTINEL v5: Open-Meteo Wind (10m/250hPa) & Marine Currents Streamlines (60 FPS zero-alloc)
    if st.weather_flow_mode != 0 {
        overlay.weather_flow.draw_2d(painter, proj, st.weather_flow_mode);
    }

    // SENTINEL v5: STAC Sentinel-2 EO Scene Bbox Footprints
    if filters.show_stac_footprints && !st.stac_scenes.is_empty() {
        draw_stac_footprints_2d(painter, proj, st, overlay.hover_lat_lon, &mut placed_labels, p);
    }

    // SENTINEL v5: DEM 360° Viewshed Coverage Domes (Visible vs Mountain-Shadow Blind Sectors)
    if filters.show_viewshed_cbrn && !st.viewshed_sites.is_empty() {
        draw_viewshed_sites_2d(painter, proj, &st.viewshed_sites, &mut placed_labels, p);
    }

    // SENTINEL v5: CBRN Blast Rings, Downwind Gaussian Plume & Highlighted Affected POIs
    if filters.show_viewshed_cbrn && !st.cbrn_sims.is_empty() {
        draw_cbrn_sims_2d(painter, proj, &st.cbrn_sims, &mut placed_labels, p);
    }

    // SENTINEL v5: WSPR.live HF Propagation Arcs
    if filters.show_wspr_arcs && !st.wspr_spots.is_empty() {
        draw_wspr_arcs_2d(painter, proj, &st.wspr_spots, &mut placed_labels, p);
    }

    // Bit 8: Denizaltı Fiber Kabloları
    if layer_on(8) {
        let cbl_col = Color32::from_rgba_unmultiplied(p.cyan.r(), p.cyan.g(), p.cyan.b(), 85);
        for cable in &st.subsea_cables {
            for seg in &cable.lines {
                let mut pts: Vec<Pos2> = Vec::with_capacity(seg.len());
                let mut prev: Option<Pos2> = None;
                for &(lon, lat) in seg {
                    let pt = proj.lat_lon_to_screen(lat, lon);
                    if let Some(pr) = prev {
                        if (pt.x - pr.x).abs() > proj.rect.width() * 0.4 {
                            if pts.len() >= 2 {
                                painter.add(Shape::line(
                                    std::mem::take(&mut pts),
                                    Stroke::new(0.9, cbl_col),
                                ));
                            } else {
                                pts.clear();
                            }
                        }
                    }
                    pts.push(pt);
                    prev = Some(pt);
                }
                if pts.len() >= 2 {
                    painter.add(Shape::line(pts, Stroke::new(0.9, cbl_col)));
                }
            }
        }
    }

    // Bit 16: GNSS Bütünlük Izgarası (NIC/NACp)
    if layer_on(16) {
        for cell in &st.gnss_grid {
            let pt = proj.lat_lon_to_screen(cell.lat, cell.lon);
            if !proj.rect.contains(pt) {
                continue;
            }
            let r_px = proj.km_to_px(55.0, cell.lat).clamp(4.0, 28.0);
            let alpha = ((cell.degraded_pct / 100.0 * 110.0) as u8).clamp(24, 120);
            let col = Color32::from_rgba_unmultiplied(p.red.r(), p.red.g(), p.red.b(), alpha);
            painter.rect_filled(
                egui::Rect::from_center_size(pt, egui::Vec2::splat(r_px * 1.4)),
                2.0,
                col,
            );
        }
    }

    // Bit 9: GPS Jamming Bölgeleri
    if layer_on(9) {
        for &(lat, lon, radius_km, ref name) in &st.gps_jamming_zones {
            let pt = proj.lat_lon_to_screen(lat, lon);
            if !proj.rect.expand(80.0).contains(pt) {
                continue;
            }
            let r_px = proj.km_to_px(radius_km, lat).clamp(6.0, 90.0);
            painter.circle(
                pt,
                r_px,
                Color32::from_rgba_unmultiplied(p.red.r(), p.red.g(), p.red.b(), 24),
                Stroke::new(0.9, Color32::from_rgba_unmultiplied(p.red.r(), p.red.g(), p.red.b(), 170)),
            );
            if proj.zoom >= 3.2 {
                let txt = format!("JAM:{}", name);
                let lpos = Pos2::new(pt.x - (txt.len() as f32 * 2.8), pt.y - r_px - 14.0);
                if try_place_label_2d(&mut placed_labels, lpos, &txt, 9.0) {
                    painter.text(
                        Pos2::new(pt.x, pt.y - r_px - 2.0),
                        Align2::CENTER_BOTTOM,
                        txt,
                        FontId::monospace(9.0),
                        p.red,
                    );
                }
            }
        }
    }

    // Bit 11: Hava Sahası NOTAM/SIGMET & Deniz Uyarıları
    if layer_on(11) {
        let warn_fill = filters
            .show_notam_fill
            .then(|| Color32::from_rgba_unmultiplied(p.yellow.r(), p.yellow.g(), p.yellow.b(), 14));
        let warn_stroke = Stroke::new(
            1.1,
            Color32::from_rgba_unmultiplied(p.yellow.r(), p.yellow.g(), p.yellow.b(), 175),
        );
        let mut notam_labels = 0usize;
        for w in &st.airspace_warnings {
            if w.polygon.len() >= 3 {
                draw_geo_polygon_2d(painter, proj, &w.polygon, warn_fill, warn_stroke, true);
            } else {
                let pt = proj.lat_lon_to_screen(w.center_lat, w.center_lon);
                if proj.rect.expand(60.0).contains(pt) {
                    let r_px = proj.km_to_px(80.0, w.center_lat).clamp(6.0, 42.0);
                    painter.circle(
                        pt,
                        r_px,
                        warn_fill.unwrap_or(Color32::TRANSPARENT),
                        warn_stroke,
                    );
                }
            }
            if proj.zoom >= 4.5 && notam_labels < 10 {
                let pt = proj.lat_lon_to_screen(w.center_lat, w.center_lon);
                if proj.rect.contains(pt) {
                    let raw = if !w.fir_or_zone.trim().is_empty() {
                        w.fir_or_zone.trim()
                    } else {
                        w.kind.trim()
                    };
                    let short: String = raw.chars().take(18).collect();
                    let txt = format!("NOTAM {}", short);
                    let w_px = ((txt.chars().count() as f32) * 5.6 + 8.0).clamp(44.0, 128.0);
                    let lrect = Rect::from_center_size(pt, Vec2::new(w_px, 14.0));
                    if callout_grid.try_claim(lrect, false) {
                        notam_labels += 1;
                        painter.text(
                            pt,
                            Align2::CENTER_CENTER,
                            txt,
                            FontId::monospace(8.5),
                            Color32::from_rgba_unmultiplied(p.yellow.r(), p.yellow.g(), p.yellow.b(), 205),
                        );
                    }
                }
            }
        }
        for mw in &st.maritime_warnings {
            let pt = proj.lat_lon_to_screen(mw.center_lat, mw.center_lon);
            if proj.rect.contains(pt) {
                painter.circle_stroke(pt, 4.5, warn_stroke);
            }
        }
    }

    // Bit 13: Askeri Üsler, Cephe Hatları & Roket Fırlatmaları
    if layer_on(13) {
        let fl_fill = filters
            .show_notam_fill
            .then(|| Color32::from_rgba_unmultiplied(p.red.r(), p.red.g(), p.red.b(), 14));
        let fl_stroke = Stroke::new(
            1.1,
            Color32::from_rgba_unmultiplied(p.red.r(), p.red.g(), p.red.b(), 185),
        );
        for fz in &st.frontline_zones {
            if fz.polygon.len() >= 3 {
                draw_geo_polygon_2d(painter, proj, &fz.polygon, fl_fill, fl_stroke, true);
            }
        }
        let mut base_labels = 0usize;
        for base in &st.military_bases {
            let pt = proj.lat_lon_to_screen(base.lat, base.lon);
            if !proj.rect.contains(pt) {
                continue;
            }
            let sz = 3.2;
            painter.rect_stroke(
                egui::Rect::from_center_size(pt, egui::Vec2::splat(sz * 2.0)),
                1.0,
                Stroke::new(
                    1.0,
                    Color32::from_rgba_unmultiplied(p.yellow.r(), p.yellow.g(), p.yellow.b(), 190),
                ),
                egui::StrokeKind::Middle,
            );
            if proj.zoom >= 4.5 && base_labels < 12 {
                let short_name: String = base.name.chars().take(20).collect();
                let w_px = ((short_name.chars().count() as f32) * 5.6 + 8.0).clamp(40.0, 132.0);
                let lrect = Rect::from_min_size(Pos2::new(pt.x + 6.0, pt.y - 7.0), Vec2::new(w_px, 14.0));
                if callout_grid.try_claim(lrect, false) {
                    base_labels += 1;
                    painter.text(
                        Pos2::new(pt.x + 6.0, pt.y),
                        Align2::LEFT_CENTER,
                        short_name,
                        FontId::monospace(9.0),
                        p.yellow,
                    );
                }
            }
        }
    }

    // Bit 18: Kritik Altyapı & OSM Overpass POI
    if layer_on(18) {
        for site in &st.infra_sites {
            let pt = proj.lat_lon_to_screen(site.lat, site.lon);
            if !proj.rect.contains(pt) {
                continue;
            }
            painter.circle_filled(pt, 2.2, p.magenta);
        }
        for poi in &st.tactical_pois {
            let pt = proj.lat_lon_to_screen(poi.lat, poi.lon);
            if !proj.rect.contains(pt) {
                continue;
            }
            painter.circle_stroke(pt, 3.0, Stroke::new(1.0, p.cyan));
            if proj.zoom >= 6.8 {
                let lpos = Pos2::new(pt.x + 5.0, pt.y - 6.0);
                if try_place_label_2d(&mut placed_labels, lpos, &poi.name, 9.0) {
                    painter.text(
                        Pos2::new(pt.x + 5.0, pt.y),
                        Align2::LEFT_CENTER,
                        &poi.name,
                        FontId::monospace(9.0),
                        p.cyan,
                    );
                }
            }
        }
    }

    // Bit 17: Siklonlar & WFIGS Yangın Poligonları
    if layer_on(17) {
        for cyc in &st.cyclones {
            let pt = proj.lat_lon_to_screen(cyc.lat, cyc.lon);
            if proj.rect.contains(pt) {
                painter.circle_stroke(pt, 8.5, Stroke::new(1.3, p.magenta));
                let lpos = Pos2::new(pt.x + 10.0, pt.y - 6.0);
                if try_place_label_2d(&mut placed_labels, lpos, &cyc.name, 9.5) {
                    painter.text(
                        Pos2::new(pt.x + 10.0, pt.y),
                        Align2::LEFT_CENTER,
                        &cyc.name,
                        FontId::monospace(9.5),
                        p.magenta,
                    );
                }
            }
        }
        let fp_fill = filters
            .show_notam_fill
            .then(|| Color32::from_rgba_unmultiplied(240, 110, 40, 14));
        let fp_stroke = Stroke::new(1.0, Color32::from_rgb(240, 110, 40));
        for fp in &st.fire_perimeters {
            if fp.polygon.len() >= 3 {
                draw_geo_polygon_2d(painter, proj, &fp.polygon, fp_fill, fp_stroke, true);
            } else {
                let pt = proj.lat_lon_to_screen(fp.center_lat, fp.center_lon);
                if proj.rect.contains(pt) {
                    painter.circle_filled(pt, 3.5, Color32::from_rgb(240, 110, 40));
                }
            }
        }
    }

    // Bit 4: NASA FIRMS Termal Sıcak Noktalar & Eskalasyon Kümeleri
    if layer_on(4) {
        let fire_col = Color32::from_rgba_unmultiplied(245, 118, 42, 190);
        for f in st.firms_fires.iter() {
            let pt = proj.lat_lon_to_screen(f.lat, f.lon);
            if !proj.rect.contains(pt) {
                continue;
            }
            let r = (1.8 + ((f.brightness - 300.0).max(0.0) / 40.0).min(3.0)) as f32;
            painter.circle_filled(pt, r, fire_col);
        }
        for cl in &st.thermal_clusters {
            let pt = proj.lat_lon_to_screen(cl.lat, cl.lon);
            if proj.rect.contains(pt) {
                painter.circle_stroke(pt, 8.5, Stroke::new(1.3, p.red));
            }
        }
    }

    // Bit 3: Depremler (USGS/Kandilli/EMSC)
    if layer_on(3) {
        for eq in st.earthquakes.iter() {
            let pt = proj.lat_lon_to_screen(eq.lat, eq.lon);
            if !proj.rect.contains(pt) {
                continue;
            }
            let r = (2.6 + (eq.mag * 1.1).max(1.0)) as f32;
            let col = if eq.mag >= 5.0 { p.red } else { p.yellow };
            painter.circle_stroke(pt, r, Stroke::new(1.2, col));
            if (eq.mag >= 5.2 && proj.zoom >= 2.8) || proj.zoom >= 4.5 {
                let txt = format!("M{:.1}", eq.mag);
                let lpos = Pos2::new(pt.x + r + 2.0, pt.y - 6.0);
                if try_place_label_2d(&mut placed_labels, lpos, &txt, 9.0) {
                    painter.text(
                        Pos2::new(pt.x + r + 2.0, pt.y),
                        Align2::LEFT_CENTER,
                        txt,
                        FontId::monospace(9.0),
                        col,
                    );
                }
            }
        }
    }

    // Bit 5: Çatışmalar (GDELT / ACLED)
    if layer_on(5) {
        for ev in st.acled_events.iter() {
            let pt = proj.lat_lon_to_screen(ev.lat, ev.lon);
            if !proj.rect.contains(pt) {
                continue;
            }
            draw_diamond(painter, pt, 3.2, Color32::from_rgba_unmultiplied(p.red.r(), p.red.g(), p.red.b(), 190));
        }
    }

    // Bit 6: CBRN Radyasyon
    if layer_on(6) {
        for rad in st.radiation_measurements.iter() {
            let pt = proj.lat_lon_to_screen(rad.lat, rad.lon);
            if !proj.rect.contains(pt) {
                continue;
            }
            let col = if rad.value > 120.0 { p.red } else { p.green };
            painter.circle_filled(pt, 2.2, col);
        }
    }

    // Bit 7: KiwiSDR Alıcıları & [DF-FIX] Üçgenleme
    if layer_on(7) {
        for rx in &st.sdr_nodes {
            if let (Some(lat), Some(lon)) = (rx.lat, rx.lon) {
                let pt = proj.lat_lon_to_screen(lat, lon);
                if proj.rect.contains(pt) {
                    painter.circle_filled(pt, 2.0, Color32::from_rgba_unmultiplied(p.green.r(), p.green.g(), p.green.b(), 170));
                }
            }
        }
        for fix in &st.df_fixes {
            let pt = proj.lat_lon_to_screen(fix.est_lat, fix.est_lon);
            if !proj.rect.contains(pt) {
                continue;
            }
            let r_px = proj.km_to_px(fix.radius_km.max(40.0), fix.est_lat).clamp(6.0, 50.0);
            painter.circle_stroke(pt, r_px, Stroke::new(1.2, p.yellow));
            let txt = format!("[DF-FIX {:.0}kHz]", fix.frequency_khz);
            let lpos = Pos2::new(pt.x - (txt.len() as f32 * 2.8), pt.y - r_px - 14.0);
            if try_place_label_2d(&mut placed_labels, lpos, &txt, 9.5) {
                painter.text(
                    Pos2::new(pt.x, pt.y - r_px - 2.0),
                    Align2::CENTER_BOTTOM,
                    txt,
                    FontId::monospace(9.5),
                    p.yellow,
                );
            }
        }
    }

    // Bit 10: K-4 Füzyon Kümeleri
    if layer_on(10) {
        for fc in &st.fusion_clusters {
            let pt = proj.lat_lon_to_screen(fc.lat, fc.lon);
            if !proj.rect.contains(pt) {
                continue;
            }
            let r_px = proj.km_to_px(65.0, fc.lat).clamp(8.0, 48.0);
            painter.circle_stroke(pt, r_px, Stroke::new(1.4, p.red));
            let txt = format!("FUSION:{}", fc.domains.join("+"));
            let lpos = Pos2::new(pt.x - (txt.len() as f32 * 2.8), pt.y - r_px - 14.0);
            if try_place_label_2d(&mut placed_labels, lpos, &txt, 9.5) {
                painter.text(
                    Pos2::new(pt.x, pt.y - r_px - 2.0),
                    Align2::CENTER_BOTTOM,
                    txt,
                    FontId::monospace(9.5),
                    p.red,
                );
            }
        }
    }

    // Bit 14: Stratosferik Balonlar & APRS
    if layer_on(14) {
        for b in &st.strat_balloons {
            let pt = proj.lat_lon_to_screen(b.lat, b.lon);
            if proj.rect.contains(pt) {
                painter.circle_filled(pt, 2.6, p.magenta);
            }
        }
    }

    // Bit 15: Doğal Afetler (GDACS/EONET)
    if layer_on(15) {
        for ne in &st.natural_events {
            let pt = proj.lat_lon_to_screen(ne.lat, ne.lon);
            if proj.rect.contains(pt) {
                draw_diamond(painter, pt, 3.8, p.yellow);
            }
        }
    }

    // Açık Trafik CCTV Katmanı
    if st.show_cctv_layer {
        for cam in &st.cctv_cameras {
            let pt = proj.lat_lon_to_screen(cam.lat, cam.lon);
            if proj.rect.contains(pt) {
                painter.circle_filled(pt, 2.6, p.cyan);
            }
        }
    }

    // Bit 2: Uydular (CelesTrak SGP4)
    if layer_on(2) {
        let mut sat_labels = 0usize;
        for sat in &st.satellites {
            let pt = proj.lat_lon_to_screen(sat.lat, sat.lon);
            if !proj.rect.contains(pt) {
                continue;
            }
            let is_sel = st.selected_target_id.as_deref() == Some(sat.name.as_str());
            if is_sel && sat.ground_track.len() >= 2 {
                let mut pts = Vec::with_capacity(sat.ground_track.len());
                let mut prev: Option<Pos2> = None;
                for &(tlat, tlon) in &sat.ground_track {
                    let tp = proj.lat_lon_to_screen(tlat, tlon);
                    if let Some(pr) = prev {
                        if (tp.x - pr.x).abs() > proj.rect.width() * 0.4 {
                            if pts.len() >= 2 {
                                painter.add(Shape::line(
                                    std::mem::take(&mut pts),
                                    Stroke::new(1.1, Color32::from_rgba_unmultiplied(p.magenta.r(), p.magenta.g(), p.magenta.b(), 150)),
                                ));
                            } else {
                                pts.clear();
                            }
                        }
                    }
                    pts.push(tp);
                    prev = Some(tp);
                }
                if pts.len() >= 2 {
                    painter.add(Shape::line(
                        pts,
                        Stroke::new(1.1, Color32::from_rgba_unmultiplied(p.magenta.r(), p.magenta.g(), p.magenta.b(), 150)),
                    ));
                }
            }
            painter.circle_filled(pt, if is_sel { 4.0 } else { 2.5 }, p.magenta);
            if is_sel || (proj.zoom >= 2.4 && sat_labels < 12) {
                let lpos = Pos2::new(pt.x + 5.0, pt.y - 15.0);
                if is_sel || try_place_label_2d(&mut placed_labels, lpos, &sat.name, 9.0) {
                    sat_labels += 1;
                    painter.text(
                        Pos2::new(pt.x + 5.0, pt.y - 4.0),
                        Align2::LEFT_BOTTOM,
                        &sat.name,
                        FontId::monospace(9.0),
                        p.magenta,
                    );
                }
            }
        }
    }

    // Ortak Öncelikli Etiket Kuyruğu (Hava + Deniz)
    struct CalloutItem {
        priority: u8, // 4=selected, 3=emerg, 2=watch, 1=mil, 0=civ
        pt: Pos2,
        line1: String,
        line2: Option<String>,
        col: Color32,
        boxed: bool,
        force: bool,
    }
    let mut callouts: Vec<CalloutItem> = Vec::with_capacity(64);

    let dvr_snap = st.dvr.active_snapshot();

    // Bit 1: Deniz Hedefleri (AIS) — 3-Kademeli Kartografik LOD + DVR Playback
    if layer_on(1) {
        let civ_sea_dot = Color32::from_rgba_unmultiplied(16, 185, 129, 145);
        let civ_sea_vec = Color32::from_rgba_unmultiplied(16, 185, 129, 215);
        let (sea_cell_px, sea_cap) = match lod {
            CartoLod::Macro => (11.0, 220),
            CartoLod::Regional => (12.0, 260),
            CartoLod::Tactical => (7.0, 360),
        };
        let mut sea_density_grid = MacroCellGrid::new(proj.rect, sea_cell_px, sea_cap);
        let mut prio_sea = Vec::with_capacity(32);

        if let Some(snap) = dvr_snap {
            for tp in &snap.tracks {
                if tp.domain != Domain::Sea || !tp.lat.is_finite() || !tp.lon.is_finite() {
                    continue;
                }
                let raw_lat = tp.lat as f64;
                let raw_lon = tp.lon as f64;
                if raw_lat < vis_min_lat - 1.5 || raw_lat > vis_max_lat + 1.5 {
                    continue;
                }
                if check_lon_bounds {
                    let mut dlon = raw_lon - st.map_center_lon;
                    if dlon > 180.0 {
                        dlon -= 360.0;
                    } else if dlon < -180.0 {
                        dlon += 360.0;
                    }
                    if dlon.abs() > half_lon_span {
                        continue;
                    }
                }
                let is_watch = st.watchlist.contains(&tp.id);
                if filters.military_only && !tp.is_military {
                    continue;
                }
                if filters.watchlist_only && !is_watch {
                    continue;
                }
                let pt = proj.lat_lon_to_screen(raw_lat, raw_lon);
                if !proj.rect.contains(pt) {
                    continue;
                }
                let is_sel = st.selected_target_id.as_deref() == Some(tp.id.as_str());
                let is_prio = is_sel || is_watch || tp.is_military;
                let v_cls = classify_vessel_fields(&tp.callsign, "", "", "", "", tp.is_military);
                if (filters.vessel_class_mask & v_cls.bit()) == 0 {
                    continue;
                }
                if is_prio {
                    let col = if is_sel {
                        p.yellow
                    } else if tp.is_military {
                        p.red
                    } else {
                        p.yellow
                    };
                    draw_vessel_2d(
                        painter,
                        pt,
                        if is_sel { 9.5 } else { 7.5 },
                        Some(tp.hdg_deg as f64),
                        v_cls,
                        col,
                        is_sel,
                    );
                    if callouts.len() < 120 {
                        callouts.push(CalloutItem {
                            priority: if is_sel { 4 } else if is_watch { 2 } else { 1 },
                            pt,
                            line1: tp.callsign.clone(),
                            line2: None,
                            col,
                            boxed: is_sel,
                            force: is_sel,
                        });
                    }
                } else if sea_density_grid.try_claim(pt) {
                    match lod {
                        CartoLod::Macro => {
                            painter.circle_filled(pt, 2.0, civ_sea_dot);
                        }
                        CartoLod::Regional => draw_vessel_2d(
                            painter,
                            pt,
                            5.8,
                            Some(tp.hdg_deg as f64),
                            v_cls,
                            civ_sea_vec,
                            false,
                        ),
                        CartoLod::Tactical => draw_vessel_2d(
                            painter,
                            pt,
                            9.0,
                            Some(tp.hdg_deg as f64),
                            v_cls,
                            p.green,
                            false,
                        ),
                    }
                }
                if picks.len() < 2000 {
                    picks.push(PickCandidate {
                        pos: pt,
                        id: tp.id.clone(),
                        is_air: false,
                    });
                }
            }
        } else {
        for v in st.sea_targets.iter() {
            let raw_lat = v.geo.lat;
            if raw_lat < vis_min_lat - 1.5 || raw_lat > vis_max_lat + 1.5 {
                continue;
            }
            if check_lon_bounds {
                let mut dlon = v.geo.lon - st.map_center_lon;
                if dlon > 180.0 {
                    dlon -= 360.0;
                } else if dlon < -180.0 {
                    dlon += 360.0;
                }
                if dlon.abs() > half_lon_span {
                    continue;
                }
            }
            let is_watch = st.watchlist.contains(&v.id);
            if !filters.matches_sea(v, is_watch) {
                continue;
            }
            let (lat, lon) = v.extrapolated_pos(now);
            let pt = proj.lat_lon_to_screen(lat, lon);
            if !proj.rect.contains(pt) {
                continue;
            }
            let is_sel = st.selected_target_id.as_deref() == Some(v.id.as_str());
            let is_prio = is_sel || is_watch || v.is_military;

            let drawn = if is_prio {
                prio_sea.push((v, pt, is_sel, is_watch));
                true
            } else if sea_density_grid.try_claim(pt) {
                match lod {
                    CartoLod::Macro => {
                        painter.circle_filled(pt, 2.0, civ_sea_dot);
                    }
                    CartoLod::Regional => {
                        let v_cls = classify_vessel(v);
                        draw_vessel_2d(painter, pt, 5.8, v.heading_deg, v_cls, civ_sea_vec, false);
                        if callouts.len() < 96 {
                            callouts.push(CalloutItem {
                                priority: 0,
                                pt,
                                line1: v.callsign.clone(),
                                line2: None,
                                col: p.green,
                                boxed: false,
                                force: false,
                            });
                        }
                    }
                    CartoLod::Tactical => {
                        if let (Some(spd), Some(hdg)) = (v.speed_kts, v.heading_deg) {
                            if spd > 1.0 {
                                draw_velocity_vector(painter, pt, hdg, (spd as f32 / 1.4).clamp(6.0, 20.0), p.green);
                            }
                        }
                        let v_cls = classify_vessel(v);
                        draw_vessel_2d(painter, pt, 9.5, v.heading_deg, v_cls, p.green, false);
                        if callouts.len() < 160 {
                            let sub = format!(
                                "{:.1}kt · {:03.0}deg",
                                v.speed_kts.unwrap_or(0.0),
                                v.heading_deg.unwrap_or(0.0)
                            );
                            callouts.push(CalloutItem {
                                priority: 0,
                                pt,
                                line1: v.callsign.clone(),
                                line2: Some(sub),
                                col: p.green,
                                boxed: false,
                                force: false,
                            });
                        }
                    }
                }
                true
            } else {
                false
            };

            if drawn && picks.len() < 2000 {
                picks.push(PickCandidate {
                    pos: pt,
                    id: v.id.clone(),
                    is_air: false,
                });
            }
        }

        // Öncelikli Deniz Hedefleri üstte çizilir
        for (v, pt, is_sel, is_watch) in prio_sea {
            let col = if is_sel {
                p.yellow
            } else if v.is_military {
                p.red
            } else {
                p.yellow
            };
            let aff = if v.is_military {
                Affiliation::Hostile
            } else if is_watch {
                Affiliation::Unknown
            } else {
                Affiliation::Neutral
            };
            let fill = Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 40);

            if is_sel {
                let hr_px = proj.km_to_px(45.0, v.geo.lat).clamp(16.0, 90.0);
                painter.circle(
                    pt,
                    hr_px,
                    Color32::from_rgba_unmultiplied(p.yellow.r(), p.yellow.g(), p.yellow.b(), 12),
                    Stroke::new(1.0, Color32::from_rgba_unmultiplied(p.yellow.r(), p.yellow.g(), p.yellow.b(), 135)),
                );
            }

            let v_cls = classify_vessel(v);
            match lod {
                CartoLod::Macro => {
                    draw_vessel_2d(
                        painter,
                        pt,
                        if is_sel { 8.0 } else { 5.8 },
                        v.heading_deg,
                        v_cls,
                        col,
                        is_sel,
                    );
                }
                CartoLod::Regional => {
                    draw_mil2525_marker(
                        painter,
                        pt,
                        if is_sel { 9.0 } else { 8.0 },
                        aff,
                        v.heading_deg,
                        fill,
                        col,
                        is_sel,
                    );
                    draw_vessel_2d(
                        painter,
                        pt,
                        if is_sel { 7.2 } else { 5.6 },
                        v.heading_deg,
                        v_cls,
                        col,
                        is_sel,
                    );
                }
                CartoLod::Tactical => {
                    if let (Some(spd), Some(hdg)) = (v.speed_kts, v.heading_deg) {
                        if spd > 1.0 {
                            draw_velocity_vector(painter, pt, hdg, (spd as f32 / 1.4).clamp(7.0, 22.0), col);
                        }
                    }
                    draw_mil2525_marker(
                        painter,
                        pt,
                        if is_sel { 9.5 } else { 8.5 },
                        aff,
                        v.heading_deg,
                        fill,
                        col,
                        is_sel,
                    );
                    draw_vessel_2d(
                        painter,
                        pt,
                        if is_sel { 10.0 } else { 9.5 },
                        v.heading_deg,
                        v_cls,
                        col,
                        is_sel,
                    );
                }
            }

            let prio = if is_sel {
                4
            } else if is_watch {
                2
            } else {
                1
            };
            let line2 = if lod == CartoLod::Tactical {
                Some(format!(
                    "{:.1}kt · {:03.0}deg",
                    v.speed_kts.unwrap_or(0.0),
                    v.heading_deg.unwrap_or(0.0)
                ))
            } else {
                None
            };
            callouts.push(CalloutItem {
                priority: prio,
                pt,
                line1: v.callsign.clone(),
                line2,
                col,
                boxed: is_sel || lod == CartoLod::Tactical,
                force: is_sel,
            });
        }
        }

        for ds in &st.dark_ships {
            let pt = proj.lat_lon_to_screen(ds.dr_lat, ds.dr_lon);
            if proj.rect.contains(pt) {
                painter.circle_stroke(pt, 5.5, Stroke::new(1.3, p.red));
                let txt = format!("DARK:{}", ds.callsign);
                let lpos = Pos2::new(pt.x + 7.0, pt.y - 6.0);
                if try_place_label_2d(&mut placed_labels, lpos, &txt, 9.0) {
                    painter.text(
                        Pos2::new(pt.x + 7.0, pt.y),
                        Align2::LEFT_CENTER,
                        txt,
                        FontId::monospace(9.0),
                        p.red,
                    );
                }
            }
        }
    }

    // Bit 0: Hava Hedefleri (ADS-B) — 3-Kademeli Kartografik LOD + Forensics + DVR Playback
    if layer_on(0) {
        // SENTINEL v5: tar1090-style multi-color altitude/speed trails (zero per-segment heap alloc)
        if filters.show_forensics && dvr_snap.is_none() {
            draw_forensics_trails_2d(painter, proj, st);
        }

        // Seçili veya izlenen hedeflerin geçmiş izlerini çiz (fallback when forensics trail empty)
        if dvr_snap.is_none() {
            for (tid, trail) in &st.target_trails {
                if st.forensics.trails.get(tid).is_some_and(|b| b.samples.len() >= 2) {
                    continue;
                }
                let is_sel = st.selected_target_id.as_deref() == Some(tid.as_str());
                if !is_sel && !st.watchlist.contains(tid) && proj.zoom < 4.5 {
                    continue;
                }
                if trail.len() >= 2 {
                    let col = if is_sel {
                        p.yellow
                    } else {
                        Color32::from_rgba_unmultiplied(56, 189, 248, 100)
                    };
                    let width = if is_sel { 1.6 } else { 0.9 };
                    let mut prev_px: Option<Pos2> = None;
                    for &(lat, lon) in trail {
                        let px = proj.lat_lon_to_screen(lat, lon);
                        if let Some(pr) = prev_px {
                            if (px.x - pr.x).abs() < proj.rect.width() * 0.4 {
                                painter.line_segment([pr, px], Stroke::new(width, col));
                            }
                        }
                        prev_px = Some(px);
                    }
                }
            }
        }

        // DVR Track History path (selected target or show_track_history)
        if !overlay.dvr_selected_history.is_empty() {
            let hcol = Color32::from_rgba_unmultiplied(p.yellow.r(), p.yellow.g(), p.yellow.b(), 200);
            let mut prev_px: Option<Pos2> = None;
            for &(lon, lat) in overlay.dvr_selected_history {
                let px = proj.lat_lon_to_screen(lat, lon);
                if let Some(pr) = prev_px {
                    if (px.x - pr.x).abs() < proj.rect.width() * 0.4 {
                        painter.line_segment([pr, px], Stroke::new(2.0, hcol));
                    }
                }
                painter.circle_filled(px, 2.0, p.yellow);
                prev_px = Some(px);
            }
        } else if st.dvr.show_track_history && dvr_snap.is_some() {
            draw_dvr_multi_history_2d(painter, proj, st, p);
        }

        // Seçili hedefin uçuş planı büyük çember yayı
        if dvr_snap.is_none() {
            if let Some(ref sel_id) = st.selected_target_id {
                if let Some(a) = st.air_targets.iter().find(|t| &t.id == sel_id) {
                    let cs_key = a.callsign.trim().to_uppercase();
                    if let Some(sched) = st.flight_schedule_cache.get(&cs_key) {
                        if let (Some(olat), Some(olon), Some(dlat), Some(dlon)) = (
                            sched.origin_lat,
                            sched.origin_lon,
                            sched.dest_lat,
                            sched.dest_lon,
                        ) {
                            draw_great_circle_arc_2d(
                                painter,
                                proj,
                                olat,
                                olon,
                                dlat,
                                dlon,
                                Color32::from_rgba_unmultiplied(p.yellow.r(), p.yellow.g(), p.yellow.b(), 165),
                            );
                        }
                    }
                }
            }
        }

        let civ_air_dart = Color32::from_rgba_unmultiplied(56, 189, 248, 115);
        let civ_air_vec = Color32::from_rgba_unmultiplied(56, 189, 248, 215);
        let (air_cell_px, air_cap) = match lod {
            CartoLod::Macro => (11.0, 280),
            CartoLod::Regional => (14.0, 360),
            CartoLod::Tactical => (8.0, 450),
        };
        let mut air_density_grid = MacroCellGrid::new(proj.rect, air_cell_px, air_cap);
        let mut prio_air = Vec::with_capacity(64);

        if let Some(snap) = dvr_snap {
            for tp in &snap.tracks {
                if tp.domain != Domain::Air || !tp.lat.is_finite() || !tp.lon.is_finite() {
                    continue;
                }
                let raw_lat = tp.lat as f64;
                let raw_lon = tp.lon as f64;
                if raw_lat < vis_min_lat - 1.5 || raw_lat > vis_max_lat + 1.5 {
                    continue;
                }
                if check_lon_bounds {
                    let mut dlon = raw_lon - st.map_center_lon;
                    if dlon > 180.0 {
                        dlon -= 360.0;
                    } else if dlon < -180.0 {
                        dlon += 360.0;
                    }
                    if dlon.abs() > half_lon_span {
                        continue;
                    }
                }
                let is_watch = st.watchlist.contains(&tp.id);
                if filters.military_only && !tp.is_military {
                    continue;
                }
                if filters.emergency_only {
                    continue;
                }
                if filters.watchlist_only && !is_watch {
                    continue;
                }
                let pt = proj.lat_lon_to_screen(raw_lat, raw_lon);
                if !proj.rect.contains(pt) {
                    continue;
                }
                let a_cls = classify_aircraft_fields(
                    &tp.callsign,
                    "",
                    "",
                    "",
                    tp.is_military,
                    Some(tp.alt_m as f64),
                    Some(tp.spd_kts as f64),
                );
                if (filters.aircraft_class_mask & a_cls.bit()) == 0 {
                    continue;
                }
                let is_sel = st.selected_target_id.as_deref() == Some(tp.id.as_str());
                let is_prio = is_sel || is_watch || tp.is_military;
                if is_prio {
                    let col = if is_sel {
                        p.yellow
                    } else if tp.is_military {
                        p.red
                    } else {
                        p.yellow
                    };
                    draw_aircraft_2d(
                        painter,
                        pt,
                        if is_sel { 10.5 } else { 8.5 },
                        Some(tp.hdg_deg as f64),
                        a_cls,
                        col,
                        is_sel,
                    );
                    if callouts.len() < 160 {
                        callouts.push(CalloutItem {
                            priority: if is_sel { 4 } else if is_watch { 2 } else { 1 },
                            pt,
                            line1: tp.callsign.clone(),
                            line2: if lod == CartoLod::Tactical {
                                Some(format_air_subline(Some(tp.alt_m as f64), Some(tp.spd_kts as f64)))
                            } else {
                                None
                            },
                            col,
                            boxed: is_sel || is_watch,
                            force: is_sel,
                        });
                    }
                } else if air_density_grid.try_claim(pt) {
                    match lod {
                        CartoLod::Macro => draw_micro_dart(
                            painter,
                            pt,
                            1.7,
                            Some(tp.hdg_deg as f64),
                            civ_air_dart,
                        ),
                        CartoLod::Regional => draw_aircraft_2d(
                            painter,
                            pt,
                            6.4,
                            Some(tp.hdg_deg as f64),
                            a_cls,
                            civ_air_vec,
                            false,
                        ),
                        CartoLod::Tactical => draw_aircraft_2d(
                            painter,
                            pt,
                            9.8,
                            Some(tp.hdg_deg as f64),
                            a_cls,
                            p.cyan,
                            false,
                        ),
                    }
                }
                if picks.len() < 4000 {
                    picks.push(PickCandidate {
                        pos: pt,
                        id: tp.id.clone(),
                        is_air: true,
                    });
                }
            }
        } else {
        for a in st.air_targets.iter() {
            let raw_lat = a.geo.lat;
            if raw_lat < vis_min_lat - 1.5 || raw_lat > vis_max_lat + 1.5 {
                continue;
            }
            if check_lon_bounds {
                let mut dlon = a.geo.lon - st.map_center_lon;
                if dlon > 180.0 {
                    dlon -= 360.0;
                } else if dlon < -180.0 {
                    dlon += 360.0;
                }
                if dlon.abs() > half_lon_span {
                    continue;
                }
            }
            let is_watch = st.watchlist.contains(&a.id);
            if !filters.matches_air(a, is_watch) {
                continue;
            }
            let (lat, lon) = a.extrapolated_pos(now);
            let pt = proj.lat_lon_to_screen(lat, lon);
            if !proj.rect.contains(pt) {
                continue;
            }
            let is_sel = st.selected_target_id.as_deref() == Some(a.id.as_str());
            let is_emerg = matches!(a.squawk.as_deref(), Some("7500" | "7600" | "7700"));
            let is_prio = is_sel || is_emerg || is_watch || a.is_military;

            let drawn = if is_prio {
                prio_air.push((a, pt, is_sel, is_emerg, is_watch));
                true
            } else if air_density_grid.try_claim(pt) {
                match lod {
                    CartoLod::Macro => {
                        draw_micro_dart(painter, pt, 1.7, a.heading_deg, civ_air_dart);
                    }
                    CartoLod::Regional => {
                        let a_cls = classify_aircraft(a);
                        draw_aircraft_2d(painter, pt, 6.4, a.heading_deg, a_cls, civ_air_vec, false);
                        if callouts.len() < 120 {
                            callouts.push(CalloutItem {
                                priority: 0,
                                pt,
                                line1: a.callsign.clone(),
                                line2: None,
                                col: p.cyan,
                                boxed: false,
                                force: false,
                            });
                        }
                    }
                    CartoLod::Tactical => {
                        if let (Some(spd), Some(hdg)) = (a.speed_kts, a.heading_deg) {
                            if spd > 15.0 {
                                draw_velocity_vector(painter, pt, hdg, (spd as f32 / 26.0).clamp(7.0, 26.0), p.cyan);
                            }
                        }
                        let a_cls = classify_aircraft(a);
                        draw_aircraft_2d(painter, pt, 9.8, a.heading_deg, a_cls, p.cyan, false);
                        if callouts.len() < 200 {
                            callouts.push(CalloutItem {
                                priority: 0,
                                pt,
                                line1: a.callsign.clone(),
                                line2: Some(format_air_subline(a.geo.alt_m, a.speed_kts)),
                                col: p.cyan,
                                boxed: false,
                                force: false,
                            });
                        }
                    }
                }
                true
            } else {
                false
            };

            if drawn && picks.len() < 4000 {
                picks.push(PickCandidate {
                    pos: pt,
                    id: a.id.clone(),
                    is_air: true,
                });
            }
        }

        // Öncelikli Hava Hedefleri (Askeri / Acil / İzlenen / Seçili) üstte çizilir
        for (a, pt, is_sel, is_emerg, is_watch) in prio_air {
            let col = if is_sel {
                p.yellow
            } else if is_emerg || a.is_military {
                p.red
            } else {
                p.yellow
            };
            let aff = if is_emerg || a.is_military {
                Affiliation::Hostile
            } else if is_watch {
                Affiliation::Unknown
            } else {
                Affiliation::Friendly
            };
            let fill = Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 38);

            if is_sel {
                let horizon_km = a
                    .geo
                    .alt_m
                    .filter(|v| v.is_finite())
                    .map(|alt| (3.57_f64 * alt.max(100.0_f64).sqrt() * 1.15_f64).clamp(45.0_f64, 420.0_f64))
                    .unwrap_or(180.0_f64);
                let hr_px = proj.km_to_px(horizon_km, a.geo.lat).clamp(20.0, 175.0);
                painter.circle(
                    pt,
                    hr_px,
                    Color32::from_rgba_unmultiplied(p.yellow.r(), p.yellow.g(), p.yellow.b(), 12),
                    Stroke::new(1.0, Color32::from_rgba_unmultiplied(p.yellow.r(), p.yellow.g(), p.yellow.b(), 140)),
                );
                painter.text(
                    Pos2::new(pt.x, pt.y - hr_px - 2.0),
                    Align2::CENTER_BOTTOM,
                    format!("RDR HORIZON {:.0}km", horizon_km),
                    FontId::monospace(9.0),
                    p.yellow,
                );
            }

            let a_cls = classify_aircraft(a);
            match lod {
                CartoLod::Macro => {
                    draw_aircraft_2d(
                        painter,
                        pt,
                        if is_sel { 8.5 } else { 6.0 },
                        a.heading_deg,
                        a_cls,
                        col,
                        is_sel,
                    );
                }
                CartoLod::Regional => {
                    draw_mil2525_marker(
                        painter,
                        pt,
                        if is_sel { 9.5 } else { 8.0 },
                        aff,
                        a.heading_deg,
                        fill,
                        col,
                        is_sel,
                    );
                    draw_aircraft_2d(
                        painter,
                        pt,
                        if is_sel { 8.0 } else { 6.2 },
                        a.heading_deg,
                        a_cls,
                        col,
                        is_sel,
                    );
                }
                CartoLod::Tactical => {
                    if let (Some(spd), Some(hdg)) = (a.speed_kts, a.heading_deg) {
                        if spd > 15.0 {
                            draw_velocity_vector(painter, pt, hdg, (spd as f32 / 26.0).clamp(7.0, 28.0), col);
                        }
                    }
                    draw_mil2525_marker(
                        painter,
                        pt,
                        if is_sel { 10.0 } else { 8.5 },
                        aff,
                        a.heading_deg,
                        fill,
                        col,
                        is_sel,
                    );
                    draw_aircraft_2d(
                        painter,
                        pt,
                        if is_sel { 10.8 } else { 9.8 },
                        a.heading_deg,
                        a_cls,
                        col,
                        is_sel,
                    );
                }
            }

            let prio = if is_sel {
                4
            } else if is_emerg {
                3
            } else if is_watch {
                2
            } else {
                1
            };
            let line2 = if lod == CartoLod::Tactical {
                Some(format_air_subline(a.geo.alt_m, a.speed_kts))
            } else {
                None
            };
            callouts.push(CalloutItem {
                priority: prio,
                pt,
                line1: a.callsign.clone(),
                line2,
                col,
                boxed: is_sel || is_emerg || is_watch || lod == CartoLod::Tactical,
                force: is_sel,
            });

            // SENTINEL v5: ISR / Tanker Racetrack / Orbit badge
            if filters.show_forensics {
                let is_orbit = st
                    .track_anomalies
                    .get(&a.id)
                    .is_some_and(|tag| tag.contains("ORBIT"))
                    || st
                        .forensics
                        .trails
                        .get(&a.id)
                        .is_some_and(|b| is_trail_orbit_pattern(&b.samples));
                if is_orbit {
                    draw_orbit_badge_2d(painter, pt, p);
                }
            }
        }
        }
    }

    // SENTINEL v5: Aviation/Maritime Forensics (GPS SPOOF vs Jamming, STS Transfer, DarkDriftCone)
    if filters.show_forensics {
        draw_forensics_incidents_2d(painter, proj, st, &mut placed_labels, p);
    }

    // SENTINEL v5: abuse.ch FeodoTracker Botnet C2 Threat Markers
    if filters.show_feodo_c2 && !st.feodo_c2s.is_empty() {
        draw_feodo_c2_2d(painter, proj, st, &mut placed_labels, p);
    }

    // SENTINEL v5: Interactive Shadow Chronolocation (24h solar fan, shadow ray, ±3m pass matches)
    if st.chrono_map_tool.enabled {
        draw_shadow_chrono_2d(painter, proj, st, overlay, p);
    }

    // Çakışma Engelleyici 3-Kademeli Etiket Yerleştirme (68x20px OccupancyGrid)
    if !callouts.is_empty() {
        callouts.sort_by_key(|c| std::cmp::Reverse(c.priority));
        let max_callouts = match lod {
            CartoLod::Macro => 10usize,
            CartoLod::Regional => 24usize,
            CartoLod::Tactical => 48usize,
        };
        let mut drawn_count = 0usize;
        for c in callouts {
            if !c.force && drawn_count >= max_callouts {
                break;
            }
            if c.line1.trim().is_empty() {
                continue;
            }
            if let Some(ref l2) = c.line2 {
                let w = ((c.line1.len().max(l2.len()) as f32) * 5.8 + 10.0).clamp(52.0, 132.0);
                let blk_rect = Rect::from_min_size(Pos2::new(c.pt.x + 10.0, c.pt.y - 11.0), Vec2::new(w, 24.0));
                if callout_grid.try_claim(blk_rect, c.force) {
                    drawn_count += 1;
                    draw_two_line_datablock(painter, c.pt, &c.line1, l2, c.col, p, c.boxed);
                }
            } else {
                let w = ((c.line1.chars().count() as f32) * 5.8 + 10.0).clamp(42.0, 96.0);
                let tag_rect = Rect::from_min_size(Pos2::new(c.pt.x + 8.0, c.pt.y - 9.0), Vec2::new(w, 18.0));
                if callout_grid.try_claim(tag_rect, c.force) {
                    drawn_count += 1;
                    draw_single_line_callout(painter, c.pt, &c.line1, c.col, p, c.boxed);
                }
            }
        }
    }

    // Bit 19: Taktik Çizim Tahtası (Whiteboard: Pin / Rota / Geofence)
    if layer_on(19) {
        for ann in &st.whiteboard.annotations {
            if ann.points.is_empty() {
                continue;
            }
            let pts: Vec<Pos2> = ann
                .points
                .iter()
                .map(|&(lon, lat)| proj.lat_lon_to_screen(lat, lon))
                .collect();
            match ann.kind {
                AnnotationKind::Pin => {
                    let pt = pts[0];
                    painter.circle_filled(pt, 4.5, p.yellow);
                    painter.text(
                        Pos2::new(pt.x + 6.0, pt.y - 4.0),
                        Align2::LEFT_BOTTOM,
                        &ann.name,
                        FontId::monospace(10.0),
                        p.yellow,
                    );
                }
                AnnotationKind::Route => {
                    if pts.len() >= 2 {
                        painter.add(Shape::line(pts.clone(), Stroke::new(1.8, p.cyan)));
                    }
                    for pt in &pts {
                        painter.circle_filled(*pt, 3.0, p.cyan);
                    }
                }
                AnnotationKind::Polygon => {
                    if ann.points.len() >= 3 {
                        draw_geo_polygon_2d(
                            painter,
                            proj,
                            &ann.points,
                            Some(Color32::from_rgba_unmultiplied(p.yellow.r(), p.yellow.g(), p.yellow.b(), 28)),
                            Stroke::new(1.6, p.yellow),
                            false,
                        );
                    } else if pts.len() == 2 {
                        painter.add(Shape::line(pts.clone(), Stroke::new(1.6, p.yellow)));
                    }
                    if let Some(&first) = pts.first() {
                        painter.text(
                            Pos2::new(first.x + 5.0, first.y - 4.0),
                            Align2::LEFT_BOTTOM,
                            format!("GF:{}", ann.name),
                            FontId::monospace(10.0),
                            p.yellow,
                        );
                    }
                }
            }
        }
        if !st.whiteboard.draft_points.is_empty() {
            let dpts: Vec<Pos2> = st
                .whiteboard
                .draft_points
                .iter()
                .map(|&(lon, lat)| proj.lat_lon_to_screen(lat, lon))
                .collect();
            if dpts.len() >= 2 {
                painter.add(Shape::line(dpts.clone(), Stroke::new(1.8, p.green)));
            }
            for pt in dpts {
                painter.circle_filled(pt, 3.5, p.green);
            }
        }
    }

    // Yakın Temaslar Radar Halkası (`Y`)
    if let Some(radius_km) = st.nearby_radius_km {
        let center_pt = proj.lat_lon_to_screen(st.map_center_lat, st.map_center_lon);
        let r_px = proj.km_to_px(radius_km, st.map_center_lat).clamp(12.0, 420.0);
        painter.circle(
            center_pt,
            r_px,
            Color32::from_rgba_unmultiplied(p.green.r(), p.green.g(), p.green.b(), 18),
            Stroke::new(1.5, p.green),
        );
        painter.text(
            Pos2::new(center_pt.x, center_pt.y - r_px - 3.0),
            Align2::CENTER_BOTTOM,
            format!("RADAR RING {:.0} km ({} temas)", radius_km, st.nearby_contacts_cache.len()),
            FontId::monospace(10.5),
            p.green,
        );
    }

    // Taktik Cetvel (`TacticalRuler`)
    if let Some(ref ruler) = st.tactical_ruler {
        let (slat, slon, _) = &ruler.pin_a;
        let (elat, elon) = ruler
            .pin_b
            .as_ref()
            .map(|(la, lo, _)| (*la, *lo))
            .or(overlay.hover_lat_lon)
            .unwrap_or((st.map_center_lat, st.map_center_lon));
        let a = proj.lat_lon_to_screen(*slat, *slon);
        let b = proj.lat_lon_to_screen(elat, elon);
        painter.line_segment([a, b], Stroke::new(1.6, p.yellow));
        painter.circle_filled(a, 4.0, p.yellow);
        if ruler.pin_b.is_some() {
            painter.circle_filled(b, 4.0, p.cyan);
        }
        let dist_km = haversine_km(*slat, *slon, elat, elon);
        let mid = Pos2::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5);
        painter.text(
            mid,
            Align2::CENTER_BOTTOM,
            format!("{:.1} km / {:.1} NM", dist_km, dist_km / 1.852),
            FontId::monospace(10.5),
            p.yellow,
        );
    }

    // Gözlem İstasyonu İmleci
    let st_pt = proj.lat_lon_to_screen(st.station_lat, st.station_lon);
    if proj.rect.contains(st_pt) {
        painter.circle_stroke(st_pt, 5.0, Stroke::new(1.3, p.green));
        painter.line_segment(
            [Pos2::new(st_pt.x - 7.0, st_pt.y), Pos2::new(st_pt.x + 7.0, st_pt.y)],
            Stroke::new(1.0, p.green),
        );
        painter.line_segment(
            [Pos2::new(st_pt.x, st_pt.y - 7.0), Pos2::new(st_pt.x, st_pt.y + 7.0)],
            Stroke::new(1.0, p.green),
        );
    }

    picks
}

/// İmleç altındaki hava/deniz hedefi için cam efektli yüzen taktik bilgi + uçak fotoğrafı kartı
#[allow(clippy::too_many_arguments)]
pub fn render_target_hover_card(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    map_rect: Rect,
    hover_pos: Pos2,
    cand: &PickCandidate,
    st: &AppState,
    photos: &mut PhotoTextureCache,
    p: &GuiPalette,
) {
    let dvr_fallback = if cand.is_air {
        st.air_targets.iter().find(|t| t.id == cand.id).cloned()
    } else {
        st.sea_targets.iter().find(|t| t.id == cand.id).cloned()
    }
    .or_else(|| {
        let snap = st.dvr.active_snapshot()?;
        let tp = snap.tracks.iter().find(|tp| tp.id == cand.id)?;
        Some(argus_core::types::TargetTrack {
            id: tp.id.clone(),
            callsign: tp.callsign.clone(),
            domain: tp.domain,
            geo: argus_core::types::GeoPoint::new(
                tp.lat as f64,
                tp.lon as f64,
                Some(tp.alt_m as f64),
            ),
            alt_geom: None,
            speed_kts: Some(tp.spd_kts as f64),
            heading_deg: Some(tp.hdg_deg as f64),
            vertical_rate_fpm: None,
            squawk: None,
            is_military: tp.is_military,
            operator_country: None,
            operator_branch: None,
            airframe_or_vessel_class: None,
            origin: Some(format!("DVR -{}m", st.dvr.replay_offset_mins)),
            destination: Some(snap.timestamp.format("%H:%MZ").to_string()),
            vessel_type: None,
            info: String::new(),
            last_seen: snap.timestamp,
        })
    });
    let Some(ref t) = dvr_fallback else {
        return;
    };

    let key_lower = cand.id.to_lowercase();
    if photos.get(&key_lower).is_none() {
        if let Some(entry) = st.aircraft_photo_cache.get(&key_lower) {
            if let Some(ref bytes) = entry.image_bytes {
                let _ = photos.get_or_decode(ctx, &key_lower, bytes);
            }
        }
    }
    let tex_id_size = photos
        .get(&key_lower)
        .map(|tex| (tex.id(), tex.resolution_vec2()));

    let card_w = 248.0_f32;
    let card_h = if tex_id_size.is_some() { 205.0 } else { 104.0 };
    let mut cx = hover_pos.x + 16.0;
    let mut cy = hover_pos.y + 16.0;
    if cx + card_w > map_rect.right() - 10.0 {
        cx = (hover_pos.x - card_w - 14.0).max(map_rect.left() + 8.0);
    }
    if cy + card_h > map_rect.bottom() - 36.0 {
        cy = (hover_pos.y - card_h - 14.0).max(map_rect.top() + 44.0);
    }
    let card_rect = Rect::from_min_size(Pos2::new(cx, cy), Vec2::new(card_w, card_h));

    let is_emerg = matches!(t.squawk.as_deref(), Some("7500" | "7600" | "7700"));
    let accent = if is_emerg || t.is_military {
        p.red
    } else if cand.is_air {
        p.cyan
    } else {
        p.green
    };

    ui.scope_builder(egui::UiBuilder::new().max_rect(card_rect), |ui| {
        glass_frame(p, 236).show(ui, |ui| {
            ui.set_width(card_w - 18.0);
            if let Some((tid, tsz)) = tex_id_size {
                let img_w = (card_w - 20.0).max(120.0);
                let aspect = (tsz.y / tsz.x.max(1.0)).clamp(0.45, 0.72);
                let img_h = (img_w * aspect).min(106.0);
                ui.add(
                    egui::Image::new(egui::load::SizedTexture::new(tid, Vec2::new(img_w, img_h)))
                        .corner_radius(CornerRadius::same(4)),
                );
                ui.add_space(4.0);
            }

            ui.horizontal(|ui| {
                let (sym_rect, _) = ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
                if cand.is_air {
                    draw_aircraft_2d(
                        ui.painter(),
                        sym_rect.center(),
                        7.0,
                        t.heading_deg,
                        classify_aircraft(t),
                        accent,
                        false,
                    );
                } else {
                    draw_vessel_2d(
                        ui.painter(),
                        sym_rect.center(),
                        7.0,
                        t.heading_deg,
                        classify_vessel(t),
                        accent,
                        false,
                    );
                }
                ui.label(RichText::new(&t.callsign).strong().size(13.5).color(accent));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(t.id.to_uppercase())
                            .monospace()
                            .size(10.5)
                            .color(p.fg_muted),
                    );
                });
            });

            let class_lbl = if cand.is_air {
                let c = classify_aircraft(t);
                argus_core::i18n::t(c.label_tr(), c.label_en())
            } else {
                let c = classify_vessel(t);
                argus_core::i18n::t(c.label_tr(), c.label_en())
            };
            let raw_type = t
                .airframe_or_vessel_class
                .as_deref()
                .or(t.vessel_type.as_deref())
                .unwrap_or(class_lbl);
            let country = t.operator_country.as_deref().unwrap_or("--");
            ui.label(
                RichText::new(format!("{} · {}  |  {}", class_lbl, raw_type, country))
                    .size(11.0)
                    .color(p.fg_secondary),
            );

            let alt_txt = t
                .geo
                .alt_m
                .filter(|v| v.is_finite())
                .map(|m| format!("{:.0} ft ({:.0} m)", m * 3.28084, m))
                .unwrap_or_else(|| "--".to_string());
            let spd_txt = t
                .speed_kts
                .filter(|v| v.is_finite())
                .map(|s| format!("{:.0} kt", s))
                .unwrap_or_else(|| "--".to_string());
            let hdg_txt = t
                .heading_deg
                .filter(|v| v.is_finite())
                .map(|h| format!("{:03.0} deg", h))
                .unwrap_or_else(|| "--".to_string());

            ui.label(
                RichText::new(format!("ALT {}  |  {}  |  {}", alt_txt, spd_txt, hdg_txt))
                    .monospace()
                    .size(10.5)
                    .color(p.fg_primary),
            );

            ui.horizontal(|ui| {
                if let Some(ref sq) = t.squawk {
                    let sq_col = if is_emerg { p.red } else { p.yellow };
                    ui.label(
                        RichText::new(format!("SQK {}", sq))
                            .monospace()
                            .strong()
                            .size(10.5)
                            .color(sq_col),
                    );
                }
                if t.origin.is_some() || t.destination.is_some() {
                    ui.label(
                        RichText::new(format!(
                            "{} -> {}",
                            t.origin.as_deref().unwrap_or("?"),
                            t.destination.as_deref().unwrap_or("?")
                        ))
                        .monospace()
                        .size(10.5)
                        .color(p.cyan),
                    );
                }
            });
        });
    });
}

fn try_place_label_2d(placed: &mut Vec<Rect>, top_left: Pos2, text: &str, font_px: f32) -> bool {
    let w = ((text.chars().count() as f32) * (font_px * 0.62) + 8.0).clamp(24.0, 220.0);
    let h = font_px + 4.0;
    let rect = Rect::from_min_size(top_left, Vec2::new(w, h));
    if placed.iter().any(|r| r.intersects(rect)) {
        return false;
    }
    placed.push(rect);
    true
}

fn draw_velocity_vector(painter: &Painter, pt: Pos2, hdg_deg: f64, len_px: f32, col: Color32) {
    let rad = (hdg_deg as f32).to_radians();
    let end = Pos2::new(pt.x + rad.sin() * len_px, pt.y - rad.cos() * len_px);
    painter.line_segment(
        [pt, end],
        Stroke::new(
            1.1,
            Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 190),
        ),
    );
}

fn format_air_subline(alt_m: Option<f64>, speed_kts: Option<f64>) -> String {
    let alt_str = match alt_m {
        Some(m) if m.is_finite() => {
            let ft = m * 3.28084;
            if ft >= 10_000.0 {
                format!("FL{:03}", (ft / 100.0).round() as i32)
            } else {
                format!("{:.0}ft", ft.max(0.0))
            }
        }
        _ => "---".to_string(),
    };
    let spd_str = match speed_kts {
        Some(s) if s.is_finite() => format!("{:.0}kt", s),
        _ => "--kt".to_string(),
    };
    format!("{} · {}", alt_str, spd_str)
}

fn draw_single_line_callout(
    painter: &Painter,
    pt: Pos2,
    line1: &str,
    col: Color32,
    p: &GuiPalette,
    boxed: bool,
) {
    let base = Pos2::new(pt.x + 9.0, pt.y - 7.0);
    if boxed {
        let w = ((line1.chars().count() as f32) * 5.8 + 8.0).clamp(36.0, 96.0);
        let bg = Rect::from_min_size(Pos2::new(base.x - 3.0, base.y - 2.0), Vec2::new(w, 15.0));
        painter.rect_filled(bg, 3.0, p.glass_fill(185));
        painter.rect_stroke(
            bg,
            3.0,
            Stroke::new(0.75, Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 110)),
            egui::StrokeKind::Inside,
        );
    }
    painter.text(
        base,
        Align2::LEFT_TOP,
        line1,
        FontId::monospace(9.5),
        col,
    );
}

fn draw_two_line_datablock(
    painter: &Painter,
    pt: Pos2,
    line1: &str,
    line2: &str,
    col: Color32,
    p: &GuiPalette,
    boxed: bool,
) {
    let base = Pos2::new(pt.x + 11.0, pt.y - 9.0);
    // Kısa lider çizgisi
    painter.line_segment(
        [
            Pos2::new(pt.x + 4.0, pt.y - 2.0),
            Pos2::new(base.x - 3.0, base.y + 4.0),
        ],
        Stroke::new(0.8, Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 130)),
    );
    if boxed {
        let w = ((line1.len().max(line2.len()) as f32) * 5.8 + 8.0).clamp(48.0, 128.0);
        let bg = Rect::from_min_size(Pos2::new(base.x - 3.0, base.y - 2.0), Vec2::new(w, 23.0));
        painter.rect_filled(bg, 3.0, p.glass_fill(185));
        painter.rect_stroke(
            bg,
            3.0,
            Stroke::new(0.75, Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 115)),
            egui::StrokeKind::Inside,
        );
    }
    painter.text(
        base,
        Align2::LEFT_TOP,
        line1,
        FontId::monospace(9.5),
        col,
    );
    painter.text(
        Pos2::new(base.x, base.y + 10.5),
        Align2::LEFT_TOP,
        line2,
        FontId::monospace(8.5),
        p.fg_secondary,
    );
}

fn draw_great_circle_arc_2d(
    painter: &Painter,
    proj: &MapProjection,
    lat1: f64,
    lon1: f64,
    lat2: f64,
    lon2: f64,
    col: Color32,
) {
    let p1 = latlon_to_vec3(lat1, lon1);
    let p2 = latlon_to_vec3(lat2, lon2);
    let dot = (p1[0] * p2[0] + p1[1] * p2[1] + p1[2] * p2[2]).clamp(-1.0, 1.0);
    let omega = dot.acos();
    let steps = 28usize;
    let mut pts: Vec<Pos2> = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let t = (i as f64) / (steps as f64);
        let v = if omega < 1e-4 {
            p1
        } else {
            let s = omega.sin();
            let a = ((1.0 - t) * omega).sin() / s;
            let b = (t * omega).sin() / s;
            [
                a * p1[0] + b * p2[0],
                a * p1[1] + b * p2[1],
                a * p1[2] + b * p2[2],
            ]
        };
        let lat = v[2].clamp(-1.0, 1.0).asin().to_degrees();
        let lon = v[1].atan2(v[0]).to_degrees();
        let px = proj.lat_lon_to_screen(lat, lon);
        if let Some(&prev) = pts.last() {
            if (px.x - prev.x).abs() > proj.rect.width() * 0.4 {
                if pts.len() >= 2 {
                    painter.add(Shape::line(std::mem::take(&mut pts), Stroke::new(1.3, col)));
                } else {
                    pts.clear();
                }
            }
        }
        pts.push(px);
    }
    if pts.len() >= 2 {
        painter.add(Shape::line(pts, Stroke::new(1.3, col)));
    }
}

fn latlon_to_vec3(lat_deg: f64, lon_deg: f64) -> [f64; 3] {
    let lat = lat_deg.to_radians();
    let lon = lon_deg.to_radians();
    [lat.cos() * lon.cos(), lat.cos() * lon.sin(), lat.sin()]
}

fn draw_diamond(painter: &Painter, center: Pos2, r: f32, color: Color32) {
    let pts = vec![
        Pos2::new(center.x, center.y - r),
        Pos2::new(center.x + r, center.y),
        Pos2::new(center.x, center.y + r),
        Pos2::new(center.x - r, center.y),
    ];
    painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
}

fn draw_solar_terminator(painter: &Painter, proj: &MapProjection) {
    let now = Utc::now();
    let doy = now.ordinal() as f64;
    let decl_deg = -23.44 * ((360.0 / 365.0) * (doy + 10.0)).to_radians().cos();
    let decl_rad = decl_deg.to_radians();
    let utc_hours = now.hour() as f64 + now.minute() as f64 / 60.0 + now.second() as f64 / 3600.0;
    let subsolar_lon = (12.0 - utc_hours) * 15.0;

    let mut curve: Vec<Pos2> = Vec::with_capacity(91);
    for deg in (-180..=180).step_by(4) {
        let lon = deg as f64;
        let ha = (lon - subsolar_lon).to_radians();
        let lat = (-ha.cos() / decl_rad.tan().max(1e-4).copysign(decl_rad.tan()))
            .atan()
            .to_degrees()
            .clamp(-84.0, 84.0);
        curve.push(proj.lat_lon_to_screen(lat, lon));
    }

    let term_col = Color32::from_rgba_unmultiplied(120, 145, 200, 130);
    for seg in curve.windows(2) {
        if (seg[1].x - seg[0].x).abs() < proj.rect.width() * 0.4 {
            painter.line_segment([seg[0], seg[1]], Stroke::new(1.2, term_col));
        }
    }
}

/// 2D Kulak-Kesme (Ear-Clipping) Üçgenleyici — içbükey coğrafi poligonları (NOTAM/Cephe/Yangın) bozulmasız doldurur.
pub fn triangulate_earclip(pts: &[Pos2]) -> Vec<[usize; 3]> {
    let n = pts.len();
    if n < 3 {
        return Vec::new();
    }

    let mut poly: Vec<usize> = Vec::with_capacity(n);
    for (i, &p) in pts.iter().enumerate() {
        if !p.x.is_finite() || !p.y.is_finite() {
            continue;
        }
        if let Some(&prev) = poly.last() {
            if pts[prev].distance_sq(p) < 0.25 {
                continue;
            }
        }
        poly.push(i);
    }
    if poly.len() > 2 && pts[poly[0]].distance_sq(pts[*poly.last().unwrap()]) < 0.25 {
        poly.pop();
    }
    if poly.len() < 3 {
        return Vec::new();
    }

    let mut area2 = 0.0_f32;
    for i in 0..poly.len() {
        let a = pts[poly[i]];
        let b = pts[poly[(i + 1) % poly.len()]];
        area2 += a.x * b.y - b.x * a.y;
    }
    if area2.abs() < 1e-3 {
        return Vec::new();
    }
    if area2 < 0.0 {
        poly.reverse();
    }

    let mut tris = Vec::with_capacity(poly.len().saturating_sub(2));
    let mut guard = poly.len() * poly.len() + 8;
    while poly.len() > 3 && guard > 0 {
        guard -= 1;
        let m = poly.len();
        let mut clipped = false;
        for i in 0..m {
            let prev = poly[(i + m - 1) % m];
            let curr = poly[i];
            let next = poly[(i + 1) % m];
            let a = pts[prev];
            let b = pts[curr];
            let c = pts[next];
            let cross = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
            if cross <= 1e-4 {
                continue;
            }
            let mut contains_other = false;
            for &vi in &poly {
                if vi == prev || vi == curr || vi == next {
                    continue;
                }
                let p = pts[vi];
                if p.distance_sq(a) < 1e-3 || p.distance_sq(b) < 1e-3 || p.distance_sq(c) < 1e-3 {
                    continue;
                }
                if point_in_triangle_2d(p, a, b, c) {
                    contains_other = true;
                    break;
                }
            }
            if !contains_other {
                tris.push([prev, curr, next]);
                poly.remove(i);
                clipped = true;
                break;
            }
        }
        if !clipped {
            // Dejenere veya neredeyse doğrusal köşeyi güvenli şekilde atla
            let mut dropped_collinear = false;
            for i in 0..m {
                let prev = poly[(i + m - 1) % m];
                let curr = poly[i];
                let next = poly[(i + 1) % m];
                let a = pts[prev];
                let b = pts[curr];
                let c = pts[next];
                let cross = ((b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)).abs();
                if cross < 0.5 {
                    poly.remove(i);
                    dropped_collinear = true;
                    break;
                }
            }
            if !dropped_collinear {
                break;
            }
        }
    }
    if poly.len() == 3 {
        tris.push([poly[0], poly[1], poly[2]]);
    }
    tris
}

#[inline]
fn point_in_triangle_2d(p: Pos2, a: Pos2, b: Pos2, c: Pos2) -> bool {
    let c1 = (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
    let c2 = (c.x - b.x) * (p.y - b.y) - (c.y - b.y) * (p.x - b.x);
    let c3 = (a.x - c.x) * (p.y - c.y) - (a.y - c.y) * (p.x - c.x);
    c1 >= -1e-4 && c2 >= -1e-4 && c3 >= -1e-4
}

fn draw_geo_polygon_2d(
    painter: &Painter,
    proj: &MapProjection,
    geo_poly: &[(f64, f64)],
    fill_color: Option<Color32>,
    border_stroke: Stroke,
    dashed: bool,
) {
    if geo_poly.len() < 3 {
        return;
    }
    let screen_pts: Vec<Pos2> = geo_poly
        .iter()
        .map(|&(lon, lat)| proj.lat_lon_to_screen(lat, lon))
        .collect();

    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for &pt in &screen_pts {
        if pt.x.is_finite() && pt.y.is_finite() {
            min_x = min_x.min(pt.x);
            max_x = max_x.max(pt.x);
            min_y = min_y.min(pt.y);
            max_y = max_y.max(pt.y);
        }
    }
    if !min_x.is_finite() {
        return;
    }
    let bbox = Rect::from_min_max(Pos2::new(min_x, min_y), Pos2::new(max_x, max_y));
    if !bbox.intersects(proj.rect.expand(48.0)) {
        return;
    }

    let max_seg_len = proj.rect.width() * 0.6;
    let n = geo_poly.len();
    let mut has_oversize_edge = false;
    for i in 0..n {
        let j = (i + 1) % n;
        let lon_jump = (geo_poly[j].0 - geo_poly[i].0).abs() > 180.0;
        let seg_len = screen_pts[i].distance(screen_pts[j]);
        if lon_jump || seg_len > max_seg_len {
            has_oversize_edge = true;
            break;
        }
    }

    if !has_oversize_edge {
        if let Some(fc) = fill_color {
            let tris = triangulate_earclip(&screen_pts);
            if !tris.is_empty() {
                let mut mesh = Mesh::default();
                for &pt in &screen_pts {
                    mesh.colored_vertex(pt, fc);
                }
                for [a, b, c] in tris {
                    mesh.add_triangle(a as u32, b as u32, c as u32);
                }
                painter.add(Shape::mesh(mesh));
            }
        }
    }

    if dashed {
        draw_dashed_ring(
            painter,
            geo_poly,
            &screen_pts,
            proj.rect,
            max_seg_len,
            6.0,
            4.0,
            border_stroke,
        );
    } else {
        let view = proj.rect.expand(24.0);
        for i in 0..n {
            let j = (i + 1) % n;
            if (geo_poly[j].0 - geo_poly[i].0).abs() > 180.0 {
                continue;
            }
            let a = screen_pts[i];
            let b = screen_pts[j];
            if a.distance(b) > max_seg_len {
                continue;
            }
            let seg_box = Rect::from_two_pos(a, b);
            if seg_box.intersects(view) {
                painter.line_segment([a, b], border_stroke);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_dashed_ring(
    painter: &Painter,
    geo_poly: &[(f64, f64)],
    screen_pts: &[Pos2],
    viewport: Rect,
    max_seg_len: f32,
    dash_len: f32,
    gap_len: f32,
    stroke: Stroke,
) {
    let n = geo_poly.len().min(screen_pts.len());
    if n < 2 {
        return;
    }
    let view = viewport.expand(24.0);
    let period = (dash_len + gap_len).max(2.0);
    let mut phase = 0.0_f32;

    for i in 0..n {
        let j = (i + 1) % n;
        if (geo_poly[j].0 - geo_poly[i].0).abs() > 180.0 {
            phase = 0.0;
            continue;
        }
        let a = screen_pts[i];
        let b = screen_pts[j];
        let delta = b - a;
        let total = delta.length();
        if total < 0.5 || total > max_seg_len {
            phase = 0.0;
            continue;
        }
        if !Rect::from_two_pos(a, b).intersects(view) {
            phase = (phase + total).rem_euclid(period);
            continue;
        }
        let dir = delta / total;
        let mut d = 0.0_f32;
        while d < total {
            if phase < dash_len {
                let take = (dash_len - phase).min(total - d);
                if take > 0.3 {
                    painter.line_segment([a + dir * d, a + dir * (d + take)], stroke);
                }
                d += take;
                phase = (phase + take).rem_euclid(period);
            } else {
                let skip = (period - phase).min(total - d);
                d += skip;
                phase = (phase + skip).rem_euclid(period);
            }
        }
    }
}

// ============================================================================
// SENTINEL v5: SpaceWx, STAC EO, DEM Viewshed, CBRN, Forensics, WSPR, Feodo, Shadow Chrono
// ============================================================================

fn draw_space_wx_2d(painter: &Painter, proj: &MapProjection, st: &AppState) {
    // NOAA SWPC D-RAP HF Absorption Blackout Contours
    for dp in &st.drap_grid {
        if dp.absorption_mhz < 0.5 || !dp.lat.is_finite() || !dp.lon.is_finite() {
            continue;
        }
        let pt = proj.lat_lon_to_screen(dp.lat, dp.lon);
        if !proj.rect.expand(40.0).contains(pt) {
            continue;
        }
        let intensity = ((dp.absorption_mhz - 0.5) / 30.0).clamp(0.0, 1.0) as f32;
        let alpha = (22.0 + intensity * 78.0) as u8;
        let col = if dp.absorption_mhz >= 15.0 {
            Color32::from_rgba_unmultiplied(239, 68, 68, alpha)
        } else if dp.absorption_mhz >= 5.0 {
            Color32::from_rgba_unmultiplied(249, 115, 22, alpha)
        } else {
            Color32::from_rgba_unmultiplied(234, 179, 8, alpha)
        };
        let r = proj.km_to_px(180.0, dp.lat).clamp(6.0, 28.0);
        painter.circle_filled(pt, r, col);
    }

    // NOAA SWPC Ovation Aurora Oval
    for ap in &st.aurora_points {
        if ap.probability < 10 || !ap.lat.is_finite() || !ap.lon.is_finite() {
            continue;
        }
        let pt = proj.lat_lon_to_screen(ap.lat, ap.lon);
        if !proj.rect.expand(30.0).contains(pt) {
            continue;
        }
        let frac = (ap.probability as f32 / 100.0).clamp(0.1, 1.0);
        let alpha = (18.0 + frac * 90.0) as u8;
        let col = if ap.probability >= 65 {
            Color32::from_rgba_unmultiplied(168, 85, 247, alpha)
        } else if ap.probability >= 35 {
            Color32::from_rgba_unmultiplied(52, 211, 153, alpha)
        } else {
            Color32::from_rgba_unmultiplied(16, 185, 129, alpha)
        };
        let r = proj.km_to_px(140.0, ap.lat).clamp(4.0, 22.0);
        painter.circle_filled(pt, r, col);
    }
}

fn draw_stac_footprints_2d(
    painter: &Painter,
    proj: &MapProjection,
    st: &AppState,
    hover_lat_lon: Option<(f64, f64)>,
    placed_labels: &mut Vec<Rect>,
    p: &GuiPalette,
) {
    for scene in &st.stac_scenes {
        let [min_lon, min_lat, max_lon, max_lat] = scene.bbox;
        if !min_lon.is_finite() || !max_lon.is_finite() || !min_lat.is_finite() || !max_lat.is_finite() {
            continue;
        }
        let hovered = hover_lat_lon.is_some_and(|(hlat, hlon)| {
            hlat >= min_lat && hlat <= max_lat && hlon >= min_lon && hlon <= max_lon
        });
        let poly = [
            (min_lon, min_lat),
            (max_lon, min_lat),
            (max_lon, max_lat),
            (min_lon, max_lat),
            (min_lon, min_lat),
        ];
        let stroke_col = if hovered {
            p.yellow
        } else {
            Color32::from_rgba_unmultiplied(56, 189, 248, 155)
        };
        let fill_col = hovered.then(|| Color32::from_rgba_unmultiplied(56, 189, 248, 22));
        draw_geo_polygon_2d(painter, proj, &poly, fill_col, Stroke::new(if hovered { 1.6 } else { 1.0 }, stroke_col), !hovered);

        let tl = proj.lat_lon_to_screen(max_lat, min_lon);
        if proj.rect.contains(tl) && (hovered || proj.zoom >= 3.2) {
            let date_short: String = scene.datetime.chars().take(10).collect();
            let txt = if hovered {
                let sun_az = scene
                    .sun_azimuth_deg
                    .map(|a| format!(" · SUN {:.0}°", a))
                    .unwrap_or_default();
                format!("S2 {} · {:.0}% CLD{}", date_short, scene.cloud_cover_pct, sun_az)
            } else {
                format!("S2 {} ({:.0}%)", date_short, scene.cloud_cover_pct)
            };
            let lpos = Pos2::new(tl.x + 4.0, tl.y + 3.0);
            if hovered || try_place_label_2d(placed_labels, lpos, &txt, 9.0) {
                painter.text(lpos, Align2::LEFT_TOP, txt, FontId::monospace(9.0), stroke_col);
            }
        }
    }
}

fn draw_viewshed_sites_2d(
    painter: &Painter,
    proj: &MapProjection,
    sites: &[argus_core::terrain::ViewshedSite],
    placed_labels: &mut Vec<Rect>,
    p: &GuiPalette,
) {
    let vis_fill = Color32::from_rgba_unmultiplied(16, 185, 129, 40);
    let blind_fill = Color32::from_rgba_unmultiplied(239, 68, 68, 28);
    let vis_stroke = Stroke::new(1.4, p.green);
    let range_stroke = Stroke::new(1.0, Color32::from_rgba_unmultiplied(239, 68, 68, 135));

    for site in sites {
        if !site.lat.is_finite() || !site.lon.is_finite() {
            continue;
        }
        let center_px = proj.lat_lon_to_screen(site.lat, site.lon);
        let n = site.rays_deg.len().min(site.ray_distances_km.len());

        if n >= 3 {
            let mut mesh = Mesh::default();
            for i in 0..n {
                let j = (i + 1) % n;
                let (az_i, clear_i) = site.rays_deg[i];
                let (az_j, clear_j) = site.rays_deg[j];
                let d_i = site.ray_distances_km[i].max(0.2);
                let d_j = site.ray_distances_km[j].max(0.2);

                let (vlat_i, vlon_i) = dest_point(site.lat, site.lon, az_i, d_i);
                let (vlat_j, vlon_j) = dest_point(site.lat, site.lon, az_j, d_j);
                let vpx_i = proj.lat_lon_to_screen(vlat_i, vlon_i);
                let vpx_j = proj.lat_lon_to_screen(vlat_j, vlon_j);

                let base_idx = mesh.vertices.len() as u32;
                mesh.colored_vertex(center_px, vis_fill);
                mesh.colored_vertex(vpx_i, vis_fill);
                mesh.colored_vertex(vpx_j, vis_fill);
                mesh.add_triangle(base_idx, base_idx + 1, base_idx + 2);

                if !clear_i || !clear_j || d_i < site.range_km * 0.985 || d_j < site.range_km * 0.985 {
                    let (mlat_i, mlon_i) = dest_point(site.lat, site.lon, az_i, site.range_km);
                    let (mlat_j, mlon_j) = dest_point(site.lat, site.lon, az_j, site.range_km);
                    let mpx_i = proj.lat_lon_to_screen(mlat_i, mlon_i);
                    let mpx_j = proj.lat_lon_to_screen(mlat_j, mlon_j);
                    let qbase = mesh.vertices.len() as u32;
                    mesh.colored_vertex(vpx_i, blind_fill);
                    mesh.colored_vertex(mpx_i, blind_fill);
                    mesh.colored_vertex(mpx_j, blind_fill);
                    mesh.colored_vertex(vpx_j, blind_fill);
                    mesh.add_triangle(qbase, qbase + 1, qbase + 2);
                    mesh.add_triangle(qbase, qbase + 2, qbase + 3);
                }
            }
            if !mesh.indices.is_empty() {
                painter.add(Shape::mesh(mesh));
            }
        }

        if site.polygon.len() >= 3 {
            draw_geo_polygon_2d(painter, proj, &site.polygon, None, vis_stroke, false);
        }

        // Outer max range circle (dashed red boundary of mountain-shadow blind sectors)
        let ring_steps = 48usize;
        let mut prev_pt: Option<Pos2> = None;
        for step in 0..=ring_steps {
            let az = (step as f64) * 360.0 / (ring_steps as f64);
            let (rlat, rlon) = dest_point(site.lat, site.lon, az, site.range_km);
            let rpt = proj.lat_lon_to_screen(rlat, rlon);
            if let Some(pr) = prev_pt {
                if step % 2 == 1 && (rpt.x - pr.x).abs() < proj.rect.width() * 0.4 {
                    painter.line_segment([pr, rpt], range_stroke);
                }
            }
            prev_pt = Some(rpt);
        }

        if proj.rect.contains(center_px) {
            draw_diamond(painter, center_px, 4.5, p.green);
            let txt = format!("VIEWSHED:{} ({:.0}km)", site.name, site.range_km);
            let lpos = Pos2::new(center_px.x + 7.0, center_px.y - 8.0);
            if try_place_label_2d(placed_labels, lpos, &txt, 9.5) {
                painter.text(lpos, Align2::LEFT_TOP, txt, FontId::monospace(9.5), p.green);
            }
        }
    }
}

fn draw_cbrn_sims_2d(
    painter: &Painter,
    proj: &MapProjection,
    sims: &[argus_core::cbrn::CbrnSimulation],
    placed_labels: &mut Vec<Rect>,
    p: &GuiPalette,
) {
    for sim in sims {
        if sim.plume_polygon.len() >= 3 {
            let plume_fill = Color32::from_rgba_unmultiplied(245, 158, 11, 46);
            let plume_stroke = Stroke::new(1.5, Color32::from_rgb(245, 158, 11));
            draw_geo_polygon_2d(painter, proj, &sim.plume_polygon, Some(plume_fill), plume_stroke, true);
        }

        // Draw outer-to-inner so high-psi inner rings render visibly on top
        for ring in sim.rings.iter().rev() {
            if ring.polygon.len() < 3 {
                continue;
            }
            let base = parse_hex_color(&ring.color_hint);
            let fill = Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), 26);
            draw_geo_polygon_2d(painter, proj, &ring.polygon, Some(fill), Stroke::new(1.3, base), false);

            let (lbl_lat, lbl_lon) = dest_point(sim.lat, sim.lon, 0.0, ring.radius_km);
            let lpt = proj.lat_lon_to_screen(lbl_lat, lbl_lon);
            if proj.rect.contains(lpt) && proj.zoom >= 3.8 {
                let txt = format!("{} ({:.2}km)", ring.label, ring.radius_km);
                let lpos = Pos2::new(lpt.x + 3.0, lpt.y - 6.0);
                if try_place_label_2d(placed_labels, lpos, &txt, 8.5) {
                    painter.text(lpos, Align2::LEFT_TOP, txt, FontId::monospace(8.5), base);
                }
            }
        }

        for poi in &sim.affected_pois {
            let pt = proj.lat_lon_to_screen(poi.lat, poi.lon);
            if !proj.rect.contains(pt) {
                continue;
            }
            painter.circle_stroke(pt, 7.0, Stroke::new(1.6, p.red));
            draw_diamond(painter, pt, 4.0, p.yellow);
            let txt = format!("CBRN ETKİ: {}", poi.name);
            let lpos = Pos2::new(pt.x + 8.0, pt.y - 6.0);
            if try_place_label_2d(placed_labels, lpos, &txt, 9.0) {
                painter.text(lpos, Align2::LEFT_TOP, txt, FontId::monospace(9.0), p.red);
            }
        }

        let gz = proj.lat_lon_to_screen(sim.lat, sim.lon);
        if proj.rect.contains(gz) {
            painter.circle_stroke(gz, 6.0, Stroke::new(1.8, p.red));
            painter.line_segment([Pos2::new(gz.x - 8.0, gz.y), Pos2::new(gz.x + 8.0, gz.y)], Stroke::new(1.3, p.red));
            painter.line_segment([Pos2::new(gz.x, gz.y - 8.0), Pos2::new(gz.x, gz.y + 8.0)], Stroke::new(1.3, p.red));
            let txt = format!(
                "CBRN:{} ({:.0}kt/{:.0}° · {} POI)",
                sim.name,
                sim.wind_speed_kts,
                sim.wind_dir_deg,
                sim.affected_pois.len()
            );
            let lpos = Pos2::new(gz.x + 9.0, gz.y + 4.0);
            if try_place_label_2d(placed_labels, lpos, &txt, 9.5) {
                painter.text(lpos, Align2::LEFT_TOP, txt, FontId::monospace(9.5), p.yellow);
            }
        }
    }
}

fn draw_wspr_arcs_2d(
    painter: &Painter,
    proj: &MapProjection,
    spots: &[argus_core::types::WsprSpot],
    placed_labels: &mut Vec<Rect>,
    p: &GuiPalette,
) {
    for spot in spots.iter().take(80) {
        if !spot.tx_lat.is_finite()
            || !spot.tx_lon.is_finite()
            || !spot.rx_lat.is_finite()
            || !spot.rx_lon.is_finite()
        {
            continue;
        }
        let col = if spot.snr_db >= 0 {
            Color32::from_rgba_unmultiplied(p.green.r(), p.green.g(), p.green.b(), 125)
        } else if spot.snr_db >= -15 {
            Color32::from_rgba_unmultiplied(p.cyan.r(), p.cyan.g(), p.cyan.b(), 105)
        } else {
            Color32::from_rgba_unmultiplied(p.yellow.r(), p.yellow.g(), p.yellow.b(), 85)
        };
        draw_great_circle_arc_2d(
            painter,
            proj,
            spot.tx_lat,
            spot.tx_lon,
            spot.rx_lat,
            spot.rx_lon,
            col,
        );
        let tx_px = proj.lat_lon_to_screen(spot.tx_lat, spot.tx_lon);
        let rx_px = proj.lat_lon_to_screen(spot.rx_lat, spot.rx_lon);
        if proj.rect.contains(tx_px) {
            painter.circle_filled(tx_px, 2.2, col);
        }
        if proj.rect.contains(rx_px) {
            painter.circle_filled(rx_px, 2.2, col);
        }
        if proj.zoom >= 4.2 && proj.rect.contains(tx_px) {
            let txt = format!("WSPR {}→{} {:.1}MHz", spot.tx_sign, spot.rx_sign, spot.freq_mhz);
            let lpos = Pos2::new(tx_px.x + 5.0, tx_px.y - 6.0);
            if try_place_label_2d(placed_labels, lpos, &txt, 8.5) {
                painter.text(lpos, Align2::LEFT_TOP, txt, FontId::monospace(8.5), col);
            }
        }
    }
}

fn draw_forensics_trails_2d(painter: &Painter, proj: &MapProjection, st: &AppState) {
    let max_jump = proj.rect.width() * 0.4;
    for (tid, buf) in &st.forensics.trails {
        if buf.samples.len() < 2 {
            continue;
        }
        let is_sel = st.selected_target_id.as_deref() == Some(tid.as_str());
        let is_watch = st.watchlist.contains(tid);
        if !is_sel && !is_watch && proj.zoom < 3.6 {
            continue;
        }
        let Some(last) = buf.latest() else {
            continue;
        };
        let last_px = proj.lat_lon_to_screen(last.lat, last.lon);
        if !is_sel && !proj.rect.expand(120.0).contains(last_px) {
            continue;
        }

        let width = if is_sel { 2.1 } else { 1.35 };
        let mut prev: Option<(&TrailSample, Pos2)> = None;
        for sample in &buf.samples {
            let px = proj.lat_lon_to_screen(sample.lat, sample.lon);
            if let Some((ps, ppx)) = prev {
                if (sample.lon - ps.lon).abs() <= 180.0
                    && (px.x - ppx.x).abs() < max_jump
                    && (proj.rect.contains(ppx) || proj.rect.contains(px))
                {
                    let alt = sample.alt_baro_m.or(sample.alt_geom_m);
                    let col = if let Some(a_m) = alt.filter(|v| v.is_finite() && *v > 50.0) {
                        tar1090_altitude_color(a_m)
                    } else {
                        sea_speed_color(sample.speed_kts.unwrap_or(0.0))
                    };
                    painter.line_segment([ppx, px], Stroke::new(width, col));
                }
            }
            prev = Some((sample, px));
        }
    }
}

fn draw_dvr_multi_history_2d(
    painter: &Painter,
    proj: &MapProjection,
    st: &AppState,
    p: &GuiPalette,
) {
    let max_jump = proj.rect.width() * 0.4;
    let col = Color32::from_rgba_unmultiplied(p.yellow.r(), p.yellow.g(), p.yellow.b(), 120);
    // Draw history segments across consecutive DVR snapshots for military/watched tracks without allocations
    let mut drawn_pairs = 0usize;
    for win in st.dvr.snapshots.as_slices().0.windows(2) {
        let s0 = &win[0];
        let s1 = &win[1];
        for t1 in &s1.tracks {
            if !t1.is_military && !st.watchlist.contains(&t1.id) {
                continue;
            }
            if let Some(t0) = s0.tracks.iter().find(|x| x.id == t1.id) {
                let p0 = proj.lat_lon_to_screen(t0.lat as f64, t0.lon as f64);
                let p1 = proj.lat_lon_to_screen(t1.lat as f64, t1.lon as f64);
                if (p1.x - p0.x).abs() < max_jump && (proj.rect.contains(p0) || proj.rect.contains(p1)) {
                    painter.line_segment([p0, p1], Stroke::new(1.3, col));
                    drawn_pairs += 1;
                    if drawn_pairs > 1200 {
                        return;
                    }
                }
            }
        }
    }
}

fn draw_orbit_badge_2d(painter: &Painter, pt: Pos2, p: &GuiPalette) {
    let orbit_col = Color32::from_rgb(245, 158, 11);
    painter.circle_stroke(pt, 14.5, Stroke::new(1.2, Color32::from_rgba_unmultiplied(orbit_col.r(), orbit_col.g(), orbit_col.b(), 175)));
    let badge_rect = Rect::from_min_size(Pos2::new(pt.x - 24.0, pt.y + 13.0), Vec2::new(48.0, 12.0));
    painter.rect_filled(badge_rect, CornerRadius::same(3), Color32::from_rgba_unmultiplied(p.bg_primary.r(), p.bg_primary.g(), p.bg_primary.b(), 210));
    painter.rect_stroke(badge_rect, CornerRadius::same(3), Stroke::new(0.8, orbit_col), egui::StrokeKind::Inside);
    painter.text(badge_rect.center(), Align2::CENTER_CENTER, "ORBIT", FontId::monospace(8.0), orbit_col);
}

fn draw_forensics_incidents_2d(
    painter: &Painter,
    proj: &MapProjection,
    st: &AppState,
    placed_labels: &mut Vec<Rect>,
    p: &GuiPalette,
) {
    // 1. GPS Spoofing vs EW Jamming incidents
    for inc in &st.forensics.spoofing_incidents {
        if !inc.lat.is_finite() || !inc.lon.is_finite() {
            continue;
        }
        let pt = proj.lat_lon_to_screen(inc.lat, inc.lon);
        if !proj.rect.expand(40.0).contains(pt) {
            continue;
        }
        match inc.kind {
            SpoofKind::BaroGeomMismatch | SpoofKind::ImpossibleVelocity | SpoofKind::SpoofCircleCluster => {
                let col = Color32::from_rgb(244, 63, 94);
                let tri = vec![
                    Pos2::new(pt.x, pt.y - 8.0),
                    Pos2::new(pt.x + 7.0, pt.y + 5.0),
                    Pos2::new(pt.x - 7.0, pt.y + 5.0),
                ];
                painter.add(Shape::closed_line(tri, Stroke::new(1.5, col)));
                painter.circle_filled(pt, 2.2, col);
                let detail = match inc.kind {
                    SpoofKind::BaroGeomMismatch => inc
                        .delta_alt_m
                        .map(|d| format!("GPS SPOOF Δ{:.0}m", d))
                        .unwrap_or_else(|| "GPS SPOOF".to_string()),
                    SpoofKind::ImpossibleVelocity => inc
                        .implied_speed_mach
                        .map(|m| format!("GPS SPOOF M{:.1}", m))
                        .unwrap_or_else(|| "GPS SPOOF".to_string()),
                    SpoofKind::SpoofCircleCluster => format!("SPOOF CIRCLE ({})", inc.target_ids.len()),
                    SpoofKind::EwJammingDegradation => String::new(),
                };
                let lpos = Pos2::new(pt.x + 9.0, pt.y - 7.0);
                if try_place_label_2d(placed_labels, lpos, &detail, 9.0) {
                    painter.text(lpos, Align2::LEFT_TOP, detail, FontId::monospace(9.0), col);
                }
            }
            SpoofKind::EwJammingDegradation => {
                let col = Color32::from_rgb(245, 158, 11);
                let r_px = proj.km_to_px(70.0, inc.lat).clamp(9.0, 42.0);
                painter.circle(
                    pt,
                    r_px,
                    Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 20),
                    Stroke::new(1.2, col),
                );
                let txt = "EW JAMMING";
                let lpos = Pos2::new(pt.x + r_px * 0.5, pt.y - r_px - 4.0);
                if try_place_label_2d(placed_labels, lpos, txt, 8.5) {
                    painter.text(lpos, Align2::LEFT_BOTTOM, txt, FontId::monospace(8.5), col);
                }
            }
        }
    }

    // 2. Maritime STS Transfer Pairs
    for sts in &st.forensics.sts_events {
        let mid_pt = proj.lat_lon_to_screen(sts.lat, sts.lon);
        if !proj.rect.expand(40.0).contains(mid_pt) {
            continue;
        }
        let col = Color32::from_rgb(251, 146, 60);
        if let (Some(va), Some(vb)) = (
            st.sea_targets.iter().find(|v| v.id == sts.vessel_a_id),
            st.sea_targets.iter().find(|v| v.id == sts.vessel_b_id),
        ) {
            let pa = proj.lat_lon_to_screen(va.geo.lat, va.geo.lon);
            let pb = proj.lat_lon_to_screen(vb.geo.lat, vb.geo.lon);
            painter.line_segment([pa, pb], Stroke::new(1.6, col));
            painter.circle_stroke(pa, 6.5, Stroke::new(1.2, col));
            painter.circle_stroke(pb, 6.5, Stroke::new(1.2, col));
        } else {
            painter.circle_stroke(mid_pt, 8.0, Stroke::new(1.4, col));
        }
        let txt = format!("STS TRANSFER ({:.0}m)", sts.distance_m);
        let lpos = Pos2::new(mid_pt.x + 8.0, mid_pt.y - 8.0);
        if try_place_label_2d(placed_labels, lpos, &txt, 9.0) {
            painter.text(lpos, Align2::LEFT_TOP, txt, FontId::monospace(9.0), col);
        }
    }

    // 3. DarkDriftCone Uncertainty Fans
    for cone in &st.forensics.dark_drift_cones {
        if cone.cone_polygon.len() < 3 {
            continue;
        }
        let col = Color32::from_rgb(192, 132, 252);
        let fill = Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 34);
        draw_geo_polygon_2d(painter, proj, &cone.cone_polygon, Some(fill), Stroke::new(1.2, col), true);
        let p0 = proj.lat_lon_to_screen(cone.last_lat, cone.last_lon);
        let p1 = proj.lat_lon_to_screen(cone.predicted_lat, cone.predicted_lon);
        if proj.rect.contains(p0) || proj.rect.contains(p1) {
            painter.line_segment([p0, p1], Stroke::new(1.3, col));
            painter.circle_filled(p1, 3.0, p.yellow);
            let txt = format!("DRIFT:{} ({:.0}m)", cone.callsign, cone.elapsed_mins);
            let lpos = Pos2::new(p1.x + 5.0, p1.y - 6.0);
            if try_place_label_2d(placed_labels, lpos, &txt, 8.5) {
                painter.text(lpos, Align2::LEFT_TOP, txt, FontId::monospace(8.5), col);
            }
        }
    }
}

fn draw_feodo_c2_2d(
    painter: &Painter,
    proj: &MapProjection,
    st: &AppState,
    placed_labels: &mut Vec<Rect>,
    p: &GuiPalette,
) {
    let col = Color32::from_rgb(244, 63, 94);
    for node in st.feodo_c2s.iter().take(120) {
        let Some((lat, lon)) = feodo_c2_coords(node) else {
            continue;
        };
        let pt = proj.lat_lon_to_screen(lat, lon);
        if !proj.rect.contains(pt) {
            continue;
        }
        draw_diamond(painter, pt, 3.8, col);
        painter.circle_stroke(pt, 5.5, Stroke::new(0.9, Color32::from_rgba_unmultiplied(p.magenta.r(), p.magenta.g(), p.magenta.b(), 170)));
        if proj.zoom >= 3.2 {
            let txt = format!("C2:{} ({}:{})", node.malware, node.ip, node.port);
            let lpos = Pos2::new(pt.x + 6.0, pt.y - 6.0);
            if try_place_label_2d(placed_labels, lpos, &txt, 8.5) {
                painter.text(lpos, Align2::LEFT_TOP, txt, FontId::monospace(8.5), col);
            }
        }
    }
}

fn draw_shadow_chrono_2d(
    painter: &Painter,
    proj: &MapProjection,
    st: &AppState,
    overlay: &MapOverlayCtx<'_>,
    p: &GuiPalette,
) {
    let Some((alat, alon)) = overlay.chrono_anchor else {
        return;
    };
    let anchor_px = proj.lat_lon_to_screen(alat, alon);
    painter.circle_filled(anchor_px, 4.5, p.yellow);
    painter.circle_stroke(anchor_px, 8.0, Stroke::new(1.3, p.cyan));

    // 24h Solar Azimuth Sweep Fan
    for hr in 0..24u32 {
        let Some(ndt) = overlay.chrono_date.and_hms_opt(hr, 0, 0) else {
            continue;
        };
        let dt = Utc.from_utc_datetime(&ndt);
        let pos = solar_position_utc(alat, alon, dt);
        let Some(ratio) = pos.shadow_ratio else {
            continue;
        };
        let ray_px = (38.0 + (ratio as f32) * 14.0).clamp(38.0, 118.0);
        let az_rad = pos.shadow_azimuth_deg.to_radians() as f32;
        let end = Pos2::new(
            anchor_px.x + az_rad.sin() * ray_px,
            anchor_px.y - az_rad.cos() * ray_px,
        );
        let ray_col = Color32::from_rgba_unmultiplied(250, 204, 21, 58);
        painter.line_segment([anchor_px, end], Stroke::new(1.0, ray_col));
        if hr % 3 == 0 {
            painter.text(
                end,
                Align2::CENTER_CENTER,
                format!("{:02}Z", hr),
                FontId::monospace(8.0),
                Color32::from_rgba_unmultiplied(250, 204, 21, 155),
            );
        }
    }

    // Measured user shadow ray
    let tip_geo = overlay.chrono_tip.or(overlay.hover_lat_lon);
    if let Some((tlat, tlon)) = tip_geo {
        let tip_px = proj.lat_lon_to_screen(tlat, tlon);
        painter.line_segment([anchor_px, tip_px], Stroke::new(2.2, p.yellow));
        painter.circle_filled(tip_px, 3.5, p.cyan);
        let dist_m = haversine_km(alat, alon, tlat, tlon) * 1000.0;
        let az = initial_bearing_deg(alat, alon, tlat, tlon);
        let mid = Pos2::new((anchor_px.x + tip_px.x) * 0.5, (anchor_px.y + tip_px.y) * 0.5);
        painter.text(
            mid,
            Align2::CENTER_BOTTOM,
            format!("{:.1}m · {:03.0}°", dist_m, az),
            FontId::monospace(9.5),
            p.yellow,
        );
    }

    // Locked Best UTC Solar Direction & ±3 min Pass Matches
    if let Some(best) = overlay.chrono_matches.get(overlay.chrono_selected_idx) {
        let sun_az_rad = ((best.shadow_azimuth_deg + 180.0) % 360.0).to_radians() as f32;
        let sun_end = Pos2::new(
            anchor_px.x + sun_az_rad.sin() * 68.0,
            anchor_px.y - sun_az_rad.cos() * 68.0,
        );
        painter.line_segment([anchor_px, sun_end], Stroke::new(2.0, Color32::from_rgb(249, 115, 22)));
        painter.circle_filled(sun_end, 4.0, Color32::from_rgb(249, 115, 22));
        painter.text(
            sun_end + Vec2::new(5.0, -4.0),
            Align2::LEFT_BOTTOM,
            format!("SUN {} (±3m)", best.utc_hhmm),
            FontId::monospace(9.5),
            Color32::from_rgb(249, 115, 22),
        );
    }

    if let Some(sel_utc) = st.chrono_map_tool.selected_utc {
        let target_secs = sel_utc.num_seconds_from_midnight() as i64;
        let mut highlighted = 0usize;
        for snap in &st.dvr.snapshots {
            let s_secs = snap.timestamp.num_seconds_from_midnight() as i64;
            let diff = (s_secs - target_secs).abs();
            if diff <= 180 || (86400 - diff) <= 180 {
                for tp in &snap.tracks {
                    if haversine_km(alat, alon, tp.lat as f64, tp.lon as f64) <= 150.0 {
                        let pt = proj.lat_lon_to_screen(tp.lat as f64, tp.lon as f64);
                        if proj.rect.contains(pt) {
                            painter.circle_stroke(pt, 9.0, Stroke::new(1.6, p.yellow));
                            painter.text(
                                Pos2::new(pt.x + 10.0, pt.y),
                                Align2::LEFT_CENTER,
                                format!("PASS:{}", tp.callsign),
                                FontId::monospace(9.0),
                                p.yellow,
                            );
                            highlighted += 1;
                            if highlighted >= 12 {
                                return;
                            }
                        }
                    }
                }
            }
        }
        for a in st.air_targets.iter() {
            let a_secs = a.last_seen.num_seconds_from_midnight() as i64;
            let diff = (a_secs - target_secs).abs();
            if (diff <= 180 || (86400 - diff) <= 180)
                && haversine_km(alat, alon, a.geo.lat, a.geo.lon) <= 150.0
            {
                let pt = proj.lat_lon_to_screen(a.geo.lat, a.geo.lon);
                if proj.rect.contains(pt) {
                    painter.circle_stroke(pt, 9.0, Stroke::new(1.6, p.cyan));
                    painter.text(
                        Pos2::new(pt.x + 10.0, pt.y),
                        Align2::LEFT_CENTER,
                        format!("LIVE:{}", a.callsign),
                        FontId::monospace(9.0),
                        p.cyan,
                    );
                    highlighted += 1;
                    if highlighted >= 16 {
                        return;
                    }
                }
            }
        }
    }
}

#[inline]
pub(crate) fn is_trail_orbit_pattern(samples: &VecDeque<TrailSample>) -> bool {
    if samples.len() < 6 {
        return false;
    }
    let mut prev_brg: Option<f64> = None;
    let mut signed_turn = 0.0_f64;
    let mut origin: Option<(f64, f64)> = None;
    let mut max_span_km = 0.0_f64;
    let mut prev_pt: Option<(f64, f64)> = None;

    for s in samples {
        if !s.lat.is_finite() || !s.lon.is_finite() {
            continue;
        }
        let (olat, olon) = *origin.get_or_insert((s.lat, s.lon));
        max_span_km = max_span_km.max(haversine_km(olat, olon, s.lat, s.lon));
        if let Some((plat, plon)) = prev_pt {
            if haversine_km(plat, plon, s.lat, s.lon) >= 0.8 {
                let brg = initial_bearing_deg(plat, plon, s.lat, s.lon);
                if let Some(pb) = prev_brg {
                    let delta = (brg - pb + 540.0).rem_euclid(360.0) - 180.0;
                    if delta.abs() < 135.0 {
                        signed_turn += delta;
                    }
                }
                prev_brg = Some(brg);
                prev_pt = Some((s.lat, s.lon));
            }
        } else {
            prev_pt = Some((s.lat, s.lon));
        }
    }
    origin.is_some() && signed_turn.abs() >= 260.0 && max_span_km <= 180.0
}

#[inline]
pub(crate) fn tar1090_altitude_color(alt_m: f64) -> Color32 {
    let ft = alt_m * 3.28084;
    if ft < 2_500.0 {
        Color32::from_rgba_unmultiplied(249, 115, 22, 185) // Ground / Low: Orange-Red
    } else if ft < 10_000.0 {
        Color32::from_rgba_unmultiplied(234, 179, 8, 175) // Climb: Amber-Yellow
    } else if ft < 20_000.0 {
        Color32::from_rgba_unmultiplied(34, 197, 94, 175) // Mid: Emerald
    } else if ft < 32_000.0 {
        Color32::from_rgba_unmultiplied(34, 211, 238, 180) // Cruise: Cyan
    } else if ft < 41_000.0 {
        Color32::from_rgba_unmultiplied(59, 130, 246, 185) // High: Blue
    } else {
        Color32::from_rgba_unmultiplied(168, 85, 247, 195) // Stratospheric: Violet
    }
}

#[inline]
pub(crate) fn sea_speed_color(speed_kts: f64) -> Color32 {
    if speed_kts < 2.5 {
        Color32::from_rgba_unmultiplied(245, 158, 11, 170)
    } else if speed_kts < 12.0 {
        Color32::from_rgba_unmultiplied(16, 185, 129, 170)
    } else {
        Color32::from_rgba_unmultiplied(34, 211, 238, 185)
    }
}

pub(crate) fn parse_hex_color(hex: &str) -> Color32 {
    let s = hex.trim().trim_start_matches('#');
    if s.len() == 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&s[0..2], 16),
            u8::from_str_radix(&s[2..4], 16),
            u8::from_str_radix(&s[4..6], 16),
        ) {
            return Color32::from_rgb(r, g, b);
        }
    }
    Color32::from_rgb(255, 122, 0)
}

pub(crate) fn feodo_c2_coords(node: &argus_core::types::FeodoC2Node) -> Option<(f64, f64)> {
    let raw = node.country.as_deref()?.trim();
    if raw.is_empty() {
        return None;
    }
    let (base_lat, base_lon) = match raw.to_ascii_uppercase().as_str() {
        "US" | "UNITED STATES" => (38.9, -97.0),
        "RU" | "RUSSIA" | "RUSSIAN FEDERATION" => (55.75, 37.62),
        "CN" | "CHINA" => (35.86, 104.19),
        "DE" | "GERMANY" => (51.16, 10.45),
        "NL" | "NETHERLANDS" => (52.13, 5.29),
        "FR" | "FRANCE" => (46.22, 2.21),
        "GB" | "UK" | "UNITED KINGDOM" => (54.0, -2.5),
        "UA" | "UKRAINE" => (48.38, 31.16),
        "TR" | "TURKEY" | "TURKIYE" => (39.0, 35.2),
        "PL" | "POLAND" => (51.91, 19.14),
        "RO" | "ROMANIA" => (45.94, 24.96),
        "BG" | "BULGARIA" => (42.73, 25.48),
        "IT" | "ITALY" => (41.87, 12.56),
        "ES" | "SPAIN" => (40.46, -3.74),
        "SE" | "SWEDEN" => (60.12, 18.64),
        "FI" | "FINLAND" => (61.92, 25.74),
        "NO" | "NORWAY" => (60.47, 8.46),
        "CH" | "SWITZERLAND" => (46.81, 8.22),
        "CZ" | "CZECHIA" | "CZECH REPUBLIC" => (49.81, 15.47),
        "HU" | "HUNGARY" => (47.16, 19.50),
        "MD" | "MOLDOVA" => (47.41, 28.36),
        "BY" | "BELARUS" => (53.70, 27.95),
        "KZ" | "KAZAKHSTAN" => (48.01, 66.92),
        "IR" | "IRAN" => (32.42, 53.68),
        "IQ" | "IRAQ" => (33.22, 43.67),
        "SY" | "SYRIA" => (34.80, 38.99),
        "IL" | "ISRAEL" => (31.04, 34.85),
        "SA" | "SAUDI ARABIA" => (23.88, 45.07),
        "AE" | "UNITED ARAB EMIRATES" => (23.42, 53.84),
        "EG" | "EGYPT" => (26.82, 30.80),
        "ZA" | "SOUTH AFRICA" => (-30.55, 22.93),
        "NG" | "NIGERIA" => (9.08, 8.67),
        "IN" | "INDIA" => (20.59, 78.96),
        "PK" | "PAKISTAN" => (30.37, 69.34),
        "JP" | "JAPAN" => (36.20, 138.25),
        "KR" | "SOUTH KOREA" => (35.90, 127.76),
        "TW" | "TAIWAN" => (23.69, 120.96),
        "HK" | "HONG KONG" => (22.31, 114.16),
        "SG" | "SINGAPORE" => (1.35, 103.81),
        "VN" | "VIETNAM" => (14.05, 108.27),
        "TH" | "THAILAND" => (15.87, 100.99),
        "ID" | "INDONESIA" => (-0.78, 113.92),
        "AU" | "AUSTRALIA" => (-25.27, 133.77),
        "CA" | "CANADA" => (56.13, -106.34),
        "MX" | "MEXICO" => (23.63, -102.55),
        "BR" | "BRAZIL" => (-14.23, -51.92),
        "AR" | "ARGENTINA" => (-38.41, -63.61),
        "CO" | "COLOMBIA" => (4.57, -74.29),
        "CL" | "CHILE" => (-35.67, -71.54),
        "LT" | "LITHUANIA" => (55.16, 23.88),
        "LV" | "LATVIA" => (56.87, 24.60),
        "EE" | "ESTONIA" => (58.59, 25.01),
        "GR" | "GREECE" => (39.07, 21.82),
        "BE" | "BELGIUM" => (50.50, 4.46),
        "AT" | "AUSTRIA" => (47.51, 14.55),
        "PT" | "PORTUGAL" => (39.39, -8.22),
        "IE" | "IRELAND" => (53.41, -8.24),
        "DK" | "DENMARK" => (56.26, 9.50),
        _ => return None,
    };
    let mut h: u32 = 2166136261;
    for b in node.ip.as_bytes() {
        h ^= *b as u32;
        h = h.wrapping_mul(16777619);
    }
    let dlat = (((h & 0xFF) as f64) / 255.0 - 0.5) * 1.4;
    let dlon = ((((h >> 8) & 0xFF) as f64) / 255.0 - 0.5) * 1.8;
    Some((base_lat + dlat, base_lon + dlon))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_earclip_convex_and_concave_polygons() {
        // Konveks kare
        let square = [
            Pos2::new(0.0, 0.0),
            Pos2::new(100.0, 0.0),
            Pos2::new(100.0, 100.0),
            Pos2::new(0.0, 100.0),
        ];
        let sq_tris = triangulate_earclip(&square);
        assert_eq!(sq_tris.len(), 2);

        // İçbükey L-şekilli NOTAM poligonu (6 köşe -> 4 üçgen)
        let l_shape = [
            Pos2::new(0.0, 0.0),
            Pos2::new(120.0, 0.0),
            Pos2::new(120.0, 40.0),
            Pos2::new(40.0, 40.0),
            Pos2::new(40.0, 120.0),
            Pos2::new(0.0, 120.0),
        ];
        let l_tris = triangulate_earclip(&l_shape);
        assert_eq!(l_tris.len(), 4);

        // İçbükey U-şekilli poligon (saat yönünde sıralı, 8 köşe -> 6 üçgen)
        let u_shape_cw = [
            Pos2::new(0.0, 0.0),
            Pos2::new(0.0, 100.0),
            Pos2::new(30.0, 100.0),
            Pos2::new(30.0, 30.0),
            Pos2::new(70.0, 30.0),
            Pos2::new(70.0, 100.0),
            Pos2::new(100.0, 100.0),
            Pos2::new(100.0, 0.0),
        ];
        let u_tris = triangulate_earclip(&u_shape_cw);
        assert_eq!(u_tris.len(), 6);

        // Dejenere girdi güvenli boş dönmeli
        assert!(triangulate_earclip(&[Pos2::ZERO, Pos2::new(10.0, 0.0)]).is_empty());
    }
}
