use crate::icons::{draw_icon, Affiliation, Icon};
use crate::map::aircraft_icons::{
    classify_aircraft, classify_vessel, draw_aircraft_2d, draw_vessel_2d,
};
use crate::map::HybridMapWidget;
use crate::theme::GuiPalette;
use crate::widgets::PhotoTextureCache;
use crate::workspace::{PaneKind, WorkspaceState};
use argus_core::cbrn::{simulate_cbrn, CbrnAgentPreset};
use argus_core::geo::haversine_km;
use argus_core::i18n::t;
use argus_core::state::AppState;
use argus_core::tak_cot::{target_to_cot_xml, targets_to_geojson};
use argus_core::terrain::{compute_viewshed_polygon, DemTileGrid, ViewshedSite};
use argus_core::theme::SensorOptics;
use argus_core::types::{AircraftMediaStatus, Domain, StacSceneItem, TargetTrack};
use argus_runtime::ArgusController;
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Layout, Pos2, Rect, RichText, ScrollArea,
    Sense, Stroke, StrokeKind, Vec2,
};

struct InspectorColors {
    surface: Color32,
    hairline: Color32,
    accent: Color32,
    fg_bright: Color32,
    fg_muted: Color32,
}

impl InspectorColors {
    fn from_state(st: &AppState, p: &GuiPalette) -> Self {
        if st.sensor_optics == SensorOptics::Graphite {
            Self {
                surface: Color32::from_rgb(0x12, 0x18, 0x21),
                hairline: Color32::from_rgb(0x1c, 0x25, 0x33),
                accent: Color32::from_rgb(0x38, 0xbd, 0xf8),
                fg_bright: Color32::from_rgb(0xe6, 0xed, 0xf5),
                fg_muted: Color32::from_rgb(0x64, 0x74, 0x8b),
            }
        } else {
            Self {
                surface: p.bg_surface,
                hairline: p.border_dim,
                accent: p.cyan,
                fg_bright: p.fg_primary,
                fg_muted: p.fg_muted,
            }
        }
    }
}

fn track_affiliation(track: &TargetTrack, is_watched: bool) -> Affiliation {
    if is_watched
        || matches!(
            track.squawk.as_deref(),
            Some("7500") | Some("7600") | Some("7700")
        )
        || track.is_military
    {
        if track.is_military && !is_watched && track.squawk.as_deref() != Some("7700") {
            let allied = matches!(
                track.operator_country.as_deref(),
                Some("TR") | Some("Turkey") | Some("US") | Some("United States") | Some("UK") | Some("NATO")
            );
            if allied {
                Affiliation::Friendly
            } else {
                Affiliation::Hostile
            }
        } else {
            Affiliation::Hostile
        }
    } else if track.callsign.trim().is_empty() {
        Affiliation::Unknown
    } else if track.domain == Domain::Sea {
        Affiliation::Neutral
    } else {
        Affiliation::Friendly
    }
}

fn hairline(ui: &mut egui::Ui, color: Color32) {
    let w = ui.available_width().max(20.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 1.0), Sense::hover());
    ui.painter()
        .line_segment([rect.left_center(), rect.right_center()], Stroke::new(1.0, color));
}

fn ghost_icon_toggle(
    ui: &mut egui::Ui,
    icon: Icon,
    active_col: Color32,
    active: bool,
    ic: &InspectorColors,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
    if ui.is_rect_visible(rect) {
        if active {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(4), ic.surface);
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(4),
                Stroke::new(1.0, Color32::from_rgba_unmultiplied(active_col.r(), active_col.g(), active_col.b(), 120)),
                StrokeKind::Inside,
            );
        } else if resp.hovered() {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(4), ic.surface);
        }
        let col = if active || resp.hovered() {
            active_col
        } else {
            ic.fg_muted
        };
        draw_icon(ui.painter(), rect.center(), 12.5, icon, col);
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn ghost_action_cell(
    ui: &mut egui::Ui,
    size: Vec2,
    icon: Icon,
    label: &str,
    accent: Color32,
    active: bool,
    ic: &InspectorColors,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if ui.is_rect_visible(rect) {
        let fill = if active {
            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 28)
        } else if resp.hovered() {
            ic.surface
        } else {
            Color32::from_rgba_unmultiplied(ic.surface.r(), ic.surface.g(), ic.surface.b(), 95)
        };
        let stroke_col = if active {
            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 140)
        } else if resp.hovered() {
            ic.hairline
        } else {
            Color32::from_rgba_unmultiplied(ic.hairline.r(), ic.hairline.g(), ic.hairline.b(), 160)
        };
        ui.painter().rect(
            rect,
            CornerRadius::same(5),
            fill,
            Stroke::new(1.0, stroke_col),
            StrokeKind::Inside,
        );

        let fg = if active || resp.hovered() {
            ic.fg_bright
        } else {
            Color32::from_rgb(0xcb, 0xd5, 0xe1)
        };
        let icon_col = if active || resp.hovered() { accent } else { ic.fg_muted };

        let galley = ui
            .painter()
            .layout_no_wrap(label.to_string(), FontId::proportional(11.5), fg);
        let content_w = 12.0 + 6.0 + galley.size().x;
        let start_x = rect.center().x - content_w * 0.5;
        draw_icon(
            ui.painter(),
            Pos2::new(start_x + 6.0, rect.center().y),
            12.0,
            icon,
            icon_col,
        );
        ui.painter().galley(
            Pos2::new(start_x + 18.0, rect.center().y - galley.size().y * 0.5),
            galley,
            fg,
        );
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn kv_row(ui: &mut egui::Ui, label: &str, value: &str, val_col: Color32, ic: &InspectorColors) {
    ui.horizontal(|ui| {
        ui.set_min_height(18.0);
        ui.label(RichText::new(label).size(11.0).color(ic.fg_muted));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add(
                egui::Label::new(
                    RichText::new(value)
                        .monospace()
                        .size(11.5)
                        .color(val_col),
                )
                .truncate(),
            );
        });
    });
}

