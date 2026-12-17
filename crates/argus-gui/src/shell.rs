use crate::icons::{draw_icon, Icon};
use crate::map::HybridMapWidget;
use crate::theme::GuiPalette;
use crate::workspace::{PaneKind, WorkspacePreset, WorkspaceState};
use argus_core::i18n::t;
use argus_core::state::AppState;
use argus_core::theme::SensorOptics;
use argus_core::types::ActiveView;
use argus_runtime::{ArgusController, SoundEffect};
use chrono::Utc;
use eframe::egui::{
    self, Align, Color32, CornerRadius, FontId, Layout, Margin, Pos2, Rect, RichText, Sense,
    Stroke, StrokeKind, Vec2,
};

struct StudioPalette {
    chrome_bg: Color32,
    well_bg: Color32,
    surface_bg: Color32,
    hairline: Color32,
    accent: Color32,
    fg_bright: Color32,
    fg_muted: Color32,
}

impl StudioPalette {
    fn from_state(st: &AppState, p: &GuiPalette) -> Self {
        if st.sensor_optics == SensorOptics::Graphite {
            Self {
                chrome_bg: Color32::from_rgb(0x0b, 0x0f, 0x16),
                well_bg: Color32::from_rgb(0x09, 0x0c, 0x11),
                surface_bg: Color32::from_rgb(0x12, 0x18, 0x21),
                hairline: Color32::from_rgb(0x1c, 0x25, 0x33),
                accent: Color32::from_rgb(0x38, 0xbd, 0xf8),
                fg_bright: Color32::from_rgb(0xe6, 0xed, 0xf5),
                fg_muted: Color32::from_rgb(0x64, 0x74, 0x8b),
            }
        } else {
            Self {
                chrome_bg: p.bg_panel,
                well_bg: p.bg_primary,
                surface_bg: p.bg_surface,
                hairline: p.border_dim,
                accent: p.cyan,
                fg_bright: p.fg_primary,
                fg_muted: p.fg_muted,
            }
        }
    }
}

fn draw_gear_icon(painter: &egui::Painter, center: Pos2, size: f32, color: Color32) {
    let r = (size * 0.38).max(3.0);
    let tooth_r = (size * 0.48).max(4.0);
    let sw = (size * 0.12).clamp(1.1, 2.0);
    painter.circle_stroke(center, r * 0.56, Stroke::new(sw, color));
    painter.circle_stroke(center, r * 0.22, Stroke::new(sw, color));
    for i in 0..8 {
        let a = (i as f32) * std::f32::consts::FRAC_PI_4;
        let p0 = Pos2::new(center.x + a.cos() * (r * 0.68), center.y + a.sin() * (r * 0.68));
        let p1 = Pos2::new(center.x + a.cos() * tooth_r, center.y + a.sin() * tooth_r);
        painter.line_segment([p0, p1], Stroke::new(sw * 1.1, color));
    }
}

