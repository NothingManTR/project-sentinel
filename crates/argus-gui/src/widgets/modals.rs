use crate::icons::{draw_icon, Icon};
use crate::theme::GuiPalette;
use crate::widgets::PhotoTextureCache;
use argus_core::i18n::{t, UiLang};
use argus_core::playbooks::{save_playbooks, PlaybookRule};
use argus_core::state::AppState;
use argus_core::theme::SensorOptics;
use argus_core::types::AircraftMediaStatus;
use argus_runtime::palette::build_palette_entries;
use argus_runtime::ArgusController;
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Layout, Margin, Pos2, Rect, RichText,
    ScrollArea, Sense, Stroke, StrokeKind, TextEdit, Vec2, Window,
};

struct ModalColors {
    glass_bg: Color32,
    well_bg: Color32,
    surface: Color32,
    hairline: Color32,
    accent: Color32,
    fg_bright: Color32,
    fg_muted: Color32,
}

impl ModalColors {
    fn from_state(st: &AppState, p: &GuiPalette, alpha: u8) -> Self {
        if st.sensor_optics == SensorOptics::Graphite {
            Self {
                glass_bg: Color32::from_rgba_unmultiplied(0x0b, 0x0f, 0x16, alpha),
                well_bg: Color32::from_rgb(0x09, 0x0c, 0x11),
                surface: Color32::from_rgb(0x12, 0x18, 0x21),
                hairline: Color32::from_rgb(0x1c, 0x25, 0x33),
                accent: Color32::from_rgb(0x38, 0xbd, 0xf8),
                fg_bright: Color32::from_rgb(0xe6, 0xed, 0xf5),
                fg_muted: Color32::from_rgb(0x64, 0x74, 0x8b),
            }
        } else {
            Self {
                glass_bg: p.glass_fill(alpha),
                well_bg: p.bg_primary,
                surface: p.bg_surface,
                hairline: p.border_dim,
                accent: p.cyan,
                fg_bright: p.fg_primary,
                fg_muted: p.fg_muted,
            }
        }
    }

    fn frame(&self, margin: Margin) -> egui::Frame {
        egui::Frame::new()
            .fill(self.glass_bg)
            .stroke(Stroke::new(1.0, self.hairline))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(margin)
    }
}

fn hairline(ui: &mut egui::Ui, color: Color32) {
    let w = ui.available_width().max(20.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 1.0), Sense::hover());
    ui.painter()
        .line_segment([rect.left_center(), rect.right_center()], Stroke::new(1.0, color));
}

fn ghost_pill_btn(
    ui: &mut egui::Ui,
    icon: Option<Icon>,
    label: &str,
    accent: Color32,
    active: bool,
    mc: &ModalColors,
) -> egui::Response {
    let btn = egui::Button::new(
        RichText::new(label)
            .size(11.0)
            .color(if active { accent } else { mc.fg_bright }),
    )
    .fill(if active { mc.surface } else { Color32::TRANSPARENT })
    .stroke(Stroke::new(
        1.0,
        if active { accent } else { mc.hairline },
    ))
    .corner_radius(CornerRadius::same(5));
    if let Some(ic) = icon {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let (r, _) = ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
            draw_icon(ui.painter(), r.center(), 11.5, ic, accent);
            ui.add(btn)
        })
        .inner
    } else {
        ui.add(btn)
    }
}

fn inline_tag(ui: &mut egui::Ui, text: &str, fg: Color32, bg: Color32) {
    egui::Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).monospace().size(10.0).strong().color(fg));
        });
}

pub fn render_modals(
    ctx: &egui::Context,
    ctrl: &ArgusController,
    st: &mut AppState,
    photos: &mut PhotoTextureCache,
    p: &GuiPalette,
) {
    render_command_palette_modal(ctx, ctrl, st, p);
    render_analyst_bar_modal(ctx, st, p);
    render_vault_search_modal(ctx, ctrl, st, p);
    render_dialog_modal(ctx, ctrl, st, photos, p);
    render_settings_modal(ctx, ctrl, st, p);
    render_playbook_editor_modal(ctx, st, p);
}

