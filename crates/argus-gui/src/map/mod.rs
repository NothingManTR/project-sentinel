pub mod aircraft_icons;
pub mod globe;
pub mod layers;
pub mod projection;
pub mod terrain_cache;
pub mod tiles;
pub mod weather_flow;

use crate::icons::{draw_icon, Icon};
use crate::map::aircraft_icons::{
    classify_aircraft, classify_vessel, draw_aircraft_2d, draw_vessel_2d, AircraftClass,
    VesselClass,
};
use crate::map::globe::TacticalGlobe;
use crate::map::layers::{
    draw_tactical_layers, draw_vector_basemap, render_target_hover_card, MapOverlayCtx,
    PickCandidate,
};
use crate::map::projection::{wrap_lon, MapProjection, MAX_MERCATOR_LAT};
use crate::map::terrain_cache::{TerrariumDemCache, DEM_MAX_ZOOM};
use crate::map::tiles::{BasemapStyle, TileCacheManager, TileKey, RAINVIEWER_MAX_ZOOM};
use crate::map::weather_flow::WeatherFlowSystem;
use crate::theme::GuiPalette;
use crate::widgets::{glass_frame, PhotoTextureCache};
use argus_core::cbrn::{simulate_cbrn, CbrnAgentPreset};
use argus_core::geo::{haversine_km, initial_bearing_deg};
use argus_core::i18n::t;
use argus_core::state::AppState;
use argus_core::terrain::{
    compute_elevation_profile, compute_viewshed_polygon, DemTileGrid, ViewshedSite,
};
use argus_core::tradecraft::{chronolocate_by_shadow, solar_position_utc, ChronolocationMatch};
use argus_core::types::TargetTrack;
use argus_core::whiteboard::DrawTool;
use argus_runtime::ArgusController;
use chrono::{NaiveDate, TimeZone, Timelike, Utc};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Margin, Pos2, Rect, RichText, Role, ScrollArea,
    Sense, Stroke, StrokeKind, Vec2, WidgetInfo,
};
use egui_plot::{Line, Plot, PlotPoints, Points};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TacticalFilters {
    pub military_only: bool,
    pub emergency_only: bool,
    pub watchlist_only: bool,
    pub aircraft_class_mask: u16,
    pub vessel_class_mask: u8,
    pub show_notam_fill: bool,
    pub show_stac_footprints: bool,
    pub show_forensics: bool,
    pub show_wspr_arcs: bool,
    pub show_space_wx: bool,
    pub show_feodo_c2: bool,
    pub show_viewshed_cbrn: bool,
}

impl Default for TacticalFilters {
    fn default() -> Self {
        Self {
            military_only: false,
            emergency_only: false,
            watchlist_only: false,
            aircraft_class_mask: u16::MAX,
            vessel_class_mask: u8::MAX,
            show_notam_fill: true,
            show_stac_footprints: true,
            show_forensics: true,
            show_wspr_arcs: true,
            show_space_wx: true,
            show_feodo_c2: true,
            show_viewshed_cbrn: true,
        }
    }
}

impl TacticalFilters {
    #[inline]
    pub fn matches_air(&self, tr: &TargetTrack, is_watched: bool) -> bool {
        if self.military_only && !tr.is_military {
            return false;
        }
        if self.emergency_only && !matches!(tr.squawk.as_deref(), Some("7500" | "7600" | "7700")) {
            return false;
        }
        if self.watchlist_only && !is_watched {
            return false;
        }
        if self.aircraft_class_mask == u16::MAX {
            return true;
        }
        let cls = classify_aircraft(tr);
        (self.aircraft_class_mask & cls.bit()) != 0
    }

    #[inline]
    pub fn matches_sea(&self, tr: &TargetTrack, is_watched: bool) -> bool {
        if self.military_only && !tr.is_military {
            return false;
        }
        if self.emergency_only && !matches!(tr.squawk.as_deref(), Some("7500" | "7600" | "7700")) {
            return false;
        }
        if self.watchlist_only && !is_watched {
            return false;
        }
        if self.vessel_class_mask == u8::MAX {
            return true;
        }
        let cls = classify_vessel(tr);
        (self.vessel_class_mask & cls.bit()) != 0
    }

    pub fn reset_targets(&mut self) {
        self.military_only = false;
        self.emergency_only = false;
        self.watchlist_only = false;
        self.aircraft_class_mask = u16::MAX;
        self.vessel_class_mask = u8::MAX;
    }

    pub fn is_all_targets(&self) -> bool {
        !self.military_only
            && !self.emergency_only
            && !self.watchlist_only
            && self.aircraft_class_mask == u16::MAX
            && self.vessel_class_mask == u8::MAX
    }
}

const LAYER_META: [(u32, &str, &str); 21] = [
    (0, "Hava Hedefleri (ADS-B)", "Air Tracks (ADS-B)"),
    (1, "Deniz Hedefleri (AIS)", "Sea Tracks (AIS)"),
    (2, "Uydular (CelesTrak SGP4)", "Satellites (SGP4)"),
    (3, "Depremler (USGS/Kandilli)", "Earthquakes (Seismic)"),
    (4, "NASA FIRMS Termal / Yangın", "NASA FIRMS Thermal"),
    (5, "Çatışma Olayları (GDELT)", "Conflicts (GDELT)"),
    (6, "CBRN Radyasyon & Hava", "CBRN Radiation"),
    (7, "KiwiSDR Alıcıları & DF-FIX", "KiwiSDR & DF-FIX"),
    (8, "Denizaltı Fiber Kabloları", "Subsea Fiber Cables"),
    (9, "GPS Jamming Bölgeleri", "GPS Jamming Zones"),
    (10, "K-4 Füzyon Kümeleri", "K-4 Fusion Clusters"),
    (11, "NOTAM / SIGMET & Deniz Uyarı", "NOTAM / SIGMET"),
    (12, "Gece/Gündüz Terminatörü", "Day/Night Terminator"),
    (13, "Askerî Üsler & Cephe Hatları", "Military Bases & Frontlines"),
    (14, "Stratosfer Balonları & APRS", "Strat Balloons & APRS"),
    (15, "GDACS / EONET Afetler", "Natural Disasters"),
    (16, "GNSS Bütünlük Izgarası", "GNSS Integrity Grid"),
    (17, "Siklonlar & Yangın Çevreleri", "Cyclones & Fire Perimeters"),
    (18, "Kritik Altyapı & OSM POI", "Critical Infra & OSM POI"),
    (19, "Taktik Çizim & Geofence", "Tactical Whiteboard"),
    (20, "Dünya Radyosu İstasyonları", "World Radio Stations"),
];

const LAYER_GROUPS: [(&str, &str, &[u32]); 4] = [
    ("Hava & Deniz", "Air & Sea", &[0, 1, 14]),
    ("Uzay & SIGINT", "Space & SIGINT", &[2, 7, 10, 12, 20]),
    ("Bölgeler & NOTAM", "Zones & NOTAM", &[9, 11, 13, 16, 19]),
    ("Afet & Altyapı", "Disaster & Infra", &[3, 4, 5, 6, 8, 15, 17, 18]),
];

pub struct HybridMapWidget {
    pub tiles: TileCacheManager,
    pub dem: TerrariumDemCache,
    dem_grid: DemTileGrid,
    pub weather_flow: WeatherFlowSystem,
    pub mode_3d: bool,
    pub globe: TacticalGlobe,
    pub basemap: BasemapStyle,
    pub layer_popover_open: bool,
    pub show_vector_overlay_on_tiles: bool,
    pub filters: TacticalFilters,
    last_hover_lat_lon: Option<(f64, f64)>,
    last_synced_center: Option<(f64, f64)>,
    last_hud_rects: Vec<Rect>,
    active_aor_label: &'static str,
    cached_air_counts: [usize; 9],
    cached_sea_counts: [usize; 5],
    cached_counts_at: Option<Instant>,
    cached_counts_lens: (usize, usize),
    rainviewer_frame_idx: usize,
    rainviewer_last_tick: Instant,
    cached_dvr_history_key: Option<(Option<String>, usize, Option<String>)>,
    cached_dvr_history: Vec<(f64, f64)>,
    cached_profile_key: Option<(i64, i64, i64, i64, i64, usize)>,
    chrono_anchor: Option<(f64, f64)>,
    chrono_tip: Option<(f64, f64)>,
    chrono_object_height_m: f64,
    chrono_date: NaiveDate,
    chrono_matches: Vec<ChronolocationMatch>,
    chrono_selected_idx: usize,
    #[allow(dead_code)]
    fallback_photos: PhotoTextureCache,
}

impl Default for HybridMapWidget {
    fn default() -> Self {
        Self::new()
    }
}

impl HybridMapWidget {
    pub fn new() -> Self {
        Self {
            tiles: TileCacheManager::new(),
            dem: TerrariumDemCache::new(),
            dem_grid: DemTileGrid::new(160),
            weather_flow: WeatherFlowSystem::new(),
            mode_3d: false,
            globe: TacticalGlobe::new(),
            basemap: BasemapStyle::EsriDarkHybrid,
            layer_popover_open: false,
            show_vector_overlay_on_tiles: false,
            filters: TacticalFilters::default(),
            last_hover_lat_lon: None,
            last_synced_center: None,
            last_hud_rects: Vec::new(),
            active_aor_label: "Bölge",
            cached_air_counts: [0; 9],
            cached_sea_counts: [0; 5],
            cached_counts_at: None,
            cached_counts_lens: (0, 0),
            rainviewer_frame_idx: 0,
            rainviewer_last_tick: Instant::now(),
            cached_dvr_history_key: None,
            cached_dvr_history: Vec::new(),
            cached_profile_key: None,
            chrono_anchor: None,
            chrono_tip: None,
            chrono_object_height_m: 15.0,
            chrono_date: Utc::now().date_naive(),
            chrono_matches: Vec::new(),
            chrono_selected_idx: 0,
            fallback_photos: PhotoTextureCache::default(),
        }
    }

    #[allow(dead_code)]
    #[inline]
    pub fn matches_air(&self, tr: &TargetTrack, is_watched: bool) -> bool {
        self.filters.matches_air(tr, is_watched)
    }

    #[allow(dead_code)]
    #[inline]
    pub fn matches_sea(&self, tr: &TargetTrack, is_watched: bool) -> bool {
        self.filters.matches_sea(tr, is_watched)
    }

    pub fn render_with_photos(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        st: &mut AppState,
        photos: &mut PhotoTextureCache,
        p: &GuiPalette,
    ) {
        self.render_inner(ui, ctx, st, photos, p);
    }

    #[allow(dead_code)]
    pub fn render(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        st: &mut AppState,
        p: &GuiPalette,
    ) {
        let mut fallback = std::mem::take(&mut self.fallback_photos);
        self.render_inner(ui, ctx, st, &mut fallback, p);
        self.fallback_photos = fallback;
    }