fn ghost_gear_btn(
    ui: &mut egui::Ui,
    color: Color32,
    active: bool,
    sp: &StudioPalette,
) -> egui::Response {
    let size = Vec2::splat(22.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if ui.is_rect_visible(rect) {
        if active {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(4), sp.surface_bg);
        } else if resp.hovered() {
            ui.painter().rect_filled(
                rect,
                CornerRadius::same(4),
                Color32::from_rgba_unmultiplied(
                    sp.surface_bg.r(),
                    sp.surface_bg.g(),
                    sp.surface_bg.b(),
                    180,
                ),
            );
        }
        let col = if active || resp.hovered() {
            color
        } else {
            sp.fg_muted
        };
        draw_gear_icon(ui.painter(), rect.center(), 14.0, col);
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn ghost_icon_btn(
    ui: &mut egui::Ui,
    icon: Icon,
    color: Color32,
    active: bool,
    sp: &StudioPalette,
) -> egui::Response {
    let size = Vec2::splat(22.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if ui.is_rect_visible(rect) {
        if active {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(4), sp.surface_bg);
        } else if resp.hovered() {
            ui.painter().rect_filled(
                rect,
                CornerRadius::same(4),
                Color32::from_rgba_unmultiplied(sp.surface_bg.r(), sp.surface_bg.g(), sp.surface_bg.b(), 180),
            );
        }
        let col = if active || resp.hovered() {
            color
        } else {
            sp.fg_muted
        };
        draw_icon(ui.painter(), rect.center(), 13.0, icon, col);
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

#[allow(clippy::too_many_arguments)]
pub fn render_top_hud(
    ui: &mut egui::Ui,
    ctrl: &ArgusController,
    st: &mut AppState,
    ws: &mut WorkspaceState,
    map: &mut HybridMapWidget,
    show_inspector: &mut bool,
    p: &GuiPalette,
) {
    let sp = StudioPalette::from_state(st, p);
    let frame = egui::Frame::new()
        .fill(sp.chrome_bg)
        .stroke(Stroke::NONE)
        .inner_margin(Margin::symmetric(10, 0));

    let panel_resp = egui::Panel::top("sentinel_top_hud")
        .exact_size(40.0)
        .frame(frame)
        .show(ui, |ui| {
            let win_w = ui.ctx().content_rect().width();
            ui.horizontal(|ui| {
                ui.set_height(40.0);
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);

                // LEFT: Nav Rail toggle + Compact Wordmark + Sleek Underline Workspace Tabs
                if ghost_icon_btn(ui, Icon::Layers, sp.accent, st.nav_rail_mode != 2, &sp)
                    .on_hover_text(t("Navigasyon Rayı (Ctrl+N)", "Toggle Nav Rail (Ctrl+N)"))
                    .clicked()
                {
                    st.nav_rail_mode = (st.nav_rail_mode + 1) % 3;
                }

                // Compact SENTINEL wordmark
                ui.add(
                    egui::Label::new(
                        RichText::new("SENTINEL")
                            .strong()
                            .size(12.5)
                            .color(sp.fg_bright),
                    )
                    .selectable(false),
                );

                ui.add_space(4.0);

                // Sleek underline workspace tabs (no bordered gray boxes)
                for preset in WorkspacePreset::all() {
                    let active = ws.preset == *preset;
                    let label_txt = preset.label();
                    let font = FontId::proportional(12.0);
                    let galley = ui.painter().layout_no_wrap(
                        label_txt.to_string(),
                        font,
                        if active { sp.fg_bright } else { sp.fg_muted },
                    );
                    let tab_w = galley.size().x + 14.0;
                    let (tab_rect, resp) =
                        ui.allocate_exact_size(Vec2::new(tab_w, 40.0), Sense::click());

                    if ui.is_rect_visible(tab_rect) {
                        let text_col = if active || resp.hovered() {
                            sp.fg_bright
                        } else {
                            sp.fg_muted
                        };
                        let text_pos = Pos2::new(
                            tab_rect.center().x - galley.size().x * 0.5,
                            tab_rect.center().y - galley.size().y * 0.5,
                        );
                        ui.painter().galley(text_pos, galley, text_col);
                        if active {
                            ui.painter().line_segment(
                                [
                                    Pos2::new(tab_rect.left() + 4.0, tab_rect.bottom() - 1.5),
                                    Pos2::new(tab_rect.right() - 4.0, tab_rect.bottom() - 1.5),
                                ],
                                Stroke::new(2.0, sp.accent),
                            );
                        }
                    }
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        ws.apply_preset(*preset, map);
                        *show_inspector = match *preset {
                            WorkspacePreset::GothamCommand => st.selected_target_id.is_some(),
                            _ => false,
                        };
                    }
                }

                ui.add_space(6.0);

                // CENTER: Single unified recessed Omnibar / Command Palette pill
                let avail_after_left = ui.available_width();
                let pill_w = if win_w < 1020.0 {
                    (avail_after_left * 0.34).clamp(140.0, 195.0)
                } else if win_w < 1320.0 {
                    215.0
                } else {
                    256.0
                };

                // Slight flexible push to center the pill nicely on wide screens
                let est_right_w = if avail_after_left > 680.0 {
                    540.0
                } else if avail_after_left > 480.0 {
                    370.0
                } else {
                    260.0
                };
                let pre_pad = ((avail_after_left - pill_w - est_right_w) * 0.42).max(0.0);
                if pre_pad > 2.0 {
                    ui.add_space(pre_pad);
                }

                let (pill_rect, pill_resp) =
                    ui.allocate_exact_size(Vec2::new(pill_w, 24.0), Sense::click());
                if ui.is_rect_visible(pill_rect) {
                    let border_col = if pill_resp.hovered() || st.command_palette.is_open {
                        sp.accent
                    } else {
                        sp.hairline
                    };
                    ui.painter().rect(
                        pill_rect,
                        CornerRadius::same(6),
                        sp.well_bg,
                        Stroke::new(1.0, border_col),
                        StrokeKind::Inside,
                    );
                    draw_icon(
                        ui.painter(),
                        Pos2::new(pill_rect.left() + 12.0, pill_rect.center().y),
                        11.5,
                        Icon::Search,
                        sp.fg_muted,
                    );

                    // Keycap badge on right inside the pill
                    let kbd_galley = ui.painter().layout_no_wrap(
                        "Ctrl+K".to_string(),
                        FontId::monospace(10.0),
                        sp.fg_muted,
                    );
                    let kbd_w = kbd_galley.size().x + 8.0;
                    let kbd_rect = Rect::from_min_max(
                        Pos2::new(pill_rect.right() - kbd_w - 4.0, pill_rect.top() + 4.0),
                        Pos2::new(pill_rect.right() - 4.0, pill_rect.bottom() - 4.0),
                    );
                    ui.painter().rect(
                        kbd_rect,
                        CornerRadius::same(3),
                        sp.surface_bg,
                        Stroke::new(1.0, sp.hairline),
                        StrokeKind::Inside,
                    );
                    ui.painter().galley(
                        Pos2::new(
                            kbd_rect.center().x - kbd_galley.size().x * 0.5,
                            kbd_rect.center().y - kbd_galley.size().y * 0.5,
                        ),
                        kbd_galley,
                        sp.fg_muted,
                    );

                    let hint_max_x = kbd_rect.left() - 6.0;
                    let hint_left_x = pill_rect.left() + 23.0;
                    if hint_max_x > hint_left_x + 20.0 {
                        let prompt = if pill_w >= 230.0 {
                            t("Uçuş, gemi, komut, kasa ara...", "Search flights, vessels, commands...")
                        } else if pill_w >= 180.0 {
                            t("Komut, hedef, kasa ara...", "Search tracks, commands...")
                        } else {
                            t("Ara...", "Search...")
                        };
                        let clip = Rect::from_min_max(
                            Pos2::new(hint_left_x, pill_rect.top()),
                            Pos2::new(hint_max_x, pill_rect.bottom()),
                        );
                        let hint_galley = ui.painter().layout_no_wrap(
                            prompt.to_string(),
                            FontId::proportional(11.0),
                            sp.fg_muted,
                        );
                        ui.painter().with_clip_rect(clip).galley(
                            Pos2::new(hint_left_x, pill_rect.center().y - hint_galley.size().y * 0.5),
                            hint_galley,
                            sp.fg_muted,
                        );
                    }
                }
                if pill_resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if pill_resp
                    .on_hover_text(t(
                        "Komut Paleti (Ctrl+K) | Sorgu (:) | Kasa (Ctrl+G)",
                        "Command Palette (Ctrl+K) | Query (:) | Vault (Ctrl+G)",
                    ))
                    .clicked()
                {
                    st.command_palette.is_open = !st.command_palette.is_open;
                }

                // RIGHT: Single-row width-aware compact telemetry & tools
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);
                    let initial_right_w = ui.available_width();

                    // Fixed-width UTC clock (always visible)
                    ui.label(
                        RichText::new(format!("{}Z", Utc::now().format("%H:%M:%S")))
                            .monospace()
                            .size(11.0)
                            .color(sp.fg_bright),
                    );

                    // Settings & Playbook Rule Editor buttons (always visible)
                    let settings_id = egui::Id::unique("modal_settings_open");
                    let settings_open = ui
                        .ctx()
                        .data(|d| d.get_temp::<bool>(settings_id).unwrap_or(false));
                    if ghost_gear_btn(ui, sp.accent, settings_open, &sp)
                        .on_hover_text(t(
                            "Ayarlar, Entegrasyonlar & Webhook Testi",
                            "Settings, Integrations & Webhook Test",
                        ))
                        .clicked()
                    {
                        ui.ctx().data_mut(|d| d.insert_temp(settings_id, !settings_open));
                    }

                    let playbooks_id = egui::Id::unique("modal_playbooks_open");
                    let playbooks_open = ui
                        .ctx()
                        .data(|d| d.get_temp::<bool>(playbooks_id).unwrap_or(false));
                    if initial_right_w >= 330.0
                        && ghost_icon_btn(ui, Icon::Shield, p.yellow, playbooks_open, &sp)
                            .on_hover_text(t(
                                "Canlı Playbook & Geofence Kural Düzenleyici",
                                "Live Playbook & Geofence Rule Editor",
                            ))
                            .clicked()
                    {
                        ui.ctx()
                            .data_mut(|d| d.insert_temp(playbooks_id, !playbooks_open));
                    }

                    // Inspector toggle icon (always visible)
                    if ghost_icon_btn(ui, Icon::Target, sp.accent, *show_inspector, &sp)
                        .on_hover_text(t("Denetçiyi Aç/Kapat (Ctrl+I)", "Toggle Inspector (Ctrl+I)"))
                        .clicked()
                    {
                        *show_inspector = !*show_inspector;
                    }

                    // TR / EN Ghost Toggle (always visible)
                    let lang_btn = egui::Button::new(
                        RichText::new(st.ui_lang.code())
                            .monospace()
                            .strong()
                            .size(10.5)
                            .color(sp.accent),
                    )
                    .fill(Color32::TRANSPARENT)
                    .stroke(Stroke::NONE)
                    .min_size(Vec2::new(22.0, 22.0));
                    if ui
                        .add(lang_btn)
                        .on_hover_text(t("Dil Değiştir (Alt+G)", "Switch Language (Alt+G)"))
                        .clicked()
                    {
                        ArgusController::toggle_language(st);
                    }

                    // Secondary icons gated by initial_right_w so 900px never wraps
                    if initial_right_w >= 390.0 {
                        // 6 Sensor Optics selector
                        egui::ComboBox::from_id_salt("optics_selector")
                            .width(74.0)
                            .selected_text(
                                RichText::new(st.sensor_optics.short_tag())
                                    .monospace()
                                    .size(10.5)
                                    .color(p.yellow),
                            )
                            .show_ui(ui, |ui| {
                                for opt in [
                                    SensorOptics::Graphite,
                                    SensorOptics::Nvg,
                                    SensorOptics::FlirIronbow,
                                    SensorOptics::CrtAmber,
                                    SensorOptics::Noir,
                                    SensorOptics::OmarchyLive,
                                ] {
                                    if ui
                                        .selectable_label(st.sensor_optics == opt, opt.label())
                                        .clicked()
                                    {
                                        ArgusController::set_sensor_optics(st, opt);
                                    }
                                }
                            });
                    }

                    if initial_right_w >= 410.0
                        && ghost_icon_btn(ui, Icon::Sparkles, p.magenta, false, &sp)
                            .on_hover_text(t("AI Durum Özeti (Shift+A)", "AI Sitrep Brief (Shift+A)"))
                            .clicked()
                    {
                        ArgusController::spawn_ai_sitrep(&ctrl.state, st, false);
                    }

                    if initial_right_w >= 490.0 {
                        if ghost_icon_btn(ui, Icon::Camera, sp.accent, ws.show_cctv_pip, &sp)
                            .on_hover_text(t("Canlı CCTV PiP", "Live CCTV PiP"))
                            .clicked()
                        {
                            ws.show_cctv_pip = !ws.show_cctv_pip;
                        }
                        if ghost_icon_btn(ui, Icon::Cockpit, p.yellow, ws.show_cockpit_pip, &sp)
                            .on_hover_text(t("Yüzer PFD & TCAS Kokpit (K)", "Floating PFD & TCAS Cockpit (K)"))
                            .clicked()
                        {
                            ws.show_cockpit_pip = !ws.show_cockpit_pip;
                        }

                        // Compact [+ Pane] menu
                        ui.menu_button(
                            RichText::new("+").strong().size(13.0).color(sp.fg_bright),
                            |ui| {
                                ui.set_min_width(196.0);
                                for kind in PaneKind::all() {
                                    ui.horizontal(|ui| {
                                        let (r, _) =
                                            ui.allocate_exact_size(Vec2::splat(15.0), Sense::hover());
                                        draw_icon(ui.painter(), r.center(), 12.0, kind.icon(), sp.accent);
                                        if ui.button(RichText::new(kind.title()).size(11.5)).clicked() {
                                            ws.focus_or_open_pane(*kind);
                                            st.active_view = kind.to_active_view();
                                            ui.close();
                                        }
                                    });
                                }
                            },
                        )
                        .response
                        .on_hover_text(t("Panel Ekle / Odakla", "Add / Focus Pane"));
                    }

                    // DEFCON minimal pill (always visible)
                    let defcon_lvl = st.defcon_status.as_ref().map(|d| d.overall_level);
                    let defcon_txt = match defcon_lvl {
                        Some(l) => format!("D{}", l),
                        None => "D--".to_string(),
                    };
                    let defcon_full = match defcon_lvl {
                        Some(l) => format!("DEFCON {}", l),
                        None => "DEFCON --".to_string(),
                    };
                    let defcon_lbl = if initial_right_w >= 430.0 {
                        &defcon_full
                    } else {
                        &defcon_txt
                    };
                    let (ok_f, tot_f) = st.feed_health_counts();
                    let sat_cnt = st.satellites.len();
                    let cii_tip = st
                        .cii_rankings
                        .first()
                        .map(|c| format!("CII#1 {}:{}", c.iso2, c.score))
                        .unwrap_or_else(|| "CII --".to_string());
                    let defcon_btn = egui::Button::new(
                        RichText::new(defcon_lbl)
                            .monospace()
                            .strong()
                            .size(10.5)
                            .color(Color32::WHITE),
                    )
                    .corner_radius(CornerRadius::same(4))
                    .min_size(Vec2::new(0.0, 20.0))
                    .fill(p.defcon_bg(defcon_lvl))
                    .stroke(Stroke::NONE);
                    if ui
                        .add(defcon_btn)
                        .on_hover_text(format!(
                            "{} | API {}/{} | Sat {} | {}",
                            defcon_full, ok_f, tot_f, sat_cnt, cii_tip
                        ))
                        .clicked()
                    {
                        ArgusController::open_defcon_dialog(st);
                    }

                    // Compact live Air/Sea/Alert counters (+ Sat/CII#1 when ample room)
                    let air_cnt = st.air_targets.len();
                    let mil_cnt = st.air_targets.iter().filter(|x| x.is_military).count();
                    let sea_cnt = st.sea_targets.len();
                    let alt_cnt = st.alerts.len();

                    if initial_right_w >= 640.0 {
                        if let Some(top_cii) = st.cii_rankings.first() {
                            let cii_col = if top_cii.score >= 70 {
                                p.red
                            } else if top_cii.score >= 45 {
                                p.yellow
                            } else {
                                p.green
                            };
                            ui.label(
                                RichText::new(format!("{}:{}", top_cii.iso2, top_cii.score))
                                    .monospace()
                                    .size(10.5)
                                    .color(cii_col),
                            )
                            .on_hover_text("Top CII-32 Instability Index");
                        }
                    }

                    if initial_right_w >= 250.0 {
                        let stat_item =
                            |ui: &mut egui::Ui, icon: Icon, col: Color32, text: String, tip: String| {
                                let lbl_resp = ui.label(
                                    RichText::new(text)
                                        .monospace()
                                        .size(10.5)
                                        .color(sp.fg_bright),
                                );
                                let (r, icon_resp) =
                                    ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
                                draw_icon(ui.painter(), r.center(), 10.5, icon, col);
                                let _ = lbl_resp.on_hover_text(tip.clone());
                                let _ = icon_resp.on_hover_text(tip);
                            };

                        stat_item(
                            ui,
                            Icon::Alert,
                            if alt_cnt > 0 { p.yellow } else { sp.fg_muted },
                            format!("{}", alt_cnt),
                            format!("Active Alerts: {}", alt_cnt),
                        );
                        if initial_right_w >= 560.0 {
                            stat_item(
                                ui,
                                Icon::Satellite,
                                p.magenta,
                                format!("{}", sat_cnt),
                                format!("Tracked Satellites (SGP4): {}", sat_cnt),
                            );
                        }
                        stat_item(
                            ui,
                            Icon::Naval,
                            p.green,
                            format!("{}", sea_cnt),
                            format!("Maritime AIS Vessels: {}", sea_cnt),
                        );
                        stat_item(
                            ui,
                            Icon::Radar,
                            sp.accent,
                            format!("{}({}M)", air_cnt, mil_cnt),
                            format!(
                                "Air ADS-B Tracks: {} ({} Military) | Sat: {} | {}",
                                air_cnt, mil_cnt, sat_cnt, cii_tip
                            ),
                        );
                    }
                });
            });
        });

    // Crisp 1px bottom hairline
    let r = panel_resp.response.rect;
    ui.painter().line_segment(
        [Pos2::new(r.left(), r.bottom()), Pos2::new(r.right(), r.bottom())],
        Stroke::new(1.0, sp.hairline),
    );
}