fn render_command_palette_modal(
    ctx: &egui::Context,
    ctrl: &ArgusController,
    st: &mut AppState,
    p: &GuiPalette,
) {
    if !st.command_palette.is_open {
        return;
    }

    let mc = ModalColors::from_state(st, p, 240);
    let mut chosen_cmd = None;
    let mut trigger_analyst = false;
    let mut trigger_vault = false;
    let mut trigger_ai = false;
    let mut close_req = false;

    Window::new(t("KOMUT PALETİ", "COMMAND PALETTE"))
        .id(egui::Id::unique("obsidian_cmd_palette"))
        .title_bar(false)
        .frame(mc.frame(Margin::same(12)))
        .anchor(Align2::CENTER_TOP, Vec2::new(0.0, 62.0))
        .fixed_size(Vec2::new(620.0, 430.0))
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            // Recessed search well
            egui::Frame::new()
                .fill(mc.well_bg)
                .stroke(Stroke::new(1.0, mc.hairline))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::symmetric(10, 7))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                        draw_icon(ui.painter(), r.center(), 13.0, Icon::Search, mc.accent);
                        let input_resp = ui.add(
                            TextEdit::singleline(&mut st.command_palette.query)
                                .frame(egui::Frame::NONE)
                                .hint_text(t(
                                    "Komut, ekran, katman, bölge veya çağrı kodu ara...",
                                    "Search commands, views, layers, regions, or callsigns...",
                                ))
                                .desired_width(ui.available_width() - 42.0),
                        );
                        input_resp.request_focus();
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("ESC")
                                            .monospace()
                                            .size(10.0)
                                            .color(mc.fg_muted),
                                    )
                                    .fill(mc.surface)
                                    .stroke(Stroke::new(1.0, mc.hairline))
                                    .corner_radius(CornerRadius::same(3)),
                                )
                                .clicked()
                            {
                                close_req = true;
                            }
                        });
                    });
                });

            ui.add_space(6.0);

            // Quick-action strip for Query (:), Vault (Ctrl+G), AI Sitrep (Shift+A)
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if ghost_pill_btn(
                    ui,
                    Some(Icon::Search),
                    t(": Analist Sorgu", ": Analyst Query"),
                    mc.accent,
                    false,
                    &mc,
                )
                .clicked()
                {
                    trigger_analyst = true;
                }
                if ghost_pill_btn(
                    ui,
                    Some(Icon::Briefcase),
                    t("Kasa Arama (^G)", "Vault Search (^G)"),
                    p.green,
                    false,
                    &mc,
                )
                .clicked()
                {
                    trigger_vault = true;
                }
                if ghost_pill_btn(
                    ui,
                    Some(Icon::Sparkles),
                    t("AI Durum Özeti", "AI Sitrep"),
                    p.magenta,
                    false,
                    &mc,
                )
                .clicked()
                {
                    trigger_ai = true;
                }
            });

            ui.add_space(6.0);
            hairline(ui, mc.hairline);
            ui.add_space(6.0);

            let entries = build_palette_entries(st);
            if !entries.is_empty() && st.command_palette.selected_idx >= entries.len() {
                st.command_palette.selected_idx = entries.len() - 1;
            }

            if ui.input(|i| i.key_pressed(egui::Key::ArrowDown)) && !entries.is_empty() {
                st.command_palette.selected_idx =
                    (st.command_palette.selected_idx + 1) % entries.len();
            }
            if ui.input(|i| i.key_pressed(egui::Key::ArrowUp)) && !entries.is_empty() {
                st.command_palette.selected_idx = st
                    .command_palette
                    .selected_idx
                    .checked_sub(1)
                    .unwrap_or(entries.len() - 1);
            }
            if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                if let Some(e) = entries.get(st.command_palette.selected_idx) {
                    chosen_cmd = Some(e.command.clone());
                }
            }

            ScrollArea::vertical().max_height(315.0).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                for (idx, entry) in entries.iter().enumerate() {
                    let selected = idx == st.command_palette.selected_idx;
                    let row_w = ui.available_width();
                    let (row_rect, row_resp) =
                        ui.allocate_exact_size(Vec2::new(row_w, 28.0), Sense::click());

                    if ui.is_rect_visible(row_rect) {
                        if selected {
                            ui.painter().rect_filled(
                                row_rect,
                                CornerRadius::same(5),
                                mc.surface,
                            );
                            ui.painter().line_segment(
                                [
                                    Pos2::new(row_rect.left() + 1.0, row_rect.top() + 5.0),
                                    Pos2::new(row_rect.left() + 1.0, row_rect.bottom() - 5.0),
                                ],
                                Stroke::new(2.0, mc.accent),
                            );
                        } else if row_resp.hovered() {
                            ui.painter().rect_filled(
                                row_rect,
                                CornerRadius::same(5),
                                Color32::from_rgba_unmultiplied(
                                    mc.surface.r(),
                                    mc.surface.g(),
                                    mc.surface.b(),
                                    140,
                                ),
                            );
                        }

                        // Category badge
                        let cat_galley = ui.painter().layout_no_wrap(
                            entry.category.to_string(),
                            FontId::monospace(9.5),
                            mc.accent,
                        );
                        let cat_w = (cat_galley.size().x + 10.0).max(52.0);
                        let cat_rect = Rect::from_min_size(
                            Pos2::new(row_rect.left() + 8.0, row_rect.center().y - 9.0),
                            Vec2::new(cat_w, 18.0),
                        );
                        ui.painter()
                            .rect_filled(cat_rect, CornerRadius::same(3), mc.well_bg);
                        ui.painter().galley(
                            Pos2::new(
                                cat_rect.center().x - cat_galley.size().x * 0.5,
                                cat_rect.center().y - cat_galley.size().y * 0.5,
                            ),
                            cat_galley,
                            mc.accent,
                        );

                        // Hint on right
                        let hint_galley = ui.painter().layout_no_wrap(
                            entry.hint.clone(),
                            FontId::monospace(10.0),
                            mc.fg_muted,
                        );
                        let hint_x = row_rect.right() - hint_galley.size().x - 10.0;
                        ui.painter().galley(
                            Pos2::new(hint_x, row_rect.center().y - hint_galley.size().y * 0.5),
                            hint_galley,
                            mc.fg_muted,
                        );

                        // Label
                        let lbl_col = if selected {
                            mc.fg_bright
                        } else {
                            Color32::from_rgb(0xcb, 0xd5, 0xe1)
                        };
                        let lbl_galley = ui.painter().layout_no_wrap(
                            entry.label.clone(),
                            FontId::proportional(12.0),
                            lbl_col,
                        );
                        let lbl_x = cat_rect.right() + 10.0;
                        let clip = Rect::from_min_max(
                            Pos2::new(lbl_x, row_rect.top()),
                            Pos2::new((hint_x - 8.0).max(lbl_x + 20.0), row_rect.bottom()),
                        );
                        ui.painter().with_clip_rect(clip).galley(
                            Pos2::new(lbl_x, row_rect.center().y - lbl_galley.size().y * 0.5),
                            lbl_galley,
                            lbl_col,
                        );
                    }

                    if row_resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if row_resp.clicked() {
                        chosen_cmd = Some(entry.command.clone());
                    }
                }
            });
        });

    if close_req || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        st.command_palette.is_open = false;
    }
    if trigger_analyst {
        st.command_palette.is_open = false;
        st.analyst_bar_active = true;
    } else if trigger_vault {
        st.command_palette.is_open = false;
        ctrl.open_vault_search(st);
    } else if trigger_ai {
        st.command_palette.is_open = false;
        ArgusController::spawn_ai_sitrep(&ctrl.state, st, false);
    } else if let Some(cmd) = chosen_cmd {
        st.command_palette.is_open = false;
        st.command_palette.query.clear();
        ctrl.execute_palette_command(st, cmd);
    }
}

fn render_analyst_bar_modal(ctx: &egui::Context, st: &mut AppState, p: &GuiPalette) {
    if !st.analyst_bar_active {
        return;
    }

    let mc = ModalColors::from_state(st, p, 240);
    let mut open = true;
    Window::new(t("ANALİST SORGU ÇUBUĞU (:)", "ANALYST QUERY BAR (:)"))
        .frame(mc.frame(Margin::same(12)))
        .anchor(Align2::CENTER_TOP, Vec2::new(0.0, 72.0))
        .fixed_size(Vec2::new(660.0, 320.0))
        .collapsible(false)
        .open(&mut open)
        .show(ctx, |ui| {
            ui.label(
                RichText::new(t(
                    "Örnekler: alt>40000 mil  |  near:Incirlik 300km  |  sat:ISS pass  |  class:tanker  |  count:flights  |  geo:41.0,28.9",
                    "Examples: alt>40000 mil  |  near:Incirlik 300km  |  sat:ISS pass  |  class:tanker  |  count:flights  |  geo:41.0,28.9",
                ))
                .monospace()
                .size(10.5)
                .color(mc.fg_muted),
            );
            ui.add_space(6.0);
            egui::Frame::new()
                .fill(mc.well_bg)
                .stroke(Stroke::new(1.0, mc.hairline))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::symmetric(8, 5))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let resp = ui.add(
                            TextEdit::singleline(&mut st.analyst_input)
                                .frame(egui::Frame::NONE)
                                .desired_width(ui.available_width() - 96.0),
                        );
                        resp.request_focus();
                        let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if ghost_pill_btn(
                            ui,
                            Some(Icon::Search),
                            t("Çalıştır", "Execute"),
                            mc.accent,
                            false,
                            &mc,
                        )
                        .clicked()
                            || enter
                        {
                            ArgusController::execute_analyst_query(st);
                        }
                    });
                });

            ui.add_space(8.0);
            if let Some(ref ans) = st.analyst_last_answer {
                hairline(ui, mc.hairline);
                ui.add_space(6.0);
                ui.label(
                    RichText::new(&ans.headline)
                        .strong()
                        .size(13.0)
                        .color(p.yellow),
                );
                ui.add_space(4.0);
                ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
                    for line in &ans.lines {
                        ui.label(RichText::new(line).size(11.5).color(mc.fg_bright));
                    }
                });
            }
        });

    if !open || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        st.analyst_bar_active = false;
    }
}

fn render_vault_search_modal(
    ctx: &egui::Context,
    ctrl: &ArgusController,
    st: &mut AppState,
    p: &GuiPalette,
) {
    if !st.vault_search_active {
        return;
    }

    let mc = ModalColors::from_state(st, p, 240);
    let mut open = true;
    Window::new(format!(
        "{} ({})",
        t("SQLITE VAULT FTS5 ARAMA (Ctrl+G)", "SQLITE VAULT FTS5 SEARCH (Ctrl+G)"),
        st.vault_stats_summary
    ))
    .frame(mc.frame(Margin::same(12)))
    .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
    .default_size(Vec2::new(720.0, 440.0))
    .collapsible(false)
    .open(&mut open)
    .show(ctx, |ui| {
        egui::Frame::new()
            .fill(mc.well_bg)
            .stroke(Stroke::new(1.0, mc.hairline))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::symmetric(8, 5))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let resp = ui.add(
                        TextEdit::singleline(&mut st.vault_search_query)
                            .frame(egui::Frame::NONE)
                            .hint_text(t(
                                "Tam metin istihbarat araması (FTS5)...",
                                "Full-text intelligence search (FTS5)...",
                            ))
                            .desired_width(ui.available_width() - 88.0),
                    );
                    resp.request_focus();
                    if ghost_pill_btn(
                        ui,
                        Some(Icon::Search),
                        t("Ara", "Search"),
                        mc.accent,
                        false,
                        &mc,
                    )
                    .clicked()
                        || ui.input(|i| i.key_pressed(egui::Key::Enter))
                    {
                        ctrl.run_vault_fts_search(st);
                    }
                });
            });

        ui.add_space(8.0);
        hairline(ui, mc.hairline);
        ui.add_space(6.0);

        ScrollArea::vertical().show(ui, |ui| {
            if st.vault_search_results.is_empty() {
                ui.label(
                    RichText::new(t("Sonuç yok veya henüz arama yapılmadı.", "No results yet."))
                        .color(mc.fg_muted),
                );
            } else {
                for (idx, hit) in st.vault_search_results.iter().enumerate() {
                    if idx > 0 {
                        ui.add_space(4.0);
                        hairline(ui, mc.hairline);
                        ui.add_space(4.0);
                    }
                    ui.horizontal(|ui| {
                        inline_tag(ui, &hit.kind, mc.accent, mc.surface);
                        inline_tag(ui, &hit.admiralty, p.yellow, mc.surface);
                        ui.label(
                            RichText::new(&hit.source)
                                .size(11.0)
                                .color(mc.fg_muted),
                        );
                    });
                    ui.label(
                        RichText::new(&hit.title)
                            .strong()
                            .size(12.5)
                            .color(mc.fg_bright),
                    );
                    if !hit.snippet.is_empty() {
                        ui.label(
                            RichText::new(&hit.snippet)
                                .size(11.5)
                                .color(Color32::from_rgb(0xcb, 0xd5, 0xe1)),
                        );
                    }
                }
            }
        });
    });

    if !open || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        st.vault_search_active = false;
    }
}