#[allow(clippy::too_many_arguments)]
pub fn render_inspector_panel(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    ctrl: &ArgusController,
    st: &mut AppState,
    photos: &mut PhotoTextureCache,
    map: &mut HybridMapWidget,
    ws: &mut WorkspaceState,
    p: &GuiPalette,
) -> bool {
    let ic = InspectorColors::from_state(st, p);
    let max_w = ui.available_width().max(180.0);
    ui.set_max_width(max_w);
    let mut close_clicked = false;

    // Subtle top header bar with crisp X close button
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(t("DENETÇİ", "INSPECTOR"))
                .strong()
                .size(11.0)
                .color(ic.fg_muted),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let (x_rect, x_resp) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
            if ui.is_rect_visible(x_rect) {
                if x_resp.hovered() {
                    ui.painter()
                        .rect_filled(x_rect, CornerRadius::same(4), ic.surface);
                }
                let x_col = if x_resp.hovered() {
                    ic.fg_bright
                } else {
                    ic.fg_muted
                };
                let r = x_rect.shrink(5.0);
                let stroke = Stroke::new(1.4, x_col);
                ui.painter().line_segment([r.left_top(), r.right_bottom()], stroke);
                ui.painter().line_segment([r.right_top(), r.left_bottom()], stroke);
            }
            if x_resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if x_resp
                .on_hover_text(t("Denetçiyi Kapat (Ctrl+I)", "Close Inspector (Ctrl+I)"))
                .clicked()
            {
                close_clicked = true;
            }

            ui.add_space(4.0);
            ui.label(
                RichText::new(t("CANLI TELEMETRİ", "TELEMETRY"))
                    .monospace()
                    .size(10.0)
                    .color(ic.fg_muted),
            );
        });
    });
    ui.add_space(4.0);
    hairline(ui, ic.hairline);
    ui.add_space(6.0);

    // Toast notification banner (3.5s auto-dismiss)
    let toast_id = egui::Id::unique("inspector_toast_msg");
    if let Some((msg, ts)) = ctx.data(|d| d.get_temp::<(String, chrono::DateTime<chrono::Utc>)>(toast_id)) {
        let age_ms = chrono::Utc::now().signed_duration_since(ts).num_milliseconds();
        if (0..3500).contains(&age_ms) {
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(p.green.r(), p.green.g(), p.green.b(), 28))
                .stroke(Stroke::new(
                    1.0,
                    Color32::from_rgba_unmultiplied(p.green.r(), p.green.g(), p.green.b(), 140),
                ))
                .corner_radius(CornerRadius::same(5))
                .inner_margin(egui::Margin::symmetric(8, 4))
                .show(ui, |ui| {
                    ui.label(RichText::new(msg).size(10.5).strong().color(p.green));
                });
            ui.add_space(6.0);
        }
    }

    ScrollArea::vertical()
        .id_salt("inspector_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let inner_w = ui.available_width().max(160.0);
            ui.set_max_width(inner_w);

            if let Some(track) = st.inspected_target() {
                let is_air = track.domain == Domain::Air;
                let is_followed = st.follow_target_id.as_deref() == Some(track.id.as_str());
                let is_watched = st.watchlist.contains(&track.id);
                let aff = track_affiliation(&track, is_watched);
                let accent = match aff {
                    Affiliation::Hostile => p.red,
                    Affiliation::Friendly => ic.accent,
                    Affiliation::Neutral => p.green,
                    Affiliation::Unknown => p.yellow,
                };

                // 1. Target Header with AircraftClass / VesselClass drawn vector icon + Turkish class label
                let class_label = if is_air {
                    classify_aircraft(&track).label()
                } else {
                    classify_vessel(&track).label()
                };

                ui.horizontal(|ui| {
                    let (icon_box, _) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
                    ui.painter().rect(
                        icon_box,
                        CornerRadius::same(6),
                        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 24),
                        Stroke::new(
                            1.0,
                            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 90),
                        ),
                        StrokeKind::Inside,
                    );
                    if is_air {
                        let acls = classify_aircraft(&track);
                        draw_aircraft_2d(
                            ui.painter(),
                            icon_box.center(),
                            18.0,
                            Some(35.0),
                            acls,
                            accent,
                            false,
                        );
                    } else {
                        let vcls = classify_vessel(&track);
                        draw_vessel_2d(
                            ui.painter(),
                            icon_box.center(),
                            18.0,
                            Some(35.0),
                            vcls,
                            accent,
                            false,
                        );
                    }

                    let cs = if track.callsign.trim().is_empty() {
                        track.id.as_str()
                    } else {
                        track.callsign.as_str()
                    };
                    ui.add(
                        egui::Label::new(
                            RichText::new(cs)
                                .monospace()
                                .strong()
                                .size(14.5)
                                .color(ic.fg_bright),
                        )
                        .truncate(),
                    );

                    if track.is_military {
                        ui.label(
                            RichText::new("MIL")
                                .monospace()
                                .strong()
                                .size(10.0)
                                .color(p.red),
                        );
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 3.0;
                        if ghost_icon_toggle(ui, Icon::Pin, p.red, is_watched, &ic)
                            .on_hover_text(t("İzleme Listesi", "Watch / Pin Target"))
                            .clicked()
                        {
                            ArgusController::toggle_selected_watchlist(st);
                        }
                        if ghost_icon_toggle(ui, Icon::Compass, p.yellow, is_followed, &ic)
                            .on_hover_text(t("Kamerayı Takibe Kilitle", "Follow Target"))
                            .clicked()
                        {
                            ArgusController::toggle_selected_follow(st);
                        }
                    });
                });

                ui.add_space(3.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 2.0);
                    egui::Frame::new()
                        .fill(Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 26))
                        .stroke(Stroke::new(
                            1.0,
                            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 95),
                        ))
                        .corner_radius(CornerRadius::same(4))
                        .inner_margin(egui::Margin::symmetric(6, 1))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(class_label)
                                    .size(10.5)
                                    .strong()
                                    .color(accent),
                            );
                        });
                    let sub = format!(
                        "{}  |  {}",
                        track.id,
                        track
                            .airframe_or_vessel_class
                            .as_deref()
                            .or(track.vessel_type.as_deref())
                            .or(track.operator_country.as_deref())
                            .unwrap_or(track.domain.as_str())
                    );
                    ui.add(
                        egui::Label::new(
                            RichText::new(sub)
                                .monospace()
                                .size(10.5)
                                .color(ic.fg_muted),
                        )
                        .truncate(),
                    );
                });
                ui.add_space(8.0);

                // 2. Aircraft Photo Card (rounded 6px 16:9 image)
                if is_air {
                    let icao_key = track.id.to_lowercase();
                    match &st.aircraft_media_status {
                        AircraftMediaStatus::Ready(entry)
                            if entry.icao.eq_ignore_ascii_case(&icao_key) =>
                        {
                            if let Some(bytes) = entry.image_bytes.as_deref() {
                                if let Some(tex) = photos.get_or_decode(ctx, &icao_key, bytes) {
                                    let avail_w = ui.available_width().max(120.0);
                                    let img_h = (avail_w * 9.0 / 16.0).clamp(96.0, 146.0);
                                    let draw_sz = Vec2::new(avail_w, img_h);
                                    let (img_rect, _) =
                                        ui.allocate_exact_size(draw_sz, Sense::hover());

                                    ui.painter().rect_filled(
                                        img_rect,
                                        CornerRadius::same(6),
                                        Color32::from_rgb(0x08, 0x0b, 0x10),
                                    );
                                    // Crisp 16:9 fit with UV crop
                                    let tex_sz = tex.resolution_vec2();
                                    let target_ar = draw_sz.x / draw_sz.y.max(1.0);
                                    let tex_ar = tex_sz.x / tex_sz.y.max(1.0);
                                    let uv = if tex_ar > target_ar {
                                        let w_frac = target_ar / tex_ar;
                                        let pad = (1.0 - w_frac) * 0.5;
                                        Rect::from_min_max(Pos2::new(pad, 0.0), Pos2::new(1.0 - pad, 1.0))
                                    } else {
                                        let h_frac = tex_ar / target_ar;
                                        let pad = (1.0 - h_frac) * 0.5;
                                        Rect::from_min_max(Pos2::new(0.0, pad), Pos2::new(1.0, 1.0 - pad))
                                    };
                                    ui.painter().image(tex.id(), img_rect, uv, Color32::WHITE);
                                    ui.painter().rect_stroke(
                                        img_rect,
                                        CornerRadius::same(6),
                                        Stroke::new(1.0, ic.hairline),
                                        StrokeKind::Inside,
                                    );

                                    let caption = format!(
                                        "{}  {}",
                                        entry.registration.as_deref().unwrap_or(""),
                                        entry.aircraft_type.as_deref().unwrap_or("")
                                    );
                                    if !caption.trim().is_empty() {
                                        let bar_rect = Rect::from_min_max(
                                            Pos2::new(img_rect.left() + 1.0, img_rect.bottom() - 20.0),
                                            Pos2::new(img_rect.right() - 1.0, img_rect.bottom() - 1.0),
                                        );
                                        ui.painter().rect_filled(
                                            bar_rect,
                                            CornerRadius {
                                                nw: 0,
                                                ne: 0,
                                                sw: 5,
                                                se: 5,
                                            },
                                            Color32::from_rgba_unmultiplied(0x0b, 0x0f, 0x16, 204),
                                        );
                                        ui.painter().text(
                                            Pos2::new(bar_rect.left() + 7.0, bar_rect.center().y),
                                            Align2::LEFT_CENTER,
                                            caption.trim(),
                                            FontId::monospace(10.0),
                                            ic.fg_bright,
                                        );
                                    }
                                    ui.add_space(8.0);
                                }
                            }
                        }
                        AircraftMediaStatus::Loading { icao: l_icao }
                            if l_icao.eq_ignore_ascii_case(&icao_key) =>
                        {
                            ui.label(
                                RichText::new(t("Fotoğraf indiriliyor...", "Fetching aircraft photo..."))
                                    .size(10.5)
                                    .color(ic.fg_muted),
                            );
                            ui.add_space(6.0);
                        }
                        _ => {}
                    }
                }

                hairline(ui, ic.hairline);
                ui.add_space(6.0);

                // 3. Clean 2-Column Telemetry Key-Values
                let alt_str = track
                    .geo
                    .alt_m
                    .map(|m| format!("{:.0} ft", m * 3.28084))
                    .unwrap_or_else(|| "--".to_string());
                kv_row(ui, t("İrtifa", "Altitude"), &alt_str, ic.fg_bright, &ic);

                let spd_str = track
                    .speed_kts
                    .map(|s| format!("{:.0} kt", s))
                    .unwrap_or_else(|| "--".to_string());
                kv_row(ui, t("Hız", "Speed"), &spd_str, ic.fg_bright, &ic);

                let hdg_str = track
                    .heading_deg
                    .map(|h| format!("{:03.0}°", h))
                    .unwrap_or_else(|| "--".to_string());
                kv_row(ui, t("Yön", "Heading"), &hdg_str, ic.fg_bright, &ic);

                if let Some(vs) = track.vertical_rate_fpm {
                    kv_row(
                        ui,
                        t("Dikey Hız", "V/S"),
                        &format!("{:+.0} fpm", vs),
                        ic.fg_bright,
                        &ic,
                    );
                }

                if let Some(ref sq) = track.squawk {
                    let sq_col = if matches!(sq.as_str(), "7500" | "7600" | "7700") {
                        p.red
                    } else {
                        ic.fg_bright
                    };
                    kv_row(ui, "Squawk", sq, sq_col, &ic);
                }

                kv_row(
                    ui,
                    "Lat/Lon",
                    &format!("{:.3}°, {:.3}°", track.geo.lat, track.geo.lon),
                    ic.fg_bright,
                    &ic,
                );

                let route_or_op = if track.origin.is_some() || track.destination.is_some() {
                    format!(
                        "{} -> {}",
                        track.origin.as_deref().unwrap_or("?"),
                        track.destination.as_deref().unwrap_or("?")
                    )
                } else {
                    track
                        .operator_country
                        .as_deref()
                        .unwrap_or("--")
                        .to_string()
                };
                kv_row(
                    ui,
                    t("Rota / Op", "Route / Op"),
                    &route_or_op,
                    ic.accent,
                    &ic,
                );

                if let Some(anom) = st.track_anomalies.get(&track.id) {
                    kv_row(ui, t("Anomali", "Anomaly"), anom, p.red, &ic);
                }

                let cs_key = track.callsign.trim().to_uppercase();
                if let Some(sched) = st.flight_schedule_cache.get(&cs_key) {
                    kv_row(
                        ui,
                        t("Plan", "Schedule"),
                        &format!(
                            "{} {}->{}",
                            sched.ident,
                            sched.origin_code.as_deref().unwrap_or("?"),
                            sched.dest_code.as_deref().unwrap_or("?")
                        ),
                        ic.accent,
                        &ic,
                    );
                }

                if !track.info.is_empty() {
                    ui.add_space(3.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(&track.info)
                                .size(10.5)
                                .color(ic.fg_muted),
                        )
                        .wrap(),
                    );
                }

                ui.add_space(8.0);
                hairline(ui, ic.hairline);
                ui.add_space(8.0);

                // 4. Compact 2x2 Ghost Action Grid (Track, Pin Case, Cockpit/Dossier, Clear)
                let gap = 6.0;
                let cell_w = ((ui.available_width() - gap) * 0.5).max(76.0);
                let cell_sz = Vec2::new(cell_w, 28.0);

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    if ghost_action_cell(
                        ui,
                        cell_sz,
                        Icon::Target,
                        if is_followed {
                            t("Takipte", "Tracking")
                        } else {
                            t("Takip", "Track")
                        },
                        ic.accent,
                        is_followed,
                        &ic,
                    )
                    .clicked()
                    {
                        ArgusController::focus_selected_on_map(st);
                        ArgusController::toggle_selected_follow(st);
                        ws.focus_or_open_pane(PaneKind::SpatialMap);
                    }

                    if ghost_action_cell(
                        ui,
                        cell_sz,
                        Icon::Briefcase,
                        t("Vaka Ekle", "Pin Case"),
                        p.green,
                        false,
                        &ic,
                    )
                    .clicked()
                    {
                        ctrl.add_selected_to_case(st);
                    }
                });
                ui.add_space(gap);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    if is_air {
                        if ghost_action_cell(
                            ui,
                            cell_sz,
                            Icon::Cockpit,
                            t("Kokpit", "Cockpit"),
                            p.yellow,
                            ws.show_cockpit_pip,
                            &ic,
                        )
                        .clicked()
                        {
                            ws.show_cockpit_pip = !ws.show_cockpit_pip;
                        }
                    } else if ghost_action_cell(
                        ui,
                        cell_sz,
                        Icon::Osint,
                        t("Dosya", "Dossier"),
                        ic.accent,
                        false,
                        &ic,
                    )
                    .clicked()
                    {
                        ArgusController::open_inspected_dossier(st);
                    }

                    if ghost_action_cell(
                        ui,
                        cell_sz,
                        Icon::Stop,
                        t("Temizle", "Clear"),
                        ic.fg_muted,
                        false,
                        &ic,
                    )
                    .clicked()
                    {
                        st.selected_target_id = None;
                        st.follow_target_id = None;
                        close_clicked = true;
                    }
                });

                // Subtle secondary utility links (3D Globe, Dossier, AI Brief)
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let mini_link = |ui: &mut egui::Ui, lbl: &str, col: Color32| {
                        ui.add(
                            egui::Button::new(RichText::new(lbl).size(10.5).color(col))
                                .fill(Color32::TRANSPARENT)
                                .stroke(Stroke::NONE),
                        )
                    };
                    if mini_link(ui, t("3D Küre", "3D Globe"), ic.accent).clicked() {
                        map.mode_3d = true;
                        ArgusController::focus_selected_on_map(st);
                        st.follow_target_id = Some(track.id.clone());
                        ws.focus_or_open_pane(PaneKind::SpatialMap);
                    }
                    ui.label(RichText::new("/").size(10.0).color(ic.fg_muted));
                    if mini_link(ui, t("Dosya", "Dossier"), ic.fg_muted).clicked() {
                        ArgusController::open_inspected_dossier(st);
                    }
                    ui.label(RichText::new("/").size(10.0).color(ic.fg_muted));
                    if mini_link(ui, t("AI Brifing", "AI Brief"), p.magenta).clicked() {
                        st.ai_mode = 1;
                        ArgusController::spawn_ai_sitrep(&ctrl.state, st, true);
                    }
                });

                ui.add_space(8.0);
                hairline(ui, ic.hairline);
                ui.add_space(6.0);

                // 4b. Tactical Frontier Actions: Viewshed, CBRN Plume, CoT XML & GeoJSON
                let t_name = if track.callsign.trim().is_empty() {
                    track.id.clone()
                } else {
                    track.callsign.clone()
                };
                render_tactical_actions_section(
                    ui,
                    ctx,
                    st,
                    ws,
                    &ic,
                    p,
                    Some(&track),
                    &t_name,
                    track.geo.lat,
                    track.geo.lon,
                    track.geo.alt_m,
                );

                // 4c. Sentinel-2 EO STAC Card near target
                ui.add_space(8.0);
                hairline(ui, ic.hairline);
                ui.add_space(6.0);
                render_stac_eo_card(ui, ctx, ctrl, st, photos, &ic, p, track.geo.lat, track.geo.lon, false);

                // 4d. Cyber Enrichment Summary (when cyber target or pivot/shodan data present)
                if track.domain == Domain::Cyber
                    || st.last_cyber_pivot.is_some()
                    || !st.shodan_recon_cache.is_empty()
                {
                    ui.add_space(8.0);
                    hairline(ui, ic.hairline);
                    ui.add_space(6.0);
                    render_cyber_enrichment_summary(ui, st, ws, &ic, p, Some(&track));
                }
            } else {
                // Situational summary (borderless) when no target is selected
                ui.add(
                    egui::Label::new(
                        RichText::new(t(
                            "Harita veya tablodan bir hedef seçin.",
                            "Select a target from the map or tables.",
                        ))
                        .size(11.5)
                        .color(ic.fg_muted),
                    )
                    .wrap(),
                );
                ui.add_space(8.0);
                let mil_air = st.air_targets.iter().filter(|t| t.is_military).count();
                let mil_sea = st.sea_targets.iter().filter(|t| t.is_military).count();

                kv_row(
                    ui,
                    t("Hava (ADS-B)", "Air (ADS-B)"),
                    &format!("{} ({} MIL)", st.air_targets.len(), mil_air),
                    ic.accent,
                    &ic,
                );
                kv_row(
                    ui,
                    t("Deniz (AIS)", "Sea (AIS)"),
                    &format!("{} ({} MIL)", st.sea_targets.len(), mil_sea),
                    p.green,
                    &ic,
                );
                kv_row(
                    ui,
                    t("Uydular (SGP4)", "Satellites"),
                    &format!("{}", st.satellites.len()),
                    p.magenta,
                    &ic,
                );
                kv_row(
                    ui,
                    t("Füzyon", "Fusions"),
                    &format!("{}", st.fusion_clusters.len()),
                    p.yellow,
                    &ic,
                );
                kv_row(
                    ui,
                    t("Alarmlar", "Alerts"),
                    &format!("{}", st.alerts.len()),
                    if st.alerts.is_empty() {
                        ic.fg_muted
                    } else {
                        p.red
                    },
                    &ic,
                );

                ui.add_space(8.0);
                hairline(ui, ic.hairline);
                ui.add_space(6.0);

                // AOI / Nearest POI Tactical Actions (Viewshed, CBRN, GeoJSON)
                let (aoi_name, aoi_lat, aoi_lon) = st
                    .tactical_pois
                    .iter()
                    .min_by(|a, b| {
                        let da = haversine_km(st.map_center_lat, st.map_center_lon, a.lat, a.lon);
                        let db = haversine_km(st.map_center_lat, st.map_center_lon, b.lat, b.lon);
                        da.total_cmp(&db)
                    })
                    .filter(|poi| haversine_km(st.map_center_lat, st.map_center_lon, poi.lat, poi.lon) < 40.0)
                    .map(|poi| (poi.name.clone(), poi.lat, poi.lon))
                    .unwrap_or_else(|| ("AOI".to_string(), st.map_center_lat, st.map_center_lon));

                render_tactical_actions_section(
                    ui,
                    ctx,
                    st,
                    ws,
                    &ic,
                    p,
                    None,
                    &aoi_name,
                    aoi_lat,
                    aoi_lon,
                    None,
                );

                // AOI Sentinel-2 EO STAC Card
                ui.add_space(8.0);
                hairline(ui, ic.hairline);
                ui.add_space(6.0);
                render_stac_eo_card(
                    ui,
                    ctx,
                    ctrl,
                    st,
                    photos,
                    &ic,
                    p,
                    st.map_center_lat,
                    st.map_center_lon,
                    true,
                );

                if st.last_cyber_pivot.is_some() || !st.shodan_recon_cache.is_empty() {
                    ui.add_space(8.0);
                    hairline(ui, ic.hairline);
                    ui.add_space(6.0);
                    render_cyber_enrichment_summary(ui, st, ws, &ic, p, None);
                }
            }

            ui.add_space(10.0);
            hairline(ui, ic.hairline);
            ui.add_space(8.0);

            // 5. Slim Active Alerts Feed (max 4 clean rows, zero card boxes)
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(t("AKTİF ALARMLAR", "ACTIVE ALERTS"))
                        .strong()
                        .size(10.5)
                        .color(ic.fg_muted),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("{}", st.alerts.len()))
                            .monospace()
                            .size(10.5)
                            .color(if st.alerts.is_empty() {
                                ic.fg_muted
                            } else {
                                p.yellow
                            }),
                    );
                });
            });
            ui.add_space(6.0);

            if st.alerts.is_empty() {
                ui.label(
                    RichText::new(t("Aktif alarm yok.", "No active alerts."))
                        .size(11.0)
                        .color(ic.fg_muted),
                );
            } else {
                let mut clicked_alert: Option<usize> = None;
                for (rev_idx, alert) in st.alerts.iter().rev().take(4).enumerate() {
                    let sev_col = p.severity_color(alert.severity);
                    let row_resp = ui
                        .vertical(|ui| {
                            ui.horizontal(|ui| {
                                let (dot_r, _) =
                                    ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                                ui.painter().circle_filled(dot_r.center(), 3.0, sev_col);
                                ui.label(
                                    RichText::new(&alert.domain)
                                        .monospace()
                                        .strong()
                                        .size(10.0)
                                        .color(sev_col),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(
                                        RichText::new(alert.timestamp.format("%H:%M:%S").to_string())
                                            .monospace()
                                            .size(10.0)
                                            .color(ic.fg_muted),
                                    );
                                });
                            });
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&alert.message)
                                        .size(11.0)
                                        .color(ic.fg_bright),
                                )
                                .wrap(),
                            );
                        })
                        .response
                        .interact(Sense::click());
                    if row_resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if row_resp.clicked() {
                        clicked_alert = Some(rev_idx);
                    }
                    ui.add_space(5.0);
                    if rev_idx < 3 && rev_idx + 1 < st.alerts.len() {
                        hairline(ui, Color32::from_rgba_unmultiplied(ic.hairline.r(), ic.hairline.g(), ic.hairline.b(), 140));
                        ui.add_space(5.0);
                    }
                }
                if let Some(idx) = clicked_alert {
                    let _ = ArgusController::handle_alert_click(st, idx, false);
                }
            }
        });
    close_clicked
}

