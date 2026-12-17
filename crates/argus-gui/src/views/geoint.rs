use crate::icons::{icon_button, Icon};
use crate::map::tiles::BasemapStyle;
use crate::map::HybridMapWidget;
use crate::theme::GuiPalette;
use crate::views::GuiLocalState;
use crate::widgets::PhotoTextureCache;
use argus_core::i18n::t;
use argus_core::state::AppState;
use argus_core::theme::SensorOptics;
use argus_core::whiteboard::DrawTool;
use argus_runtime::ArgusController;
use eframe::egui::{self, Color32, Pos2, RichText, ScrollArea, Stroke, TextEdit, Vec2};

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
    (13, "Askeri Üsler & Cephe Hatları", "Military Bases & Frontlines"),
    (14, "Stratosfer Balonları & APRS", "Strat Balloons & APRS"),
    (15, "GDACS / EONET Afetler", "Natural Disasters"),
    (16, "GNSS Bütünlük Izgarası", "GNSS Integrity Grid"),
    (17, "Siklonlar & Yangın Çevreleri", "Cyclones & Fire Perimeters"),
    (18, "Kritik Altyapı & OSM POI", "Critical Infra & OSM POI"),
    (19, "Taktik Çizim & Geofence", "Tactical Whiteboard"),
    (20, "Dünya Radyosu İstasyonları", "World Radio Stations"),
];