fn render_dialog_modal(
    ctx: &egui::Context,
    ctrl: &ArgusController,
    st: &mut AppState,
    photos: &mut PhotoTextureCache,
    p: &GuiPalette,
) {
    if !st.is_dialog_open {
        return;
    }

    let mc = ModalColors::from_state(st, p, 244);
    let mut open = true;
    let title = st.dialog_title.clone();
    let is_ai = ArgusController::is_ai_dialog_title(&title);

    Window::new(&title)
        .frame(mc.frame(Margin::same(14)))
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .default_size(Vec2::new(820.0, 560.0))
        .collapsible(false)
        .open(&mut open)
        .show(ctx, |ui| {
            // Dossier Aircraft Photo Banner
            if let Some(ref d_icao) = st.dialog_aircraft_icao.clone() {
                if let AircraftMediaStatus::Ready(ref entry) = st.aircraft_media_status {
                    if entry.icao.eq_ignore_ascii_case(d_icao) {
                        if let Some(bytes) = entry.image_bytes.as_deref() {
                            if let Some(tex) =
                                photos.get_or_decode(ctx, &d_icao.to_lowercase(), bytes)
                            {
                                ui.horizontal(|ui| {
                                    let sz = tex.resolution_vec2();
                                    let h = 118.0_f32;
                                    let w = (h * (sz.x / sz.y.max(1.0))).min(240.0);
                                    let (img_rect, _) =
                                        ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
                                    ui.painter().image(
                                        tex.id(),
                                        img_rect,
                                        egui::Rect::from_min_max(
                                            Pos2::ZERO,
                                            Pos2::new(1.0, 1.0),
                                        ),
                                        Color32::WHITE,
                                    );
                                    ui.painter().rect_stroke(
                                        img_rect,
                                        CornerRadius::same(6),
                                        Stroke::new(1.0, mc.hairline),
                                        StrokeKind::Inside,
                                    );
                                    ui.add_space(6.0);
                                    ui.vertical(|ui| {
                                        ui.label(
                                            RichText::new(
                                                entry.registration.as_deref().unwrap_or(d_icao),
                                            )
                                            .monospace()
                                            .strong()
                                            .size(15.0)
                                            .color(p.yellow),
                                        );
                                        if let Some(ref at) = entry.aircraft_type {
                                            ui.label(
                                                RichText::new(at).size(12.5).color(mc.accent),
                                            );
                                        }
                                        if let Some(ref op) = entry.registered_owner {
                                            ui.label(
                                                RichText::new(op).size(12.0).color(mc.fg_muted),
                                            );
                                        }
                                    });
                                });
                                ui.add_space(6.0);
                            }
                        }
                    }
                }
            }

            // Action Strip
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if ghost_pill_btn(
                    ui,
                    Some(Icon::Download),
                    t("Panoya Kopyala", "Copy"),
                    mc.accent,
                    false,
                    &mc,
                )
                .clicked()
                {
                    ctx.copy_text(st.dialog_content.join("\n"));
                }
                if ghost_pill_btn(
                    ui,
                    Some(Icon::Osint),
                    t("Not Defterine Ekle", "Append to Notepad"),
                    p.green,
                    false,
                    &mc,
                )
                .clicked()
                {
                    ArgusController::append_dialog_to_notepad(st);
                }
                if is_ai {
                    ui.separator();
                    let modes = [
                        (0, t("1:Flashpoint", "1:Flashpoint")),
                        (1, t("2:Hedef", "2:Target")),
                        (2, t("3:Bölge", "3:Region")),
                        (4, t("5:OPFOR", "5:OPFOR")),
                        (5, t("6:Delta", "6:Delta")),
                    ];
                    for (m_idx, lbl) in modes {
                        if ghost_pill_btn(ui, None, lbl, mc.accent, st.ai_mode == m_idx, &mc)
                            .clicked()
                        {
                            st.ai_mode = m_idx;
                            ArgusController::spawn_ai_sitrep(&ctrl.state, st, true);
                        }
                    }
                }
            });

            ui.add_space(6.0);
            hairline(ui, mc.hairline);
            ui.add_space(6.0);

            // Structured Markdown & Badge Body
            let body_h = if is_ai { 380.0 } else { 440.0 };
            ScrollArea::vertical()
                .max_height(body_h)
                .stick_to_bottom(false)
                .show(ui, |ui| {
                    render_structured_markdown_body(ui, &st.dialog_content, &mc, p);
                });

            // AI Multi-turn Follow-up Bar
            if is_ai {
                ui.add_space(6.0);
                hairline(ui, mc.hairline);
                ui.add_space(6.0);
                egui::Frame::new()
                    .fill(mc.well_bg)
                    .stroke(Stroke::new(1.0, mc.hairline))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::symmetric(8, 5))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (r, _) =
                                ui.allocate_exact_size(Vec2::splat(15.0), Sense::hover());
                            draw_icon(ui.painter(), r.center(), 12.5, Icon::Sparkles, p.magenta);
                            let resp = ui.add(
                                TextEdit::singleline(&mut st.ai_followup_input)
                                    .frame(egui::Frame::NONE)
                                    .hint_text(t(
                                        "AI Baş Analiste takip sorusu sor...",
                                        "Ask follow-up question...",
                                    ))
                                    .desired_width(ui.available_width() - 92.0),
                            );
                            let enter =
                                resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            if ghost_pill_btn(
                                ui,
                                Some(Icon::Sparkles),
                                t("Gönder", "Send"),
                                p.magenta,
                                false,
                                &mc,
                            )
                            .clicked()
                                || enter
                            {
                                let q = st.ai_followup_input.trim().to_string();
                                if !q.is_empty() {
                                    st.ai_followup_input.clear();
                                    ArgusController::spawn_ai_followup(&ctrl.state, st, q);
                                }
                            }
                        });
                    });
            }
        });

    if !open || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        st.close_dialog();
    }
}

fn detect_severity_badge(line: &str, p: &GuiPalette, accent: Color32) -> Option<(&'static str, Color32)> {
    let up = line.to_uppercase();
    if up.contains("[!]")
        || up.contains("CRITICAL")
        || up.contains("KRİTİK")
        || up.contains("KRITIK")
        || up.contains("EMERGENCY")
    {
        Some(("CRITICAL", p.red))
    } else if up.contains("HIGH")
        || up.contains("DEFCON 1")
        || up.contains("DEFCON 2")
        || up.contains("HOSTILE")
    {
        Some(("HIGH", p.red))
    } else if up.contains("WARNING")
        || up.contains("DİKKAT")
        || up.contains("ALERT")
        || up.contains("ELEVATED")
    {
        Some(("WARNING", p.yellow))
    } else if up.contains("ADVISORY")
        || up.contains("MIL")
        || up.contains("OSINT")
        || up.contains("SIGINT")
    {
        Some(("INTEL", accent))
    } else {
        None
    }
}