    fn render_inner(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        st: &mut AppState,
        photos: &mut PhotoTextureCache,
        p: &GuiPalette,
    ) {
        // Takip edilen hedef varsa kamerayı otomatik ortala
        if let Some(ref fid) = st.follow_target_id {
            if let Some(tr) = st
                .air_targets
                .iter()
                .chain(st.sea_targets.iter())
                .find(|t| t.id == *fid)
            {
                st.map_center_lat = tr.geo.lat;
                st.map_center_lon = tr.geo.lon;
            } else if let Some(snap) = st.dvr.active_snapshot() {
                if let Some(tp) = snap.tracks.iter().find(|t| t.id == *fid) {
                    st.map_center_lat = tp.lat as f64;
                    st.map_center_lon = tp.lon as f64;
                }
            }
        }

        // Dışarıdan gelen merkez değişikliklerini 3B Küre ile senkronize et
        let center_now = (st.map_center_lat, st.map_center_lon);
        let center_changed = self
            .last_synced_center
            .map(|(la, lo)| (la - center_now.0).abs() > 1e-5 || (lo - center_now.1).abs() > 1e-5)
            .unwrap_or(true);
        if center_changed {
            self.globe.center_on(center_now.0, center_now.1, None);
            self.last_synced_center = Some(center_now);
        }

        let _ = self.tiles.poll_uploads(ctx);
        let dem_updated = self.dem.poll_uploads(ctx);
        #[allow(deprecated)]
        let dem_stats_id = egui::Id::new("dem_cache_stats");
        ctx.data_mut(|d| d.insert_temp(dem_stats_id, self.dem.stats()));

        if st.dvr.is_playing {
            ctx.request_repaint_after(Duration::from_millis(120));
        }

        // Cache selected target DVR history (zero-alloc on hot frames)
        let hist_key = (
            st.selected_target_id.clone(),
            st.dvr.snapshots.len(),
            st.dvr.active_archive.clone(),
        );
        if self.cached_dvr_history_key.as_ref() != Some(&hist_key) {
            self.cached_dvr_history = if let Some(ref sid) = st.selected_target_id {
                if st.dvr.active_snapshot().is_some() || st.dvr.show_track_history {
                    st.dvr.extract_track_history(sid)
                } else {
                    Vec::new()
                }
            } else {
                Vec::new()
            };
            self.cached_dvr_history_key = Some(hist_key);
        }

        // RainViewer animated Doppler frame tick
        if st.rainviewer_enabled && !st.rainviewer_frames.is_empty() {
            if self.rainviewer_last_tick.elapsed() >= Duration::from_millis(650) {
                self.rainviewer_frame_idx =
                    (self.rainviewer_frame_idx + 1) % st.rainviewer_frames.len();
                self.rainviewer_last_tick = Instant::now();
            }
            ctx.request_repaint_after(Duration::from_millis(650));
        }

        let avail = ui.available_size();
        let size = Vec2::new(avail.x.max(220.0), avail.y.max(200.0));
        let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let painter = ui.painter_at(rect);

        // HUD alanlarını hesapla (fare üzerindeyken harita sürükleme/seçim çakışmasını önlemek için)
        let pointer_pos = ctx.input(|i| i.pointer.hover_pos());
        let pointer_in_hud =
            pointer_pos.is_some_and(|pos| self.last_hud_rects.iter().any(|r| r.contains(pos)));

        // Sync/prefetch DEM tiles for Viewsheds & Fresnel Profile
        self.sync_and_recompute_terrain(ctx, st, dem_updated);

        // 1. Arka Plan & Etkileşim + 2D/3D Render
        let picks: Vec<PickCandidate>;
        let active_proj: Option<MapProjection>;

        if self.mode_3d {
            self.globe
                .handle_interaction(rect, &response, ctx, pointer_in_hud, st);
            self.last_synced_center = Some((st.map_center_lat, st.map_center_lon));

            if response.hovered() && !pointer_in_hud {
                let earth_r = TacticalGlobe::earth_radius(rect, self.globe.zoom);
                self.last_hover_lat_lon = response
                    .hover_pos()
                    .and_then(|pos| self.globe.screen_to_lat_lon(rect.center(), earth_r, pos));
            }
            if st.weather_flow_mode != 0 {
                self.weather_flow.step(
                    st.weather_flow_mode,
                    &st.wind_grid,
                    &st.marine_grid,
                    (-180.0, 180.0, -78.0, 78.0),
                );
                if !st.wind_grid.is_empty() || !st.marine_grid.is_empty() {
                    ctx.request_repaint_after(Duration::from_millis(16));
                }
            }
            let overlay_ctx = MapOverlayCtx {
                weather_flow: &self.weather_flow,
                hover_lat_lon: self.last_hover_lat_lon,
                dvr_selected_history: &self.cached_dvr_history,
                chrono_anchor: self.chrono_anchor,
                chrono_tip: self.chrono_tip,
                chrono_date: self.chrono_date,
                chrono_matches: &self.chrono_matches,
                chrono_selected_idx: self.chrono_selected_idx,
            };
            picks = self
                .globe
                .render(&painter, rect, st, &self.filters, &overlay_ctx, p);
            active_proj = None;
        } else {
            painter.rect_filled(rect, 4.0, p.bg_primary);
            let proj = MapProjection::new(rect, st.map_center_lat, st.map_center_lon, st.map_zoom);

            // Interactive Shadow Chronolocation drag/ray input takes priority over primary pan when active
            let chrono_dragging = st.chrono_map_tool.enabled
                && !pointer_in_hud
                && response.dragged_by(egui::PointerButton::Primary);
            if chrono_dragging {
                if let Some(pos) = response.interact_pointer_pos() {
                    let (glat, glon) = proj.screen_to_lat_lon(pos);
                    if response.drag_started() || self.chrono_anchor.is_none() {
                        self.chrono_anchor = Some((glat, glon));
                    }
                    self.chrono_tip = Some((glat, glon));
                    self.recompute_shadow_chronolocation(st);
                }
            } else if response.dragged_by(egui::PointerButton::Primary) && !pointer_in_hud {
                let delta = response.drag_delta();
                if delta != Vec2::ZERO {
                    st.follow_target_id = None;
                    let center_after =
                        Pos2::new(rect.center().x - delta.x, rect.center().y - delta.y);
                    let (new_lat, new_lon) = proj.screen_to_lat_lon(center_after);
                    st.map_center_lat = new_lat.clamp(-MAX_MERCATOR_LAT, MAX_MERCATOR_LAT);
                    st.map_center_lon = wrap_lon(new_lon);
                    self.last_synced_center = Some((st.map_center_lat, st.map_center_lon));
                }
            }

            if response.hovered() && !pointer_in_hud {
                let scroll_y = ctx.input(|i| i.smooth_scroll_delta.y);
                if scroll_y.abs() > 0.1 {
                    let factor = (1.0 + (scroll_y as f64) * 0.0028).clamp(0.75, 1.35);
                    let hover_pos = response.hover_pos().unwrap_or(rect.center());
                    let (anchor_lat, anchor_lon) = proj.screen_to_lat_lon(hover_pos);
                    let new_zoom = (st.map_zoom * factor).clamp(0.7, 5000.0);
                    let next_proj =
                        MapProjection::new(rect, st.map_center_lat, st.map_center_lon, new_zoom);
                    let anchor_now = next_proj.lat_lon_to_screen(anchor_lat, anchor_lon);
                    let shift = hover_pos - anchor_now;
                    let new_center = Pos2::new(rect.center().x - shift.x, rect.center().y - shift.y);
                    let (clat, clon) = next_proj.screen_to_lat_lon(new_center);
                    st.map_zoom = new_zoom;
                    st.map_center_lat = clat.clamp(-MAX_MERCATOR_LAT, MAX_MERCATOR_LAT);
                    st.map_center_lon = wrap_lon(clon);
                    self.last_synced_center = Some((st.map_center_lat, st.map_center_lon));
                }
                self.last_hover_lat_lon = response.hover_pos().map(|pos| proj.screen_to_lat_lon(pos));
            }

            let proj = MapProjection::new(rect, st.map_center_lat, st.map_center_lon, st.map_zoom);
            if self.basemap == BasemapStyle::VectorOnly {
                draw_vector_basemap(&painter, &proj, p, false);
            } else {
                if !self.are_visible_tiles_cached(&proj) {
                    draw_vector_basemap(&painter, &proj, p, false);
                }
                self.draw_slippy_tiles(&painter, ctx, &proj, st.sensor_optics, p);
                if self.show_vector_overlay_on_tiles {
                    draw_vector_basemap(&painter, &proj, p, true);
                }
            }

            // SENTINEL v5: Terrarium DEM Hillshade Overlay + visible DEM prefetching
            if st.terrain_hillshade_enabled {
                self.draw_hillshade_tiles(&painter, ctx, &proj, p);
            }

            // SENTINEL v5: RainViewer Animated Doppler Radar Overlay
            if st.rainviewer_enabled && !st.rainviewer_frames.is_empty() {
                self.draw_rainviewer_tiles(&painter, ctx, &proj, st);
            }

            if st.weather_flow_mode != 0 {
                self.weather_flow.step(
                    st.weather_flow_mode,
                    &st.wind_grid,
                    &st.marine_grid,
                    proj.visible_bounds(),
                );
                if !st.wind_grid.is_empty() || !st.marine_grid.is_empty() {
                    ctx.request_repaint_after(Duration::from_millis(16));
                }
            }

            let overlay_ctx = MapOverlayCtx {
                weather_flow: &self.weather_flow,
                hover_lat_lon: self.last_hover_lat_lon,
                dvr_selected_history: &self.cached_dvr_history,
                chrono_anchor: self.chrono_anchor,
                chrono_tip: self.chrono_tip,
                chrono_date: self.chrono_date,
                chrono_matches: &self.chrono_matches,
                chrono_selected_idx: self.chrono_selected_idx,
            };
            picks = draw_tactical_layers(&painter, &proj, st, &self.filters, &overlay_ctx, p);
            active_proj = Some(proj);
        }

        // 2. Harita Tıklaması: Çizim Modu, Kronolokasyon, Cetvel Pin-B veya En Yakın Hedef Seçimi
        if response.clicked() && !pointer_in_hud {
            if let Some(click_pos) = response.interact_pointer_pos() {
                let clicked_geo = if let Some(ref proj) = active_proj {
                    Some(proj.screen_to_lat_lon(click_pos))
                } else {
                    let earth_r = TacticalGlobe::earth_radius(rect, self.globe.zoom);
                    self.globe.screen_to_lat_lon(rect.center(), earth_r, click_pos)
                };

                if st.chrono_map_tool.enabled {
                    if let Some((clat, clon)) = clicked_geo {
                        if self.chrono_anchor.is_none() || self.chrono_tip.is_some() {
                            self.chrono_anchor = Some((clat, clon));
                            self.chrono_tip = None;
                            self.chrono_matches.clear();
                        } else {
                            self.chrono_tip = Some((clat, clon));
                            self.recompute_shadow_chronolocation(st);
                        }
                    }
                } else if st.whiteboard.active {
                    if let Some((clat, clon)) = clicked_geo {
                        if st.whiteboard.tool == DrawTool::Pin {
                            st.whiteboard.draft_points.clear();
                            st.whiteboard.draft_points.push((clon, clat));
                            ArgusController::finish_whiteboard_draw(st);
                        } else {
                            st.whiteboard.draft_points.push((clon, clat));
                        }
                    }
                } else {
                    let mut best: Option<(f32, &PickCandidate)> = None;
                    for cand in &picks {
                        let d = cand.pos.distance(click_pos);
                        if d <= 14.0 && best.map(|(bd, _)| d < bd).unwrap_or(true) {
                            best = Some((d, cand));
                        }
                    }
                    if let Some((_, cand)) = best {
                        st.selected_target_id = Some(cand.id.clone());
                        st.selected_domain = if cand.is_air { 0 } else { 2 };
                    } else if let Some((clat, clon)) = clicked_geo {
                        if let Some(ref mut ruler) = st.tactical_ruler {
                            if ruler.pin_b.is_none() {
                                ruler.pin_b = Some((clat, clon, format!("{:.2},{:.2}", clat, clon)));
                            }
                        }
                    }
                }
            }
        }

        // 3. Zengin Yüzen Hedef Kartı (Hover Card)
        if !pointer_in_hud {
            if let Some(hover_pos) = response.hover_pos() {
                let mut best: Option<(f32, &PickCandidate)> = None;
                for cand in &picks {
                    let d = cand.pos.distance(hover_pos);
                    if d <= 14.0 && best.map(|(bd, _)| d < bd).unwrap_or(true) {
                        best = Some((d, cand));
                    }
                }
                if let Some((_, cand)) = best {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    render_target_hover_card(ui, ctx, rect, hover_pos, cand, st, photos, p);
                }
            }
        }

        // 4. Yüzen Cam Efektli HUD Çubukları (Top-Left, Top-Right, Layer Popover, Bottom-Left, Bottom-Right)
        self.render_floating_hud(ui, rect, active_proj.as_ref(), st, p);

        // Harita dış çerçevesi
        painter.rect_stroke(
            rect,
            4.0,
            Stroke::new(1.0, p.border_dim),
            egui::StrokeKind::Inside,
        );

        // 5. Sağ tık bağlam menüsü (Unicode emoji yok)
        response.context_menu(|ui| {
            if let Some((hlat, hlon)) = self.last_hover_lat_lon {
                ui.label(
                    RichText::new(format!("{:.4} deg, {:.4} deg", hlat, hlon))
                        .monospace()
                        .color(p.yellow),
                );
                ui.separator();
                if ui.button(t("Buraya İğne Bırak", "Drop Pin Here")).clicked() {
                    st.whiteboard.active = true;
                    st.whiteboard.tool = DrawTool::Pin;
                    st.whiteboard.draft_points = vec![(hlon, hlat)];
                    ArgusController::finish_whiteboard_draw(st);
                    ui.close();
                }
                if ui
                    .button(t("Cetvel Başlat / Temizle", "Start / Clear Ruler"))
                    .clicked()
                {
                    if st.tactical_ruler.is_some() {
                        st.tactical_ruler = None;
                        st.elevation_profile = None;
                    } else {
                        st.tactical_ruler = Some(argus_core::types::TacticalRuler {
                            pin_a: (hlat, hlon, format!("{:.2},{:.2}", hlat, hlon)),
                            pin_b: None,
                            threat_ring_km: None,
                        });
                    }
                    ui.close();
                }
                if ui
                    .button(t("İstasyondan LOS Profili Çiz", "Station LOS Terrain Profile"))
                    .clicked()
                {
                    st.tactical_ruler = Some(argus_core::types::TacticalRuler {
                        pin_a: (st.station_lat, st.station_lon, "ISTASYON".to_string()),
                        pin_b: Some((hlat, hlon, format!("{:.2},{:.2}", hlat, hlon))),
                        threat_ring_km: None,
                    });
                    self.cached_profile_key = None;
                    ui.close();
                }
                ui.menu_button(
                    t("Radar / SAM Kapsama Analizi", "Radar / SAM Viewshed Analysis"),
                    |ui| {
                        for (lbl, range_km, ant_m) in [
                            (t("Kısa Menzil SAM (35 km / 20m)", "Short-Range SAM (35 km / 20m)"), 35.0, 20.0),
                            (t("Orta Menzil Radar (80 km / 30m)", "Medium Radar (80 km / 30m)"), 80.0, 30.0),
                            (t("Uzun Menzil ERAM (150 km / 50m)", "Long-Range ERAM (150 km / 50m)"), 150.0, 50.0),
                        ] {
                            if ui.button(lbl).clicked() {
                                self.spawn_viewshed_at(ctx, st, hlat, hlon, range_km, ant_m);
                                ui.close();
                            }
                        }
                    },
                );
                ui.menu_button(
                    t("CBRN / Patlama Simülasyonu", "CBRN / Blast Simulation"),
                    |ui| {
                        for &preset in CbrnAgentPreset::all() {
                            if ui.button(preset.label()).clicked() {
                                self.spawn_cbrn_at(st, hlat, hlon, preset);
                                ui.close();
                            }
                        }
                    },
                );
                if ui
                    .button(t("Gölge Kronolokasyonu (Buradan)", "Shadow Chronolocation Here"))
                    .clicked()
                {
                    st.chrono_map_tool.enabled = true;
                    self.chrono_anchor = Some((hlat, hlon));
                    self.chrono_tip = None;
                    self.chrono_matches.clear();
                    ui.close();
                }
                if !st.viewshed_sites.is_empty() || !st.cbrn_sims.is_empty() {
                    ui.separator();
                    if !st.viewshed_sites.is_empty()
                        && ui.button(t("Viewshed Analizlerini Temizle", "Clear Viewsheds")).clicked()
                    {
                        st.viewshed_sites.clear();
                        ui.close();
                    }
                    if !st.cbrn_sims.is_empty()
                        && ui.button(t("CBRN Simülasyonlarını Temizle", "Clear CBRN Sims")).clicked()
                    {
                        st.cbrn_sims.clear();
                        ui.close();
                    }
                }
                ui.separator();
                if ui.button(t("Burada Merkezle", "Center Here")).clicked() {
                    st.follow_target_id = None;
                    st.map_center_lat = hlat;
                    st.map_center_lon = hlon;
                    self.globe.center_on(hlat, hlon, None);
                    self.last_synced_center = Some((hlat, hlon));
                    ui.close();
                }
            }
        });
    }