fn push_inspector_toast(ctx: &egui::Context, st: &mut AppState, msg: impl Into<String>) {
    let m = msg.into();
    st.live_status = m.clone();
    ctx.data_mut(|d| {
        d.insert_temp(
            egui::Id::unique("inspector_toast_msg"),
            (m, chrono::Utc::now()),
        );
    });
}

#[allow(clippy::too_many_arguments)]
fn render_tactical_actions_section(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    st: &mut AppState,
    ws: &mut WorkspaceState,
    ic: &InspectorColors,
    p: &GuiPalette,
    track: Option<&TargetTrack>,
    site_name: &str,
    lat: f64,
    lon: f64,
    alt_m: Option<f64>,
) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(t("TAKTİK ANALİZ & DIŞA AKTAR", "TACTICAL OPS & EXPORT"))
                .strong()
                .size(10.5)
                .color(ic.fg_muted),
        );
    });
    ui.add_space(5.0);

    let preset_id = egui::Id::unique("inspector_cbrn_preset_idx");
    let mut preset_idx = ctx.data(|d| d.get_temp::<usize>(preset_id).unwrap_or(0));
    let presets = CbrnAgentPreset::all();
    if preset_idx >= presets.len() {
        preset_idx = 0;
    }
    let active_preset = presets[preset_idx];

    let gap = 6.0;
    let cell_w = ((ui.available_width() - gap) * 0.5).max(76.0);
    let cell_sz = Vec2::new(cell_w, 26.0);

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        if ghost_action_cell(
            ui,
            cell_sz,
            Icon::Radar,
            t("Viewshed Kapsama", "Viewshed"),
            ic.accent,
            false,
            ic,
        )
        .on_hover_text(t(
            "360° Arazi Görüş Hattı / Radar Kapsama Analizi Başlat",
            "Compute 360° Terrain Viewshed Dome",
        ))
        .clicked()
        {
            let site_id = track
                .map(|tr| format!("VS-{}", tr.id))
                .unwrap_or_else(|| format!("VS-AOI-{:.2}-{:.2}", lat, lon));
            let antenna_agl_m = alt_m.map(|a| a.clamp(15.0, 15000.0)).unwrap_or(35.0);
            let range_km = if track.is_some_and(|tr| tr.domain == Domain::Air) {
                120.0
            } else {
                55.0
            };
            let mut site = ViewshedSite {
                id: site_id.clone(),
                name: site_name.to_string(),
                lat,
                lon,
                antenna_agl_m,
                range_km,
                target_agl_m: 120.0,
                rays_deg: Vec::new(),
                ray_distances_km: Vec::new(),
                polygon: Vec::new(),
            };
            let empty_dem = DemTileGrid::default();
            compute_viewshed_polygon(&empty_dem, &mut site, 72, 24);
            st.viewshed_sites.retain(|s| s.id != site_id);
            st.viewshed_sites.push(site);
            st.map_center_lat = lat;
            st.map_center_lon = lon;
            ws.focus_or_open_pane(PaneKind::SpatialMap);
            push_inspector_toast(
                ctx,
                st,
                format!(
                    "{}: {} ({:.0}km)",
                    t("Viewshed eklendi", "Viewshed added"),
                    site_name,
                    range_km
                ),
            );
        }

        if ghost_action_cell(
            ui,
            cell_sz,
            Icon::Seismic,
            t("CBRN Plume", "CBRN Plume"),
            p.red,
            false,
            ic,
        )
        .on_hover_text(t(
            "Patlama Aşırı Basınç & Rüzgar Yönlü Gaussian Bulut Simülasyonu",
            "Run Blast Rings & Downwind Gaussian Plume Simulation",
        ))
        .clicked()
        {
            let (wind_spd, wind_dir) = st
                .wind_grid
                .iter()
                .min_by(|a, b| {
                    let da = haversine_km(lat, lon, a.lat, a.lon);
                    let db = haversine_km(lat, lon, b.lat, b.lon);
                    da.total_cmp(&db)
                })
                .map(|w| (w.speed_10m_kts, w.dir_10m_deg))
                .or_else(|| {
                    st.station_weather
                        .as_ref()
                        .map(|w| (w.wind_kts, w.wind_deg))
                })
                .unwrap_or((12.0, 270.0));
            let sim_id = track
                .map(|tr| format!("CBRN-{}", tr.id))
                .unwrap_or_else(|| format!("CBRN-AOI-{:.2}-{:.2}", lat, lon));
            let sim = simulate_cbrn(
                sim_id.clone(),
                site_name.to_string(),
                lat,
                lon,
                active_preset,
                wind_spd,
                wind_dir,
                &st.tactical_pois,
            );
            let hit_cnt = sim.affected_pois.len();
            st.cbrn_sims.retain(|s| s.id != sim_id);
            st.cbrn_sims.push(sim);
            st.map_center_lat = lat;
            st.map_center_lon = lon;
            ws.focus_or_open_pane(PaneKind::SpatialMap);
            push_inspector_toast(
                ctx,
                st,
                format!(
                    "CBRN {}: {} ({} POI)",
                    active_preset.label(),
                    site_name,
                    hit_cnt
                ),
            );
        }
    });

    ui.add_space(4.0);
    // Compact CBRN Preset selector strip
    ui.horizontal(|ui| {
        ui.label(RichText::new("CBRN:").size(10.0).color(ic.fg_muted));
        egui::ComboBox::from_id_salt("inspector_cbrn_preset_combo")
            .width((ui.available_width() - 4.0).max(110.0))
            .selected_text(
                RichText::new(active_preset.label())
                    .size(10.5)
                    .color(p.yellow),
            )
            .show_ui(ui, |ui| {
                for (idx, pr) in presets.iter().enumerate() {
                    if ui.selectable_label(preset_idx == idx, pr.label()).clicked() {
                        preset_idx = idx;
                        ctx.data_mut(|d| d.insert_temp(preset_id, idx));
                    }
                }
            });
    });

    // ATAK / WinTAK CoT XML & GeoJSON export buttons
    ui.add_space(5.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        if let Some(tr) = track {
            if ghost_action_cell(
                ui,
                cell_sz,
                Icon::Download,
                "ATAK CoT XML",
                p.yellow,
                false,
                ic,
            )
            .on_hover_text(t(
                "ATAK / WinTAK CoT v2.0 XML panoya kopyala & reports/ altına kaydet",
                "Copy ATAK / WinTAK CoT v2.0 XML & save to reports/",
            ))
            .clicked()
            {
                let xml = target_to_cot_xml(tr, 15);
                ctx.copy_text(xml);
                let path_note = ArgusController::export_target_cot_xml(st, Some(&tr.id))
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| "clipboard".to_string());
                push_inspector_toast(
                    ctx,
                    st,
                    format!(
                        "{}: {}",
                        t("CoT XML kopyalandı", "CoT XML copied"),
                        path_note
                    ),
                );
            }

            if ghost_action_cell(
                ui,
                cell_sz,
                Icon::Download,
                "GeoJSON",
                p.green,
                false,
                ic,
            )
            .on_hover_text(t(
                "Hedefi GeoJSON FeatureCollection olarak panoya kopyala",
                "Copy target as GeoJSON FeatureCollection to clipboard",
            ))
            .clicked()
            {
                let gj = targets_to_geojson(std::slice::from_ref(tr));
                ctx.copy_text(gj);
                push_inspector_toast(
                    ctx,
                    st,
                    format!(
                        "{}: {}",
                        t("GeoJSON panoya kopyalandı", "GeoJSON copied to clipboard"),
                        site_name
                    ),
                );
            }
        } else {
            let full_sz = Vec2::new(ui.available_width().max(120.0), 24.0);
            if ghost_action_cell(
                ui,
                full_sz,
                Icon::Download,
                t("Tüm Hedefler GeoJSON", "Export All Targets GeoJSON"),
                p.green,
                false,
                ic,
            )
            .clicked()
            {
                let sample: Vec<TargetTrack> = st.targets.iter().take(500).cloned().collect();
                let gj = targets_to_geojson(&sample);
                ctx.copy_text(gj);
                let saved = ArgusController::export_targets_geojson_file(st);
                push_inspector_toast(
                    ctx,
                    st,
                    format!(
                        "GeoJSON ({} {}): {}",
                        sample.len(),
                        t("hedef", "targets"),
                        saved
                            .map(|p| p.display().to_string())
                            .unwrap_or_else(|| "clipboard".to_string())
                    ),
                );
            }
        }
    });

    // Active CBRN Simulation & Affected Critical POIs List
    if let Some(sim) = st.cbrn_sims.last().cloned() {
        ui.add_space(6.0);
        let mut clear_cbrn = false;
        egui::Frame::new()
            .fill(Color32::from_rgba_unmultiplied(p.red.r(), p.red.g(), p.red.b(), 16))
            .stroke(Stroke::new(
                1.0,
                Color32::from_rgba_unmultiplied(p.red.r(), p.red.g(), p.red.b(), 95),
            ))
            .corner_radius(CornerRadius::same(5))
            .inner_margin(egui::Margin::symmetric(8, 6))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("CBRN: {}", sim.name))
                            .strong()
                            .size(10.5)
                            .color(p.red),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(egui::Button::new(RichText::new("x").size(10.5).color(ic.fg_muted)).frame(false))
                            .clicked()
                        {
                            clear_cbrn = true;
                        }
                        ui.label(
                            RichText::new(format!("{:.0}kt@{:.0}°", sim.wind_speed_kts, sim.wind_dir_deg))
                                .monospace()
                                .size(9.5)
                                .color(p.yellow),
                        );
                    });
                });
                ui.label(
                    RichText::new(sim.preset.label())
                        .size(10.0)
                        .color(ic.fg_bright),
                );
                let rings_txt: Vec<String> = sim
                    .rings
                    .iter()
                    .map(|r| format!("{}:{:.2}km", r.label, r.radius_km))
                    .collect();
                if !rings_txt.is_empty() {
                    ui.add(
                        egui::Label::new(
                            RichText::new(rings_txt.join(" | "))
                                .monospace()
                                .size(9.5)
                                .color(ic.fg_muted),
                        )
                        .wrap(),
                    );
                }
                ui.add_space(3.0);
                ui.label(
                    RichText::new(format!(
                        "{}: {}",
                        t("Etkilenen Kritik POI", "Affected Critical POIs"),
                        sim.affected_pois.len()
                    ))
                    .strong()
                    .size(10.0)
                    .color(if sim.affected_pois.is_empty() {
                        ic.fg_muted
                    } else {
                        p.yellow
                    }),
                );
                if sim.affected_pois.is_empty() {
                    ui.label(
                        RichText::new(t(
                            "Etki alanında kayıtlı kritik POI yok (Overpass ile tarayın).",
                            "No critical POIs in impact zone (scan Overpass POIs).",
                        ))
                        .size(9.5)
                        .color(ic.fg_muted),
                    );
                } else {
                    for poi in sim.affected_pois.iter().take(6) {
                        let d_km = haversine_km(sim.lat, sim.lon, poi.lat, poi.lon);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(&poi.category)
                                    .monospace()
                                    .size(9.0)
                                    .color(p.red),
                            );
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&poi.name)
                                        .size(10.0)
                                        .color(ic.fg_bright),
                                )
                                .truncate(),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(
                                    RichText::new(format!("{:.1}km", d_km))
                                        .monospace()
                                        .size(9.5)
                                        .color(ic.fg_muted),
                                );
                            });
                        });
                    }
                }
            });
        if clear_cbrn {
            st.cbrn_sims.clear();
        }
    }
}