fn render_structured_markdown_body(
    ui: &mut egui::Ui,
    lines: &[String],
    mc: &ModalColors,
    p: &GuiPalette,
) {
    for raw in lines {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            ui.add_space(4.0);
            continue;
        }

        if trimmed.chars().all(|c| c == '-' || c == '=' || c == '_') && trimmed.len() >= 3 {
            hairline(ui, mc.hairline);
            ui.add_space(4.0);
            continue;
        }

        if let Some(rest) = trimmed
            .strip_prefix("USER:")
            .or_else(|| trimmed.strip_prefix("SORU:"))
            .or_else(|| trimmed.strip_prefix(">>"))
        {
            ui.horizontal(|ui| {
                ui.add_space(40.0);
                egui::Frame::new()
                    .fill(mc.surface)
                    .stroke(Stroke::new(1.0, mc.accent))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            inline_tag(ui, t("ANALİST", "ANALYST"), mc.accent, mc.well_bg);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(rest.trim()).size(12.0).color(mc.fg_bright),
                                )
                                .wrap(),
                            );
                        });
                    });
            });
            ui.add_space(4.0);
            continue;
        }

        if let Some(rest) = trimmed
            .strip_prefix("AI:")
            .or_else(|| trimmed.strip_prefix("ASSISTANT:"))
        {
            egui::Frame::new()
                .fill(mc.surface)
                .stroke(Stroke::new(1.0, p.magenta))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        inline_tag(ui, "AI BRIEF", p.magenta, mc.well_bg);
                        ui.add(
                            egui::Label::new(
                                RichText::new(rest.trim()).size(12.0).color(mc.fg_bright),
                            )
                            .wrap(),
                        );
                    });
                });
            ui.add_space(4.0);
            continue;
        }

        // Headings
        if trimmed.starts_with('#') || (trimmed.starts_with("===") && trimmed.len() > 3) {
            let clean = trimmed
                .trim_start_matches(['#', '=', ' '])
                .trim_end_matches(['=', ' ']);
            if !clean.is_empty() {
                ui.add_space(6.0);
                ui.label(
                    RichText::new(clean)
                        .strong()
                        .size(13.5)
                        .color(p.yellow),
                );
                hairline(ui, mc.hairline);
                ui.add_space(4.0);
            }
            continue;
        }

        // Clean borderless bullet items
        if let Some(bullet_body) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
            .or_else(|| trimmed.strip_prefix("• "))
        {
            let clean_body = bullet_body.replace("**", "");
            let sev = detect_severity_badge(&clean_body, p, mc.accent);
            ui.horizontal_wrapped(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                let dot_col = sev.map(|(_, c)| c).unwrap_or(mc.fg_muted);
                ui.painter().circle_filled(r.center(), 2.2, dot_col);
                if let Some((badge, col)) = sev {
                    inline_tag(ui, badge, col, mc.surface);
                }
                ui.add(
                    egui::Label::new(
                        RichText::new(&clean_body)
                            .size(12.0)
                            .color(mc.fg_bright),
                    )
                    .wrap(),
                );
            });
            ui.add_space(2.0);
            continue;
        }

        // Key: Value structured metadata lines
        if let Some((k, v)) = trimmed.split_once(':') {
            if k.len() <= 26 && !v.trim().is_empty() && !k.contains("http") {
                let clean_v = v.trim().replace("**", "");
                let sev = detect_severity_badge(&clean_v, p, mc.accent);
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(format!("{}:", k.replace("**", "").trim()))
                            .strong()
                            .size(12.0)
                            .color(mc.accent),
                    );
                    if let Some((badge, col)) = sev {
                        inline_tag(ui, badge, col, mc.surface);
                    }
                    ui.add(
                        egui::Label::new(
                            RichText::new(&clean_v)
                                .size(12.0)
                                .color(mc.fg_bright),
                        )
                        .wrap(),
                    );
                });
                continue;
            }
        }

        let clean = trimmed.replace("**", "");
        if let Some((badge, col)) = detect_severity_badge(&clean, p, mc.accent) {
            ui.horizontal_wrapped(|ui| {
                inline_tag(ui, badge, col, mc.surface);
                ui.add(
                    egui::Label::new(RichText::new(&clean).size(12.0).color(mc.fg_bright)).wrap(),
                );
            });
        } else {
            ui.add(egui::Label::new(RichText::new(&clean).size(12.0).color(mc.fg_bright)).wrap());
        }
    }
}

// ============================================================================
// SENTINEL v5: Settings & Integrations Modal + Live Playbook & Geofence Editor
// ============================================================================

#[derive(Clone)]
struct SettingsDraft {
    tab: u8,
    show_secrets: bool,
    status_msg: Option<(String, bool)>,
    // StationConfig & UiConfig
    callsign: String,
    station_name: String,
    default_lat: String,
    default_lon: String,
    auto_ip_location: bool,
    ui_lang: String,
    // ApiKeysConfig
    shodan_key: String,
    aisstream_key: String,
    nasa_firms_key: String,
    gemini_key: String,
    openweather_key: String,
    flightaware_key: String,
    fred_key: String,
    local_adsb_url: String,
    // NotificationsConfig
    desktop_enabled: bool,
    cooldown_secs: String,
    webhook_url: String,
    discord_webhook_url: String,
    telegram_bot_token: String,
    telegram_chat_id: String,
    // LlmConfig
    llm_provider: String,
    llm_base_url: String,
    llm_model: String,
    llm_api_key: String,
}

impl SettingsDraft {
    fn from_state(st: &AppState) -> Self {
        let cfg = &st.config;
        Self {
            tab: 0,
            show_secrets: false,
            status_msg: None,
            callsign: cfg.station.callsign.clone(),
            station_name: cfg.station.name.clone(),
            default_lat: format!("{:.4}", cfg.station.default_lat),
            default_lon: format!("{:.4}", cfg.station.default_lon),
            auto_ip_location: cfg.station.auto_ip_location,
            ui_lang: cfg
                .ui
                .language
                .clone()
                .unwrap_or_else(|| st.ui_lang.code().to_lowercase()),
            shodan_key: cfg.api_keys.shodan_key.clone().unwrap_or_default(),
            aisstream_key: cfg.api_keys.aisstream_key.clone().unwrap_or_default(),
            nasa_firms_key: cfg.api_keys.nasa_firms_key.clone().unwrap_or_default(),
            gemini_key: cfg.api_keys.gemini_key.clone().unwrap_or_default(),
            openweather_key: cfg.api_keys.openweather_key.clone().unwrap_or_default(),
            flightaware_key: cfg.api_keys.flightaware_key.clone().unwrap_or_default(),
            fred_key: cfg.api_keys.fred_key.clone().unwrap_or_default(),
            local_adsb_url: cfg.api_keys.local_adsb_url.clone().unwrap_or_default(),
            desktop_enabled: cfg.notifications.desktop_enabled,
            cooldown_secs: cfg.notifications.cooldown_secs.to_string(),
            webhook_url: cfg.notifications.webhook_url.clone().unwrap_or_default(),
            discord_webhook_url: cfg
                .notifications
                .discord_webhook_url
                .clone()
                .unwrap_or_default(),
            telegram_bot_token: cfg
                .notifications
                .telegram_bot_token
                .clone()
                .unwrap_or_default(),
            telegram_chat_id: cfg
                .notifications
                .telegram_chat_id
                .clone()
                .unwrap_or_default(),
            llm_provider: cfg
                .llm
                .provider
                .clone()
                .unwrap_or_else(|| "gemini".to_string()),
            llm_base_url: cfg
                .llm
                .base_url
                .clone()
                .or_else(|| cfg.api_keys.ollama_url.clone())
                .unwrap_or_default(),
            llm_model: cfg
                .llm
                .model
                .clone()
                .or_else(|| cfg.api_keys.ollama_model.clone())
                .or_else(|| cfg.api_keys.gemini_model.clone())
                .unwrap_or_default(),
            llm_api_key: cfg.llm.api_key.clone().unwrap_or_default(),
        }
    }