    fn render_floating_hud(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        proj: Option<&MapProjection>,
        st: &mut AppState,
        p: &GuiPalette,
    ) {
        self.last_hud_rects.clear();
        let wide_hud = rect.width() >= 580.0;
        let show_scale_in_zoom = rect.width() >= 480.0;
        let active_layers = (st.geoint_layers & ((1u32 << 21) - 1)).count_ones();

        // 1. Top-Left Single-Line ~32px Smoked-Glass Floating Pill (10px, 10px inset)
        let tl_max_w = (rect.width() - 20.0).max(220.0);
        let tl_bounds = Rect::from_min_size(
            rect.left_top() + Vec2::new(10.0, 10.0),
            Vec2::new(tl_max_w, 34.0),
        );
        let tl_resp = ui.scope_builder(egui::UiBuilder::new().max_rect(tl_bounds), |ui| {
            egui::Frame::new()
                .fill(p.drawer_fill(224))
                .stroke(p.drawer_stroke())
                .corner_radius(CornerRadius::same(9))
                .shadow(p.glass_shadow())
                .inner_margin(Margin::symmetric(8, 4))
                .show(ui, |ui| {
                    ui.set_height(24.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);

                        // [2D | 3D] segmented pill toggle
                        self.render_2d_3d_segmented(ui, st, p);

                        // Altlık ComboBox
                        if !self.mode_3d {
                            egui::ComboBox::from_id_salt("map_hud_basemap_combo")
                                .width(116.0)
                                .selected_text(
                                    RichText::new(self.basemap.label())
                                        .size(11.0)
                                        .color(p.fg_primary),
                                )
                                .show_ui(ui, |ui| {
                                    for style in BasemapStyle::all() {
                                        if ui
                                            .selectable_label(
                                                self.basemap == style,
                                                RichText::new(style.label()).size(11.5),
                                            )
                                            .clicked()
                                        {
                                            self.basemap = style;
                                        }
                                    }
                                });
                        }

                        // Bölge quick-jump ComboBox
                        egui::ComboBox::from_id_salt("map_hud_aor_combo")
                            .width(70.0)
                            .selected_text(
                                RichText::new(self.active_aor_label)
                                    .size(11.0)
                                    .color(p.fg_primary),
                            )
                            .show_ui(ui, |ui| {
                                for (lbl, preset_or_geo) in [
                                    ("Global", AorTarget::Preset(4, 0.9)),
                                    ("TR", AorTarget::Preset(0, 1.85)),
                                    ("IST", AorTarget::Preset(1, 4.2)),
                                    ("D.Akdeniz", AorTarget::Preset(2, 2.0)),
                                    ("Karadeniz", AorTarget::Preset(3, 1.9)),
                                    ("Hürmüz", AorTarget::Coords(26.5, 56.2, 4.2, 2.3)),
                                    ("Tayvan", AorTarget::Coords(23.8, 120.5, 4.0, 2.2)),
                                ] {
                                    if ui
                                        .selectable_label(
                                            self.active_aor_label == lbl,
                                            RichText::new(lbl).size(11.5),
                                        )
                                        .clicked()
                                    {
                                        self.active_aor_label = lbl;
                                        self.apply_aor_target(st, preset_or_geo);
                                    }
                                }
                            });

                        // 1-Click MIL (Sadece Askerî) toggle chip
                        if hud_mil_toggle_chip(ui, self.filters.military_only, p) {
                            self.filters.military_only = !self.filters.military_only;
                        }

                        // Katmanlar & Filtreler drawer toggle
                        let layer_lbl = if wide_hud {
                            format!(
                                "{} ({}/21)",
                                t("Katmanlar & Filtreler", "Layers & Filters"),
                                active_layers
                            )
                        } else {
                            format!("{} ({}/21)", t("Filtre", "Layers"), active_layers)
                        };
                        if hud_ghost_pill(
                            ui,
                            Some(Icon::Layers),
                            &layer_lbl,
                            self.layer_popover_open,
                            p.cyan,
                            p,
                        ) {
                            self.layer_popover_open = !self.layer_popover_open;
                        }

                        // Inline Fit / Vectors ghost toggles (when room)
                        if wide_hud {
                            if hud_ghost_pill(ui, None, t("Sığdır", "Fit"), false, p.cyan, p) {
                                self.fit_map_view(st);
                            }
                            if !self.mode_3d
                                && self.basemap != BasemapStyle::VectorOnly
                                && hud_ghost_pill(
                                    ui,
                                    None,
                                    t("Vektör", "Vectors"),
                                    self.show_vector_overlay_on_tiles,
                                    p.cyan,
                                    p,
                                )
                            {
                                self.show_vector_overlay_on_tiles =
                                    !self.show_vector_overlay_on_tiles;
                            }
                        }

                        // Compact Tools dropdown
                        let tools_lbl = if st.whiteboard.active {
                            match st.whiteboard.tool {
                                DrawTool::Pin => t("Araç: İğne", "Tools: Pin"),
                                DrawTool::Route => t("Araç: Çizgi", "Tools: Line"),
                                DrawTool::Geofence => t("Araç: Alan", "Tools: Poly"),
                            }
                        } else {
                            t("Araçlar", "Tools")
                        };
                        ui.menu_button(
                            RichText::new(tools_lbl).size(11.0).color(if st.whiteboard.active {
                                p.yellow
                            } else {
                                p.fg_secondary
                            }),
                            |ui| {
                                if ui
                                    .selectable_label(!st.whiteboard.active, t("Seçim (Select)", "Select"))
                                    .clicked()
                                {
                                    st.whiteboard.active = false;
                                    ui.close();
                                }
                                if ui
                                    .selectable_label(
                                        st.whiteboard.active && st.whiteboard.tool == DrawTool::Pin,
                                        t("İğne Bırak (Pin)", "Drop Pin"),
                                    )
                                    .clicked()
                                {
                                    st.whiteboard.tool = DrawTool::Pin;
                                    st.whiteboard.active = true;
                                    st.geoint_layers |= 1u32 << 19;
                                    ui.close();
                                }
                                if ui
                                    .selectable_label(
                                        st.whiteboard.active && st.whiteboard.tool == DrawTool::Route,
                                        t("Çizgi / Rota (Line)", "Line / Route"),
                                    )
                                    .clicked()
                                {
                                    st.whiteboard.tool = DrawTool::Route;
                                    st.whiteboard.active = true;
                                    st.geoint_layers |= 1u32 << 19;
                                    ui.close();
                                }
                                if ui
                                    .selectable_label(
                                        st.whiteboard.active && st.whiteboard.tool == DrawTool::Geofence,
                                        t("Poligon / Geofence", "Polygon / Geofence"),
                                    )
                                    .clicked()
                                {
                                    st.whiteboard.tool = DrawTool::Geofence;
                                    st.whiteboard.active = true;
                                    st.geoint_layers |= 1u32 << 19;
                                    ui.close();
                                }
                                if !st.whiteboard.draft_points.is_empty()
                                    && ui.button(t("Çizimi Bitir", "Finish Draft")).clicked()
                                {
                                    ArgusController::finish_whiteboard_draw(st);
                                    ui.close();
                                }
                                ui.separator();
                                if !wide_hud {
                                    if ui.button(t("Görünümü Sığdır (Fit)", "Fit View")).clicked() {
                                        self.fit_map_view(st);
                                        ui.close();
                                    }
                                    if !self.mode_3d
                                        && self.basemap != BasemapStyle::VectorOnly
                                        && ui
                                            .checkbox(
                                                &mut self.show_vector_overlay_on_tiles,
                                                t("Vektör Katmanı", "Vectors Overlay"),
                                            )
                                            .clicked()
                                    {
                                        ui.close();
                                    }
                                    ui.separator();
                                }
                                if ui.button(t("Taslak / Cetvel Temizle", "Clear Draft / Ruler")).clicked() {
                                    st.whiteboard.draft_points.clear();
                                    st.tactical_ruler = None;
                                    st.elevation_profile = None;
                                    ui.close();
                                }
                                ui.separator();
                                if ui
                                    .selectable_label(
                                        st.chrono_map_tool.enabled,
                                        t("Gölge Kronolokasyonu", "Shadow Chronolocation"),
                                    )
                                    .clicked()
                                {
                                    st.chrono_map_tool.enabled = !st.chrono_map_tool.enabled;
                                    if !st.chrono_map_tool.enabled {
                                        self.chrono_anchor = None;
                                        self.chrono_tip = None;
                                        self.chrono_matches.clear();
                                    }
                                    ui.close();
                                }
                                if let Some(ref sid) = st.selected_target_id.clone() {
                                    if let Some(tr) = st
                                        .air_targets
                                        .iter()
                                        .chain(st.sea_targets.iter())
                                        .find(|x| &x.id == sid)
                                    {
                                        if ui
                                            .button(t("İstasyon-Hedef LOS Profili", "Station-to-Target LOS"))
                                            .clicked()
                                        {
                                            st.tactical_ruler = Some(argus_core::types::TacticalRuler {
                                                pin_a: (st.station_lat, st.station_lon, "ISTASYON".to_string()),
                                                pin_b: Some((tr.geo.lat, tr.geo.lon, tr.callsign.clone())),
                                                threat_ring_km: None,
                                            });
                                            self.cached_profile_key = None;
                                            ui.close();
                                        }
                                    }
                                }
                                if !st.viewshed_sites.is_empty()
                                    && ui.button(t("Viewshed Temizle", "Clear Viewsheds")).clicked()
                                {
                                    st.viewshed_sites.clear();
                                    ui.close();
                                }
                                if !st.cbrn_sims.is_empty()
                                    && ui.button(t("CBRN Temizle", "Clear CBRN")).clicked()
                                {
                                    st.cbrn_sims.clear();
                                    ui.close();
                                }
                                if ui.button(t("GeoJSON Dışa Aktar", "Export GeoJSON")).clicked() {
                                    ArgusController::export_whiteboard_geojson(st);
                                    ui.close();
                                }
                            },
                        );
                    });
                })
                .response
                .rect
        });
        let tl_actual = tl_resp.inner;
        self.last_hud_rects.push(tl_actual);

        // 2. 292px Floating Glass Left Drawer (`Katmanlar & Filtreler`)
        if self.layer_popover_open {
            let pop_w = 292.0_f32.min((rect.width() - 20.0).max(200.0));
            let pop_top = tl_actual.bottom() + 8.0;
            let pop_h = (rect.bottom() - pop_top - 42.0).clamp(160.0, 660.0);
            let pop_rect = Rect::from_min_size(
                Pos2::new(rect.left() + 10.0, pop_top),
                Vec2::new(pop_w, pop_h),
            );
            let actual_drawer_rect = self.render_filters_layers_drawer(ui, pop_rect, st, active_layers, p);
            self.last_hud_rects.push(actual_drawer_rect);
        }

        // 2.5 Top-Right DVR Replay Indicator + Interactive Shadow Chronolocation Bar
        if let Some(snap) = st.dvr.active_snapshot() {
            let dvr_txt = format!(
                "DVR -{}m · {}Z · {}trk",
                st.dvr.replay_offset_mins,
                snap.timestamp.format("%H:%M:%S"),
                snap.tracks.len()
            );
            let dvr_bounds = Rect::from_min_size(
                Pos2::new(rect.right() - 210.0, rect.top() + 10.0),
                Vec2::new(200.0, 26.0),
            );
            let dvr_resp = ui.scope_builder(egui::UiBuilder::new().max_rect(dvr_bounds), |ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    glass_frame(p, 224)
                        .corner_radius(CornerRadius::same(7))
                        .inner_margin(Margin::symmetric(8, 3))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(dvr_txt)
                                    .monospace()
                                    .strong()
                                    .size(10.5)
                                    .color(p.yellow),
                            );
                        })
                        .response
                        .rect
                })
                .inner
            });
            self.last_hud_rects.push(dvr_resp.inner);
        }

        if st.chrono_map_tool.enabled {
            let ch_top = tl_actual.bottom() + 8.0;
            let ch_left = if self.layer_popover_open {
                rect.left() + 310.0
            } else {
                rect.left() + 10.0
            };
            let ch_w = (rect.right() - ch_left - 12.0).clamp(240.0, 440.0);
            let ch_bounds = Rect::from_min_size(Pos2::new(ch_left, ch_top), Vec2::new(ch_w, 130.0));
            let ch_resp = ui.scope_builder(egui::UiBuilder::new().max_rect(ch_bounds), |ui| {
                glass_frame(p, 234)
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(t("GÖLGE KRONOLOKASYONU", "SHADOW CHRONOLOCATION"))
                                    .strong()
                                    .size(11.0)
                                    .color(p.yellow),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button(t("Kapat", "Close")).clicked() {
                                    st.chrono_map_tool.enabled = false;
                                    self.chrono_anchor = None;
                                    self.chrono_tip = None;
                                    self.chrono_matches.clear();
                                }
                            });
                        });
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(t("Yükseklik:", "Height:")).size(10.5).color(p.fg_secondary));
                            if ui
                                .add(
                                    egui::DragValue::new(&mut self.chrono_object_height_m)
                                        .range(1.0..=300.0)
                                        .speed(0.5)
                                        .suffix(" m"),
                                )
                                .changed()
                            {
                                self.recompute_shadow_chronolocation(st);
                            }
                            ui.label(
                                RichText::new(format!("UTC {}", self.chrono_date.format("%Y-%m-%d")))
                                    .monospace()
                                    .size(10.0)
                                    .color(p.fg_muted),
                            );
                        });
                        if self.chrono_anchor.is_none() {
                            ui.label(
                                RichText::new(t(
                                    "Haritada nesne köşesini tıklayıp gölge ucuna sürükleyin.",
                                    "Click corner on map and drag to shadow tip.",
                                ))
                                .size(10.5)
                                .color(p.cyan),
                            );
                        } else if self.chrono_matches.is_empty() {
                            ui.label(
                                RichText::new(t(
                                    "Gölge ucunu tıklayın/sürükleyin (eşleşen UTC penceresi hesaplanır).",
                                    "Click/drag shadow tip to solve UTC window.",
                                ))
                                .size(10.5)
                                .color(p.fg_secondary),
                            );
                        } else {
                            let idx = self.chrono_selected_idx.min(self.chrono_matches.len() - 1);
                            let match_count = self.chrono_matches.len();
                            let m_utc = self.chrono_matches[idx].utc_hhmm.clone();
                            let m_el = self.chrono_matches[idx].elevation_deg;
                            let m_err = self.chrono_matches[idx].error_pct;
                            let mut delta_idx: Option<usize> = None;
                            ui.horizontal(|ui| {
                                if ui.small_button("<").clicked() && match_count > 1 {
                                    delta_idx = Some((idx + match_count - 1) % match_count);
                                }
                                ui.label(
                                    RichText::new(format!(
                                        "{} (±3m) · El {:.1}° · Err {:.1}% [{}/{}]",
                                        m_utc,
                                        m_el,
                                        m_err,
                                        idx + 1,
                                        match_count
                                    ))
                                    .monospace()
                                    .size(10.5)
                                    .color(p.green),
                                );
                                if ui.small_button(">").clicked() && match_count > 1 {
                                    delta_idx = Some((idx + 1) % match_count);
                                }
                            });
                            if let Some(new_idx) = delta_idx {
                                self.chrono_selected_idx = new_idx;
                                self.apply_selected_chrono_match(st);
                            }
                            if let Some((alat, alon)) = self.chrono_anchor {
                                if let Some(sel_utc) = st.chrono_map_tool.selected_utc {
                                    let pass_summary = summarize_chrono_passes(st, alat, alon, sel_utc);
                                    ui.label(
                                        RichText::new(pass_summary)
                                            .monospace()
                                            .size(9.8)
                                            .color(p.cyan),
                                    );
                                }
                            }
                        }
                    })
                    .response
                    .rect
            });
            self.last_hud_rects.push(ch_resp.inner);
        }

        // 2.6 Translucent Bottom Arazi & %60 Fresnel Kesit Profili (`egui_plot`)
        if (st.tactical_ruler.is_some() || st.elevation_profile.is_some())
            && st.elevation_profile.is_some()
        {
            if let Some(prof_rect) = self.render_fresnel_profile_hud(ui, rect, st, p) {
                self.last_hud_rects.push(prof_rect);
            }
        }

        // 3. Bottom-Left Minimal Translucent Mono Badge (LAT · LON · Z · MAP SOURCE)
        let (disp_lat, disp_lon) = self
            .last_hover_lat_lon
            .unwrap_or((st.map_center_lat, st.map_center_lon));
        let lat_hem = if disp_lat >= 0.0 { 'N' } else { 'S' };
        let lon_hem = if disp_lon >= 0.0 { 'E' } else { 'W' };
        let src_lbl = if self.mode_3d {
            "3D ORBITAL"
        } else if self.basemap == BasemapStyle::VectorOnly {
            "VECTOR"
        } else {
            self.basemap.label()
        };
        let z_txt = if self.mode_3d {
            format!("Z{:.2}", self.globe.zoom)
        } else {
            format!("Z{:.1}", st.map_zoom)
        };
        let badge_txt = format!(
            "{:05.2}{} · {:06.2}{} · {} · {}",
            disp_lat.abs(),
            lat_hem,
            disp_lon.abs(),
            lon_hem,
            z_txt,
            src_lbl
        );

        let br_w = if show_scale_in_zoom { 142.0_f32 } else { 72.0_f32 };
        let bl_max_w = (rect.width() - br_w - 28.0).clamp(130.0, 420.0);
        let bl_bounds = Rect::from_min_size(
            Pos2::new(rect.left() + 10.0, rect.bottom() - 32.0),
            Vec2::new(bl_max_w, 22.0),
        );
        let bl_resp = ui.scope_builder(egui::UiBuilder::new().max_rect(bl_bounds), |ui| {
            glass_frame(p, 185)
                .corner_radius(CornerRadius::same(6))
                .inner_margin(egui::Margin::symmetric(8, 3))
                .show(ui, |ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(badge_txt)
                                .monospace()
                                .size(10.5)
                                .color(p.fg_secondary),
                        )
                        .truncate(),
                    );
                })
                .response
                .rect
        });
        self.last_hud_rects.push(bl_resp.inner);

        // 4. Bottom-Right Subtle Zoom [- / +] Pill (+ compact scale readout)
        let br_bounds = Rect::from_min_size(
            Pos2::new(rect.right() - br_w - 10.0, rect.bottom() - 34.0),
            Vec2::new(br_w, 24.0),
        );
        let br_resp = ui.scope_builder(egui::UiBuilder::new().max_rect(br_bounds), |ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                glass_frame(p, 200)
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(egui::Margin::symmetric(6, 2))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                            if show_scale_in_zoom {
                                let (scale_km, _) = if let Some(pr) = proj {
                                    pr.nice_scale_bar(st.map_center_lat, 58.0)
                                } else {
                                    let earth_r =
                                        TacticalGlobe::earth_radius(rect, self.globe.zoom).max(40.0);
                                    let px_per_km = (earth_r as f64) / 6371.0;
                                    let raw_km = 56.0 / px_per_km;
                                    let steps = [50.0, 100.0, 250.0, 500.0, 1000.0, 2000.0, 5000.0];
                                    let chosen = steps
                                        .iter()
                                        .copied()
                                        .rfind(|&s| s <= raw_km * 1.15)
                                        .unwrap_or(50.0);
                                    (chosen, 40.0)
                                };
                                let sc_lbl = if scale_km >= 1.0 {
                                    format!("{:.0}km", scale_km)
                                } else {
                                    format!("{:.0}m", scale_km * 1000.0)
                                };
                                ui.label(
                                    RichText::new(sc_lbl)
                                        .monospace()
                                        .size(10.0)
                                        .color(p.fg_muted),
                                );
                            }

                            if hud_zoom_btn(ui, "-", p) {
                                if self.mode_3d {
                                    self.globe.zoom = (self.globe.zoom / 1.35).clamp(0.55, 85.0);
                                } else {
                                    st.map_zoom = (st.map_zoom / 1.45).clamp(0.7, 5000.0);
                                }
                            }
                            if hud_zoom_btn(ui, "+", p) {
                                if self.mode_3d {
                                    self.globe.zoom = (self.globe.zoom * 1.35).clamp(0.55, 85.0);
                                } else {
                                    st.map_zoom = (st.map_zoom * 1.45).clamp(0.7, 5000.0);
                                }
                            }
                        });
                    })
                    .response
                    .rect
            })
            .inner
        });
        self.last_hud_rects.push(br_resp.inner);
    }

    fn render_2d_3d_segmented(&mut self, ui: &mut egui::Ui, st: &mut AppState, p: &GuiPalette) {
        let (well_rect, _) = ui.allocate_exact_size(Vec2::new(62.0, 20.0), Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(well_rect, CornerRadius::same(5), p.bg_primary);
        painter.rect_stroke(
            well_rect,
            CornerRadius::same(5),
            Stroke::new(1.0, p.border_dim),
            StrokeKind::Inside,
        );

        let left_r = Rect::from_min_max(
            well_rect.min + Vec2::splat(1.0),
            Pos2::new(well_rect.center().x, well_rect.max.y - 1.0),
        );
        let right_r = Rect::from_min_max(
            Pos2::new(well_rect.center().x, well_rect.min.y + 1.0),
            well_rect.max - Vec2::splat(1.0),
        );

        let r2d = ui.interact(left_r, ui.scope_id().with("seg_2d"), Sense::click());
        r2d.widget_info(|| WidgetInfo::labeled(Role::Button, true, "2D"));
        let r3d = ui.interact(right_r, ui.scope_id().with("seg_3d"), Sense::click());
        r3d.widget_info(|| WidgetInfo::labeled(Role::Button, true, "3D"));

        let active_fill = Color32::from_rgba_unmultiplied(p.cyan.r(), p.cyan.g(), p.cyan.b(), 38);
        let active_stroke = Stroke::new(
            1.0,
            Color32::from_rgba_unmultiplied(p.cyan.r(), p.cyan.g(), p.cyan.b(), 145),
        );

        for (seg_r, resp, lbl, is_active) in [
            (left_r, &r2d, "2D", !self.mode_3d),
            (right_r, &r3d, "3D", self.mode_3d),
        ] {
            if is_active {
                painter.rect_filled(seg_r, CornerRadius::same(4), active_fill);
                painter.rect_stroke(seg_r, CornerRadius::same(4), active_stroke, StrokeKind::Inside);
            } else if resp.hovered() {
                painter.rect_filled(seg_r, CornerRadius::same(4), p.bg_highlight);
            }
            painter.text(
                seg_r.center(),
                Align2::CENTER_CENTER,
                lbl,
                FontId::proportional(11.0),
                if is_active { p.cyan } else { p.fg_secondary },
            );
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
        }

        if r2d.clicked() {
            self.mode_3d = false;
        }
        if r3d.clicked() {
            self.mode_3d = true;
            let gzoom = (st.map_zoom.sqrt() * 0.65).clamp(0.85, 85.0);
            self.globe
                .center_on(st.map_center_lat, st.map_center_lon, Some(gzoom));
        }
    }

    fn render_filters_layers_drawer(
        &mut self,
        ui: &mut egui::Ui,
        pop_rect: Rect,
        st: &mut AppState,
        active_layers: u32,
        p: &GuiPalette,
    ) -> Rect {
        let cur_lens = (st.air_targets.len(), st.sea_targets.len());
        let needs_recount = self.cached_counts_at.is_none_or(|t| {
            let el = t.elapsed();
            el >= Duration::from_millis(1200)
                || (self.cached_counts_lens != cur_lens && el >= Duration::from_millis(500))
        });
        if needs_recount {
            let mut air_counts = [0usize; 9];
            for a in st.air_targets.iter() {
                let idx = classify_aircraft(a) as usize;
                if idx < air_counts.len() {
                    air_counts[idx] += 1;
                }
            }
            let mut sea_counts = [0usize; 5];
            for v in st.sea_targets.iter() {
                let idx = classify_vessel(v) as usize;
                if idx < sea_counts.len() {
                    sea_counts[idx] += 1;
                }
            }
            self.cached_air_counts = air_counts;
            self.cached_sea_counts = sea_counts;
            self.cached_counts_at = Some(Instant::now());
            self.cached_counts_lens = cur_lens;
        }
        let air_counts = self.cached_air_counts;
        let sea_counts = self.cached_sea_counts;

        let resp = ui.scope_builder(egui::UiBuilder::new().max_rect(pop_rect), |ui| {
            egui::Frame::new()
                .fill(p.drawer_fill(238))
                .stroke(p.drawer_stroke())
                .corner_radius(CornerRadius::same(10))
                .shadow(p.glass_shadow())
                .inner_margin(Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.set_width((pop_rect.width() - 22.0).max(160.0));
                ui.horizontal(|ui| {
                    let (icon_r, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                    draw_icon(ui.painter(), icon_r.center(), 12.0, Icon::Layers, p.cyan);
                    ui.label(
                        RichText::new(format!(
                            "{} ({}/21)",
                            t("Katmanlar & Filtreler", "Layers & Filters"),
                            active_layers
                        ))
                        .strong()
                        .size(12.5)
                        .color(p.fg_primary),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("x").clicked() {
                            self.layer_popover_open = false;
                        }
                    });
                });
                ui.add_space(3.0);
                let (div_r, _) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
                ui.painter()
                    .line_segment([div_r.left_center(), div_r.right_center()], p.hairline_stroke());
                ui.add_space(5.0);

                    ScrollArea::vertical()
                        .id_salt("hybrid_map_layers_filters_drawer_v4")
                        .max_height((pop_rect.height() - 48.0).max(100.0))
                        .show(ui, |ui| {
                            // 1. Hızlı Hedef Filtreleri
                            drawer_section_label(
                                ui,
                                t("HIZLI HEDEF FİLTRELERİ", "QUICK TARGET FILTERS"),
                                p,
                            );
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
                                let all_active = self.filters.is_all_targets();
                                if drawer_chip(ui, t("Tümü", "All"), all_active, p.cyan, p) {
                                    self.filters.reset_targets();
                                }
                                if drawer_chip(
                                    ui,
                                    t("Sadece Askerî (MIL)", "Military Only (MIL)"),
                                    self.filters.military_only,
                                    p.red,
                                    p,
                                ) {
                                    self.filters.military_only = !self.filters.military_only;
                                }
                                if drawer_chip(
                                    ui,
                                    t("Acil (7500/7600/7700)", "Emergency (7500/7600/7700)"),
                                    self.filters.emergency_only,
                                    p.red,
                                    p,
                                ) {
                                    self.filters.emergency_only = !self.filters.emergency_only;
                                }
                                if drawer_chip(
                                    ui,
                                    t("İzleme Listesi", "Watchlist"),
                                    self.filters.watchlist_only,
                                    p.yellow,
                                    p,
                                ) {
                                    self.filters.watchlist_only = !self.filters.watchlist_only;
                                }
                            });
                            ui.add_space(7.0);

                            // 2. Uçak Türleri (9 sınıf)
                            ui.horizontal(|ui| {
                                drawer_section_label(
                                    ui,
                                    t("UÇAK TÜRLERİ (9 SINIF)", "AIRCRAFT CLASSES (9)"),
                                    p,
                                );
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.small_button(t("Hiçbiri", "None")).clicked() {
                                        self.filters.aircraft_class_mask = 0;
                                    }
                                    if ui.small_button(t("Tümü", "All")).clicked() {
                                        self.filters.aircraft_class_mask = u16::MAX;
                                    }
                                });
                            });
                            for cls in AircraftClass::all() {
                                let bit = cls.bit();
                                let mut enabled = (self.filters.aircraft_class_mask & bit) != 0;
                                let count = air_counts[cls as usize];
                                if drawer_class_row(
                                    ui,
                                    &mut enabled,
                                    t(cls.label_tr(), cls.label_en()),
                                    count,
                                    p.cyan,
                                    p,
                                    |painter, center, col| {
                                        draw_aircraft_2d(
                                            painter,
                                            center,
                                            6.2,
                                            Some(45.0),
                                            cls,
                                            col,
                                            false,
                                        );
                                    },
                                ) {
                                    if enabled {
                                        self.filters.aircraft_class_mask |= bit;
                                    } else {
                                        self.filters.aircraft_class_mask &= !bit;
                                    }
                                }
                            }
                            ui.add_space(7.0);

                            // 3. Deniz Araçları (5 sınıf)
                            ui.horizontal(|ui| {
                                drawer_section_label(
                                    ui,
                                    t("DENİZ ARAÇLARI (5 SINIF)", "VESSEL CLASSES (5)"),
                                    p,
                                );
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.small_button(t("Hiçbiri", "None")).clicked() {
                                        self.filters.vessel_class_mask = 0;
                                    }
                                    if ui.small_button(t("Tümü", "All")).clicked() {
                                        self.filters.vessel_class_mask = u8::MAX;
                                    }
                                });
                            });
                            for cls in VesselClass::all() {
                                let bit = cls.bit();
                                let mut enabled = (self.filters.vessel_class_mask & bit) != 0;
                                let count = sea_counts[cls as usize];
                                if drawer_class_row(
                                    ui,
                                    &mut enabled,
                                    t(cls.label_tr(), cls.label_en()),
                                    count,
                                    p.green,
                                    p,
                                    |painter, center, col| {
                                        draw_vessel_2d(
                                            painter,
                                            center,
                                            6.0,
                                            Some(45.0),
                                            cls,
                                            col,
                                            false,
                                        );
                                    },
                                ) {
                                    if enabled {
                                        self.filters.vessel_class_mask |= bit;
                                    } else {
                                        self.filters.vessel_class_mask &= !bit;
                                    }
                                }
                            }
                            ui.add_space(7.0);

                            // 4. Kategorize Katmanlar (21 katman) + NOTAM Dolgusu + Temel / Tümü + CCTV
                            ui.horizontal(|ui| {
                                drawer_section_label(
                                    ui,
                                    t("KATEGORİZE KATMANLAR (21)", "CATEGORIZED LAYERS (21)"),
                                    p,
                                );
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.small_button(t("Temel", "Core")).clicked() {
                                        st.geoint_layers = 0b111;
                                    }
                                    if ui.small_button(t("Tümü", "All")).clicked() {
                                        st.geoint_layers = (1u32 << 21) - 1;
                                    }
                                });
                            });
                            for (grp_tr, grp_en, bits) in LAYER_GROUPS {
                                ui.add_space(3.0);
                                ui.label(
                                    RichText::new(t(grp_tr, grp_en))
                                        .size(10.5)
                                        .strong()
                                        .color(p.yellow),
                                );
                                for &bit in bits {
                                    if let Some(&(_, tr_l, en_l)) =
                                        LAYER_META.iter().find(|&&(b, _, _)| b == bit)
                                    {
                                        let mask = 1u32 << bit;
                                        let mut enabled = (st.geoint_layers & mask) != 0;
                                        if ui
                                            .checkbox(
                                                &mut enabled,
                                                RichText::new(t(tr_l, en_l)).size(11.2),
                                            )
                                            .changed()
                                        {
                                            if enabled {
                                                st.geoint_layers |= mask;
                                            } else {
                                                st.geoint_layers &= !mask;
                                            }
                                        }
                                    }
                                }
                            }
                            ui.separator();
                            ui.checkbox(
                                &mut self.filters.show_notam_fill,
                                RichText::new(t("NOTAM Dolgusu", "NOTAM Polygon Fill")).size(11.2),
                            );
                            ui.checkbox(
                                &mut st.show_cctv_layer,
                                RichText::new(t("Açık Trafik CCTV", "Public Traffic CCTV")).size(11.2),
                            );
                            ui.add_space(6.0);
                            drawer_section_label(
                                ui,
                                t("SENTINEL v5 KATMANLARI", "SENTINEL v5 LAYERS"),
                                p,
                            );
                            ui.checkbox(
                                &mut st.terrain_hillshade_enabled,
                                RichText::new(t("DEM Kabartma (Hillshade)", "DEM Terrain Hillshade")).size(11.2),
                            );
                            ui.checkbox(
                                &mut st.rainviewer_enabled,
                                RichText::new(t("RainViewer Doppler Radar", "RainViewer Weather Radar")).size(11.2),
                            );
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(t("Akış:", "Flow:")).size(11.0).color(p.fg_secondary));
                                let flow_lbl = match st.weather_flow_mode {
                                    1 => t("10m Yüzey Rüzgarı", "10m Surface Wind"),
                                    2 => t("250hPa Jetstream", "250hPa Jetstream"),
                                    3 => t("Deniz Akıntıları", "Marine Currents"),
                                    _ => t("Kapalı", "Off"),
                                };
                                egui::ComboBox::from_id_salt("v5_weather_flow_combo")
                                    .width(136.0)
                                    .selected_text(RichText::new(flow_lbl).size(10.8))
                                    .show_ui(ui, |ui| {
                                        for (m, lbl) in [
                                            (0u8, t("Kapalı", "Off")),
                                            (1u8, t("10m Yüzey Rüzgarı", "10m Surface Wind")),
                                            (2u8, t("250hPa Jetstream", "250hPa Jetstream")),
                                            (3u8, t("Deniz Akıntıları", "Marine Currents")),
                                        ] {
                                            ui.selectable_value(&mut st.weather_flow_mode, m, lbl);
                                        }
                                    });
                            });
                            ui.checkbox(
                                &mut self.filters.show_stac_footprints,
                                RichText::new(t("STAC Sentinel-2 İzleri", "STAC Sentinel-2 Footprints")).size(11.2),
                            );
                            ui.checkbox(
                                &mut self.filters.show_viewshed_cbrn,
                                RichText::new(t("Viewshed & CBRN Katmanı", "Viewshed & CBRN Overlay")).size(11.2),
                            );
                            ui.checkbox(
                                &mut self.filters.show_forensics,
                                RichText::new(t("Forensics (tar1090/Spoof/STS)", "Forensics (tar1090/Spoof/STS)")).size(11.2),
                            );
                            ui.checkbox(
                                &mut self.filters.show_wspr_arcs,
                                RichText::new(t("WSPR HF Yayılım Yayları", "WSPR HF Propagation Arcs")).size(11.2),
                            );
                            ui.checkbox(
                                &mut self.filters.show_space_wx,
                                RichText::new(t("Uzay Hava (D-RAP & Aurora)", "SpaceWx (D-RAP & Aurora)")).size(11.2),
                            );
                            ui.checkbox(
                                &mut self.filters.show_feodo_c2,
                                RichText::new(t("Feodo C2 Tehdit Noktaları", "Feodo C2 Threat Markers")).size(11.2),
                            );
                        });
                })
                .response
                .rect
        });
        resp.inner
    }

    fn apply_aor_target(&mut self, st: &mut AppState, target: AorTarget) {
        match target {
            AorTarget::Preset(idx, gzoom) => {
                ArgusController::apply_region_preset(st, idx);
                if self.mode_3d {
                    self.globe
                        .center_on(st.map_center_lat, st.map_center_lon, Some(gzoom));
                }
            }
            AorTarget::Coords(lat, lon, z2d, z3d) => {
                st.follow_target_id = None;
                st.map_center_lat = lat;
                st.map_center_lon = lon;
                st.map_zoom = z2d;
                if self.mode_3d {
                    self.globe.center_on(lat, lon, Some(z3d));
                }
            }
        }
        self.last_synced_center = Some((st.map_center_lat, st.map_center_lon));
    }

    fn fit_map_view(&mut self, st: &mut AppState) {
        if let Some(ref sid) = st.selected_target_id {
            if let Some(tr) = st
                .air_targets
                .iter()
                .chain(st.sea_targets.iter())
                .find(|t| &t.id == sid)
            {
                st.map_center_lat = tr.geo.lat;
                st.map_center_lon = tr.geo.lon;
                st.map_zoom = st.map_zoom.max(5.5);
                self.globe.center_on(tr.geo.lat, tr.geo.lon, Some(2.8));
                self.last_synced_center = Some((st.map_center_lat, st.map_center_lon));
                return;
            }
        }
        ArgusController::apply_region_preset(st, 0);
        self.active_aor_label = "TR";
        self.globe
            .center_on(st.map_center_lat, st.map_center_lon, Some(1.85));
        self.last_synced_center = Some((st.map_center_lat, st.map_center_lon));
    }

    fn visible_tile_range(proj: &MapProjection, z: u8) -> (i32, i32, i32, i32, i32) {
        let n = 1i32 << z;
        let (lat_n, lon_w) = proj.screen_to_lat_lon(proj.rect.left_top());
        let (lat_s, lon_e) = proj.screen_to_lat_lon(proj.rect.right_bottom());
        let (nx0, ny0) = projection::lat_lon_to_norm(lat_n, lon_w);
        let (nx1, ny1) = projection::lat_lon_to_norm(lat_s, lon_e);

        let ty_min = ((ny0 * n as f64).floor() as i32 - 1).clamp(0, n - 1);
        let ty_max = ((ny1 * n as f64).ceil() as i32 + 1).clamp(0, n - 1);

        let span_norm = (proj.rect.width() as f64) / proj.world_px;
        let tx_start = if span_norm >= 0.95 {
            0
        } else {
            ((nx0 * n as f64).floor() as i32) - 1
        };
        let tx_end = if span_norm >= 0.95 {
            n - 1
        } else {
            let mut e = ((nx1 * n as f64).ceil() as i32) + 1;
            if e < tx_start {
                e += n;
            }
            e
        };
        (n, tx_start, tx_end, ty_min, ty_max)
    }

    fn are_visible_tiles_cached(&self, proj: &MapProjection) -> bool {
        if self.basemap == BasemapStyle::VectorOnly {
            return false;
        }
        let z = proj.slippy_zoom().min(self.basemap.max_zoom());
        let (n, tx_start, tx_end, ty_min, ty_max) = Self::visible_tile_range(proj, z);
        let mut checked = 0usize;
        for tx_raw in tx_start..=tx_end {
            let wrap = tx_raw.div_euclid(n);
            let tx = tx_raw.rem_euclid(n) as u32;
            for ty in ty_min..=ty_max {
                if checked > 96 {
                    return true;
                }
                let t_rect = proj.tile_screen_rect(z, tx as i32, ty, wrap);
                if !t_rect.intersects(proj.rect) {
                    continue;
                }
                checked += 1;
                let key = TileKey {
                    style: self.basemap,
                    z,
                    x: tx,
                    y: ty as u32,
                };
                if !self.tiles.is_cached(&key) {
                    return false;
                }
            }
        }
        checked > 0
    }

    fn draw_slippy_tiles(
        &mut self,
        painter: &egui::Painter,
        ctx: &egui::Context,
        proj: &MapProjection,
        optics: argus_core::theme::SensorOptics,
        p: &GuiPalette,
    ) {
        let z = proj.slippy_zoom().min(self.basemap.max_zoom());
        let tint = p.tile_tint(optics);
        let (n, tx_start, tx_end, ty_min, ty_max) = Self::visible_tile_range(proj, z);

        let mut drawn = 0usize;
        for tx_raw in tx_start..=tx_end {
            let wrap = tx_raw.div_euclid(n);
            let tx = tx_raw.rem_euclid(n) as u32;
            for ty in ty_min..=ty_max {
                if drawn > 96 {
                    break;
                }
                let t_rect = proj.tile_screen_rect(z, tx as i32, ty, wrap);
                if !t_rect.intersects(proj.rect) {
                    continue;
                }
                drawn += 1;
                let key = TileKey {
                    style: self.basemap,
                    z,
                    x: tx,
                    y: ty as u32,
                };
                if let Some(tex) = self.tiles.get_texture(&key) {
                    painter.image(
                        tex.id(),
                        t_rect,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        tint,
                    );
                } else {
                    if let Some((parent_tex, uv)) = self.tiles.find_parent_fallback(key) {
                        painter.image(parent_tex.id(), t_rect, uv, tint);
                    }
                    self.tiles.request_tile(key, ctx);
                }
            }
        }
    }

    fn draw_hillshade_tiles(
        &mut self,
        painter: &egui::Painter,
        ctx: &egui::Context,
        proj: &MapProjection,
        _p: &GuiPalette,
    ) {
        let z = proj.slippy_zoom().clamp(2, DEM_MAX_ZOOM.min(13));
        let tint = Color32::from_white_alpha(115);
        let (n, tx_start, tx_end, ty_min, ty_max) = Self::visible_tile_range(proj, z);

        let mut drawn = 0usize;
        for tx_raw in tx_start..=tx_end {
            let wrap = tx_raw.div_euclid(n);
            let tx = tx_raw.rem_euclid(n) as u32;
            for ty in ty_min..=ty_max {
                if drawn > 64 {
                    break;
                }
                let t_rect = proj.tile_screen_rect(z, tx as i32, ty, wrap);
                if !t_rect.intersects(proj.rect) {
                    continue;
                }
                drawn += 1;
                if let Some(tex) = self.dem.hillshade_texture(z, tx, ty as u32, ctx) {
                    painter.image(
                        tex.id(),
                        t_rect,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        tint,
                    );
                } else if let Some((parent_tex, uv)) =
                    self.dem.find_parent_hillshade_fallback(z, tx, ty as u32)
                {
                    painter.image(parent_tex.id(), t_rect, uv, tint);
                }
            }
        }
    }

    fn draw_rainviewer_tiles(
        &mut self,
        painter: &egui::Painter,
        ctx: &egui::Context,
        proj: &MapProjection,
        st: &AppState,
    ) {
        if st.rainviewer_frames.is_empty() {
            return;
        }
        let idx = self.rainviewer_frame_idx % st.rainviewer_frames.len();
        let frame = &st.rainviewer_frames[idx];
        let z = proj.slippy_zoom().min(RAINVIEWER_MAX_ZOOM);
        let tint = Color32::from_white_alpha(165);
        let (n, tx_start, tx_end, ty_min, ty_max) = Self::visible_tile_range(proj, z);

        let mut drawn = 0usize;
        for tx_raw in tx_start..=tx_end {
            let wrap = tx_raw.div_euclid(n);
            let tx = tx_raw.rem_euclid(n) as u32;
            for ty in ty_min..=ty_max {
                if drawn > 64 {
                    break;
                }
                let t_rect = proj.tile_screen_rect(z, tx as i32, ty, wrap);
                if !t_rect.intersects(proj.rect) {
                    continue;
                }
                drawn += 1;
                if let Some(tex) = self
                    .tiles
                    .get_rainviewer_texture(&frame.path, z, tx, ty as u32)
                {
                    painter.image(
                        tex.id(),
                        t_rect,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        tint,
                    );
                } else {
                    if let Some((ptex, uv)) = self.tiles.find_rainviewer_parent_fallback(
                        &frame.path,
                        z,
                        tx,
                        ty as u32,
                    ) {
                        painter.image(ptex.id(), t_rect, uv, tint);
                    }
                    self.tiles.request_rainviewer_tile(
                        &frame.host,
                        &frame.path,
                        z,
                        tx,
                        ty as u32,
                        ctx,
                    );
                }
            }
        }
    }

    fn prefetch_dem_bbox(
        &mut self,
        ctx: &egui::Context,
        lat_a: f64,
        lon_a: f64,
        lat_b: f64,
        lon_b: f64,
        z: u8,
    ) {
        let min_lat = lat_a.min(lat_b).clamp(-84.0, 84.0);
        let max_lat = lat_a.max(lat_b).clamp(-84.0, 84.0);
        let min_lon = lon_a.min(lon_b);
        let max_lon = lon_a.max(lon_b);
        let (tx0, ty0) = TerrariumDemCache::lat_lon_to_tile(max_lat, min_lon, z);
        let (tx1, ty1) = TerrariumDemCache::lat_lon_to_tile(min_lat, max_lon, z);
        let n = 1u32 << z;
        let x_lo = tx0.min(tx1);
        let x_hi = tx0.max(tx1).min(x_lo + 4);
        let y_lo = ty0.min(ty1);
        let y_hi = ty0.max(ty1).min(y_lo + 4);
        for tx in x_lo..=x_hi {
            let wx = tx % n;
            for ty in y_lo..=y_hi {
                if let Some(grid) = self.dem.get_elevation_grid(z, wx, ty) {
                    if self.dem_grid.get_tile(z, wx, ty).is_none() {
                        self.dem_grid.insert_tile(z, wx, ty, grid.to_vec());
                    }
                } else {
                    self.dem.request_tile(z, wx, ty, ctx);
                }
            }
        }
    }

    fn sync_and_recompute_terrain(
        &mut self,
        ctx: &egui::Context,
        st: &mut AppState,
        dem_updated: bool,
    ) {
        for i in 0..st.viewshed_sites.len() {
            let (lat, lon, range_km, empty_poly) = {
                let s = &st.viewshed_sites[i];
                (s.lat, s.lon, s.range_km, s.polygon.is_empty())
            };
            let z = if range_km > 60.0 { 9 } else { 10 };
            let ddeg = (range_km / 111.0).clamp(0.15, 2.5);
            self.prefetch_dem_bbox(ctx, lat - ddeg, lon - ddeg, lat + ddeg, lon + ddeg, z);
            if dem_updated || empty_poly {
                compute_viewshed_polygon(&self.dem_grid, &mut st.viewshed_sites[i], 72, 32);
            }
        }

        if let Some(ref ruler) = st.tactical_ruler {
            let (slat, slon, _) = ruler.pin_a;
            let (elat, elon) = ruler
                .pin_b
                .as_ref()
                .map(|(la, lo, _)| (*la, *lo))
                .or(self.last_hover_lat_lon)
                .unwrap_or((st.map_center_lat, st.map_center_lon));

            self.prefetch_dem_bbox(ctx, slat, slon, elat, elon, 10);

            let key = (
                (slat * 1000.0).round() as i64,
                (slon * 1000.0).round() as i64,
                (elat * 1000.0).round() as i64,
                (elon * 1000.0).round() as i64,
                st.selected_target_id.as_ref().map(|s| s.len() as i64).unwrap_or(0),
                self.dem_grid.len(),
            );
            if dem_updated || self.cached_profile_key != Some(key) || st.elevation_profile.is_none() {
                let ground_a = self.dem.sample_elevation_m(slat, slon).unwrap_or(0.0) as f64;
                let ground_b = self.dem.sample_elevation_m(elat, elon).unwrap_or(0.0) as f64;
                let alt_a_m = ground_a + 30.0;
                let target_alt_m = st
                    .selected_target_id
                    .as_ref()
                    .and_then(|sid| {
                        st.air_targets
                            .iter()
                            .find(|a| &a.id == sid)
                            .and_then(|a| a.geo.alt_m)
                    })
                    .filter(|v| v.is_finite() && *v > ground_b)
                    .unwrap_or(ground_b + 30.0);
                let prof = compute_elevation_profile(
                    &self.dem_grid,
                    slat,
                    slon,
                    alt_a_m,
                    elat,
                    elon,
                    target_alt_m,
                    2400.0,
                    96,
                );
                st.elevation_profile = Some(prof);
                self.cached_profile_key = Some(key);
            }
        }
    }

    fn spawn_viewshed_at(
        &mut self,
        ctx: &egui::Context,
        st: &mut AppState,
        lat: f64,
        lon: f64,
        range_km: f64,
        antenna_agl_m: f64,
    ) {
        let nearest_name = st
            .tactical_pois
            .iter()
            .filter(|poi| haversine_km(lat, lon, poi.lat, poi.lon) <= 4.0)
            .map(|poi| poi.name.clone())
            .next()
            .or_else(|| {
                st.military_bases
                    .iter()
                    .filter(|b| haversine_km(lat, lon, b.lat, b.lon) <= 6.0)
                    .map(|b| b.name.clone())
                    .next()
            })
            .unwrap_or_else(|| format!("{:.2},{:.2}", lat, lon));

        let z = if range_km > 60.0 { 9 } else { 10 };
        let ddeg = (range_km / 111.0).clamp(0.15, 2.5);
        self.prefetch_dem_bbox(ctx, lat - ddeg, lon - ddeg, lat + ddeg, lon + ddeg, z);

        let mut site = ViewshedSite {
            id: format!("VS-{}", st.viewshed_sites.len() + 1),
            name: nearest_name,
            lat,
            lon,
            antenna_agl_m,
            range_km,
            target_agl_m: 50.0,
            rays_deg: Vec::new(),
            ray_distances_km: Vec::new(),
            polygon: Vec::new(),
        };
        compute_viewshed_polygon(&self.dem_grid, &mut site, 72, 32);
        if st.viewshed_sites.len() >= 8 {
            st.viewshed_sites.remove(0);
        }
        st.viewshed_sites.push(site);
    }

    fn spawn_cbrn_at(
        &self,
        st: &mut AppState,
        lat: f64,
        lon: f64,
        preset: CbrnAgentPreset,
    ) {
        let (wind_spd, wind_dir) = st
            .wind_grid
            .iter()
            .filter(|w| w.lat.is_finite() && w.lon.is_finite() && w.speed_10m_kts.is_finite())
            .min_by(|a, b| {
                haversine_km(lat, lon, a.lat, a.lon)
                    .total_cmp(&haversine_km(lat, lon, b.lat, b.lon))
            })
            .map(|w| (w.speed_10m_kts, w.dir_10m_deg))
            .or_else(|| {
                st.station_weather
                    .as_ref()
                    .map(|sw| (sw.wind_kts, sw.wind_deg))
            })
            .unwrap_or((12.0, 270.0));

        let sim = simulate_cbrn(
            format!("CBRN-{}", st.cbrn_sims.len() + 1),
            preset.label(),
            lat,
            lon,
            preset,
            wind_spd,
            wind_dir,
            &st.tactical_pois,
        );
        if st.cbrn_sims.len() >= 6 {
            st.cbrn_sims.remove(0);
        }
        st.cbrn_sims.push(sim);
    }

    fn recompute_shadow_chronolocation(&mut self, st: &mut AppState) {
        let (Some((alat, alon)), Some((tlat, tlon))) = (self.chrono_anchor, self.chrono_tip) else {
            return;
        };
        let shadow_m = (haversine_km(alat, alon, tlat, tlon) * 1000.0).max(0.2);
        let shadow_az = initial_bearing_deg(alat, alon, tlat, tlon);
        self.chrono_matches = chronolocate_by_shadow(
            alat,
            alon,
            self.chrono_date,
            self.chrono_object_height_m,
            shadow_m,
            Some(shadow_az),
        );
        self.chrono_selected_idx = 0;
        self.apply_selected_chrono_match(st);
    }

    fn apply_selected_chrono_match(&self, st: &mut AppState) {
        let Some((alat, alon)) = self.chrono_anchor else {
            return;
        };
        if let Some(m) = self.chrono_matches.get(self.chrono_selected_idx) {
            let hhmm = m.utc_hhmm.trim_end_matches('Z');
            let parts: Vec<&str> = hhmm.split(':').collect();
            if parts.len() == 2 {
                if let (Ok(hh), Ok(mm)) = (parts[0].parse::<u32>(), parts[1].parse::<u32>()) {
                    if let Some(ndt) = self.chrono_date.and_hms_opt(hh, mm, 0) {
                        let dt = Utc.from_utc_datetime(&ndt);
                        let pos = solar_position_utc(alat, alon, dt);
                        st.chrono_map_tool.sun_azimuth_deg = pos.azimuth_deg;
                        st.chrono_map_tool.sun_elevation_deg = pos.elevation_deg;
                        st.chrono_map_tool.shadow_ratio = pos.shadow_ratio.unwrap_or(1.0);
                        st.chrono_map_tool.selected_utc = Some(dt);
                    }
                }
            }
        }
    }

    fn render_fresnel_profile_hud(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        st: &mut AppState,
        p: &GuiPalette,
    ) -> Option<Rect> {
        let prof = st.elevation_profile.as_ref()?;
        let panel_w = (rect.width() - 320.0).clamp(280.0, 620.0).min(rect.width() - 20.0);
        let panel_h = 146.0_f32;
        let panel_pos = Pos2::new(
            rect.center().x - panel_w * 0.5,
            (rect.bottom() - panel_h - 40.0).max(rect.top() + 50.0),
        );
        let panel_rect = Rect::from_min_size(panel_pos, Vec2::new(panel_w, panel_h));

        let mut close_clicked = false;
        let resp = ui.scope_builder(egui::UiBuilder::new().max_rect(panel_rect), |ui| {
            glass_frame(p, 228)
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(8, 5))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(t(
                                "ARAZİ & %60 FRESNEL KESİT PROFİLİ",
                                "TERRAIN & 60% FRESNEL PROFILE",
                            ))
                            .strong()
                            .size(10.5)
                            .color(p.cyan),
                        );
                        let status_txt = if let Some(obs_km) = prof.first_obstruction_km {
                            format!(
                                "{} {:.1} km | Min {:.0}m | {:.1} km",
                                t("ENGEL:", "OBSTRUCTED:"),
                                obs_km,
                                prof.min_clearance_m,
                                prof.total_dist_km
                            )
                        } else {
                            format!(
                                "{} | Min +{:.0}m | {:.1} km",
                                t("LOS & %60 FRESNEL AÇIK", "LOS & 60% FRESNEL CLEAR"),
                                prof.min_clearance_m,
                                prof.total_dist_km
                            )
                        };
                        ui.label(
                            RichText::new(status_txt)
                                .monospace()
                                .size(10.0)
                                .color(if prof.is_obstructed { p.red } else { p.green }),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("x").clicked() {
                                close_clicked = true;
                            }
                        });
                    });

                    let terrain_pts: PlotPoints<'_> = prof
                        .points
                        .iter()
                        .map(|pt| [pt.dist_km, pt.terrain_m + pt.earth_bulge_m])
                        .collect();
                    let los_pts: PlotPoints<'_> =
                        prof.points.iter().map(|pt| [pt.dist_km, pt.los_m]).collect();
                    let fresnel_pts: PlotPoints<'_> = prof
                        .points
                        .iter()
                        .map(|pt| [pt.dist_km, pt.los_m - 0.6 * pt.fresnel_radius_m])
                        .collect();
                    let obs_pts: PlotPoints<'_> = prof
                        .points
                        .iter()
                        .filter(|pt| pt.obstructed)
                        .map(|pt| [pt.dist_km, pt.terrain_m + pt.earth_bulge_m])
                        .collect();

                    Plot::new("map_fresnel_terrain_profile")
                        .height(106.0)
                        .allow_drag(false)
                        .allow_zoom(false)
                        .allow_scroll(false)
                        .show_axes([true, true])
                        .show(ui, |plot_ui| {
                            plot_ui.line(
                                Line::new(t("Arazi + 4/3 Eğrilik (m)", "Terrain + 4/3 Bulge (m)"), terrain_pts)
                                    .color(p.green)
                                    .fill(-50.0)
                                    .width(1.6),
                            );
                            plot_ui.line(
                                Line::new("LOS (m)", los_pts)
                                    .color(p.cyan)
                                    .width(1.5),
                            );
                            plot_ui.line(
                                Line::new("60% Fresnel", fresnel_pts)
                                    .color(p.yellow)
                                    .width(1.1),
                            );
                            if prof.is_obstructed {
                                plot_ui.points(
                                    Points::new(t("Çarpışma", "Collision"), obs_pts)
                                        .color(p.red)
                                        .radius(3.2),
                                );
                            }
                        });
                })
                .response
                .rect
        });
        if close_clicked {
            st.tactical_ruler = None;
            st.elevation_profile = None;
            self.cached_profile_key = None;
        }
        Some(resp.inner)
    }
}