pub fn render_nav_rail(
    ui: &mut egui::Ui,
    st: &mut AppState,
    ws: &mut WorkspaceState,
    p: &GuiPalette,
) {
    if st.nav_rail_mode == 2 {
        return;
    }
    let sp = StudioPalette::from_state(st, p);
    let compact = st.nav_rail_mode == 1;
    let width = if compact { 40.0 } else { 160.0 };

    let frame = egui::Frame::new()
        .fill(sp.chrome_bg)
        .stroke(Stroke::NONE)
        .inner_margin(Margin::symmetric(0, 6));

    let panel_resp = egui::Panel::left("sentinel_nav_rail")
        .resizable(false)
        .exact_size(width)
        .frame(frame)
        .show(ui, |ui| {
            let items: [(ActiveView, PaneKind, &str, &str, &str); 15] = [
                (ActiveView::Dashboard, PaneKind::SpatialMap, "F1", "Komuta", "Command"),
                (ActiveView::Geoint, PaneKind::SpatialMap, "F2", "GEOINT Harita", "GEOINT Map"),
                (ActiveView::AirTracks, PaneKind::AirRadar, "F3", "Hava (ADS-B)", "Air (ADS-B)"),
                (ActiveView::SeaTracks, PaneKind::MaritimeFleet, "F4", "Deniz (AIS)", "Sea (AIS)"),
                (ActiveView::Sigint, PaneKind::SigintSpectrum, "F5", "SIGINT / SDR", "SIGINT / SDR"),
                (ActiveView::Osint, PaneKind::OsintIntel, "F6", "OSINT / CII", "OSINT / CII"),
                (ActiveView::Cyberint, PaneKind::CyberRecon, "F7", "Siber / LEI", "Cyber / LEI"),
                (ActiveView::Satint, PaneKind::SatPolar, "F8", "Uydu / SGP4", "Sat / SGP4"),
                (ActiveView::Masint, PaneKind::MasintSensors, "F9", "MASINT / Afet", "MASINT"),
                (ActiveView::Masint, PaneKind::CctvWall, "CCTV", "CCTV Duvarı", "CCTV Wall"),
                (ActiveView::Notepad, PaneKind::TacticalNotepad, "F10", "Notlar & AI", "Notepad"),
                (ActiveView::Calculator, PaneKind::ToolsSunCalc, "F11", "Araç & SunCalc", "Tools & Sun"),
                (ActiveView::Graph, PaneKind::OntologyGraph, "L", "Ontoloji Graf", "Link Graph"),
                (ActiveView::Workbench, PaneKind::AchWorkbench, "^W", "ACH Vaka", "ACH Cases"),
                (ActiveView::SystemOps, PaneKind::SensorOps, "F12", "Sensör Ops", "Sensor Ops"),
            ];

            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(0.0, 2.0);
                for (view, pane_kind, key, tr_lbl, en_lbl) in items {
                    let active = st.active_view == view
                        && (pane_kind != PaneKind::CctvWall || st.masint_tab == 5);
                    let row_h = 30.0;
                    let row_w = ui.available_width();
                    let (rect, resp) =
                        ui.allocate_exact_size(Vec2::new(row_w, row_h), Sense::click());

                    if ui.is_rect_visible(rect) {
                        if active {
                            ui.painter().rect_filled(
                                rect.shrink2(Vec2::new(4.0, 1.0)),
                                CornerRadius::same(4),
                                sp.surface_bg,
                            );
                            // Subtle 2px cyan left indicator bar
                            ui.painter().line_segment(
                                [
                                    Pos2::new(rect.left() + 1.0, rect.top() + 5.0),
                                    Pos2::new(rect.left() + 1.0, rect.bottom() - 5.0),
                                ],
                                Stroke::new(2.0, sp.accent),
                            );
                        } else if resp.hovered() {
                            ui.painter().rect_filled(
                                rect.shrink2(Vec2::new(4.0, 1.0)),
                                CornerRadius::same(4),
                                Color32::from_rgba_unmultiplied(
                                    sp.surface_bg.r(),
                                    sp.surface_bg.g(),
                                    sp.surface_bg.b(),
                                    140,
                                ),
                            );
                        }

                        let icon_col = if active {
                            sp.accent
                        } else if resp.hovered() {
                            sp.fg_bright
                        } else {
                            sp.fg_muted
                        };
                        let icon_center = if compact {
                            rect.center()
                        } else {
                            Pos2::new(rect.left() + 18.0, rect.center().y)
                        };
                        draw_icon(ui.painter(), icon_center, 14.5, pane_kind.icon(), icon_col);

                        if !compact {
                            let lbl_col = if active || resp.hovered() {
                                sp.fg_bright
                            } else {
                                sp.fg_muted
                            };
                            let galley = ui.painter().layout_no_wrap(
                                t(tr_lbl, en_lbl).to_string(),
                                FontId::proportional(11.5),
                                lbl_col,
                            );
                            ui.painter().galley(
                                Pos2::new(rect.left() + 34.0, rect.center().y - galley.size().y * 0.5),
                                galley,
                                lbl_col,
                            );
                        }
                    }

                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    let resp = if compact {
                        resp.on_hover_text(format!("{} [{}]", t(tr_lbl, en_lbl), key))
                    } else {
                        resp
                    };
                    if resp.clicked() {
                        st.active_view = view;
                        ws.focus_or_open_pane(pane_kind);
                    }
                }
            });
        });

    let r = panel_resp.response.rect;
    ui.painter().line_segment(
        [Pos2::new(r.right(), r.top()), Pos2::new(r.right(), r.bottom())],
        Stroke::new(1.0, sp.hairline),
    );
}