    fn apply_to_state(&self, st: &mut AppState) -> Result<std::path::PathBuf, String> {
        let opt = |s: &str| {
            let t = s.trim();
            if t.is_empty() {
                None
            } else {
                Some(t.to_string())
            }
        };

        let lat = self
            .default_lat
            .trim()
            .parse::<f64>()
            .map_err(|_| t("Geçersiz enlem (lat)", "Invalid latitude").to_string())?;
        let lon = self
            .default_lon
            .trim()
            .parse::<f64>()
            .map_err(|_| t("Geçersiz boylam (lon)", "Invalid longitude").to_string())?;
        if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
            return Err(t(
                "Koordinat aralığı dışında (-90..90, -180..180)",
                "Coordinates out of range (-90..90, -180..180)",
            )
            .to_string());
        }

        st.config.station.callsign = self.callsign.trim().to_string();
        st.config.station.name = self.station_name.trim().to_string();
        st.config.station.default_lat = lat;
        st.config.station.default_lon = lon;
        st.config.station.auto_ip_location = self.auto_ip_location;
        st.config.ui.language = Some(UiLang::from_str_lossy(&self.ui_lang).code().to_lowercase());

        st.config.api_keys.shodan_key = opt(&self.shodan_key);
        st.config.api_keys.aisstream_key = opt(&self.aisstream_key);
        st.config.api_keys.nasa_firms_key = opt(&self.nasa_firms_key);
        st.config.api_keys.gemini_key = opt(&self.gemini_key);
        st.config.api_keys.openweather_key = opt(&self.openweather_key);
        st.config.api_keys.flightaware_key = opt(&self.flightaware_key);
        st.config.api_keys.fred_key = opt(&self.fred_key);
        st.config.api_keys.local_adsb_url = opt(&self.local_adsb_url);

        st.config.notifications.desktop_enabled = self.desktop_enabled;
        if let Ok(cd) = self.cooldown_secs.trim().parse::<u64>() {
            st.config.notifications.cooldown_secs = cd;
        }
        st.config.notifications.webhook_url = opt(&self.webhook_url);
        st.config.notifications.discord_webhook_url = opt(&self.discord_webhook_url);
        st.config.notifications.telegram_bot_token = opt(&self.telegram_bot_token);
        st.config.notifications.telegram_chat_id = opt(&self.telegram_chat_id);

        st.config.llm.provider = opt(&self.llm_provider);
        st.config.llm.base_url = opt(&self.llm_base_url);
        st.config.llm.model = opt(&self.llm_model);
        st.config.llm.api_key = opt(&self.llm_api_key);
        if self.llm_provider.eq_ignore_ascii_case("ollama") {
            st.config.api_keys.ollama_url = opt(&self.llm_base_url);
            st.config.api_keys.ollama_model = opt(&self.llm_model);
        }

        st.save_config().map_err(|e| e.to_string())
    }
}

fn form_row_text(
    ui: &mut egui::Ui,
    label: &str,
    buf: &mut String,
    hint: &str,
    password: bool,
    mc: &ModalColors,
) {
    ui.horizontal(|ui| {
        ui.allocate_ui(Vec2::new(155.0, 22.0), |ui| {
            ui.label(RichText::new(label).size(11.5).color(mc.fg_muted));
        });
        egui::Frame::new()
            .fill(mc.well_bg)
            .stroke(Stroke::new(1.0, mc.hairline))
            .corner_radius(CornerRadius::same(4))
            .inner_margin(Margin::symmetric(8, 4))
            .show(ui, |ui| {
                ui.add(
                    TextEdit::singleline(buf)
                        .frame(egui::Frame::NONE)
                        .password(password)
                        .hint_text(hint)
                        .desired_width((ui.available_width() - 8.0).max(160.0)),
                );
            });
    });
}