fn summarize_chrono_passes(
    st: &AppState,
    alat: f64,
    alon: f64,
    sel_utc: chrono::DateTime<Utc>,
) -> String {
    let target_secs = sel_utc.num_seconds_from_midnight() as i64;
    let mut matches: Vec<String> = Vec::new();
    for snap in &st.dvr.snapshots {
        let s_secs = snap.timestamp.num_seconds_from_midnight() as i64;
        let diff = (s_secs - target_secs).abs();
        if diff <= 180 || (86400 - diff) <= 180 {
            for tp in &snap.tracks {
                if haversine_km(alat, alon, tp.lat as f64, tp.lon as f64) <= 150.0
                    && !matches.iter().any(|m| m == &tp.callsign)
                {
                    matches.push(tp.callsign.clone());
                    if matches.len() >= 4 {
                        break;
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
            && !matches.iter().any(|m| m == &a.callsign)
        {
            matches.push(a.callsign.clone());
            if matches.len() >= 4 {
                break;
            }
        }
    }
    if matches.is_empty() {
        t("±3dk DVR/Hava geçişi yok (150km)", "No ±3m DVR/Air pass within 150km").to_string()
    } else {
        format!("±3m PASS: {}", matches.join(", "))
    }
}

/// AOR hızlı atlama hedefi: runtime bölge ön ayarı veya doğrudan koordinat
#[derive(Debug, Clone, Copy)]
enum AorTarget {
    /// (apply_region_preset indeksi, 3B küre zoom)
    Preset(usize, f64),
    /// (lat, lon, 2B zoom, 3B küre zoom)
    Coords(f64, f64, f64, f64),
}

/// Flat/ghost HUD pill: inaktifken şeffaf, hover'da hafif vurgu, seçiliyken ince accent çerçeve
fn hud_ghost_pill(
    ui: &mut egui::Ui,
    icon: Option<Icon>,
    label: &str,
    selected: bool,
    accent: Color32,
    p: &GuiPalette,
) -> bool {
    let font = FontId::proportional(11.0);
    let text_w = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), p.fg_primary)
        .size()
        .x;
    let icon_w = if icon.is_some() { 15.0 } else { 0.0 };
    let w = (text_w + icon_w + 14.0).max(28.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 20.0), Sense::click());
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));

    let painter = ui.painter();
    if selected {
        painter.rect_filled(
            rect,
            CornerRadius::same(5),
            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 38),
        );
        painter.rect_stroke(
            rect,
            CornerRadius::same(5),
            Stroke::new(
                1.0,
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 135),
            ),
            StrokeKind::Inside,
        );
    } else if resp.hovered() {
        painter.rect_filled(rect, CornerRadius::same(5), p.bg_highlight);
    }

    let fg = if selected {
        accent
    } else if resp.hovered() {
        p.fg_primary
    } else {
        p.fg_secondary
    };
    let mut x = rect.left() + 7.0;
    if let Some(ic) = icon {
        draw_icon(painter, Pos2::new(x + 5.5, rect.center().y), 11.5, ic, fg);
        x += icon_w;
    }
    painter.text(Pos2::new(x, rect.center().y), Align2::LEFT_CENTER, label, font, fg);

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

