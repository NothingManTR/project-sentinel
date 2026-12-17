use crate::icons::draw_micro_dart;
use crate::map::aircraft_icons::{
    classify_aircraft, classify_aircraft_fields, classify_vessel, classify_vessel_fields,
    draw_aircraft_3d, draw_satellite_3d, draw_vessel_3d,
};
use crate::map::layers::{
    feodo_c2_coords, is_trail_orbit_pattern, parse_hex_color, tar1090_altitude_color,
    MapOverlayCtx, PickCandidate,
};
use crate::map::projection::wrap_lon;
use crate::map::TacticalFilters;
use crate::theme::GuiPalette;
use argus_core::forensics::SpoofKind;
use argus_core::geo::dest_point;
use argus_core::state::AppState;
use argus_core::types::Domain;
use argus_runtime::straits_geo::{
    ADALAR_BUYUKADA, ADALAR_HEYBELI, BOGAZ_ANADOLU_VE_IZMIT, BOGAZ_AVRUPA_VE_HALIC,
    CANAKKALE_ANADOLU, CANAKKALE_AVRUPA,
};
use argus_runtime::world_vectors::{
    is_land_bitmap, NE_10M_REGIONAL_COASTS, NE_50M_BORDERS, NE_50M_COASTLINES, NE_50M_LAKES,
};
use chrono::{Datelike, Timelike, Utc};
use eframe::egui::epaint::Vertex;
use eframe::egui::{
    self, Align2, Color32, FontId, Mesh, Painter, Pos2, Rect, Shape, Stroke, Vec2,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GlobeLod {
    Macro,    // zoom < 2.2
    Regional, // 2.2 <= zoom < 5.0
    Tactical, // zoom >= 5.0
}

impl GlobeLod {
    #[inline]
    fn from_zoom(zoom: f64) -> Self {
        if zoom < 2.2 {
            Self::Macro
        } else if zoom < 5.0 {
            Self::Regional
        } else {
            Self::Tactical
        }
    }
}

struct GlobeOccupancyGrid {
    bounds: Rect,
    cell_w: f32,
    cell_h: f32,
    cols: usize,
    rows: usize,
    cells: Vec<bool>,
    placed: Vec<Rect>,
}

impl GlobeOccupancyGrid {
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

#[derive(Debug, Clone, Copy)]
pub struct GlobePoint {
    pub pos: Pos2,
    pub cos_c: f64,
    pub visible: bool,
}

pub struct TacticalGlobe {
    pub yaw_deg: f64,
    pub pitch_deg: f64,
    pub zoom: f64,
}

impl Default for TacticalGlobe {
    fn default() -> Self {
        Self::new()
    }
}

impl TacticalGlobe {
    pub fn new() -> Self {
        Self {
            yaw_deg: 29.0,
            pitch_deg: 36.0,
            zoom: 1.0,
        }
    }

    /// Hedef koordinata yumuşak veya anlık merkezleme yapar.
    pub fn center_on(&mut self, lat: f64, lon: f64, zoom: Option<f64>) {
        if lat.is_finite() && lon.is_finite() {
            self.pitch_deg = lat.clamp(-85.0, 85.0);
            self.yaw_deg = wrap_lon(lon);
        }
        if let Some(z) = zoom {
            self.zoom = z.clamp(0.55, 85.0);
        }
    }

    pub fn earth_radius(rect: Rect, zoom: f64) -> f32 {
        let base = rect.width().min(rect.height()) * 0.40;
        (base as f64 * zoom.clamp(0.55, 85.0)) as f32
    }

    /// Yörünge yüksekliği ölçek faktörü: `1.0 + (alt_km / 6371.0).clamp(0.04, 0.65)`
    #[inline]
    pub fn sat_radial_scale(alt_km: f64) -> f64 {
        let safe_alt = if alt_km.is_finite() { alt_km } else { 400.0 };
        1.0 + (safe_alt / 6371.0).clamp(0.04, 0.65)
    }

    #[inline]
    pub fn surface_cos_c(&self, lat_deg: f64, lon_deg: f64) -> f64 {
        let lat0 = self.pitch_deg.to_radians();
        let lon0 = self.yaw_deg.to_radians();
        let phi = lat_deg.to_radians();
        let dlam = lon_deg.to_radians() - lon0;
        lat0.sin() * phi.sin() + lat0.cos() * phi.cos() * dlam.cos()
    }

    #[allow(dead_code)]
    #[inline]
    pub fn is_surface_visible(&self, lat_deg: f64, lon_deg: f64) -> bool {
        self.surface_cos_c(lat_deg, lon_deg) > 0.0
    }

    /// 3B Ortografik projeksiyon (yüzey için `radial_scale = 1.0`, uydular için `sat_radial_scale(alt_km)`)
    pub fn project_point(
        &self,
        center: Pos2,
        earth_r: f32,
        lat_deg: f64,
        lon_deg: f64,
        radial_scale: f64,
    ) -> GlobePoint {
        let lat0 = self.pitch_deg.to_radians();
        let lon0 = self.yaw_deg.to_radians();
        let phi = lat_deg.to_radians();
        let dlam = lon_deg.to_radians() - lon0;

        let cos_c = lat0.sin() * phi.sin() + lat0.cos() * phi.cos() * dlam.cos();
        let x_norm = phi.cos() * dlam.sin();
        let y_norm = lat0.cos() * phi.sin() - lat0.sin() * phi.cos() * dlam.cos();

        let sx = center.x + (x_norm * (earth_r as f64) * radial_scale) as f32;
        let sy = center.y - (y_norm * (earth_r as f64) * radial_scale) as f32;

        let visible = if radial_scale <= 1.0001 {
            cos_c > 0.0
        } else {
            let proj_r_norm = ((x_norm * radial_scale).powi(2) + (y_norm * radial_scale).powi(2)).sqrt();
            cos_c > 0.0 || proj_r_norm >= 1.0
        };

        GlobePoint {
            pos: Pos2::new(sx, sy),
            cos_c,
            visible,
        }
    }

    /// Ters ortografik projeksiyon: ekran noktası küre üzerindeyse `(lat, lon)` döndürür.
    pub fn screen_to_lat_lon(&self, center: Pos2, earth_r: f32, pos: Pos2) -> Option<(f64, f64)> {
        let r = (earth_r as f64).max(1.0);
        let dx = (pos.x - center.x) as f64 / r;
        let dy = (center.y - pos.y) as f64 / r;
        let rho = (dx * dx + dy * dy).sqrt();
        if rho > 1.0 {
            return None;
        }
        if rho < 1e-9 {
            return Some((self.pitch_deg, wrap_lon(self.yaw_deg)));
        }
        let c = rho.clamp(-1.0, 1.0).asin();
        let lat0 = self.pitch_deg.to_radians();
        let lon0 = self.yaw_deg.to_radians();
        let lat = (c.cos() * lat0.sin() + (dy * c.sin() * lat0.cos()) / rho)
            .clamp(-1.0, 1.0)
            .asin();
        let lon = lon0 + (dx * c.sin()).atan2(rho * lat0.cos() * c.cos() - dy * lat0.sin() * c.sin());
        Some((lat.to_degrees(), wrap_lon(lon.to_degrees())))
    }

    pub fn handle_interaction(
        &mut self,
        rect: Rect,
        response: &egui::Response,
        ctx: &egui::Context,
        pointer_in_hud: bool,
        st: &mut AppState,
    ) {
        if response.dragged_by(egui::PointerButton::Primary) && !pointer_in_hud {
            let delta = response.drag_delta();
            if delta != Vec2::ZERO {
                st.follow_target_id = None;
                let sens = (0.32 / self.zoom).clamp(0.004, 0.45);
                self.yaw_deg = wrap_lon(self.yaw_deg - (delta.x as f64) * sens);
                self.pitch_deg = (self.pitch_deg + (delta.y as f64) * sens).clamp(-85.0, 85.0);
                st.map_center_lat = self.pitch_deg;
                st.map_center_lon = self.yaw_deg;
            }
        }
        if response.hovered() && !pointer_in_hud {
            let scroll_y = ctx.input(|i| i.smooth_scroll_delta.y);
            if scroll_y.abs() > 0.1 {
                let factor = (1.0 + (scroll_y as f64) * 0.0025).clamp(0.78, 1.32);
                self.zoom = (self.zoom * factor).clamp(0.55, 85.0);
            }
        }
        let _ = rect;
    }

    pub fn render(
        &self,
        painter: &Painter,
        rect: Rect,
        st: &AppState,
        filters: &TacticalFilters,
        overlay: &MapOverlayCtx<'_>,
        p: &GuiPalette,
    ) -> Vec<PickCandidate> {
        let center = rect.center();
        let earth_r = Self::earth_radius(rect, self.zoom);
        let lod = GlobeLod::from_zoom(self.zoom);
        let mut picks = Vec::with_capacity(512);

        // 1. Uzay Arka Planı & Yıldız Alanı
        painter.rect_filled(rect, 4.0, Color32::from_rgb(6, 9, 15));
        draw_starfield(painter, rect);

        // 2. Yumuşak 2-Halkalı Atmosferik Fresnel Kenar Parıltısı
        for (mult, alpha) in [(1.032_f32, 20u8), (1.010, 50)] {
            painter.circle_stroke(
                center,
                earth_r * mult,
                Stroke::new(
                    (earth_r * 0.020).clamp(1.5, 5.0),
                    Color32::from_rgba_unmultiplied(56, 178, 248, alpha),
                ),
            );
        }

        // 3. Küre Okyanus Tabanı (#080e18) + Dolgulu LAND_BITMAP (#131b27) + Güneş Limb Gölgeleme
        painter.circle_filled(center, earth_r, Color32::from_rgb(8, 14, 24));
        let (decl_rad, subsolar_lon) = solar_subpoint();
        self.draw_shaded_sphere_mesh(painter, center, earth_r, decl_rad, subsolar_lon);
        if self.zoom >= 4.0 {
            self.draw_local_uv_patch(painter, rect, center, earth_r, decl_rad, subsolar_lon);
        }

        // 4. 3B Enlem / Boylam Ağı (uyarlanabilir ince #142234 çizgi)
        self.draw_graticule(painter, rect, center, earth_r, p);

        // 5. Natural Earth Kıyı Şeritleri, Göller, Sınırlar & Boğazlar
        let coast_col = Color32::from_rgb(38, 75, 104);
        let border_col = Color32::from_rgba_unmultiplied(30, 44, 62, 145);
        let lake_col = Color32::from_rgba_unmultiplied(38, 75, 104, 115);
        let min_deg = (0.55 / self.zoom as f32).clamp(0.004, 0.6);
        self.draw_ne_3d(
            painter,
            rect,
            center,
            earth_r,
            NE_50M_COASTLINES,
            min_deg,
            Stroke::new(0.95, coast_col),
        );
        self.draw_ne_3d(
            painter,
            rect,
            center,
            earth_r,
            NE_50M_BORDERS,
            min_deg,
            Stroke::new(0.65, border_col),
        );
        if self.zoom >= 2.0 {
            let reg_min_deg = (0.28 / self.zoom as f32).clamp(0.003, 0.25);
            self.draw_ne_3d(
                painter,
                rect,
                center,
                earth_r,
                NE_10M_REGIONAL_COASTS,
                reg_min_deg,
                Stroke::new(0.95, coast_col),
            );
        }
        if self.zoom >= 3.0 {
            self.draw_ne_3d(
                painter,
                rect,
                center,
                earth_r,
                NE_50M_LAKES,
                min_deg * 0.6,
                Stroke::new(0.8, lake_col),
            );
            for seg in [
                BOGAZ_AVRUPA_VE_HALIC,
                BOGAZ_ANADOLU_VE_IZMIT,
                CANAKKALE_AVRUPA,
                CANAKKALE_ANADOLU,
                ADALAR_BUYUKADA,
                ADALAR_HEYBELI,
            ] {
                self.draw_polyline_3d(painter, center, earth_r, seg, 1.0005, Stroke::new(1.15, p.cyan));
            }
        }

        // 6. Güneş Terminatör Çizgisi (Alacakaranlık Sınırı)
        self.draw_terminator_curve(painter, center, earth_r, decl_rad, subsolar_lon);

        // SENTINEL v5: 3D Space Weather (D-RAP & Ovation Aurora Oval) & Weather Flow Streamlines
        if filters.show_space_wx {
            self.draw_space_wx_3d(painter, rect, center, earth_r, st);
        }
        if st.weather_flow_mode != 0 {
            overlay
                .weather_flow
                .draw_3d(painter, self, center, earth_r, rect, st.weather_flow_mode);
        }

        // Keskin atmosfer dış sınırı
        painter.circle_stroke(
            center,
            earth_r,
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(64, 156, 224, 96)),
        );

        let layers = st.geoint_layers;
        let layer_on = |bit: u32| (layers & (1u32 << bit)) != 0;
        let now = Utc::now();
        let mut placed_labels: Vec<Rect> = Vec::with_capacity(64);
        let mut callout_grid = GlobeOccupancyGrid::new(rect, 68.0, 20.0);

        // 7. Denizaltı Fiber Kabloları (Bit 8)
        if layer_on(8) {
            let cbl_col = Color32::from_rgba_unmultiplied(p.cyan.r(), p.cyan.g(), p.cyan.b(), 72);
            for cable in &st.subsea_cables {
                for seg in &cable.lines {
                    self.draw_polyline_3d(painter, center, earth_r, seg, 1.001, Stroke::new(0.85, cbl_col));
                }
            }
        }

        // 8. Büyük Çember Uçuş Yayları (Seçili hedef veya yakın bölgesel görünüm)
        if layer_on(0) {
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
                            self.draw_great_circle_arc_3d(
                                painter,
                                center,
                                earth_r,
                                olat,
                                olon,
                                dlat,
                                dlon,
                                Color32::from_rgba_unmultiplied(p.yellow.r(), p.yellow.g(), p.yellow.b(), 150),
                            );
                        }
                    }
                }
            } else if self.zoom >= 1.8 {
                for sched in st.flight_schedule_cache.values().take(20) {
                    if let (Some(olat), Some(olon), Some(dlat), Some(dlon)) = (
                        sched.origin_lat,
                        sched.origin_lon,
                        sched.dest_lat,
                        sched.dest_lon,
                    ) {
                        self.draw_great_circle_arc_3d(
                            painter,
                            center,
                            earth_r,
                            olat,
                            olon,
                            dlat,
                            dlon,
                            Color32::from_rgba_unmultiplied(56, 189, 248, 52),
                        );
                    }
                }
            }
            for pair in &st.aar_pairs {
                let gp = self.project_point(center, earth_r, pair.lat, pair.lon, 1.002);
                if gp.visible && rect.contains(gp.pos) {
                    painter.circle_stroke(gp.pos, 4.0, Stroke::new(1.0, p.yellow));
                }
            }
        }

        if layer_on(11) {
            let warn_stroke = Stroke::new(
                1.0,
                Color32::from_rgba_unmultiplied(p.yellow.r(), p.yellow.g(), p.yellow.b(), 170),
            );
            let mut notam_labels = 0usize;
            for w in &st.airspace_warnings {
                if w.polygon.len() >= 3 {
                    self.draw_geo_ring_3d(painter, center, earth_r, &w.polygon, 1.001, warn_stroke);
                } else {
                    let gp = self.project_point(center, earth_r, w.center_lat, w.center_lon, 1.001);
                    if gp.visible && rect.contains(gp.pos) {
                        painter.circle_stroke(gp.pos, 7.0, warn_stroke);
                    }
                }
                if self.zoom >= 4.5 && notam_labels < 10 {
                    let gp = self.project_point(center, earth_r, w.center_lat, w.center_lon, 1.001);
                    if gp.visible && rect.contains(gp.pos) {
                        let raw = if !w.fir_or_zone.trim().is_empty() {
                            w.fir_or_zone.trim()
                        } else {
                            w.kind.trim()
                        };
                        let short: String = raw.chars().take(18).collect();
                        let txt = format!("NOTAM {}", short);
                        let w_px = ((txt.chars().count() as f32) * 5.6 + 8.0).clamp(44.0, 128.0);
                        let lrect = Rect::from_center_size(gp.pos, Vec2::new(w_px, 14.0));
                        if callout_grid.try_claim(lrect, false) {
                            notam_labels += 1;
                            painter.text(
                                gp.pos,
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
                let gp = self.project_point(center, earth_r, mw.center_lat, mw.center_lon, 1.001);
                if gp.visible && rect.contains(gp.pos) {
                    painter.circle_stroke(gp.pos, 4.5, warn_stroke);
                }
            }
        }

        if layer_on(13) {
            let fl_stroke = Stroke::new(
                1.1,
                Color32::from_rgba_unmultiplied(p.red.r(), p.red.g(), p.red.b(), 185),
            );
            for fz in &st.frontline_zones {
                if fz.polygon.len() >= 3 {
                    self.draw_geo_ring_3d(painter, center, earth_r, &fz.polygon, 1.001, fl_stroke);
                }
            }
            let mut base_labels = 0usize;
            let base_stroke = Stroke::new(
                1.0,
                Color32::from_rgba_unmultiplied(p.yellow.r(), p.yellow.g(), p.yellow.b(), 190),
            );
            for base in &st.military_bases {
                let gp = self.project_point(center, earth_r, base.lat, base.lon, 1.001);
                if !gp.visible || !rect.contains(gp.pos) {
                    continue;
                }
                painter.rect_stroke(
                    Rect::from_center_size(gp.pos, Vec2::splat(6.0)),
                    1.0,
                    base_stroke,
                    egui::StrokeKind::Middle,
                );
                if self.zoom >= 4.5 && base_labels < 12 {
                    let short_name: String = base.name.chars().take(20).collect();
                    let w_px = ((short_name.chars().count() as f32) * 5.6 + 8.0).clamp(40.0, 132.0);
                    let lrect = Rect::from_min_size(
                        Pos2::new(gp.pos.x + 6.0, gp.pos.y - 7.0),
                        Vec2::new(w_px, 14.0),
                    );
                    if callout_grid.try_claim(lrect, false) {
                        base_labels += 1;
                        painter.text(
                            Pos2::new(gp.pos.x + 6.0, gp.pos.y),
                            Align2::LEFT_CENTER,
                            short_name,
                            FontId::monospace(9.0),
                            p.yellow,
                        );
                    }
                }
            }
        }

        if layer_on(17) {
            let fp_stroke = Stroke::new(1.0, Color32::from_rgb(240, 110, 40));
            for fp in &st.fire_perimeters {
                if fp.polygon.len() >= 3 {
                    self.draw_geo_ring_3d(painter, center, earth_r, &fp.polygon, 1.001, fp_stroke);
                } else {
                    let gp = self.project_point(center, earth_r, fp.center_lat, fp.center_lon, 1.001);
                    if gp.visible && rect.contains(gp.pos) {
                        painter.circle_filled(gp.pos, 3.0, Color32::from_rgb(240, 110, 40));
                    }
                }
            }
        }

        // 9. GPS Jamming, Füzyon, Deprem, Termal, Çatışma (3B Yüzey — temiz/minimal)
        if layer_on(9) {
            for &(lat, lon, _, _) in &st.gps_jamming_zones {
                let gp = self.project_point(center, earth_r, lat, lon, 1.0);
                if gp.visible && rect.contains(gp.pos) {
                    painter.circle_stroke(
                        gp.pos,
                        7.0,
                        Stroke::new(0.9, Color32::from_rgba_unmultiplied(p.red.r(), p.red.g(), p.red.b(), 165)),
                    );
                }
            }
        }
        if layer_on(10) {
            for fc in &st.fusion_clusters {
                let gp = self.project_point(center, earth_r, fc.lat, fc.lon, 1.0);
                if gp.visible && rect.contains(gp.pos) {
                    painter.circle_stroke(gp.pos, 9.0, Stroke::new(1.2, p.red));
                }
            }
        }
        if layer_on(4) {
            let fire_col = Color32::from_rgba_unmultiplied(245, 118, 42, 185);
            for f in st.firms_fires.iter() {
                let gp = self.project_point(center, earth_r, f.lat, f.lon, 1.0);
                if gp.visible && rect.contains(gp.pos) {
                    painter.circle_filled(gp.pos, 1.8, fire_col);
                }
            }
        }
        if layer_on(3) {
            for eq in st.earthquakes.iter() {
                let gp = self.project_point(center, earth_r, eq.lat, eq.lon, 1.0);
                if gp.visible && rect.contains(gp.pos) {
                    let r = (2.4_f32 + (eq.mag as f32) * 0.9_f32).clamp(2.6_f32, 10.0_f32);
                    let col = if eq.mag >= 5.0 { p.red } else { p.yellow };
                    painter.circle_stroke(gp.pos, r, Stroke::new(1.1, col));
                }
            }
        }
        if layer_on(5) {
            let acled_col = Color32::from_rgba_unmultiplied(p.red.r(), p.red.g(), p.red.b(), 180);
            for ev in st.acled_events.iter() {
                let gp = self.project_point(center, earth_r, ev.lat, ev.lon, 1.0);
                if gp.visible && rect.contains(gp.pos) {
                    let r = 2.8_f32;
                    let pts = vec![
                        Pos2::new(gp.pos.x, gp.pos.y - r),
                        Pos2::new(gp.pos.x + r, gp.pos.y),
                        Pos2::new(gp.pos.x, gp.pos.y + r),
                        Pos2::new(gp.pos.x - r, gp.pos.y),
                    ];
                    painter.add(Shape::convex_polygon(pts, acled_col, Stroke::NONE));
                }
            }
        }

        struct GlobeCallout {
            priority: u8,
            pos: Pos2,
            label: String,
            col: Color32,
            force: bool,
        }
        let mut callouts: Vec<GlobeCallout> = Vec::with_capacity(64);
        let dvr_snap = st.dvr.active_snapshot();

        // SENTINEL v5: 3D STAC EO Footprints, Viewshed Domes, CBRN Rings/Plumes, WSPR HF Arcs
        if filters.show_stac_footprints && !st.stac_scenes.is_empty() {
            self.draw_stac_footprints_3d(painter, center, earth_r, st, p);
        }
        if filters.show_viewshed_cbrn && !st.viewshed_sites.is_empty() {
            self.draw_viewshed_sites_3d(painter, rect, center, earth_r, &st.viewshed_sites, p);
        }
        if filters.show_viewshed_cbrn && !st.cbrn_sims.is_empty() {
            self.draw_cbrn_sims_3d(painter, rect, center, earth_r, &st.cbrn_sims, p);
        }
        if filters.show_wspr_arcs && !st.wspr_spots.is_empty() {
            self.draw_wspr_arcs_3d(painter, center, earth_r, &st.wspr_spots, p);
        }

        // 10. Deniz Hedefleri (AIS) — 3-Kademeli Kartografik LOD + 3B Ekstrüde Gemiler + DVR Playback
        if layer_on(1) {
            let civ_sea_dot = Color32::from_rgba_unmultiplied(16, 185, 129, 145);
            let civ_sea_vec = Color32::from_rgba_unmultiplied(16, 185, 129, 215);
            let (sea_cell_px, sea_cap) = match lod {
                GlobeLod::Macro => (11.0, 220),
                GlobeLod::Regional => (14.0, 240),
                GlobeLod::Tactical => (9.0, 320),
            };
            let mut sea_density_grid = MacroCellGrid::new(rect, sea_cell_px, sea_cap);
            let mut prio_sea = Vec::with_capacity(32);

            if let Some(snap) = dvr_snap {
                for tp in &snap.tracks {
                    if tp.domain != Domain::Sea || !tp.lat.is_finite() || !tp.lon.is_finite() {
                        continue;
                    }
                    let lat = tp.lat as f64;
                    let lon = tp.lon as f64;
                    if self.surface_cos_c(lat, lon) < -0.04 {
                        continue;
                    }
                    let is_watch = st.watchlist.contains(&tp.id);
                    if filters.military_only && !tp.is_military {
                        continue;
                    }
                    if filters.watchlist_only && !is_watch {
                        continue;
                    }
                    let gp = self.project_point(center, earth_r, lat, lon, 1.0);
                    if !gp.visible || !rect.contains(gp.pos) {
                        continue;
                    }
                    let v_cls = classify_vessel_fields(&tp.callsign, "", "", "", "", tp.is_military);
                    if (filters.vessel_class_mask & v_cls.bit()) == 0 {
                        continue;
                    }
                    let is_sel = st.selected_target_id.as_deref() == Some(tp.id.as_str());
                    let is_prio = is_sel || is_watch || tp.is_military;
                    if is_prio {
                        let sun_light = ((solar_cos_zenith(lat, lon, decl_rad, subsolar_lon) + 0.35) / 1.35)
                            .clamp(0.30, 1.0) as f32;
                        let col = if is_sel {
                            p.yellow
                        } else if tp.is_military {
                            p.red
                        } else {
                            p.yellow
                        };
                        draw_vessel_3d(
                            painter,
                            gp.pos,
                            if is_sel { 10.2 } else { 8.0 },
                            Some(tp.hdg_deg as f64),
                            gp.cos_c as f32,
                            sun_light,
                            v_cls,
                            col,
                            is_sel,
                        );
                        callouts.push(GlobeCallout {
                            priority: if is_sel { 4 } else if is_watch { 2 } else { 1 },
                            pos: gp.pos,
                            label: tp.callsign.clone(),
                            col,
                            force: is_sel,
                        });
                    } else if sea_density_grid.try_claim(gp.pos) {
                        painter.circle_filled(gp.pos, 2.0, civ_sea_dot);
                    }
                    if picks.len() < 2000 {
                        picks.push(PickCandidate {
                            pos: gp.pos,
                            id: tp.id.clone(),
                            is_air: false,
                        });
                    }
                }
            } else {
            for v in st.sea_targets.iter() {
                if self.surface_cos_c(v.geo.lat, v.geo.lon) < -0.04 {
                    continue;
                }
                let is_watch = st.watchlist.contains(&v.id);
                if !filters.matches_sea(v, is_watch) {
                    continue;
                }
                let (lat, lon) = v.extrapolated_pos(now);
                let gp = self.project_point(center, earth_r, lat, lon, 1.0);
                if !gp.visible || !rect.contains(gp.pos) {
                    continue;
                }
                let is_sel = st.selected_target_id.as_deref() == Some(v.id.as_str());
                let is_prio = is_sel || is_watch || v.is_military;

                let drawn = if is_prio {
                    let sun_light = ((solar_cos_zenith(lat, lon, decl_rad, subsolar_lon) + 0.35) / 1.35)
                        .clamp(0.30, 1.0) as f32;
                    prio_sea.push((v, gp, sun_light, is_sel, is_watch));
                    true
                } else if sea_density_grid.try_claim(gp.pos) {
                    let sun_light = ((solar_cos_zenith(lat, lon, decl_rad, subsolar_lon) + 0.35) / 1.35)
                        .clamp(0.30, 1.0) as f32;
                    let v_cls = classify_vessel(v);
                    match lod {
                        GlobeLod::Macro => {
                            painter.circle_filled(gp.pos, 2.0, civ_sea_dot);
                        }
                        GlobeLod::Regional => {
                            draw_vessel_3d(
                                painter,
                                gp.pos,
                                6.2,
                                v.heading_deg,
                                gp.cos_c as f32,
                                sun_light,
                                v_cls,
                                civ_sea_vec,
                                false,
                            );
                            if callouts.len() < 80 {
                                callouts.push(GlobeCallout {
                                    priority: 0,
                                    pos: gp.pos,
                                    label: v.callsign.clone(),
                                    col: p.green,
                                    force: false,
                                });
                            }
                        }
                        GlobeLod::Tactical => {
                            draw_vessel_3d(
                                painter,
                                gp.pos,
                                9.5,
                                v.heading_deg,
                                gp.cos_c as f32,
                                sun_light,
                                v_cls,
                                p.green,
                                false,
                            );
                            if callouts.len() < 120 {
                                callouts.push(GlobeCallout {
                                    priority: 0,
                                    pos: gp.pos,
                                    label: v.callsign.clone(),
                                    col: p.green,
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
                        pos: gp.pos,
                        id: v.id.clone(),
                        is_air: false,
                    });
                }
            }

            for (v, gp, sun_light, is_sel, is_watch) in prio_sea {
                let col = if is_sel {
                    p.yellow
                } else if v.is_military {
                    p.red
                } else {
                    p.yellow
                };
                let v_cls = classify_vessel(v);
                let sz = match lod {
                    GlobeLod::Macro => if is_sel { 8.5 } else { 6.0 },
                    GlobeLod::Regional => if is_sel { 9.5 } else { 7.6 },
                    GlobeLod::Tactical => if is_sel { 11.2 } else { 9.8 },
                };
                draw_vessel_3d(
                    painter,
                    gp.pos,
                    sz,
                    v.heading_deg,
                    gp.cos_c as f32,
                    sun_light,
                    v_cls,
                    col,
                    is_sel,
                );

                callouts.push(GlobeCallout {
                    priority: if is_sel { 4 } else if is_watch { 2 } else { 1 },
                    pos: gp.pos,
                    label: v.callsign.clone(),
                    col,
                    force: is_sel,
                });
            }
            }
        }

        // 11. Hava Hedefleri (ADS-B) — 3-Kademeli Kartografik LOD + Gerçek İrtifalı 3B Uçaklar + DVR Playback
        if layer_on(0) {
            if !overlay.dvr_selected_history.is_empty() {
                self.draw_polyline_3d(
                    painter,
                    center,
                    earth_r,
                    overlay.dvr_selected_history,
                    1.005,
                    Stroke::new(1.8, p.yellow),
                );
            }
            if filters.show_forensics && dvr_snap.is_none() {
                self.draw_forensics_trails_3d(painter, rect, center, earth_r, st);
            }

            let civ_air_dart = Color32::from_rgba_unmultiplied(56, 189, 248, 115);
            let civ_air_vec = Color32::from_rgba_unmultiplied(56, 189, 248, 215);
            let (air_cell_px, air_cap) = match lod {
                GlobeLod::Macro => (11.0, 280),
                GlobeLod::Regional => (16.0, 260),
                GlobeLod::Tactical => (10.0, 380),
            };
            let mut air_density_grid = MacroCellGrid::new(rect, air_cell_px, air_cap);
            let mut prio_air = Vec::with_capacity(64);
            let screen_bounds = rect.expand(48.0);

            if let Some(snap) = dvr_snap {
                for tp in &snap.tracks {
                    if tp.domain != Domain::Air || !tp.lat.is_finite() || !tp.lon.is_finite() {
                        continue;
                    }
                    let lat = tp.lat as f64;
                    let lon = tp.lon as f64;
                    if self.surface_cos_c(lat, lon) < -0.04 {
                        continue;
                    }
                    let is_watch = st.watchlist.contains(&tp.id);
                    if filters.military_only && !tp.is_military {
                        continue;
                    }
                    if filters.emergency_only || (filters.watchlist_only && !is_watch) {
                        continue;
                    }
                    let ground_gp = self.project_point(center, earth_r, lat, lon, 1.0);
                    if !ground_gp.visible || !screen_bounds.contains(ground_gp.pos) {
                        continue;
                    }
                    let alt_m = if tp.alt_m.is_finite() { tp.alt_m as f64 } else { 9500.0 };
                    let air_scale = 1.0 + (alt_m / 12000.0).clamp(0.004, 0.028);
                    let air_gp = self.project_point(center, earth_r, lat, lon, air_scale);
                    if !air_gp.visible || !screen_bounds.contains(air_gp.pos) {
                        continue;
                    }
                    let a_cls = classify_aircraft_fields(
                        &tp.callsign,
                        "",
                        "",
                        "",
                        tp.is_military,
                        Some(alt_m),
                        Some(tp.spd_kts as f64),
                    );
                    if (filters.aircraft_class_mask & a_cls.bit()) == 0 {
                        continue;
                    }
                    let is_sel = st.selected_target_id.as_deref() == Some(tp.id.as_str());
                    let is_prio = is_sel || is_watch || tp.is_military;
                    if is_prio {
                        let sun_light = ((solar_cos_zenith(lat, lon, decl_rad, subsolar_lon) + 0.35) / 1.35)
                            .clamp(0.30, 1.0) as f32;
                        let col = if is_sel {
                            p.yellow
                        } else if tp.is_military {
                            p.red
                        } else {
                            p.yellow
                        };
                        draw_aircraft_3d(
                            painter,
                            ground_gp.pos,
                            air_gp.pos,
                            if is_sel { 11.2 } else { 8.5 },
                            Some(tp.hdg_deg as f64),
                            air_gp.cos_c as f32,
                            sun_light,
                            a_cls,
                            col,
                            is_sel,
                        );
                        callouts.push(GlobeCallout {
                            priority: if is_sel { 4 } else if is_watch { 2 } else { 1 },
                            pos: air_gp.pos,
                            label: tp.callsign.clone(),
                            col,
                            force: is_sel,
                        });
                    } else if air_density_grid.try_claim(air_gp.pos) {
                        draw_micro_dart(
                            painter,
                            air_gp.pos,
                            1.7,
                            Some(tp.hdg_deg as f64),
                            civ_air_dart,
                        );
                    }
                    if picks.len() < 4000 {
                        picks.push(PickCandidate {
                            pos: air_gp.pos,
                            id: tp.id.clone(),
                            is_air: true,
                        });
                    }
                }
            } else {
            for a in st.air_targets.iter() {
                // Fast far-hemisphere reject before expensive filtering, trig, or classification
                if self.surface_cos_c(a.geo.lat, a.geo.lon) < -0.04 {
                    continue;
                }
                let is_watch = st.watchlist.contains(&a.id);
                if !filters.matches_air(a, is_watch) {
                    continue;
                }
                let (lat, lon) = a.extrapolated_pos(now);
                let ground_gp = self.project_point(center, earth_r, lat, lon, 1.0);
                if !ground_gp.visible || !screen_bounds.contains(ground_gp.pos) {
                    continue;
                }
                let alt_m = a.geo.alt_m.filter(|v| v.is_finite()).unwrap_or(9500.0);
                let air_scale = 1.0 + (alt_m / 12000.0).clamp(0.004, 0.028);
                let air_gp = self.project_point(center, earth_r, lat, lon, air_scale);
                if !air_gp.visible || !screen_bounds.contains(air_gp.pos) {
                    continue;
                }
                let is_sel = st.selected_target_id.as_deref() == Some(a.id.as_str());
                let is_emerg = matches!(a.squawk.as_deref(), Some("7500" | "7600" | "7700"));
                let is_prio = is_sel || is_emerg || is_watch || a.is_military;

                let drawn = if is_prio {
                    let sun_light = ((solar_cos_zenith(lat, lon, decl_rad, subsolar_lon) + 0.35) / 1.35)
                        .clamp(0.30, 1.0) as f32;
                    prio_air.push((a, ground_gp.pos, air_gp, sun_light, is_sel, is_emerg, is_watch));
                    true
                } else if air_density_grid.try_claim(air_gp.pos) {
                    let a_cls = classify_aircraft(a);
                    match lod {
                        GlobeLod::Macro => {
                            draw_micro_dart(painter, air_gp.pos, 1.7, a.heading_deg, civ_air_dart);
                        }
                        GlobeLod::Regional => {
                            let sun_light = ((solar_cos_zenith(lat, lon, decl_rad, subsolar_lon) + 0.35) / 1.35)
                                .clamp(0.30, 1.0) as f32;
                            draw_aircraft_3d(
                                painter,
                                ground_gp.pos,
                                air_gp.pos,
                                7.2,
                                a.heading_deg,
                                air_gp.cos_c as f32,
                                sun_light,
                                a_cls,
                                civ_air_vec,
                                false,
                            );
                            if callouts.len() < 120 {
                                callouts.push(GlobeCallout {
                                    priority: 0,
                                    pos: air_gp.pos,
                                    label: a.callsign.clone(),
                                    col: p.cyan,
                                    force: false,
                                });
                            }
                        }
                        GlobeLod::Tactical => {
                            let sun_light = ((solar_cos_zenith(lat, lon, decl_rad, subsolar_lon) + 0.35) / 1.35)
                                .clamp(0.30, 1.0) as f32;
                            draw_aircraft_3d(
                                painter,
                                ground_gp.pos,
                                air_gp.pos,
                                10.0,
                                a.heading_deg,
                                air_gp.cos_c as f32,
                                sun_light,
                                a_cls,
                                p.cyan,
                                false,
                            );
                            if callouts.len() < 160 {
                                callouts.push(GlobeCallout {
                                    priority: 0,
                                    pos: air_gp.pos,
                                    label: a.callsign.clone(),
                                    col: p.cyan,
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
                        pos: air_gp.pos,
                        id: a.id.clone(),
                        is_air: true,
                    });
                }
            }

            for (a, ground_pos, air_gp, sun_light, is_sel, is_emerg, is_watch) in prio_air {
                let col = if is_sel {
                    p.yellow
                } else if is_emerg || a.is_military {
                    p.red
                } else {
                    p.yellow
                };
                let a_cls = classify_aircraft(a);
                let sz = match lod {
                    GlobeLod::Macro => if is_sel { 9.0 } else { 6.5 },
                    GlobeLod::Regional => if is_sel { 10.5 } else { 8.2 },
                    GlobeLod::Tactical => if is_sel { 12.0 } else { 10.2 },
                };
                draw_aircraft_3d(
                    painter,
                    ground_pos,
                    air_gp.pos,
                    sz,
                    a.heading_deg,
                    air_gp.cos_c as f32,
                    sun_light,
                    a_cls,
                    col,
                    is_sel,
                );

                callouts.push(GlobeCallout {
                    priority: if is_sel {
                        4
                    } else if is_emerg {
                        3
                    } else if is_watch {
                        2
                    } else {
                        1
                    },
                    pos: air_gp.pos,
                    label: a.callsign.clone(),
                    col,
                    force: is_sel,
                });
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
                        painter.circle_stroke(
                            air_gp.pos,
                            13.0,
                            Stroke::new(1.1, Color32::from_rgb(245, 158, 11)),
                        );
                    }
                }
            }
            }
        }

        // SENTINEL v5: 3D Forensics Markers & Feodo C2
        if filters.show_forensics {
            self.draw_forensics_markers_3d(painter, rect, center, earth_r, st, p);
        }
        if filters.show_feodo_c2 && !st.feodo_c2s.is_empty() {
            self.draw_feodo_c2_3d(painter, rect, center, earth_r, st, p);
        }

        // Çakışma Engelleyici Etiketler (68x20px OccupancyGrid)
        if !callouts.is_empty() {
            callouts.sort_by_key(|c| std::cmp::Reverse(c.priority));
            let max_callouts = match lod {
                GlobeLod::Macro => 10usize,
                GlobeLod::Regional => 24usize,
                GlobeLod::Tactical => 40usize,
            };
            let mut drawn = 0usize;
            for c in callouts {
                if !c.force && drawn >= max_callouts {
                    break;
                }
                if c.label.trim().is_empty() {
                    continue;
                }
                let w = ((c.label.chars().count() as f32) * 5.8 + 10.0).clamp(40.0, 96.0);
                let lrect = Rect::from_min_size(Pos2::new(c.pos.x + 8.0, c.pos.y - 9.0), Vec2::new(w, 18.0));
                if callout_grid.try_claim(lrect, c.force) {
                    drawn += 1;
                    painter.text(
                        Pos2::new(c.pos.x + 8.0, c.pos.y),
                        Align2::LEFT_CENTER,
                        &c.label,
                        FontId::monospace(9.5),
                        c.col,
                    );
                }
            }
        }

        // 12. Gerçek İrtifa 3B SGP4 Uydu Yörüngeleri (İnce alpha=65 yay + Nadir Düşüm)
        if layer_on(2) {
            let mut sat_labels: Vec<(bool, Pos2, String, Color32)> = Vec::new();
            for sat in &st.satellites {
                let r_scale = Self::sat_radial_scale(sat.alt_km);
                let is_sel = st.selected_target_id.as_deref() == Some(sat.name.as_str());
                let orb_pt = self.project_point(center, earth_r, sat.lat, sat.lon, r_scale);
                let nadir_pt = self.project_point(center, earth_r, sat.lat, sat.lon, 1.0);

                // Yörünge yer izi yayı (alpha=65 ince çizgi)
                if sat.ground_track.len() >= 2 && (is_sel || self.zoom >= 0.8) {
                    let track_col = Color32::from_rgba_unmultiplied(
                        p.magenta.r(),
                        p.magenta.g(),
                        p.magenta.b(),
                        if is_sel { 180 } else { 65 },
                    );
                    let mut seg_pts: Vec<Pos2> = Vec::with_capacity(sat.ground_track.len());
                    for &(tlat, tlon) in &sat.ground_track {
                        let tp = self.project_point(center, earth_r, tlat, tlon, r_scale);
                        if tp.visible {
                            if let Some(&prev) = seg_pts.last() {
                                if prev.distance(tp.pos) > earth_r * 0.45 {
                                    if seg_pts.len() >= 2 {
                                        painter.add(Shape::line(
                                            std::mem::take(&mut seg_pts),
                                            Stroke::new(if is_sel { 1.3 } else { 0.85 }, track_col),
                                        ));
                                    } else {
                                        seg_pts.clear();
                                    }
                                }
                            }
                            seg_pts.push(tp.pos);
                        } else if seg_pts.len() >= 2 {
                            painter.add(Shape::line(
                                std::mem::take(&mut seg_pts),
                                Stroke::new(if is_sel { 1.3 } else { 0.85 }, track_col),
                            ));
                        } else {
                            seg_pts.clear();
                        }
                    }
                    if seg_pts.len() >= 2 {
                        painter.add(Shape::line(
                            seg_pts,
                            Stroke::new(if is_sel { 1.3 } else { 0.85 }, track_col),
                        ));
                    }
                }

                if !orb_pt.visible || !rect.expand(40.0).contains(orb_pt.pos) {
                    continue;
                }

                // Yüzey Nadir Düşüm Çizgisi ve 3B Uydu Gövdesi
                let nadir_screen = if nadir_pt.visible { nadir_pt.pos } else { orb_pt.pos };
                let orbit_angle_rad = sat
                    .ground_track
                    .first()
                    .map(|&(tlat, tlon)| {
                        let tp = self.project_point(center, earth_r, tlat, tlon, r_scale);
                        let d = tp.pos - orb_pt.pos;
                        if d.length_sq() > 1.0 {
                            d.y.atan2(d.x)
                        } else {
                            (sat.az_deg as f32).to_radians()
                        }
                    })
                    .unwrap_or_else(|| (sat.az_deg as f32).to_radians());

                draw_satellite_3d(
                    painter,
                    nadir_screen,
                    orb_pt.pos,
                    if is_sel { 13.5 } else { 10.0 },
                    orbit_angle_rad,
                    if is_sel { p.yellow } else { p.magenta },
                    is_sel,
                );
                if is_sel || self.zoom >= 0.85 {
                    sat_labels.push((
                        is_sel,
                        orb_pt.pos,
                        format!("{} ({:.0}km)", sat.name, sat.alt_km),
                        if is_sel { p.yellow } else { p.magenta },
                    ));
                }
            }

            sat_labels.sort_by_key(|(is_sel, _, _, _)| std::cmp::Reverse(*is_sel));
            let mut sat_lbl_count = 0usize;
            for (is_sel, pos, txt, col) in sat_labels {
                if !is_sel && sat_lbl_count >= 12 {
                    break;
                }
                let lpos = Pos2::new(pos.x + 8.0, pos.y - 16.0);
                if is_sel || try_place_label(&mut placed_labels, lpos, &txt, 9.0) {
                    sat_lbl_count += 1;
                    painter.text(
                        Pos2::new(pos.x + 8.0, pos.y - 4.0),
                        Align2::LEFT_BOTTOM,
                        txt,
                        FontId::monospace(9.0),
                        col,
                    );
                }
            }
        }

        // 13. Gözlem İstasyonu
        let st_pt = self.project_point(center, earth_r, st.station_lat, st.station_lon, 1.0);
        if st_pt.visible {
            painter.circle_stroke(st_pt.pos, 5.0, Stroke::new(1.2, p.green));
            painter.line_segment(
                [Pos2::new(st_pt.pos.x - 6.0, st_pt.pos.y), Pos2::new(st_pt.pos.x + 6.0, st_pt.pos.y)],
                Stroke::new(1.0, p.green),
            );
            painter.line_segment(
                [Pos2::new(st_pt.pos.x, st_pt.pos.y - 6.0), Pos2::new(st_pt.pos.x, st_pt.pos.y + 6.0)],
                Stroke::new(1.0, p.green),
            );
        }

        picks
    }

    fn draw_shaded_sphere_mesh(
        &self,
        painter: &Painter,
        center: Pos2,
        earth_r: f32,
        decl_rad: f64,
        subsolar_lon: f64,
    ) {
        const LAT_DIVS: usize = 54;
        const LON_DIVS: usize = 108;

        let tex = get_or_build_earth_texture(painter.ctx());
        let mut mesh = Mesh::with_texture(tex.id());

        let cols = LON_DIVS + 1;
        let rows = LAT_DIVS + 1;
        let mut cos_c_grid = vec![0.0_f64; rows * cols];
        let mut vert_idx = vec![u32::MAX; rows * cols];

        for ilat in 0..rows {
            let lat = -90.0 + (ilat as f64) * (180.0 / LAT_DIVS as f64);
            for ilon in 0..cols {
                let lon = -180.0 + (ilon as f64) * (360.0 / LON_DIVS as f64);
                cos_c_grid[ilat * cols + ilon] = self.surface_cos_c(lat, lon);
            }
        }

        let mut get_or_insert = |ilat: usize, ilon: usize| -> u32 {
            let slot = ilat * cols + ilon;
            if vert_idx[slot] != u32::MAX {
                return vert_idx[slot];
            }
            let lat = -90.0 + (ilat as f64) * (180.0 / LAT_DIVS as f64);
            let lon = -180.0 + (ilon as f64) * (360.0 / LON_DIVS as f64);
            let cos_c = cos_c_grid[slot];
            let pos = self.project_clamped_limb(center, earth_r, lat, lon);
            let uv = Pos2::new(
                ((lon + 180.0) / 360.0) as f32,
                ((90.0 - lat) / 180.0) as f32,
            );

            let cos_sun = solar_cos_zenith(lat, lon, decl_rad, subsolar_lon);
            let day_t = smoothstep(-0.18, 0.14, cos_sun) as f32;
            let sun_mul = 0.52 + 0.48 * day_t;
            let limb = (0.58 + 0.42 * cos_c.max(0.0).sqrt()) as f32;
            let dusk = (1.0 - (cos_sun.abs() / 0.16).min(1.0)) as f32 * 0.14;
            let mul = sun_mul * limb;

            let color = Color32::from_rgb(
                (mul * 255.0 + dusk * 28.0).clamp(0.0, 255.0) as u8,
                (mul * 255.0 + dusk * 22.0).clamp(0.0, 255.0) as u8,
                (mul * 255.0 + dusk * 42.0).clamp(0.0, 255.0) as u8,
            );

            let idx = mesh.vertices.len() as u32;
            mesh.vertices.push(Vertex { pos, uv, color });
            vert_idx[slot] = idx;
            idx
        };

        for ilat in 0..LAT_DIVS {
            for ilon in 0..LON_DIVS {
                let c00 = cos_c_grid[ilat * cols + ilon];
                let c01 = cos_c_grid[ilat * cols + ilon + 1];
                let c10 = cos_c_grid[(ilat + 1) * cols + ilon];
                let c11 = cos_c_grid[(ilat + 1) * cols + ilon + 1];
                if c00 <= -0.06 && c01 <= -0.06 && c10 <= -0.06 && c11 <= -0.06 {
                    continue;
                }
                let v00 = get_or_insert(ilat, ilon);
                let v01 = get_or_insert(ilat, ilon + 1);
                let v10 = get_or_insert(ilat + 1, ilon);
                let v11 = get_or_insert(ilat + 1, ilon + 1);
                mesh.indices
                    .extend_from_slice(&[v00, v01, v11, v00, v11, v10]);
            }
        }

        if !mesh.vertices.is_empty() {
            painter.add(Shape::mesh(mesh));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_local_uv_patch(
        &self,
        painter: &Painter,
        rect: Rect,
        center: Pos2,
        earth_r: f32,
        decl_rad: f64,
        subsolar_lon: f64,
    ) {
        const GRID_N: usize = 36;
        let tex = get_or_build_earth_texture(painter.ctx());
        let half_diag_px = (rect.width().hypot(rect.height()) * 0.56) as f64;
        let max_sin = (half_diag_px / (earth_r as f64).max(1.0)).clamp(0.015, 0.96);
        let span_lat = max_sin.asin().to_degrees().clamp(1.0, 36.0);
        let cos_lat0 = self.pitch_deg.to_radians().cos().abs().max(0.2);
        let span_lon = (span_lat / cos_lat0).clamp(1.0, 75.0);

        let lat_min = (self.pitch_deg - span_lat).clamp(-89.5, 89.5);
        let lat_max = (self.pitch_deg + span_lat).clamp(-89.5, 89.5);
        if lat_max <= lat_min {
            return;
        }

        let lon_raw_min = self.yaw_deg - span_lon;
        let lon_raw_max = self.yaw_deg + span_lon;
        let mut ranges: Vec<(f64, f64)> = Vec::with_capacity(2);
        if lon_raw_min < -180.0 {
            ranges.push((lon_raw_min + 360.0, 180.0));
            ranges.push((-180.0, lon_raw_max));
        } else if lon_raw_max > 180.0 {
            ranges.push((lon_raw_min, 180.0));
            ranges.push((-180.0, lon_raw_max - 360.0));
        } else {
            ranges.push((lon_raw_min, lon_raw_max));
        }

        for (lon_min, lon_max) in ranges {
            if lon_max <= lon_min {
                continue;
            }
            let mut mesh = Mesh::with_texture(tex.id());
            let cols = GRID_N + 1;
            let rows = GRID_N + 1;
            for ilat in 0..rows {
                let lat = lat_min + (ilat as f64 / GRID_N as f64) * (lat_max - lat_min);
                for ilon in 0..cols {
                    let lon = lon_min + (ilon as f64 / GRID_N as f64) * (lon_max - lon_min);
                    let gp = self.project_point(center, earth_r, lat, lon, 1.0);
                    let pos = if gp.cos_c >= 0.0 {
                        gp.pos
                    } else {
                        self.project_clamped_limb(center, earth_r, lat, lon)
                    };
                    let uv = Pos2::new(
                        ((lon + 180.0) / 360.0).clamp(0.0, 1.0) as f32,
                        ((90.0 - lat) / 180.0).clamp(0.0, 1.0) as f32,
                    );
                    let cos_sun = solar_cos_zenith(lat, lon, decl_rad, subsolar_lon);
                    let day_t = smoothstep(-0.18, 0.14, cos_sun) as f32;
                    let sun_mul = 0.52 + 0.48 * day_t;
                    let limb = (0.58 + 0.42 * gp.cos_c.max(0.0).sqrt()) as f32;
                    let dusk = (1.0 - (cos_sun.abs() / 0.16).min(1.0)) as f32 * 0.14;
                    let mul = sun_mul * limb;
                    let color = Color32::from_rgb(
                        (mul * 255.0 + dusk * 28.0).clamp(0.0, 255.0) as u8,
                        (mul * 255.0 + dusk * 22.0).clamp(0.0, 255.0) as u8,
                        (mul * 255.0 + dusk * 42.0).clamp(0.0, 255.0) as u8,
                    );
                    mesh.vertices.push(Vertex { pos, uv, color });
                }
            }
            for ilat in 0..GRID_N {
                for ilon in 0..GRID_N {
                    let v00 = (ilat * cols + ilon) as u32;
                    let v01 = v00 + 1;
                    let v10 = ((ilat + 1) * cols + ilon) as u32;
                    let v11 = v10 + 1;
                    mesh.indices
                        .extend_from_slice(&[v00, v01, v11, v00, v11, v10]);
                }
            }
            painter.add(Shape::mesh(mesh));
        }
    }

    fn project_clamped_limb(
        &self,
        center: Pos2,
        earth_r: f32,
        lat_deg: f64,
        lon_deg: f64,
    ) -> Pos2 {
        let gp = self.project_point(center, earth_r, lat_deg, lon_deg, 1.0);
        if gp.cos_c >= 0.0 {
            return gp.pos;
        }
        let v = gp.pos - center;
        let len = v.length().max(1e-4);
        center + v * (earth_r / len)
    }

    fn draw_graticule(
        &self,
        painter: &Painter,
        rect: Rect,
        center: Pos2,
        earth_r: f32,
        _p: &GuiPalette,
    ) {
        let col = Color32::from_rgba_unmultiplied(20, 34, 52, 165);
        let stroke = Stroke::new(0.6, col);
        let step = if self.zoom >= 25.0 {
            1
        } else if self.zoom >= 10.0 {
            2
        } else if self.zoom >= 3.0 {
            5
        } else if self.zoom >= 2.0 {
            10
        } else {
            20
        };
        let along_step = if self.zoom >= 10.0 {
            1
        } else if self.zoom >= 3.0 {
            2
        } else {
            4
        };

        let (lat_lo, lat_hi, lon_lo, lon_hi) = if self.zoom >= 3.0 {
            let half_diag_px = (rect.width().hypot(rect.height()) * 0.6) as f64;
            let span_lat = (half_diag_px / (earth_r as f64).max(1.0))
                .clamp(0.02, 1.0)
                .asin()
                .to_degrees()
                + (step as f64) * 2.0;
            let cos_lat0 = self.pitch_deg.to_radians().cos().abs().max(0.2);
            let span_lon = (span_lat / cos_lat0).min(180.0) + (step as f64) * 2.0;
            (
                ((self.pitch_deg - span_lat).floor() as i32).max(-84),
                ((self.pitch_deg + span_lat).ceil() as i32).min(84),
                (self.yaw_deg - span_lon).floor() as i32,
                (self.yaw_deg + span_lon).ceil() as i32,
            )
        } else {
            (-84, 84, -180, 179)
        };

        let mut lon_cur = (lon_lo as f64 / step as f64).floor() as i32 * step;
        while lon_cur <= lon_hi {
            let lon_wrapped = wrap_lon(lon_cur as f64);
            let mut pts = Vec::with_capacity(48);
            let mut lat = lat_lo;
            while lat <= lat_hi {
                let gp = self.project_point(center, earth_r, lat as f64, lon_wrapped, 1.0);
                if gp.visible && rect.expand(120.0).contains(gp.pos) {
                    pts.push(gp.pos);
                } else if pts.len() >= 2 {
                    painter.add(Shape::line(std::mem::take(&mut pts), stroke));
                } else {
                    pts.clear();
                }
                lat += along_step;
            }
            if pts.len() >= 2 {
                painter.add(Shape::line(pts, stroke));
            }
            lon_cur += step;
        }

        let lat_grid_lo = lat_lo.max(-80);
        let lat_grid_hi = lat_hi.min(80);
        let mut lat_cur = (lat_grid_lo as f64 / step as f64).floor() as i32 * step;
        while lat_cur <= lat_grid_hi {
            let mut pts = Vec::with_capacity(96);
            let mut lon = lon_lo;
            while lon <= lon_hi {
                let gp = self.project_point(center, earth_r, lat_cur as f64, wrap_lon(lon as f64), 1.0);
                if gp.visible && rect.expand(120.0).contains(gp.pos) {
                    pts.push(gp.pos);
                } else if pts.len() >= 2 {
                    painter.add(Shape::line(std::mem::take(&mut pts), stroke));
                } else {
                    pts.clear();
                }
                lon += along_step;
            }
            if pts.len() >= 2 {
                painter.add(Shape::line(pts, stroke));
            }
            lat_cur += step;
        }
    }

    #[allow(clippy::too_many_arguments, clippy::type_complexity)]
    fn draw_ne_3d(
        &self,
        painter: &Painter,
        rect: Rect,
        center: Pos2,
        earth_r: f32,
        dataset: &[(f32, f32, f32, f32, &[(f32, f32)])],
        min_deg: f32,
        stroke: Stroke,
    ) {
        let view = rect.expand(220.0);
        for &(bx1, by1, bx2, by2, pts) in dataset {
            if pts.len() < 2 {
                continue;
            }
            let mid_lon = ((bx1 + bx2) * 0.5) as f64;
            let mid_lat = ((by1 + by2) * 0.5) as f64;
            let span = ((bx2 - bx1).abs()).max((by2 - by1).abs());
            if span < 35.0 && self.surface_cos_c(mid_lat, mid_lon) < -0.35 {
                continue;
            }

            let mut poly: Vec<Pos2> = Vec::with_capacity(pts.len().min(64));
            let mut prev_deg = pts[0];
            let last_idx = pts.len() - 1;

            for (i, &cur) in pts.iter().enumerate() {
                if i != 0
                    && i != last_idx
                    && (cur.0 - prev_deg.0).abs() < min_deg
                    && (cur.1 - prev_deg.1).abs() < min_deg
                {
                    continue;
                }
                prev_deg = cur;
                let gp = self.project_point(center, earth_r, cur.1 as f64, cur.0 as f64, 1.0);
                if gp.visible && view.contains(gp.pos) {
                    if let Some(&last_px) = poly.last() {
                        if last_px.distance(gp.pos) > earth_r * 0.45 {
                            if poly.len() >= 2 {
                                painter.add(Shape::line(std::mem::take(&mut poly), stroke));
                            } else {
                                poly.clear();
                            }
                        }
                    }
                    poly.push(gp.pos);
                } else if poly.len() >= 2 {
                    painter.add(Shape::line(std::mem::take(&mut poly), stroke));
                } else {
                    poly.clear();
                }
            }
            if poly.len() >= 2 {
                painter.add(Shape::line(poly, stroke));
            }
        }
    }

    fn draw_geo_ring_3d(
        &self,
        painter: &Painter,
        center: Pos2,
        earth_r: f32,
        ring: &[(f64, f64)],
        radial_scale: f64,
        stroke: Stroke,
    ) {
        if ring.len() < 2 {
            return;
        }
        let mut poly: Vec<Pos2> = Vec::with_capacity(ring.len() + 1);
        let mut prev_lon: Option<f64> = None;
        for &(lon, lat) in ring.iter().chain(ring.first()) {
            if let Some(pl) = prev_lon {
                if (lon - pl).abs() > 180.0 {
                    if poly.len() >= 2 {
                        painter.add(Shape::line(std::mem::take(&mut poly), stroke));
                    } else {
                        poly.clear();
                    }
                }
            }
            prev_lon = Some(lon);
            let gp = self.project_point(center, earth_r, lat, lon, radial_scale);
            if gp.visible {
                if let Some(&last_px) = poly.last() {
                    if last_px.distance(gp.pos) > earth_r * 0.45 {
                        if poly.len() >= 2 {
                            painter.add(Shape::line(std::mem::take(&mut poly), stroke));
                        } else {
                            poly.clear();
                        }
                    }
                }
                poly.push(gp.pos);
            } else if poly.len() >= 2 {
                painter.add(Shape::line(std::mem::take(&mut poly), stroke));
            } else {
                poly.clear();
            }
        }
        if poly.len() >= 2 {
            painter.add(Shape::line(poly, stroke));
        }
    }

    fn draw_polyline_3d(
        &self,
        painter: &Painter,
        center: Pos2,
        earth_r: f32,
        seg: &[(f64, f64)],
        radial_scale: f64,
        stroke: Stroke,
    ) {
        let mut poly: Vec<Pos2> = Vec::with_capacity(seg.len());
        for &(lon, lat) in seg {
            let gp = self.project_point(center, earth_r, lat, lon, radial_scale);
            if gp.visible {
                poly.push(gp.pos);
            } else if poly.len() >= 2 {
                painter.add(Shape::line(std::mem::take(&mut poly), stroke));
            } else {
                poly.clear();
            }
        }
        if poly.len() >= 2 {
            painter.add(Shape::line(poly, stroke));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_great_circle_arc_3d(
        &self,
        painter: &Painter,
        center: Pos2,
        earth_r: f32,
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
        let steps = 24usize;
        let mut pts = Vec::with_capacity(steps + 1);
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
            let arch = 1.0 + 0.025 * (std::f64::consts::PI * t).sin();
            let gp = self.project_point(center, earth_r, lat, lon, arch);
            if gp.visible {
                pts.push(gp.pos);
            } else if pts.len() >= 2 {
                painter.add(Shape::line(std::mem::take(&mut pts), Stroke::new(1.2, col)));
            } else {
                pts.clear();
            }
        }
        if pts.len() >= 2 {
            painter.add(Shape::line(pts, Stroke::new(1.2, col)));
        }
    }

    fn draw_terminator_curve(
        &self,
        painter: &Painter,
        center: Pos2,
        earth_r: f32,
        decl_rad: f64,
        subsolar_lon: f64,
    ) {
        let mut pts = Vec::with_capacity(91);
        let stroke = Stroke::new(1.1, Color32::from_rgba_unmultiplied(110, 165, 240, 130));
        for deg in (-180..=180).step_by(4) {
            let lon = deg as f64;
            let ha = (lon - subsolar_lon).to_radians();
            let tan_d = decl_rad.tan();
            let safe_tan = if tan_d.abs() < 1e-4 {
                1e-4_f64.copysign(tan_d)
            } else {
                tan_d
            };
            let lat = (-ha.cos() / safe_tan).atan().to_degrees().clamp(-89.0, 89.0);
            let gp = self.project_point(center, earth_r, lat, lon, 1.001);
            if gp.visible {
                pts.push(gp.pos);
            } else if pts.len() >= 2 {
                painter.add(Shape::line(std::mem::take(&mut pts), stroke));
            } else {
                pts.clear();
            }
        }
        if pts.len() >= 2 {
            painter.add(Shape::line(pts, stroke));
        }
    }

    fn draw_space_wx_3d(
        &self,
        painter: &Painter,
        rect: Rect,
        center: Pos2,
        earth_r: f32,
        st: &AppState,
    ) {
        let dot_r = (earth_r * 0.024).clamp(2.2, 8.5);
        for dp in &st.drap_grid {
            if dp.absorption_mhz < 0.5 || !dp.lat.is_finite() || !dp.lon.is_finite() {
                continue;
            }
            let gp = self.project_point(center, earth_r, dp.lat, dp.lon, 1.002);
            if !gp.visible || !rect.contains(gp.pos) {
                continue;
            }
            let intensity = ((dp.absorption_mhz - 0.5) / 30.0).clamp(0.0, 1.0) as f32;
            let alpha = (24.0 + intensity * 75.0) as u8;
            let col = if dp.absorption_mhz >= 15.0 {
                Color32::from_rgba_unmultiplied(239, 68, 68, alpha)
            } else {
                Color32::from_rgba_unmultiplied(249, 115, 22, alpha)
            };
            painter.circle_filled(gp.pos, dot_r, col);
        }

        for ap in &st.aurora_points {
            if ap.probability < 10 || !ap.lat.is_finite() || !ap.lon.is_finite() {
                continue;
            }
            let gp = self.project_point(center, earth_r, ap.lat, ap.lon, 1.008);
            if !gp.visible || !rect.contains(gp.pos) {
                continue;
            }
            let frac = (ap.probability as f32 / 100.0).clamp(0.1, 1.0);
            let alpha = (20.0 + frac * 90.0) as u8;
            let col = if ap.probability >= 65 {
                Color32::from_rgba_unmultiplied(168, 85, 247, alpha)
            } else {
                Color32::from_rgba_unmultiplied(34, 211, 153, alpha)
            };
            painter.circle_filled(gp.pos, dot_r * 0.9, col);
        }
    }

    fn draw_stac_footprints_3d(
        &self,
        painter: &Painter,
        center: Pos2,
        earth_r: f32,
        st: &AppState,
        p: &GuiPalette,
    ) {
        let stroke = Stroke::new(1.0, Color32::from_rgba_unmultiplied(p.cyan.r(), p.cyan.g(), p.cyan.b(), 150));
        for scene in &st.stac_scenes {
            let [min_lon, min_lat, max_lon, max_lat] = scene.bbox;
            let ring = [
                (min_lon, min_lat),
                (max_lon, min_lat),
                (max_lon, max_lat),
                (min_lon, max_lat),
            ];
            self.draw_geo_ring_3d(painter, center, earth_r, &ring, 1.002, stroke);
        }
    }

    fn draw_viewshed_sites_3d(
        &self,
        painter: &Painter,
        rect: Rect,
        center: Pos2,
        earth_r: f32,
        sites: &[argus_core::terrain::ViewshedSite],
        p: &GuiPalette,
    ) {
        let vis_fill = Color32::from_rgba_unmultiplied(16, 185, 129, 44);
        let blind_fill = Color32::from_rgba_unmultiplied(239, 68, 68, 28);
        let vis_stroke = Stroke::new(1.4, p.green);
        let range_stroke = Stroke::new(0.9, Color32::from_rgba_unmultiplied(239, 68, 68, 130));

        for site in sites {
            if self.surface_cos_c(site.lat, site.lon) < -0.15 {
                continue;
            }
            let cgp = self.project_point(center, earth_r, site.lat, site.lon, 1.002);
            let n = site.rays_deg.len().min(site.ray_distances_km.len());
            if cgp.visible && n >= 3 {
                let mut mesh = Mesh::default();
                for i in 0..n {
                    let j = (i + 1) % n;
                    let (az_i, clear_i) = site.rays_deg[i];
                    let (az_j, clear_j) = site.rays_deg[j];
                    let d_i = site.ray_distances_km[i].max(0.2);
                    let d_j = site.ray_distances_km[j].max(0.2);

                    let (vlat_i, vlon_i) = dest_point(site.lat, site.lon, az_i, d_i);
                    let (vlat_j, vlon_j) = dest_point(site.lat, site.lon, az_j, d_j);
                    let vgp_i = self.project_point(center, earth_r, vlat_i, vlon_i, 1.002);
                    let vgp_j = self.project_point(center, earth_r, vlat_j, vlon_j, 1.002);
                    if !vgp_i.visible || !vgp_j.visible {
                        continue;
                    }
                    let b = mesh.vertices.len() as u32;
                    mesh.colored_vertex(cgp.pos, vis_fill);
                    mesh.colored_vertex(vgp_i.pos, vis_fill);
                    mesh.colored_vertex(vgp_j.pos, vis_fill);
                    mesh.add_triangle(b, b + 1, b + 2);

                    if !clear_i || !clear_j || d_i < site.range_km * 0.985 || d_j < site.range_km * 0.985 {
                        let (mlat_i, mlon_i) = dest_point(site.lat, site.lon, az_i, site.range_km);
                        let (mlat_j, mlon_j) = dest_point(site.lat, site.lon, az_j, site.range_km);
                        let mgp_i = self.project_point(center, earth_r, mlat_i, mlon_i, 1.001);
                        let mgp_j = self.project_point(center, earth_r, mlat_j, mlon_j, 1.001);
                        if mgp_i.visible && mgp_j.visible {
                            let qb = mesh.vertices.len() as u32;
                            mesh.colored_vertex(vgp_i.pos, blind_fill);
                            mesh.colored_vertex(mgp_i.pos, blind_fill);
                            mesh.colored_vertex(mgp_j.pos, blind_fill);
                            mesh.colored_vertex(vgp_j.pos, blind_fill);
                            mesh.add_triangle(qb, qb + 1, qb + 2);
                            mesh.add_triangle(qb, qb + 2, qb + 3);
                        }
                    }
                }
                if !mesh.indices.is_empty() {
                    painter.add(Shape::mesh(mesh));
                }
            }
            if site.polygon.len() >= 3 {
                self.draw_geo_ring_3d(painter, center, earth_r, &site.polygon, 1.002, vis_stroke);
            }
            // Outer max-range geodesic ring
            let mut prev_gp: Option<GlobePoint> = None;
            for step in 0..=48usize {
                let az = (step as f64) * 360.0 / 48.0;
                let (rlat, rlon) = dest_point(site.lat, site.lon, az, site.range_km);
                let rgp = self.project_point(center, earth_r, rlat, rlon, 1.001);
                if let Some(pg) = prev_gp {
                    if pg.visible && rgp.visible && step % 2 == 1 {
                        painter.line_segment([pg.pos, rgp.pos], range_stroke);
                    }
                }
                prev_gp = Some(rgp);
            }
            if cgp.visible && rect.contains(cgp.pos) {
                painter.circle_filled(cgp.pos, 3.8, p.green);
                painter.text(
                    Pos2::new(cgp.pos.x + 6.0, cgp.pos.y - 5.0),
                    Align2::LEFT_BOTTOM,
                    format!("VIEWSHED:{}", site.name),
                    FontId::monospace(9.0),
                    p.green,
                );
            }
        }
    }

    fn draw_cbrn_sims_3d(
        &self,
        painter: &Painter,
        rect: Rect,
        center: Pos2,
        earth_r: f32,
        sims: &[argus_core::cbrn::CbrnSimulation],
        p: &GuiPalette,
    ) {
        let plume_stroke = Stroke::new(1.4, Color32::from_rgb(245, 158, 11));
        for sim in sims {
            if self.surface_cos_c(sim.lat, sim.lon) < -0.15 {
                continue;
            }
            if sim.plume_polygon.len() >= 3 {
                self.draw_geo_ring_3d(painter, center, earth_r, &sim.plume_polygon, 1.002, plume_stroke);
            }
            for ring in sim.rings.iter().rev() {
                if ring.polygon.len() >= 3 {
                    let col = parse_hex_color(&ring.color_hint);
                    self.draw_geo_ring_3d(painter, center, earth_r, &ring.polygon, 1.002, Stroke::new(1.2, col));
                }
            }
            for poi in &sim.affected_pois {
                let gp = self.project_point(center, earth_r, poi.lat, poi.lon, 1.002);
                if gp.visible && rect.contains(gp.pos) {
                    painter.circle_stroke(gp.pos, 5.5, Stroke::new(1.4, p.red));
                }
            }
            let gz = self.project_point(center, earth_r, sim.lat, sim.lon, 1.002);
            if gz.visible && rect.contains(gz.pos) {
                painter.circle_stroke(gz.pos, 5.5, Stroke::new(1.6, p.red));
                painter.text(
                    Pos2::new(gz.pos.x + 7.0, gz.pos.y),
                    Align2::LEFT_CENTER,
                    format!("CBRN:{}", sim.name),
                    FontId::monospace(9.0),
                    p.yellow,
                );
            }
        }
    }

    fn draw_wspr_arcs_3d(
        &self,
        painter: &Painter,
        center: Pos2,
        earth_r: f32,
        spots: &[argus_core::types::WsprSpot],
        p: &GuiPalette,
    ) {
        for spot in spots.iter().take(64) {
            if !spot.tx_lat.is_finite()
                || !spot.tx_lon.is_finite()
                || !spot.rx_lat.is_finite()
                || !spot.rx_lon.is_finite()
            {
                continue;
            }
            let col = if spot.snr_db >= 0 {
                Color32::from_rgba_unmultiplied(p.green.r(), p.green.g(), p.green.b(), 110)
            } else if spot.snr_db >= -15 {
                Color32::from_rgba_unmultiplied(p.cyan.r(), p.cyan.g(), p.cyan.b(), 95)
            } else {
                Color32::from_rgba_unmultiplied(p.yellow.r(), p.yellow.g(), p.yellow.b(), 80)
            };
            self.draw_great_circle_arc_3d(
                painter,
                center,
                earth_r,
                spot.tx_lat,
                spot.tx_lon,
                spot.rx_lat,
                spot.rx_lon,
                col,
            );
        }
    }

    fn draw_forensics_trails_3d(
        &self,
        painter: &Painter,
        rect: Rect,
        center: Pos2,
        earth_r: f32,
        st: &AppState,
    ) {
        let max_px = earth_r * 0.35;
        for (tid, buf) in &st.forensics.trails {
            if buf.samples.len() < 2 {
                continue;
            }
            let is_sel = st.selected_target_id.as_deref() == Some(tid.as_str());
            let is_watch = st.watchlist.contains(tid);
            if !is_sel && !is_watch && self.zoom < 2.6 {
                continue;
            }
            let Some(last) = buf.latest() else {
                continue;
            };
            if self.surface_cos_c(last.lat, last.lon) < -0.04 {
                continue;
            }
            let width = if is_sel { 2.0 } else { 1.25 };
            let mut prev_gp: Option<GlobePoint> = None;
            for sample in &buf.samples {
                let r_scale = sample
                    .alt_baro_m
                    .or(sample.alt_geom_m)
                    .filter(|v| v.is_finite() && *v > 50.0)
                    .map(|m| 1.0 + (m / 12000.0).clamp(0.004, 0.028))
                    .unwrap_or(1.0);
                let gp = self.project_point(center, earth_r, sample.lat, sample.lon, r_scale);
                if let Some(pg) = prev_gp {
                    if pg.visible
                        && gp.visible
                        && pg.pos.distance(gp.pos) < max_px
                        && (rect.contains(pg.pos) || rect.contains(gp.pos))
                    {
                        let col = sample
                            .alt_baro_m
                            .or(sample.alt_geom_m)
                            .filter(|v| v.is_finite() && *v > 50.0)
                            .map(tar1090_altitude_color)
                            .unwrap_or_else(|| Color32::from_rgba_unmultiplied(16, 185, 129, 170));
                        painter.line_segment([pg.pos, gp.pos], Stroke::new(width, col));
                    }
                }
                prev_gp = Some(gp);
            }
        }
    }

    fn draw_forensics_markers_3d(
        &self,
        painter: &Painter,
        rect: Rect,
        center: Pos2,
        earth_r: f32,
        st: &AppState,
        p: &GuiPalette,
    ) {
        for inc in &st.forensics.spoofing_incidents {
            let gp = self.project_point(center, earth_r, inc.lat, inc.lon, 1.002);
            if !gp.visible || !rect.contains(gp.pos) {
                continue;
            }
            let col = match inc.kind {
                SpoofKind::EwJammingDegradation => Color32::from_rgb(245, 158, 11),
                _ => Color32::from_rgb(244, 63, 94),
            };
            painter.circle_stroke(gp.pos, 6.5, Stroke::new(1.3, col));
        }
        for sts in &st.forensics.sts_events {
            let gp = self.project_point(center, earth_r, sts.lat, sts.lon, 1.002);
            if gp.visible && rect.contains(gp.pos) {
                painter.circle_stroke(gp.pos, 7.0, Stroke::new(1.4, Color32::from_rgb(251, 146, 60)));
            }
        }
        let drift_col = Color32::from_rgb(192, 132, 252);
        for cone in &st.forensics.dark_drift_cones {
            if cone.cone_polygon.len() >= 3 {
                self.draw_geo_ring_3d(painter, center, earth_r, &cone.cone_polygon, 1.002, Stroke::new(1.1, drift_col));
            }
            let gp = self.project_point(center, earth_r, cone.predicted_lat, cone.predicted_lon, 1.002);
            if gp.visible && rect.contains(gp.pos) {
                painter.circle_filled(gp.pos, 2.8, p.yellow);
            }
        }
    }

    fn draw_feodo_c2_3d(
        &self,
        painter: &Painter,
        rect: Rect,
        center: Pos2,
        earth_r: f32,
        st: &AppState,
        _p: &GuiPalette,
    ) {
        let col = Color32::from_rgb(244, 63, 94);
        for node in st.feodo_c2s.iter().take(120) {
            let Some((lat, lon)) = feodo_c2_coords(node) else {
                continue;
            };
            let gp = self.project_point(center, earth_r, lat, lon, 1.002);
            if gp.visible && rect.contains(gp.pos) {
                painter.circle_filled(gp.pos, 2.8, col);
                painter.circle_stroke(gp.pos, 5.0, Stroke::new(0.8, col));
            }
        }
    }
}

fn solar_subpoint() -> (f64, f64) {
    let now = Utc::now();
    let doy = now.ordinal() as f64;
    let decl_deg = -23.44 * ((360.0 / 365.0) * (doy + 10.0)).to_radians().cos();
    let utc_hours =
        now.hour() as f64 + now.minute() as f64 / 60.0 + now.second() as f64 / 3600.0;
    let subsolar_lon = (12.0 - utc_hours) * 15.0;
    (decl_deg.to_radians(), subsolar_lon)
}

#[inline]
fn solar_cos_zenith(lat_deg: f64, lon_deg: f64, decl_rad: f64, subsolar_lon: f64) -> f64 {
    let phi = lat_deg.to_radians();
    let ha = (lon_deg - subsolar_lon).to_radians();
    phi.sin() * decl_rad.sin() + phi.cos() * decl_rad.cos() * ha.cos()
}

#[inline]
fn smoothstep(edge0: f64, edge1: f64, x: f64) -> f64 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn lerp_rgb(a: (u8, u8, u8), b: (u8, u8, u8), t: f32) -> (u8, u8, u8) {
    (
        (a.0 as f32 + (b.0 as f32 - a.0 as f32) * t) as u8,
        (a.1 as f32 + (b.1 as f32 - a.1 as f32) * t) as u8,
        (a.2 as f32 + (b.2 as f32 - a.2 as f32) * t) as u8,
    )
}

fn get_or_build_earth_texture(ctx: &egui::Context) -> egui::TextureHandle {
    let key = egui::Id::unique("sentinel_globe_earth_tex_v3");
    if let Some(tex) = ctx.data_mut(|d| d.get_temp::<egui::TextureHandle>(key)) {
        return tex;
    }

    const W: usize = 720;
    const H: usize = 360;
    let mut rgba = Vec::with_capacity(W * H * 4);

    for py in 0..H {
        let lat_c = 90.0 - (py as f64 + 0.5) * 0.5;
        for px in 0..W {
            let lon_c = -180.0 + (px as f64 + 0.5) * 0.5;
            let mut land_hits = 0_u32;
            for dy in [-1_i32, 0, 1] {
                let slat = (lat_c + (dy as f64) * 0.18).clamp(-89.9, 89.9);
                for dx in [-1_i32, 0, 1] {
                    let slon = wrap_lon(lon_c + (dx as f64) * 0.18);
                    if is_land_bitmap(slon, slat) {
                        land_hits += 1;
                    }
                }
            }
            let land_t = land_hits as f32 / 9.0;
            let (r, g, b) = lerp_rgb((10, 18, 32), (30, 43, 60), land_t);
            rgba.extend_from_slice(&[r, g, b, 255]);
        }
    }

    let img = egui::ColorImage::from_rgba_unmultiplied([W, H], &rgba);
    let tex = ctx.load_texture(
        "sentinel_globe_earth_tex_v3",
        img,
        egui::TextureOptions::LINEAR,
    );
    ctx.data_mut(|d| d.insert_temp(key, tex.clone()));
    tex
}

#[inline]
fn latlon_to_vec3(lat_deg: f64, lon_deg: f64) -> [f64; 3] {
    let lat = lat_deg.to_radians();
    let lon = lon_deg.to_radians();
    [lat.cos() * lon.cos(), lat.cos() * lon.sin(), lat.sin()]
}

fn try_place_label(placed: &mut Vec<Rect>, top_left: Pos2, text: &str, font_px: f32) -> bool {
    let w = ((text.chars().count() as f32) * (font_px * 0.62) + 8.0).clamp(24.0, 220.0);
    let h = font_px + 4.0;
    let rect = Rect::from_min_size(top_left, Vec2::new(w, h));
    if placed.iter().any(|r| r.intersects(rect)) {
        return false;
    }
    placed.push(rect);
    true
}

fn draw_starfield(painter: &Painter, rect: Rect) {
    for i in 0u32..75 {
        let hx = i.wrapping_mul(2654435761) ^ 0x9E37_79B9;
        let hy = i.wrapping_mul(2246822519) ^ 0x85EB_CA77;
        let fx = (hx & 0xFFFF) as f32 / 65535.0;
        let fy = (hy & 0xFFFF) as f32 / 65535.0;
        let pos = Pos2::new(rect.left() + fx * rect.width(), rect.top() + fy * rect.height());
        let alpha = 35 + ((i * 19) % 75) as u8;
        let radius = if i % 7 == 0 { 1.3 } else { 0.85 };
        painter.circle_filled(pos, radius, Color32::from_rgba_unmultiplied(200, 218, 242, alpha));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_orthographic_backface_culling_and_roundtrip() {
        let globe = TacticalGlobe {
            yaw_deg: 29.0,
            pitch_deg: 41.0,
            zoom: 1.0,
        };
        let center = Pos2::new(500.0, 400.0);
        let earth_r = 250.0;

        // Ön yüzdeki nokta görünür olmalı
        let front = globe.project_point(center, earth_r, 41.0, 29.0, 1.0);
        assert!(front.visible);
        assert!(front.cos_c > 0.99);
        assert!((front.pos.x - center.x).abs() < 1e-2);
        assert!((front.pos.y - center.y).abs() < 1e-2);

        // Antipot nokta arka yüzde kalıp elenmeli (cos_c < 0)
        assert!(!globe.is_surface_visible(-41.0, -151.0));
        let back = globe.project_point(center, earth_r, -41.0, -151.0, 1.0);
        assert!(!back.visible);
        assert!(back.cos_c < -0.99);

        // Ters projeksiyon testi (İstanbul -> Ankara)
        let ank = globe.project_point(center, earth_r, 39.93, 32.86, 1.0);
        assert!(ank.visible);
        let (lat, lon) = globe
            .screen_to_lat_lon(center, earth_r, ank.pos)
            .expect("roundtrip on disc");
        assert!((lat - 39.93).abs() < 0.05);
        assert!((lon - 32.86).abs() < 0.05);
    }

    #[test]
    fn test_satellite_altitude_radial_scaling() {
        let r_low = TacticalGlobe::sat_radial_scale(0.0);
        assert!((r_low - 1.04).abs() < 1e-6);

        let r_iss = TacticalGlobe::sat_radial_scale(410.0);
        assert!(r_iss > 1.06 && r_iss < 1.07);

        let r_geo = TacticalGlobe::sat_radial_scale(35_786.0);
        assert!((r_geo - 1.65).abs() < 1e-6);

        // Dünya kenarının dışındaki yüksek yörünge uydusu arka yarıkürede olsa bile limb dışında görünür
        let globe = TacticalGlobe {
            yaw_deg: 0.0,
            pitch_deg: 0.0,
            zoom: 1.0,
        };
        let limb_sat = globe.project_point(Pos2::new(400.0, 400.0), 200.0, 0.0, 100.0, 1.45);
        assert!(limb_sat.cos_c < 0.0);
        assert!(limb_sat.visible);
    }

    #[test]
    fn test_deep_zoom_85x_clamping() {
        let mut globe = TacticalGlobe::new();
        globe.center_on(41.0082, 28.9784, Some(85.0));
        assert!((globe.zoom - 85.0).abs() < 1e-6);

        globe.center_on(41.0082, 28.9784, Some(200.0));
        assert!((globe.zoom - 85.0).abs() < 1e-6);

        let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 800.0));
        let r1 = TacticalGlobe::earth_radius(rect, 1.0);
        let r85 = TacticalGlobe::earth_radius(rect, 85.0);
        assert!((r85 / r1 - 85.0).abs() < 1e-3);
    }
}