fn render_settings_modal(
    ctx: &egui::Context,
    ctrl: &ArgusController,
    st: &mut AppState,
    p: &GuiPalette,
) {
    let open_id = egui::Id::unique("modal_settings_open");
    let was_open_id = egui::Id::unique("modal_settings_was_open");
    let draft_id = egui::Id::unique("settings_modal_draft");

    let is_open = ctx.data(|d| d.get_temp::<bool>(open_id).unwrap_or(false));
    if !is_open {
        ctx.data_mut(|d| d.insert_temp(was_open_id, false));
        return;
    }

    let was_open = ctx.data(|d| d.get_temp::<bool>(was_open_id).unwrap_or(false));
    let mut draft = if !was_open {
        ctx.data_mut(|d| d.insert_temp(was_open_id, true));
        SettingsDraft::from_state(st)
    } else {
        ctx.data(|d| d.get_temp::<SettingsDraft>(draft_id))
            .unwrap_or_else(|| SettingsDraft::from_state(st))
    };

    let mc = ModalColors::from_state(st, p, 245);
    let mut window_open = true;

    Window::new(t(
        "AYARLAR, ENTEGRASYONLAR & KURALLAR",
        "SETTINGS, INTEGRATIONS & PLAYBOOKS",
    ))
    .id(egui::Id::unique("sentinel_settings_modal"))
    .frame(mc.frame(Margin::same(14)))
    .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
    .default_size(Vec2::new(720.0, 520.0))
    .collapsible(false)
    .open(&mut window_open)
    .show(ctx, |ui| {
        // Tab bar
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let tabs = [
                (0u8, t("İstasyon & Dil", "Station & UI")),
                (1u8, t("API Anahtarları", "API Keys")),
                (2u8, t("Bildirim & Webhook", "Notifications")),
                (3u8, t("LLM Sağlayıcı", "LLM Provider")),
                (4u8, t("Playbook Kuralları", "Playbook Rules")),
            ];
            for (tid, lbl) in tabs {
                if ghost_pill_btn(ui, None, lbl, mc.accent, draft.tab == tid, &mc).clicked() {
                    draft.tab = tid;
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let sec_lbl = if draft.show_secrets {
                    t("Gizle", "Mask")
                } else {
                    t("Göster", "Reveal")
                };
                if ghost_pill_btn(ui, None, sec_lbl, p.yellow, draft.show_secrets, &mc).clicked() {
                    draft.show_secrets = !draft.show_secrets;
                }
            });
        });

        ui.add_space(6.0);
        hairline(ui, mc.hairline);
        ui.add_space(8.0);

        ScrollArea::vertical()
            .id_salt("settings_modal_body_scroll")
            .max_height(370.0)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                match draft.tab {
                    0 => {
                        form_row_text(
                            ui,
                            t("Çağrı İşareti", "Callsign"),
                            &mut draft.callsign,
                            "ARGUS-STATION",
                            false,
                            &mc,
                        );
                        form_row_text(
                            ui,
                            t("İstasyon Adı", "Station Name"),
                            &mut draft.station_name,
                            "Istanbul Tactical OSINT Node",
                            false,
                            &mc,
                        );
                        form_row_text(
                            ui,
                            t("Varsayılan Enlem", "Default Lat"),
                            &mut draft.default_lat,
                            "41.0082",
                            false,
                            &mc,
                        );
                        form_row_text(
                            ui,
                            t("Varsayılan Boylam", "Default Lon"),
                            &mut draft.default_lon,
                            "28.9784",
                            false,
                            &mc,
                        );
                        ui.horizontal(|ui| {
                            ui.allocate_ui(Vec2::new(155.0, 22.0), |ui| {
                                ui.label(
                                    RichText::new(t("Oto IP Konum", "Auto IP Geo"))
                                        .size(11.5)
                                        .color(mc.fg_muted),
                                );
                            });
                            ui.checkbox(
                                &mut draft.auto_ip_location,
                                t("Açılışta IP'den konum algıla", "Detect station location via IP"),
                            );
                        });
                        ui.horizontal(|ui| {
                            ui.allocate_ui(Vec2::new(155.0, 22.0), |ui| {
                                ui.label(
                                    RichText::new(t("Arayüz Dili", "UI Language"))
                                        .size(11.5)
                                        .color(mc.fg_muted),
                                );
                            });
                            if ghost_pill_btn(
                                ui,
                                None,
                                "Türkçe (TR)",
                                mc.accent,
                                draft.ui_lang.eq_ignore_ascii_case("tr"),
                                &mc,
                            )
                            .clicked()
                            {
                                draft.ui_lang = "tr".to_string();
                            }
                            if ghost_pill_btn(
                                ui,
                                None,
                                "English (EN)",
                                mc.accent,
                                draft.ui_lang.eq_ignore_ascii_case("en"),
                                &mc,
                            )
                            .clicked()
                            {
                                draft.ui_lang = "en".to_string();
                            }
                        });
                    }
                    1 => {
                        ui.label(
                            RichText::new(t(
                                "Tüm anahtarlar isteğe bağlıdır; Sentinel v5 anahtarsız modda tam çalışır.",
                                "All keys are optional; Sentinel v5 runs full keyless feeds without keys.",
                            ))
                            .size(11.0)
                            .color(mc.fg_muted),
                        );
                        let masked = !draft.show_secrets;
                        form_row_text(ui, "Shodan API Key", &mut draft.shodan_key, "optional", masked, &mc);
                        form_row_text(ui, "AISStream API Key", &mut draft.aisstream_key, "optional", masked, &mc);
                        form_row_text(ui, "NASA FIRMS Key", &mut draft.nasa_firms_key, "optional", masked, &mc);
                        form_row_text(ui, "Gemini API Key", &mut draft.gemini_key, "optional", masked, &mc);
                        form_row_text(ui, "OpenWeather Key", &mut draft.openweather_key, "optional", masked, &mc);
                        form_row_text(ui, "FlightAware Key", &mut draft.flightaware_key, "optional", masked, &mc);
                        form_row_text(ui, "FRED Macro Key", &mut draft.fred_key, "optional", masked, &mc);
                        form_row_text(
                            ui,
                            "Local ADS-B URL",
                            &mut draft.local_adsb_url,
                            "http://127.0.0.1:8080/data/aircraft.json",
                            false,
                            &mc,
                        );
                    }
                    2 => {
                        let masked = !draft.show_secrets;
                        ui.horizontal(|ui| {
                            ui.allocate_ui(Vec2::new(155.0, 22.0), |ui| {
                                ui.label(
                                    RichText::new(t("Masaüstü Bildirimi", "Desktop Notify"))
                                        .size(11.5)
                                        .color(mc.fg_muted),
                                );
                            });
                            ui.checkbox(
                                &mut draft.desktop_enabled,
                                t("Kritik alarmlarda notify-send", "Enable desktop notify-send"),
                            );
                        });
                        form_row_text(
                            ui,
                            t("Bekleme Süresi (sn)", "Cooldown (secs)"),
                            &mut draft.cooldown_secs,
                            "300",
                            false,
                            &mc,
                        );
                        form_row_text(
                            ui,
                            "Webhook URL",
                            &mut draft.webhook_url,
                            "https://hooks.slack.com/... or generic POST",
                            false,
                            &mc,
                        );
                        form_row_text(
                            ui,
                            "Discord Webhook URL",
                            &mut draft.discord_webhook_url,
                            "https://discord.com/api/webhooks/...",
                            false,
                            &mc,
                        );
                        form_row_text(
                            ui,
                            "Telegram Bot Token",
                            &mut draft.telegram_bot_token,
                            "123456:ABC-...",
                            masked,
                            &mc,
                        );
                        form_row_text(
                            ui,
                            "Telegram Chat ID",
                            &mut draft.telegram_chat_id,
                            "-100...",
                            false,
                            &mc,
                        );

                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.add_space(163.0);
                            if ghost_pill_btn(
                                ui,
                                Some(Icon::Alert),
                                t("Test Gönder", "Send Test"),
                                p.green,
                                false,
                                &mc,
                            )
                            .clicked()
                            {
                                let hook = if !draft.webhook_url.trim().is_empty() {
                                    Some(draft.webhook_url.trim().to_string())
                                } else if !draft.discord_webhook_url.trim().is_empty() {
                                    Some(draft.discord_webhook_url.trim().to_string())
                                } else {
                                    None
                                };
                                let has_tg = !draft.telegram_bot_token.trim().is_empty()
                                    && !draft.telegram_chat_id.trim().is_empty();

                                if let Some(ref url) = hook {
                                    ctrl.spawn_test_webhook(st, Some(url.clone()));
                                }
                                if has_tg {
                                    let tok = draft.telegram_bot_token.trim().to_string();
                                    let cid = draft.telegram_chat_id.trim().to_string();
                                    let state_arc = std::sync::Arc::clone(&ctrl.state);
                                    tokio::spawn(async move {
                                        let api = format!(
                                            "https://api.telegram.org/bot{}/sendMessage",
                                            tok
                                        );
                                        let client = reqwest::Client::builder()
                                            .timeout(std::time::Duration::from_secs(8))
                                            .build()
                                            .unwrap_or_default();
                                        let payload = serde_json::json!({
                                            "chat_id": cid,
                                            "text": "ARGUS Sentinel v5 — Telegram test notification OK"
                                        });
                                        let ok = client
                                            .post(&api)
                                            .json(&payload)
                                            .send()
                                            .await
                                            .is_ok_and(|r| r.status().is_success());
                                        let mut lock = state_arc.write();
                                        lock.live_status = if ok {
                                            "Telegram test OK".to_string()
                                        } else {
                                            "Telegram test ERR".to_string()
                                        };
                                    });
                                }
                                draft.status_msg = if hook.is_some() || has_tg {
                                    Some((
                                        t(
                                            "Test bildirimi gönderildi.",
                                            "Test notification dispatched.",
                                        )
                                        .to_string(),
                                        true,
                                    ))
                                } else {
                                    Some((
                                        t(
                                            "Webhook, Discord veya Telegram bilgisi girin.",
                                            "Enter Webhook, Discord, or Telegram credentials.",
                                        )
                                        .to_string(),
                                        false,
                                    ))
                                };
                            }
                        });
                    }
                    3 => {
                        ui.horizontal(|ui| {
                            ui.allocate_ui(Vec2::new(155.0, 22.0), |ui| {
                                ui.label(
                                    RichText::new(t("Sağlayıcı", "Provider"))
                                        .size(11.5)
                                        .color(mc.fg_muted),
                                );
                            });
                            let providers = [
                                "ollama",
                                "gemini",
                                "openai",
                                "anthropic",
                                "openrouter",
                                "groq",
                                "deepseek",
                                "mistral",
                            ];
                            egui::ComboBox::from_id_salt("settings_llm_provider_combo")
                                .width(180.0)
                                .selected_text(
                                    RichText::new(&draft.llm_provider)
                                        .monospace()
                                        .color(mc.accent),
                                )
                                .show_ui(ui, |ui| {
                                    for prov in providers {
                                        if ui
                                            .selectable_label(
                                                draft.llm_provider.eq_ignore_ascii_case(prov),
                                                prov,
                                            )
                                            .clicked()
                                        {
                                            draft.llm_provider = prov.to_string();
                                            if prov == "ollama" && draft.llm_base_url.is_empty() {
                                                draft.llm_base_url =
                                                    "http://127.0.0.1:11434".to_string();
                                            } else if prov == "openai" && draft.llm_base_url.is_empty()
                                            {
                                                draft.llm_base_url =
                                                    "https://api.openai.com/v1".to_string();
                                            }
                                        }
                                    }
                                });
                        });
                        form_row_text(
                            ui,
                            t("Uç Nokta (Base URL)", "Endpoint URL"),
                            &mut draft.llm_base_url,
                            "http://127.0.0.1:11434",
                            false,
                            &mc,
                        );
                        form_row_text(
                            ui,
                            "Model",
                            &mut draft.llm_model,
                            "gemini-2.5-flash / llama3.2 / gpt-4o-mini",
                            false,
                            &mc,
                        );
                        form_row_text(
                            ui,
                            "LLM API Key",
                            &mut draft.llm_api_key,
                            "optional (not needed for local Ollama)",
                            !draft.show_secrets,
                            &mc,
                        );
                    }
                    _ => {
                        render_playbook_editor_body(ui, ctx, st, &mc, p);
                    }
                }
            });

        if draft.tab != 4 {
            ui.add_space(6.0);
            hairline(ui, mc.hairline);
            ui.add_space(6.0);

            if let Some((ref msg, ok)) = draft.status_msg {
                ui.label(
                    RichText::new(msg)
                        .size(11.0)
                        .color(if ok { p.green } else { p.red }),
                );
                ui.add_space(4.0);
            }

            ui.horizontal(|ui| {
                if ghost_pill_btn(
                    ui,
                    Some(Icon::Download),
                    t("Kaydet (config.toml)", "Save (config.toml)"),
                    p.green,
                    false,
                    &mc,
                )
                .clicked()
                {
                    match draft.apply_to_state(st) {
                        Ok(path) => {
                            let m = format!(
                                "{}: {}",
                                t("Kaydedildi", "Saved"),
                                path.display()
                            );
                            st.live_status = m.clone();
                            draft.status_msg = Some((m, true));
                        }
                        Err(e) => {
                            draft.status_msg = Some((e, false));
                        }
                    }
                }
                if ghost_pill_btn(
                    ui,
                    Some(Icon::Refresh),
                    t("Sıfırla", "Reload"),
                    mc.fg_muted,
                    false,
                    &mc,
                )
                .clicked()
                {
                    draft = SettingsDraft::from_state(st);
                }
            });
        }
    });

    ctx.data_mut(|d| d.insert_temp(draft_id, draft));

    if !window_open || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        ctx.data_mut(|d| d.insert_temp(open_id, false));
    }
}