#[allow(clippy::too_many_arguments)]
pub fn render_geoint_view(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    ctrl: &ArgusController,
    st: &mut AppState,
    map: &mut HybridMapWidget,
    photos: &mut PhotoTextureCache,
    local: &mut GuiLocalState,
    p: &GuiPalette,
) {
    let is_obs = st.sensor_optics == SensorOptics::Graphite;
    let bar_bg = if is_obs {
        Color32::from_rgb(0x0b, 0x0f, 0x16)
    } else {
        p.bg_panel
    };
    let drawer_bg = if is_obs {
        Color32::from_rgb(0x0d, 0x11, 0x18)
    } else {
        p.bg_panel
    };
    let hairline_col = if is_obs {
        Color32::from_rgb(0x1c, 0x25, 0x33)
    } else {
        p.border_dim
    };

    // Slim top GEOINT toolbar (borderless Obsidian bar + 1px bottom hairline)
    let bar_resp = egui::Frame::new()
        .fill(bar_bg)
        .stroke(Stroke::NONE)
        .inner_margin(egui::Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                // 2D / 3D Globe Mode Toggle
                let mode_icon = if map.mode_3d { Icon::Globe } else { Icon::Map2D };
                let mode_lbl = if map.mode_3d {
                    t("3D Küre", "3D Globe")
                } else {
                    t("2D Harita", "2D Map")
                };
                if icon_button(ui, mode_icon, mode_lbl, p.cyan, map.mode_3d).clicked() {
                    map.mode_3d = !map.mode_3d;
                }

                ui.separator();

                // Basemap style selector
                for style in BasemapStyle::all() {
                    if ui
                        .selectable_label(
                            map.basemap == style,
                            RichText::new(style.label()).size(11.5),
                        )
                        .clicked()
                    {
                        map.basemap = style;
                        local.map_basemap = style as usize;
                    }
                }
                if map.basemap != BasemapStyle::VectorOnly {
                    ui.checkbox(
                        &mut map.show_vector_overlay_on_tiles,
                        RichText::new(t("+Vektör", "+Vectors")).size(11.5),
                    );
                }

                ui.separator();

                // Zoom & Region quick-jump
                if ui.small_button("+").clicked() {
                    st.map_zoom = (st.map_zoom * 1.6).clamp(0.7, 5000.0);
                }
                if ui.small_button("-").clicked() {
                    st.map_zoom = (st.map_zoom / 1.6).clamp(0.7, 5000.0);
                }
                for (idx, lbl) in [
                    (0, "TR"),
                    (1, "IST"),
                    (2, t("D.Akd", "E.Med")),
                    (3, t("Karad", "BlackSea")),
                    (5, "CENTCOM"),
                    (4, t("Küresel", "Global")),
                ] {
                    if ui.small_button(lbl).clicked() {
                        ArgusController::apply_region_preset(st, idx);
                    }
                }

                ui.separator();

                // Go-To Coordinate / City Input
                let resp = ui.add(
                    TextEdit::singleline(&mut st.geoint_goto_input)
                        .hint_text(t("Git: 41.0,28.9 veya şehir...", "Go-To: 41.0,28.9 or city..."))
                        .desired_width(145.0),
                );
                if (resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                    || ui.small_button(t("Git", "Go")).clicked()
                {
                    ArgusController::apply_geoint_goto(st);
                }

                ui.separator();

                // Tactical Whiteboard controls
                let draw_lbl = if !st.whiteboard.active {
                    t("Çizim: Kapalı", "Draw: Off")
                } else {
                    match st.whiteboard.tool {
                        DrawTool::Pin => t("Çizim: İğne", "Draw: Pin"),
                        DrawTool::Route => t("Çizim: Rota", "Draw: Route"),
                        DrawTool::Geofence => t("Çizim: Geofence", "Draw: Geofence"),
                    }
                };
                if icon_button(ui, Icon::Pin, draw_lbl, p.yellow, st.whiteboard.active).clicked() {
                    ArgusController::toggle_draw_mode(st);
                }
                if !st.whiteboard.draft_points.is_empty()
                    && ui.small_button(t("Bitir", "Finish")).clicked()
                {
                    ArgusController::finish_whiteboard_draw(st);
                }
                if ui.small_button("GeoJSON").clicked() {
                    ArgusController::export_whiteboard_geojson(st);
                }
                if ui
                    .small_button("AOI")
                    .on_hover_text(t("AOI GeoJSON Dışa Aktar", "Export AOI GeoJSON"))
                    .clicked()
                {
                    ArgusController::export_aoi_geojson(st);
                }
                if ui.small_button("OSM POI").clicked() {
                    ctrl.spawn_overpass_scan(st);
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icon_button(
                        ui,
                        Icon::Layers,
                        t("Katmanlar (21)", "Layers (21)"),
                        p.cyan,
                        local.geoint_layer_drawer_open,
                    )
                    .clicked()
                    {
                        local.geoint_layer_drawer_open = !local.geoint_layer_drawer_open;
                    }
                });
            });
        });
    let br = bar_resp.response.rect;
    ui.painter().line_segment(
        [Pos2::new(br.left(), br.bottom()), Pos2::new(br.right(), br.bottom())],
        Stroke::new(1.0, hairline_col),
    );

    // Main Map + Optional 21-Layer Drawer
    if local.geoint_layer_drawer_open {
        let total_w = ui.available_width();
        let drawer_w = 246.0_f32.min(total_w * 0.34);
        let map_w = (total_w - drawer_w - 1.0).max(200.0);
        let h = ui.available_height().max(200.0);

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            ui.allocate_ui(Vec2::new(map_w, h), |ui| {
                map.render_with_photos(ui, ctx, st, photos, p);
            });
            let drawer_resp = ui.allocate_ui(Vec2::new(drawer_w, h), |ui| {
                egui::Frame::new()
                    .fill(drawer_bg)
                    .stroke(Stroke::NONE)
                    .inner_margin(egui::Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(t("21 TAKTİK KATMAN", "21 TACTICAL LAYERS"))
                                .strong()
                                .size(11.0)
                                .color(p.fg_muted),
                        );
                        ui.add_space(4.0);
                        ScrollArea::vertical().id_salt("geoint_layers_scroll").show(ui, |ui| {
                            for (bit, tr_l, en_l) in LAYER_META {
                                let mask = 1u32 << bit;
                                let mut enabled = (st.geoint_layers & mask) != 0;
                                if ui.checkbox(&mut enabled, t(tr_l, en_l)).changed() {
                                    if enabled {
                                        st.geoint_layers |= mask;
                                    } else {
                                        st.geoint_layers &= !mask;
                                    }
                                }
                            }
                            ui.separator();
                            ui.checkbox(
                                &mut st.show_cctv_layer,
                                t("Açık Trafik CCTV", "Public Traffic CCTV"),
                            );
                            ui.separator();
                            ui.horizontal(|ui| {
                                if ui.small_button(t("Tümünü Aç", "All On")).clicked() {
                                    st.geoint_layers = (1u32 << 21) - 1;
                                }
                                if ui.small_button(t("Sadece Temel", "Core Only")).clicked() {
                                    st.geoint_layers = 0b111;
                                }
                            });
                            if !st.whiteboard.annotations.is_empty() {
                                ui.separator();
                                ui.label(
                                    RichText::new(format!(
                                        "{}: {}",
                                        t("Çizimler", "Annotations"),
                                        st.whiteboard.annotations.len()
                                    ))
                                    .monospace()
                                    .size(11.0)
                                    .color(p.yellow),
                                );
                            }
                        });
                    });
            });
            let dr = drawer_resp.response.rect;
            ui.painter().line_segment(
                [Pos2::new(dr.left(), dr.top()), Pos2::new(dr.left(), dr.bottom())],
                Stroke::new(1.0, hairline_col),
            );
        });
    } else {
        map.render_with_photos(ui, ctx, st, photos, p);
    }
}