/// Sağ alt köşe için kompakt `- / +` zoom düğmesi
fn hud_zoom_btn(ui: &mut egui::Ui, label: &str, p: &GuiPalette) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(20.0, 18.0), Sense::click());
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    let painter = ui.painter();
    if resp.hovered() {
        painter.rect_filled(rect, CornerRadius::same(4), p.bg_highlight);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let fg = if resp.hovered() { p.cyan } else { p.fg_secondary };
    // Vektör `-` / `+` glifleri (font bağımsız, keskin)
    let c = rect.center();
    let s = Stroke::new(1.4, fg);
    painter.line_segment([Pos2::new(c.x - 4.0, c.y), Pos2::new(c.x + 4.0, c.y)], s);
    if label == "+" {
        painter.line_segment([Pos2::new(c.x, c.y - 4.0), Pos2::new(c.x, c.y + 4.0)], s);
    }
    resp.clicked()
}

/// 1-tık `MIL` (Sadece Askerî) düğmesi: aktifken kızıl/kehribar parlar.
fn hud_mil_toggle_chip(ui: &mut egui::Ui, active: bool, p: &GuiPalette) -> bool {
    let label = "MIL";
    let font = FontId::proportional(11.0);
    let text_w = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), p.fg_primary)
        .size()
        .x;
    let w = (text_w + 26.0).max(46.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 20.0), Sense::click());
    resp.widget_info(|| {
        WidgetInfo::labeled(
            Role::Button,
            true,
            t("Sadece Askerî (MIL)", "Military Only (MIL)"),
        )
    });

    let painter = ui.painter();
    if active {
        painter.rect_stroke(
            rect.expand(1.5),
            CornerRadius::same(6),
            Stroke::new(
                1.5,
                Color32::from_rgba_unmultiplied(p.yellow.r(), p.yellow.g(), p.yellow.b(), 90),
            ),
            StrokeKind::Outside,
        );
        painter.rect_filled(
            rect,
            CornerRadius::same(5),
            Color32::from_rgba_unmultiplied(p.red.r(), p.red.g(), p.red.b(), 68),
        );
        painter.rect_stroke(
            rect,
            CornerRadius::same(5),
            Stroke::new(1.1, p.yellow),
            StrokeKind::Inside,
        );
    } else if resp.hovered() {
        painter.rect_filled(rect, CornerRadius::same(5), p.bg_highlight);
        painter.rect_stroke(
            rect,
            CornerRadius::same(5),
            Stroke::new(
                1.0,
                Color32::from_rgba_unmultiplied(p.red.r(), p.red.g(), p.red.b(), 95),
            ),
            StrokeKind::Inside,
        );
    } else {
        painter.rect_stroke(
            rect,
            CornerRadius::same(5),
            Stroke::new(1.0, p.border_dim),
            StrokeKind::Inside,
        );
    }

    let fg = if active {
        p.yellow
    } else if resp.hovered() {
        p.red
    } else {
        p.fg_secondary
    };
    draw_icon(painter, Pos2::new(rect.left() + 10.5, rect.center().y), 11.0, Icon::Shield, fg);
    painter.text(
        Pos2::new(rect.left() + 19.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        font,
        fg,
    );

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn drawer_section_label(ui: &mut egui::Ui, title: &str, p: &GuiPalette) {
    ui.label(
        RichText::new(title)
            .size(10.0)
            .strong()
            .color(p.fg_muted),
    );
}

fn drawer_chip(
    ui: &mut egui::Ui,
    label: &str,
    active: bool,
    accent: Color32,
    p: &GuiPalette,
) -> bool {
    let font = FontId::proportional(11.0);
    let text_w = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), p.fg_primary)
        .size()
        .x;
    let w = (text_w + 14.0).max(40.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 22.0), Sense::click());
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    let painter = ui.painter();

    let (fill, stroke, fg) = if active {
        (
            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 46),
            Stroke::new(
                1.0,
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 175),
            ),
            accent,
        )
    } else if resp.hovered() {
        (p.bg_highlight, Stroke::new(1.0, p.border_dim), p.fg_primary)
    } else {
        (
            Color32::from_rgba_unmultiplied(p.bg_surface.r(), p.bg_surface.g(), p.bg_surface.b(), 180),
            Stroke::new(1.0, p.border_dim),
            p.fg_secondary,
        )
    };
    painter.rect_filled(rect, CornerRadius::same(5), fill);
    painter.rect_stroke(rect, CornerRadius::same(5), stroke, StrokeKind::Inside);
    painter.text(rect.center(), Align2::CENTER_CENTER, label, font, fg);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