#[derive(Clone)]
struct PlaybookDraft {
    name: String,
    enabled: bool,
    domain: String,
    military_only: bool,
    sanctioned_only: bool,
    max_alt_ft: String,
    near_lat: String,
    near_lon: String,
    radius_km: String,
    act_flash: bool,
    act_case: bool,
    act_webhook: bool,
    status_msg: Option<(String, bool)>,
}

impl Default for PlaybookDraft {
    fn default() -> Self {
        Self {
            name: String::new(),
            enabled: true,
            domain: "any".to_string(),
            military_only: false,
            sanctioned_only: false,
            max_alt_ft: String::new(),
            near_lat: String::new(),
            near_lon: String::new(),
            radius_km: String::new(),
            act_flash: true,
            act_case: true,
            act_webhook: false,
            status_msg: None,
        }
    }
}

impl PlaybookDraft {
    fn from_rule(r: &PlaybookRule) -> Self {
        Self {
            name: r.name.clone(),
            enabled: r.enabled,
            domain: r.domain.clone(),
            military_only: r.military_only,
            sanctioned_only: r.sanctioned_only,
            max_alt_ft: r.max_alt_ft.map(|v| format!("{:.0}", v)).unwrap_or_default(),
            near_lat: r.near_lat.map(|v| format!("{:.4}", v)).unwrap_or_default(),
            near_lon: r.near_lon.map(|v| format!("{:.4}", v)).unwrap_or_default(),
            radius_km: r.radius_km.map(|v| format!("{:.1}", v)).unwrap_or_default(),
            act_flash: r.actions.iter().any(|a| a == "flash_alert"),
            act_case: r.actions.iter().any(|a| a == "add_to_case"),
            act_webhook: r.actions.iter().any(|a| a == "webhook"),
            status_msg: None,
        }
    }

    fn to_rule(&self) -> Result<PlaybookRule, String> {
        let name = self.name.trim().to_string();
        if name.is_empty() {
            return Err(t("Kural adı boş olamaz", "Rule name cannot be empty").to_string());
        }
        let max_alt_ft = if self.max_alt_ft.trim().is_empty() {
            None
        } else {
            Some(
                self.max_alt_ft
                    .trim()
                    .parse::<f64>()
                    .map_err(|_| t("Geçersiz max_alt_ft", "Invalid max_alt_ft").to_string())?,
            )
        };
        let has_geo = !self.near_lat.trim().is_empty()
            || !self.near_lon.trim().is_empty()
            || !self.radius_km.trim().is_empty();
        let (near_lat, near_lon, radius_km) = if has_geo {
            let la = self
                .near_lat
                .trim()
                .parse::<f64>()
                .map_err(|_| t("Geçersiz geofence enlem", "Invalid geofence lat").to_string())?;
            let lo = self
                .near_lon
                .trim()
                .parse::<f64>()
                .map_err(|_| t("Geçersiz geofence boylam", "Invalid geofence lon").to_string())?;
            let rk = self
                .radius_km
                .trim()
                .parse::<f64>()
                .map_err(|_| t("Geçersiz yarıçap (km)", "Invalid radius (km)").to_string())?;
            (Some(la), Some(lo), Some(rk.max(0.5)))
        } else {
            (None, None, None)
        };
        let mut actions = Vec::new();
        if self.act_flash {
            actions.push("flash_alert".to_string());
        }
        if self.act_case {
            actions.push("add_to_case".to_string());
        }
        if self.act_webhook {
            actions.push("webhook".to_string());
        }
        Ok(PlaybookRule {
            name,
            enabled: self.enabled,
            domain: self.domain.clone(),
            military_only: self.military_only,
            sanctioned_only: self.sanctioned_only,
            max_alt_ft,
            near_lat,
            near_lon,
            radius_km,
            actions,
        })
    }
}

fn render_playbook_editor_modal(ctx: &egui::Context, st: &mut AppState, p: &GuiPalette) {
    let open_id = egui::Id::unique("modal_playbooks_open");
    let is_open = ctx.data(|d| d.get_temp::<bool>(open_id).unwrap_or(false));
    if !is_open {
        return;
    }

    let mc = ModalColors::from_state(st, p, 245);
    let mut window_open = true;

    Window::new(t(
        "CANLI PLAYBOOK & GEOFENCE KURAL DÜZENLEYİCİ",
        "LIVE PLAYBOOK & GEOFENCE RULE EDITOR",
    ))
    .id(egui::Id::unique("sentinel_playbook_editor_modal"))
    .frame(mc.frame(Margin::same(14)))
    .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
    .default_size(Vec2::new(720.0, 500.0))
    .collapsible(false)
    .open(&mut window_open)
    .show(ctx, |ui| {
        ScrollArea::vertical()
            .id_salt("playbook_modal_scroll")
            .max_height(430.0)
            .show(ui, |ui| {
                render_playbook_editor_body(ui, ctx, st, &mc, p);
            });
    });

    if !window_open || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        ctx.data_mut(|d| d.insert_temp(open_id, false));
    }
}