fn find_matching_stac_scenes(st: &AppState, lat: f64, lon: f64) -> (Vec<(usize, StacSceneItem)>, bool) {
    let near: Vec<(usize, StacSceneItem)> = st
        .stac_scenes
        .iter()
        .enumerate()
        .filter(|(_, s)| {
            let [min_lon, min_lat, max_lon, max_lat] = s.bbox;
            lon >= min_lon - 1.2
                && lon <= max_lon + 1.2
                && lat >= min_lat - 1.2
                && lat <= max_lat + 1.2
        })
        .map(|(i, s)| (i, s.clone()))
        .collect();
    if !near.is_empty() {
        (near, true)
    } else {
        (
            st.stac_scenes
                .iter()
                .enumerate()
                .map(|(i, s)| (i, s.clone()))
                .collect(),
            false,
        )
    }
}

#[allow(clippy::too_many_arguments)]
fn render_stac_eo_card(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    ctrl: &ArgusController,
    st: &mut AppState,
    photos: &mut PhotoTextureCache,
    ic: &InspectorColors,
    p: &GuiPalette,
    lat: f64,
    lon: f64,
    is_aoi: bool,
) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("SENTINEL-2 EO (STAC)")
                .strong()
                .size(10.5)
                .color(ic.fg_muted),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let scan_btn = egui::Button::new(
                RichText::new(t("Sentinel-2 EO Tara", "Scan Sentinel-2 EO"))
                    .size(10.0)
                    .color(ic.accent),
            )
            .fill(ic.surface)
            .stroke(Stroke::new(1.0, ic.hairline))
            .corner_radius(CornerRadius::same(4));
            if ui
                .add(scan_btn)
                .on_hover_text(t(
                    "Element84 Earth Search STAC üzerinden bulutsuz Sentinel-2 L2A sahneleri tara",
                    "Query Element84 Earth Search STAC for Sentinel-2 L2A scenes",
                ))
                .clicked()
            {
                ctrl.spawn_stac_eo_scan(st, lat, lon);
            }
        });
    });
    ui.add_space(4.0);

    let (scenes, is_local_match) = find_matching_stac_scenes(st, lat, lon);
    if scenes.is_empty() {
        ui.label(
            RichText::new(t(
                "Henüz STAC sahnesi yok — 'Sentinel-2 EO Tara' ile çekin.",
                "No STAC scenes cached — click 'Scan Sentinel-2 EO'.",
            ))
            .size(10.5)
            .color(ic.fg_muted),
        );
        return;
    }

    let idx_id = egui::Id::unique("inspector_stac_scene_idx");
    let mut sel_idx = ctx.data(|d| d.get_temp::<usize>(idx_id).unwrap_or(0));
    if sel_idx >= scenes.len() {
        sel_idx = 0;
    }
    let (orig_idx, scene) = &scenes[sel_idx];

    // Lazy-fetch thumbnail JPEG if scene doesn't have bytes yet
    if scene.thumbnail_bytes.is_none() {
        if let Some(ref thumb_url) = scene.thumbnail_url {
            let inflight_id = egui::Id::unique("stac_thumb_inflight_ids");
            let mut inflight = ctx.data(|d| {
                d.get_temp::<std::collections::HashSet<String>>(inflight_id)
                    .unwrap_or_default()
            });
            if !inflight.contains(&scene.id) {
                inflight.insert(scene.id.clone());
                ctx.data_mut(|d| d.insert_temp(inflight_id, inflight));
                let state_arc = std::sync::Arc::clone(&ctrl.state);
                let sid = scene.id.clone();
                let url = thumb_url.clone();
                let idx_target = *orig_idx;
                tokio::spawn(async move {
                    let client = reqwest::Client::builder()
                        .user_agent("ArgusOSINT/1.0")
                        .timeout(std::time::Duration::from_secs(10))
                        .build()
                        .unwrap_or_default();
                    if let Ok(bytes) =
                        argus_ingest::stac_eo::fetch_stac_thumbnail_bytes(&client, &url).await
                    {
                        let mut lock = state_arc.write();
                        if let Some(item) = lock.stac_scenes.get_mut(idx_target) {
                            if item.id == sid {
                                item.thumbnail_bytes = Some(std::sync::Arc::new(bytes));
                            }
                        } else if let Some(item) = lock.stac_scenes.iter_mut().find(|s| s.id == sid) {
                            item.thumbnail_bytes = Some(std::sync::Arc::new(bytes));
                        }
                    }
                });
            }
        }
    }

    // Scene cycle controls + header
    ui.horizontal(|ui| {
        let scope_lbl = if is_aoi {
            "AOI"
        } else if is_local_match {
            t("HEDEF", "TARGET")
        } else {
            t("SON TARAMA", "RECENT")
        };
        ui.label(
            RichText::new(format!("[{}] {}/{}", scope_lbl, sel_idx + 1, scenes.len()))
                .monospace()
                .size(10.0)
                .color(ic.accent),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let next_btn = egui::Button::new(RichText::new(">").monospace().size(10.5).color(ic.fg_bright))
                .fill(ic.surface)
                .stroke(Stroke::new(1.0, ic.hairline))
                .min_size(Vec2::new(20.0, 18.0));
            if ui.add(next_btn).clicked() {
                sel_idx = (sel_idx + 1) % scenes.len();
                ctx.data_mut(|d| d.insert_temp(idx_id, sel_idx));
            }
            let prev_btn = egui::Button::new(RichText::new("<").monospace().size(10.5).color(ic.fg_bright))
                .fill(ic.surface)
                .stroke(Stroke::new(1.0, ic.hairline))
                .min_size(Vec2::new(20.0, 18.0));
            if ui.add(prev_btn).clicked() {
                sel_idx = sel_idx.checked_sub(1).unwrap_or(scenes.len() - 1);
                ctx.data_mut(|d| d.insert_temp(idx_id, sel_idx));
            }
        });
    });

    ui.add_space(4.0);

    // JPEG thumbnail via PhotoTextureCache
    if let Some(bytes) = scene.thumbnail_bytes.as_deref() {
        let tex_key = format!("stac:{}", scene.id);
        if let Some(tex) = photos.get_or_decode(ctx, &tex_key, bytes) {
            let avail_w = ui.available_width().max(120.0);
            let img_h = (avail_w * 9.0 / 16.0).clamp(84.0, 132.0);
            let (img_rect, _) = ui.allocate_exact_size(Vec2::new(avail_w, img_h), Sense::hover());
            ui.painter().rect_filled(
                img_rect,
                CornerRadius::same(6),
                Color32::from_rgb(0x08, 0x0b, 0x10),
            );
            let tex_sz = tex.resolution_vec2();
            let target_ar = img_rect.width() / img_rect.height().max(1.0);
            let tex_ar = tex_sz.x / tex_sz.y.max(1.0);
            let uv = if tex_ar > target_ar {
                let w_frac = target_ar / tex_ar;
                let pad = (1.0 - w_frac) * 0.5;
                Rect::from_min_max(Pos2::new(pad, 0.0), Pos2::new(1.0 - pad, 1.0))
            } else {
                let h_frac = tex_ar / target_ar;
                let pad = (1.0 - h_frac) * 0.5;
                Rect::from_min_max(Pos2::new(0.0, pad), Pos2::new(1.0, 1.0 - pad))
            };
            ui.painter().image(tex.id(), img_rect, uv, Color32::WHITE);
            ui.painter().rect_stroke(
                img_rect,
                CornerRadius::same(6),
                Stroke::new(1.0, ic.hairline),
                StrokeKind::Inside,
            );
            ui.add_space(4.0);
        }
    } else if scene.thumbnail_url.is_some() {
        ui.label(
            RichText::new(t("EO önizleme yükleniyor...", "Loading EO preview..."))
                .size(10.0)
                .color(ic.fg_muted),
        );
    }

    let date_short = if scene.datetime.len() >= 16 {
        &scene.datetime[..16]
    } else {
        scene.datetime.as_str()
    };
    let sun_str = scene
        .sun_azimuth_deg
        .map(|a| format!("{:.1}°", a))
        .unwrap_or_else(|| "--".to_string());
    let cloud_col = if scene.cloud_cover_pct <= 15.0 {
        p.green
    } else if scene.cloud_cover_pct <= 40.0 {
        p.yellow
    } else {
        p.red
    };
    kv_row(ui, t("Sahne", "Scene"), &scene.id, ic.fg_bright, ic);
    kv_row(ui, t("Tarih (UTC)", "Date (UTC)"), date_short, ic.fg_bright, ic);
    kv_row(
        ui,
        t("Bulut", "Cloud"),
        &format!("{:.1}%", scene.cloud_cover_pct),
        cloud_col,
        ic,
    );
    kv_row(ui, t("Güneş Az.", "Sun Azimuth"), &sun_str, p.yellow, ic);
}