#[allow(clippy::too_many_arguments)]
fn drawer_class_row(
    ui: &mut egui::Ui,
    enabled: &mut bool,
    label: &str,
    count: usize,
    accent: Color32,
    p: &GuiPalette,
    draw_preview: impl FnOnce(&egui::Painter, Pos2, Color32),
) -> bool {
    let mut changed = false;
    let row_w = ui.available_width();
    let (row_rect, row_resp) = ui.allocate_exact_size(Vec2::new(row_w, 22.0), Sense::click());
    if row_resp.hovered() {
        ui.painter().rect_filled(
            row_rect,
            CornerRadius::same(4),
            Color32::from_rgba_unmultiplied(p.bg_highlight.r(), p.bg_highlight.g(), p.bg_highlight.b(), 145),
        );
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if row_resp.clicked() {
        *enabled = !*enabled;
        changed = true;
    }

    let painter = ui.painter();
    // Checkbox box
    let cb_rect = Rect::from_center_size(
        Pos2::new(row_rect.left() + 10.0, row_rect.center().y),
        Vec2::splat(13.0),
    );
    painter.rect_filled(
        cb_rect,
        CornerRadius::same(3),
        if *enabled {
            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 48)
        } else {
            p.bg_primary
        },
    );
    painter.rect_stroke(
        cb_rect,
        CornerRadius::same(3),
        Stroke::new(1.0, if *enabled { accent } else { p.border_dim }),
        StrokeKind::Inside,
    );
    if *enabled {
        let c = cb_rect.center();
        painter.line_segment(
            [Pos2::new(c.x - 3.2, c.y + 0.2), Pos2::new(c.x - 0.8, c.y + 2.8)],
            Stroke::new(1.5, accent),
        );
        painter.line_segment(
            [Pos2::new(c.x - 0.8, c.y + 2.8), Pos2::new(c.x + 3.4, c.y - 2.6)],
            Stroke::new(1.5, accent),
        );
    }

    // Miniature vector silhouette preview
    let icon_col = if *enabled { accent } else { p.fg_muted };
    draw_preview(painter, Pos2::new(row_rect.left() + 29.0, row_rect.center().y), icon_col);

    // Label
    painter.text(
        Pos2::new(row_rect.left() + 44.0, row_rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(11.3),
        if *enabled { p.fg_primary } else { p.fg_muted },
    );

    // Count badge
    let cnt_txt = count.to_string();
    let badge_w = ((cnt_txt.len() as f32) * 6.2 + 10.0).clamp(22.0, 44.0);
    let badge_rect = Rect::from_center_size(
        Pos2::new(row_rect.right() - badge_w * 0.5 - 2.0, row_rect.center().y),
        Vec2::new(badge_w, 16.0),
    );
    painter.rect_filled(
        badge_rect,
        CornerRadius::same(4),
        Color32::from_rgba_unmultiplied(p.bg_surface.r(), p.bg_surface.g(), p.bg_surface.b(), 200),
    );
    painter.text(
        badge_rect.center(),
        Align2::CENTER_CENTER,
        cnt_txt,
        FontId::monospace(10.0),
        if count > 0 && *enabled { accent } else { p.fg_muted },
    );

    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use argus_core::types::{Domain, GeoPoint};
    use chrono::Utc;

    fn sample_air(id: &str, callsign: &str, cls: &str, is_mil: bool, squawk: Option<&str>) -> TargetTrack {
        TargetTrack {
            id: id.to_string(),
            callsign: callsign.to_string(),
            domain: Domain::Air,
            geo: GeoPoint::new(41.0, 29.0, Some(10000.0)),
            alt_geom: None,
            speed_kts: Some(450.0),
            heading_deg: Some(90.0),
            vertical_rate_fpm: None,
            squawk: squawk.map(str::to_string),
            is_military: is_mil,
            operator_country: None,
            operator_branch: None,
            airframe_or_vessel_class: Some(cls.to_string()),
            origin: None,
            destination: None,
            vessel_type: None,
            info: String::new(),
            last_seen: Utc::now(),
        }
    }

    fn sample_sea(id: &str, callsign: &str, vtype: &str, is_mil: bool) -> TargetTrack {
        TargetTrack {
            id: id.to_string(),
            callsign: callsign.to_string(),
            domain: Domain::Sea,
            geo: GeoPoint::new(40.9, 28.9, None),
            alt_geom: None,
            speed_kts: Some(15.0),
            heading_deg: Some(180.0),
            vertical_rate_fpm: None,
            squawk: None,
            is_military: is_mil,
            operator_country: None,
            operator_branch: None,
            airframe_or_vessel_class: None,
            origin: None,
            destination: None,
            vessel_type: Some(vtype.to_string()),
            info: String::new(),
            last_seen: Utc::now(),
        }
    }

    #[test]
    fn test_tactical_filters_defaults_and_predicates() {
        let mut f = TacticalFilters::default();
        assert_eq!(f.aircraft_class_mask, u16::MAX);
        assert_eq!(f.vessel_class_mask, u8::MAX);
        assert!(f.show_notam_fill);
        assert!(f.is_all_targets());

        let f16 = sample_air("a1", "VIPER1", "F16", true, None);
        let b738 = sample_air("a2", "THY101", "B738", false, Some("7700"));
        let warship = sample_sea("s1", "TCG-ANADOLU", "Naval Frigate", true);
        let tanker = sample_sea("s2", "MT-BOSPHORUS", "Oil Tanker", false);

        assert!(f.matches_air(&f16, false));
        assert!(f.matches_air(&b738, false));
        assert!(f.matches_sea(&warship, false));
        assert!(f.matches_sea(&tanker, false));

        f.military_only = true;
        assert!(f.matches_air(&f16, false));
        assert!(!f.matches_air(&b738, false));
        assert!(f.matches_sea(&warship, false));
        assert!(!f.matches_sea(&tanker, false));

        f.military_only = false;
        f.emergency_only = true;
        assert!(!f.matches_air(&f16, false));
        assert!(f.matches_air(&b738, false));
        assert!(!f.matches_sea(&warship, false));

        f.emergency_only = false;
        f.watchlist_only = true;
        assert!(f.matches_air(&f16, true));
        assert!(!f.matches_air(&f16, false));
        assert!(f.matches_sea(&tanker, true));
        assert!(!f.matches_sea(&tanker, false));

        f.reset_targets();
        f.aircraft_class_mask &= !AircraftClass::Fighter.bit();
        assert!(!f.matches_air(&f16, false));
        assert!(f.matches_air(&b738, false));

        f.vessel_class_mask &= !VesselClass::Tanker.bit();
        assert!(f.matches_sea(&warship, false));
        assert!(!f.matches_sea(&tanker, false));
    }
}