pub fn render_bottom_bar(
    ui: &mut egui::Ui,
    ctrl: &ArgusController,
    st: &mut AppState,
    ws: &WorkspaceState,
    p: &GuiPalette,
) {
    let sp = StudioPalette::from_state(st, p);
    let frame = egui::Frame::new()
        .fill(sp.chrome_bg)
        .stroke(Stroke::NONE)
        .inner_margin(Margin::symmetric(10, 0));

    let panel_resp = egui::Panel::bottom("sentinel_bottom_bar")
        .exact_size(24.0)
        .frame(frame)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.set_height(24.0);
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 0.0);

                // Left: Play/Live status badge + concise ticker
                let dvr_total = st.dvr.snapshots.len();
                let is_replay = st.dvr.replay_offset_mins > 0 || st.dvr.active_archive.is_some();
                let dot_col = if is_replay { p.yellow } else { p.green };
                let badge_bg = Color32::from_rgba_unmultiplied(dot_col.r(), dot_col.g(), dot_col.b(), 28);
                let badge_stroke = Stroke::new(
                    1.0,
                    Color32::from_rgba_unmultiplied(dot_col.r(), dot_col.g(), dot_col.b(), 120),
                );
                let status_txt = if is_replay {
                    let ts_str = st
                        .dvr
                        .active_snapshot()
                        .map(|s| format!(" {}", s.timestamp.format("%H:%MZ")))
                        .unwrap_or_default();
                    format!("DVR -{}m{}", st.dvr.replay_offset_mins, ts_str)
                } else {
                    t("CANLI", "LIVE").to_string()
                };
                egui::Frame::new()
                    .fill(badge_bg)
                    .stroke(badge_stroke)
                    .corner_radius(CornerRadius::same(4))
                    .inner_margin(Margin::symmetric(6, 1))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            let (dot_r, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                            ui.painter().circle_filled(dot_r.center(), 3.0, dot_col);
                            ui.label(
                                RichText::new(status_txt)
                                    .monospace()
                                    .strong()
                                    .size(10.0)
                                    .color(dot_col),
                            );
                        });
                    });

                ui.label(
                    RichText::new(ws.preset.label())
                        .size(10.5)
                        .color(sp.fg_muted),
                );

                if st.is_radio_playing {
                    ui.label(
                        RichText::new(format!("SDR {:.0}kHz", st.current_frequency_khz))
                            .monospace()
                            .size(10.5)
                            .color(p.green),
                    );
                }

                // Concise status ticker (flash alert if active, else vault/feeds status)
                let mut ticker_shown = false;
                if let Some(ref banner) = st.active_flash_alert {
                    if !banner.acked
                        && Utc::now()
                            .signed_duration_since(banner.triggered_at)
                            .num_seconds()
                            < 25
                    {
                        let sev_col = p.severity_color(banner.severity);
                        let msg: String = banner.message.chars().take(64).collect();
                        ui.label(RichText::new(msg).size(10.5).color(sev_col));
                        ticker_shown = true;
                    }
                }
                if !ticker_shown && !st.vault_stats_summary.is_empty() {
                    let vault_btn = egui::Button::new(
                        RichText::new(format!("Vault {}", st.vault_stats_summary))
                            .monospace()
                            .size(10.5)
                            .color(sp.fg_muted),
                    )
                    .fill(Color32::TRANSPARENT)
                    .stroke(Stroke::NONE);
                    if ui
                        .add(vault_btn)
                        .on_hover_text(t("SQLite Vault Arama (Ctrl+G)", "SQLite Vault Search (Ctrl+G)"))
                        .clicked()
                    {
                        ctrl.open_vault_search(st);
                    }
                }

                // Right: DVR Scrubber + Utility ghost icons
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);

                    let vol_icon = if st.audio_muted {
                        Icon::VolumeMute
                    } else {
                        Icon::VolumeOn
                    };
                    if ghost_icon_btn(
                        ui,
                        vol_icon,
                        if st.audio_muted { sp.fg_muted } else { p.green },
                        false,
                        &sp,
                    )
                    .on_hover_text(t("Sesi Aç/Kapat (M)", "Mute/Unmute (M)"))
                    .clicked()
                    {
                        st.audio_muted = !st.audio_muted;
                        ctrl.audio.set_muted(st.audio_muted);
                        if !st.audio_muted {
                            ctrl.audio.play(SoundEffect::Click);
                        }
                    }

                    if ghost_icon_btn(ui, Icon::Globe, sp.accent, false, &sp)
                        .on_hover_text(t("Yerel Web Haritası (:8090)", "Local Web Map (:8090)"))
                        .clicked()
                    {
                        ArgusController::launch_web_map(st);
                    }

                    if dvr_total > 0 {
                        ui.label(
                            RichText::new(format!("{}f", dvr_total))
                                .monospace()
                                .size(10.0)
                                .color(sp.fg_muted),
                        );
                        let max_m = st.dvr.max_offset_mins().max(1);
                        let mut off_m = st.dvr.replay_offset_mins;
                        let slider = egui::Slider::new(&mut off_m, 0..=max_m)
                            .show_value(false)
                            .custom_formatter(|v, _| format!("-{}m", v as u32));
                        if ui
                            .add_sized(Vec2::new(108.0, 14.0), slider)
                            .on_hover_text(t(
                                "DVR Zaman Çizelgesi (0 = Canlı)",
                                "DVR Timeline Scrubber (0 = Live)",
                            ))
                            .changed()
                        {
                            st.dvr.replay_offset_mins = off_m;
                            if off_m == 0 {
                                st.dvr.is_playing = false;
                            }
                        }
                        if is_replay {
                            let live_btn = egui::Button::new(
                                RichText::new(t("CANLI", "LIVE"))
                                    .monospace()
                                    .strong()
                                    .size(10.0)
                                    .color(p.green),
                            )
                            .fill(Color32::from_rgba_unmultiplied(p.green.r(), p.green.g(), p.green.b(), 24))
                            .stroke(Stroke::new(
                                1.0,
                                Color32::from_rgba_unmultiplied(p.green.r(), p.green.g(), p.green.b(), 110),
                            ))
                            .corner_radius(CornerRadius::same(3))
                            .min_size(Vec2::new(36.0, 16.0));
                            if ui
                                .add(live_btn)
                                .on_hover_text(t("Canlı Akışa Dön", "Return to LIVE"))
                                .clicked()
                            {
                                st.dvr.replay_offset_mins = 0;
                                st.dvr.is_playing = false;
                                st.dvr.active_archive = None;
                            }
                        }
                        let spd = st.dvr.play_speed.max(1);
                        let spd_btn = egui::Button::new(
                            RichText::new(format!("{}x", spd))
                                .monospace()
                                .strong()
                                .size(10.0)
                                .color(if spd > 1 { p.yellow } else { sp.fg_muted }),
                        )
                        .fill(if spd > 1 {
                            sp.surface_bg
                        } else {
                            Color32::TRANSPARENT
                        })
                        .stroke(Stroke::new(1.0, sp.hairline))
                        .corner_radius(CornerRadius::same(3))
                        .min_size(Vec2::new(28.0, 16.0));
                        if ui
                            .add(spd_btn)
                            .on_hover_text(t(
                                "DVR Hızını Değiştir (1x / 2x / 5x / 10x)",
                                "Cycle DVR Speed (1x / 2x / 5x / 10x)",
                            ))
                            .clicked()
                        {
                            st.dvr.play_speed = match spd {
                                1 => 2,
                                2 => 5,
                                5 => 10,
                                _ => 1,
                            };
                        }
                        let play_icon = if st.dvr.is_playing {
                            Icon::Pause
                        } else {
                            Icon::Play
                        };
                        if ghost_icon_btn(ui, play_icon, sp.accent, st.dvr.is_playing, &sp)
                            .on_hover_text("DVR Play / Pause")
                            .clicked()
                        {
                            st.dvr.toggle_play();
                        }
                    }
                });
            });
        });

    let r = panel_resp.response.rect;
    ui.painter().line_segment(
        [Pos2::new(r.left(), r.top()), Pos2::new(r.right(), r.top())],
        Stroke::new(1.0, sp.hairline),
    );
}