fn render_cyber_enrichment_summary(
    ui: &mut egui::Ui,
    st: &mut AppState,
    ws: &mut WorkspaceState,
    ic: &InspectorColors,
    p: &GuiPalette,
    track: Option<&TargetTrack>,
) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(t("SİBER ZENGİNLEŞTİRME", "CYBER ENRICHMENT"))
                .strong()
                .size(10.5)
                .color(ic.fg_muted),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .add(
                    egui::Button::new(RichText::new(t("Graf", "Graph")).size(10.0).color(p.magenta))
                        .fill(Color32::TRANSPARENT)
                        .stroke(Stroke::NONE),
                )
                .clicked()
            {
                if let Some(ref piv) = st.last_cyber_pivot {
                    st.graph_center_id = Some(format!("cyber:{}", piv.indicator));
                }
                ws.focus_or_open_pane(PaneKind::OntologyGraph);
            }
        });
    });
    ui.add_space(4.0);

    // Match Shodan InternetDB entry from track id/callsign, last_cyber_pivot, or latest cache entry
    let shodan_entry = track
        .and_then(|tr| {
            st.shodan_recon_cache
                .get(&tr.id)
                .or_else(|| st.shodan_recon_cache.get(&tr.callsign))
        })
        .or_else(|| {
            st.last_cyber_pivot.as_ref().and_then(|piv| {
                st.shodan_recon_cache
                    .get(&piv.indicator)
                    .or_else(|| piv.resolved_ips.iter().find_map(|ip| st.shodan_recon_cache.get(ip)))
            })
        })
        .or_else(|| st.shodan_recon_cache.values().next())
        .cloned();

    if let Some(sh) = shodan_entry {
        kv_row(ui, "InternetDB IP", &sh.ip, ic.accent, ic);
        if !sh.ports.is_empty() {
            let ports: Vec<String> = sh.ports.iter().take(12).map(|pt| format!(":{}", pt)).collect();
            kv_row(ui, "Ports", &ports.join(" "), ic.accent, ic);
        }
        if !sh.vulns.is_empty() {
            let cves: Vec<&str> = sh.vulns.iter().take(5).map(String::as_str).collect();
            kv_row(ui, "CVEs", &cves.join(", "), p.red, ic);
        }
        if !sh.cpes.is_empty() {
            let cpes: Vec<&str> = sh.cpes.iter().take(2).map(String::as_str).collect();
            kv_row(ui, "CPEs", &cpes.join(", "), ic.fg_muted, ic);
        }
    }

    if let Some(ref piv) = st.last_cyber_pivot {
        kv_row(ui, t("Gösterge", "Indicator"), &piv.indicator, p.yellow, ic);
        if let Some(ref asn) = piv.asn {
            kv_row(ui, "ASN", asn, ic.fg_bright, ic);
        }
        let idb_ports: Vec<&str> = piv
            .dns_records
            .iter()
            .filter_map(|r| r.strip_prefix("PORTS:"))
            .collect();
        if !idb_ports.is_empty() {
            kv_row(ui, "IDB Ports", &idb_ports.join(","), ic.accent, ic);
        }
        let idb_cpes: Vec<&str> = piv
            .dns_records
            .iter()
            .filter_map(|r| r.strip_prefix("CPE:"))
            .take(2)
            .collect();
        if !idb_cpes.is_empty() {
            kv_row(ui, "IDB CPE", &idb_cpes.join(", "), ic.fg_muted, ic);
        }
        let idb_cves: Vec<&str> = piv
            .threat_iocs
            .iter()
            .filter_map(|t| t.strip_prefix("InternetDB:"))
            .take(4)
            .collect();
        if !idb_cves.is_empty() {
            kv_row(ui, "IDB CVEs", &idb_cves.join(", "), p.red, ic);
        }
        let urlscan_mal: Vec<&str> = piv
            .threat_iocs
            .iter()
            .filter(|t| t.starts_with("urlscan:"))
            .take(3)
            .map(String::as_str)
            .collect();
        let urlscan_clean: Vec<&str> = piv
            .dns_records
            .iter()
            .filter_map(|r| r.strip_prefix("URLSCAN:"))
            .take(3)
            .collect();
        for hit in urlscan_mal {
            ui.add(
                egui::Label::new(RichText::new(hit).monospace().size(10.0).color(p.red))
                    .truncate(),
            );
        }
        for hit in urlscan_clean {
            ui.add(
                egui::Label::new(
                    RichText::new(format!("urlscan: {}", hit))
                        .monospace()
                        .size(10.0)
                        .color(p.magenta),
                )
                .truncate(),
            );
        }
    }
}