fn render_playbook_editor_body(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    st: &mut AppState,
    mc: &ModalColors,
    p: &GuiPalette,
) {
    let draft_id = egui::Id::unique("playbook_editor_draft");
    let mut draft = ctx
        .data(|d| d.get_temp::<PlaybookDraft>(draft_id))
        .unwrap_or_default();

    ui.label(
        RichText::new(format!(
            "{} ({})",
            t("MEVCUT KURALLAR", "ACTIVE RULES"),
            st.playbooks.len()
        ))
        .strong()
        .size(10.5)
        .color(mc.fg_muted),
    );
    ui.add_space(4.0);

    let mut toggle_idx: Option<usize> = None;
    let mut edit_rule: Option<PlaybookRule> = None;
    let mut delete_name: Option<String> = None;

    for (idx, pb) in st.playbooks.iter().enumerate() {
        egui::Frame::new()
            .fill(mc.surface)
            .stroke(Stroke::new(1.0, mc.hairline))
            .corner_radius(CornerRadius::same(5))
            .inner_margin(Margin::symmetric(8, 5))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let mut en = pb.enabled;
                    if ui.checkbox(&mut en, "").changed() {
                        toggle_idx = Some(idx);
                    }
                    inline_tag(ui, &pb.domain.to_uppercase(), mc.accent, mc.well_bg);
                    ui.label(
                        RichText::new(&pb.name)
                            .strong()
                            .size(11.5)
                            .color(if pb.enabled { mc.fg_bright } else { mc.fg_muted }),
                    );
                    if pb.military_only {
                        inline_tag(ui, "MIL", p.red, mc.well_bg);
                    }
                    if pb.sanctioned_only {
                        inline_tag(ui, "SANC", p.red, mc.well_bg);
                    }
                    if let Some(alt) = pb.max_alt_ft {
                        inline_tag(ui, &format!("<= {:.0}ft", alt), p.yellow, mc.well_bg);
                    }
                    if let (Some(la), Some(lo), Some(rk)) = (pb.near_lat, pb.near_lon, pb.radius_km)
                    {
                        inline_tag(
                            ui,
                            &format!("{:.1},{:.1} R:{:.0}km", la, lo, rk),
                            p.green,
                            mc.well_bg,
                        );
                    }
                    for act in &pb.actions {
                        inline_tag(ui, act, p.magenta, mc.well_bg);
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(RichText::new(t("Sil", "Del")).size(10.0).color(p.red))
                                    .fill(mc.well_bg)
                                    .stroke(Stroke::new(1.0, mc.hairline)),
                            )
                            .clicked()
                        {
                            delete_name = Some(pb.name.clone());
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(t("Düzenle", "Edit")).size(10.0).color(mc.accent),
                                )
                                .fill(mc.well_bg)
                                .stroke(Stroke::new(1.0, mc.hairline)),
                            )
                            .clicked()
                        {
                            edit_rule = Some(pb.clone());
                        }
                    });
                });
            });
        ui.add_space(3.0);
    }

    if let Some(idx) = toggle_idx {
        if let Some(pb) = st.playbooks.get_mut(idx) {
            pb.enabled = !pb.enabled;
        }
        let _ = save_playbooks(&st.playbooks);
    }
    if let Some(r) = edit_rule {
        draft = PlaybookDraft::from_rule(&r);
    }
    if let Some(ref name) = delete_name {
        if st.delete_playbook(name) {
            let _ = save_playbooks(&st.playbooks);
            draft.status_msg = Some((
                format!("{}: {}", t("Kural silindi", "Rule deleted"), name),
                true,
            ));
        }
    }

    ui.add_space(8.0);
    hairline(ui, mc.hairline);
    ui.add_space(6.0);

    ui.label(
        RichText::new(t("KURAL OLUŞTUR / DÜZENLE", "CREATE / EDIT RULE"))
            .strong()
            .size(10.5)
            .color(mc.fg_muted),
    );
    ui.add_space(4.0);

    form_row_text(
        ui,
        t("Kural Adı", "Rule Name"),
        &mut draft.name,
        t("Örn: Doğu Akdeniz Askeri İhlal", "e.g. EastMed Military Intrusion"),
        false,
        mc,
    );

    ui.horizontal(|ui| {
        ui.allocate_ui(Vec2::new(155.0, 22.0), |ui| {
            ui.label(RichText::new(t("Etki Alanı", "Domain")).size(11.5).color(mc.fg_muted));
        });
        for d_val in ["any", "air", "sea"] {
            if ghost_pill_btn(
                ui,
                None,
                &d_val.to_uppercase(),
                mc.accent,
                draft.domain == d_val,
                mc,
            )
            .clicked()
            {
                draft.domain = d_val.to_string();
            }
        }
        ui.checkbox(&mut draft.enabled, t("Aktif", "Enabled"));
        ui.checkbox(&mut draft.military_only, t("Sadece Askeri", "Mil Only"));
        ui.checkbox(&mut draft.sanctioned_only, t("Yaptırımlı", "Sanctioned"));
    });

    form_row_text(
        ui,
        t("Maks İrtifa (ft)", "Max Alt (ft)"),
        &mut draft.max_alt_ft,
        t("İsteğe bağlı örn: 12000", "Optional e.g. 12000"),
        false,
        mc,
    );

    ui.horizontal(|ui| {
        ui.allocate_ui(Vec2::new(155.0, 22.0), |ui| {
            ui.label(
                RichText::new(t("Geofence (Lat/Lon/km)", "Geofence (Lat/Lon/km)"))
                    .size(11.5)
                    .color(mc.fg_muted),
            );
        });
        for (buf, hint, w) in [
            (&mut draft.near_lat, "Lat", 82.0),
            (&mut draft.near_lon, "Lon", 82.0),
            (&mut draft.radius_km, "km", 64.0),
        ] {
            egui::Frame::new()
                .fill(mc.well_bg)
                .stroke(Stroke::new(1.0, mc.hairline))
                .corner_radius(CornerRadius::same(4))
                .inner_margin(Margin::symmetric(6, 4))
                .show(ui, |ui| {
                    ui.add(
                        TextEdit::singleline(buf)
                            .frame(egui::Frame::NONE)
                            .hint_text(hint)
                            .desired_width(w),
                    );
                });
        }
        if ghost_pill_btn(
            ui,
            Some(Icon::Target),
            t("Harita Merkezi", "Map Center"),
            mc.accent,
            false,
            mc,
        )
        .clicked()
        {
            draft.near_lat = format!("{:.4}", st.map_center_lat);
            draft.near_lon = format!("{:.4}", st.map_center_lon);
            if draft.radius_km.trim().is_empty() {
                draft.radius_km = "120".to_string();
            }
        }
    });

    ui.horizontal(|ui| {
        ui.allocate_ui(Vec2::new(155.0, 22.0), |ui| {
            ui.label(RichText::new(t("Aksiyonlar", "Actions")).size(11.5).color(mc.fg_muted));
        });
        ui.checkbox(&mut draft.act_flash, "flash_alert");
        ui.checkbox(&mut draft.act_case, "add_to_case");
        ui.checkbox(&mut draft.act_webhook, "webhook");
    });

    if let Some((ref msg, ok)) = draft.status_msg {
        ui.label(
            RichText::new(msg)
                .size(11.0)
                .color(if ok { p.green } else { p.red }),
        );
    }

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if ghost_pill_btn(
            ui,
            Some(Icon::Shield),
            t("Kuralı Kaydet / Güncelle", "Save / Upsert Rule"),
            p.green,
            false,
            mc,
        )
        .clicked()
        {
            match draft.to_rule() {
                Ok(rule) => {
                    let rname = rule.name.clone();
                    st.upsert_playbook(rule);
                    match save_playbooks(&st.playbooks) {
                        Ok(()) => {
                            let m = format!(
                                "{}: {}",
                                t("Playbook kaydedildi", "Playbook saved"),
                                rname
                            );
                            st.live_status = m.clone();
                            draft.status_msg = Some((m, true));
                        }
                        Err(e) => {
                            draft.status_msg = Some((e.to_string(), false));
                        }
                    }
                }
                Err(e) => {
                    draft.status_msg = Some((e, false));
                }
            }
        }
        if ghost_pill_btn(
            ui,
            None,
            t("Yeni Kural", "New Rule"),
            mc.fg_muted,
            false,
            mc,
        )
        .clicked()
        {
            draft = PlaybookDraft::default();
        }
    });

    ctx.data_mut(|d| d.insert_temp(draft_id, draft));
}
