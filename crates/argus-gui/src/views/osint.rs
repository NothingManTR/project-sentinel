use crate::icons::{draw_icon, icon_button, Icon};
use crate::theme::GuiPalette;
use crate::views::GuiLocalState;
use crate::widgets::sparkline::draw_bar_gauge;
use crate::widgets::{inline_stat, pane_toolbar};
use argus_core::cii::{CiiBand, CountryCii};
use argus_core::i18n::t;
use argus_core::state::AppState;
use argus_core::types::ActiveView;
use argus_runtime::ArgusController;
use eframe::egui::{self, Color32, Label, RichText, ScrollArea, Sense, Stroke, TextEdit, Vec2};
use egui_extras::{Column, TableBuilder};
use egui_plot::{Bar, BarChart, GridMark, Plot};

fn cii_color(score: u8, p: &GuiPalette) -> Color32 {
    if score >= 75 {
        p.red
    } else if score >= 50 {
        p.yellow
    } else if score >= 25 {
        p.cyan
    } else {
        p.green
    }
}

fn cii_tier_tag(band: CiiBand) -> &'static str {
    match band {
        CiiBand::Critical => "CRIT",
        CiiBand::High => "HIGH",
        CiiBand::Elevated => "ELEV",
        CiiBand::Stable => "NORM",
    }
}

fn editorial_divider(ui: &mut egui::Ui, p: &GuiPalette) {
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width().max(20.0), 1.0),
        Sense::hover(),
    );
    ui.painter().line_segment(
        [rect.left_center(), rect.right_center()],
        Stroke::new(
            1.0,
            Color32::from_rgba_unmultiplied(p.border_dim.r(), p.border_dim.g(), p.border_dim.b(), 120),
        ),
    );
}

fn muted_badge(ui: &mut egui::Ui, text: &str, fg: Color32, p: &GuiPalette) {
    let bg = Color32::from_rgba_unmultiplied(p.bg_surface.r(), p.bg_surface.g(), p.bg_surface.b(), 210);
    egui::Frame::new()
        .fill(bg)
        .corner_radius(3)
        .inner_margin(egui::Margin::symmetric(5, 1))
        .show(ui, |ui| {
            ui.label(RichText::new(text).monospace().size(10.0).color(fg));
        });
}

fn format_views(v: u64) -> String {
    if v >= 1_000_000 {
        format!("{:.1}M", v as f64 / 1_000_000.0)
    } else if v >= 1_000 {
        format!("{:.1}K", v as f64 / 1_000.0)
    } else {
        format!("{}", v)
    }
}

fn is_diplomatic_or_gov_flight(callsign: &str, cls: &str, branch: &str) -> bool {
    let cs = callsign.to_ascii_uppercase();
    let cl = cls.to_ascii_uppercase();
    let br = branch.to_ascii_uppercase();
    cs.starts_with("SAM")
        || cs.starts_with("AF1")
        || cs.starts_with("AF2")
        || cs.starts_with("EXEC")
        || cs.starts_with("SPAR")
        || cs.starts_with("VENUS")
        || cs.starts_with("COTAM")
        || cs.starts_with("GAF")
        || cs.starts_with("CTM")
        || cs.starts_with("IAM")
        || cs.starts_with("RRR")
        || cs.starts_with("ASCOT")
        || cs.starts_with("TUAF")
        || cs.starts_with("THK")
        || cs.starts_with("RCH")
        || cs.starts_with("RSD")
        || cs.starts_with("ASY")
        || cl.contains("GLEX")
        || cl.contains("GLF")
        || cl.contains("C32")
        || cl.contains("C40")
        || cl.contains("VC25")
        || cl.contains("B752")
        || cl.contains("A330")
        || cl.contains("IL96")
        || cl.contains("TU15")
        || br.contains("VIP")
        || br.contains("GOV")
}

fn is_tanker_or_isr(callsign: &str, cls: &str) -> bool {
    let cs = callsign.to_ascii_uppercase();
    let cl = cls.to_ascii_uppercase();
    cs.starts_with("FORTE")
        || cs.starts_with("JAKE")
        || cs.starts_with("HOMER")
        || cs.starts_with("NCHO")
        || cs.starts_with("LAGR")
        || cs.starts_with("HOBO")
        || cs.starts_with("BLUE")
        || cs.starts_with("GOLD")
        || cl.contains("KC135")
        || cl.contains("KC46")
        || cl.contains("KC10")
        || cl.contains("A332")
        || cl.contains("RQ4")
        || cl.contains("E3")
        || cl.contains("E8")
        || cl.contains("RC135")
        || cl.contains("P8")
}

pub fn render_telegram_news_pane(
    ui: &mut egui::Ui,
    st: &mut AppState,
    local: &mut GuiLocalState,
    p: &GuiPalette,
) {
    let avail_w = ui.available_width();
    let search_id = egui::Id::unique("v4_tg_news_search");
    let wire_filter_id = egui::Id::unique("v4_tg_news_wire_filter");
    let channel_filter_id = egui::Id::unique("v4_tg_channel_filter");
    let breaking_only_id = egui::Id::unique("v4_tg_breaking_only");

    let mut search = ui
        .ctx()
        .data_mut(|d| d.get_temp::<String>(search_id))
        .unwrap_or_default();
    let mut wire_filter = ui
        .ctx()
        .data_mut(|d| d.get_temp::<usize>(wire_filter_id))
        .unwrap_or(0);
    let mut channel_filter = ui
        .ctx()
        .data_mut(|d| d.get_temp::<String>(channel_filter_id))
        .unwrap_or_else(|| "ALL".to_string());
    let mut breaking_only = ui
        .ctx()
        .data_mut(|d| d.get_temp::<bool>(breaking_only_id))
        .unwrap_or(false);

    pane_toolbar(ui, p, |ui| {
        for (wf, lbl) in [
            (0usize, t("Tümü", "All")),
            (2, "Telegram (35+)"),
            (1, "Kriz RSS"),
            (3, "GDELT/ACLED"),
            (4, t("Yakınsama", "Conv")),
            (5, t("Piyasa", "Macro")),
        ] {
            if ui.selectable_label(wire_filter == wf, lbl).clicked() {
                wire_filter = wf;
                ui.ctx().data_mut(|d| d.insert_temp(wire_filter_id, wire_filter));
            }
        }

        ui.separator();

        let sw = if avail_w < 680.0 { 90.0 } else { 140.0 };
        let (srect, _) = ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
        draw_icon(ui.painter(), srect.center(), 11.5, Icon::Search, p.fg_muted);
        if ui
            .add(
                TextEdit::singleline(&mut search)
                    .hint_text(t("Kanal, bölge, kelime...", "Channel, region, text..."))
                    .desired_width(sw),
            )
            .changed()
        {
            ui.ctx().data_mut(|d| d.insert_temp(search_id, search.clone()));
        }
        if !search.is_empty()
            && ui
                .add(egui::Button::new(RichText::new("x").size(10.5).color(p.fg_muted)).frame(false))
                .clicked()
        {
            search.clear();
            ui.ctx().data_mut(|d| d.insert_temp(search_id, search.clone()));
        }

        if ui
            .selectable_label(
                breaking_only,
                RichText::new(t("Acil", "Breaking"))
                    .size(11.0)
                    .color(if breaking_only { p.red } else { p.fg_secondary }),
            )
            .clicked()
        {
            breaking_only = !breaking_only;
            ui.ctx()
                .data_mut(|d| d.insert_temp(breaking_only_id, breaking_only));
        }

        if avail_w >= 620.0 {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                inline_stat(
                    ui,
                    "TG",
                    &format!("{}", st.telegram_posts.len()),
                    p.cyan,
                    p,
                );
                inline_stat(
                    ui,
                    "RSS",
                    &format!("{}", st.news.len()),
                    p.yellow,
                    p,
                );
            });
        }
    });

    if wire_filter == 0 || wire_filter == 2 {
        render_telegram_channel_pills(ui, st, &mut channel_filter, p);
        ui.ctx()
            .data_mut(|d| d.insert_temp(channel_filter_id, channel_filter.clone()));
    }

    ui.add_space(3.0);
    let mut map_focus: Option<(f64, f64, f64)> = None;
    render_news_wire_inner(
        ui,
        st,
        &search,
        wire_filter,
        &channel_filter,
        breaking_only,
        p,
        &mut map_focus,
    );

    if let Some((lat, lon, zoom)) = map_focus {
        st.map_center_lat = lat;
        st.map_center_lon = lon;
        st.map_zoom = zoom;
        st.active_view = ActiveView::Geoint;
        local.request_harita_jump = true;
    }
}

pub fn render_cii_pane(
    ui: &mut egui::Ui,
    st: &mut AppState,
    local: &mut GuiLocalState,
    p: &GuiPalette,
) {
    let avail_w = ui.available_width();
    let search_id = egui::Id::unique("v4_cii_pane_search");
    let cii_filter_id = egui::Id::unique("v4_cii_pane_filter");
    let flt_filter_id = egui::Id::unique("v4_cii_pane_flt_filter");
    let sub_id = egui::Id::unique("v4_cii_pane_sub");

    let mut search = ui
        .ctx()
        .data_mut(|d| d.get_temp::<String>(search_id))
        .unwrap_or_default();
    let mut cii_filter = ui
        .ctx()
        .data_mut(|d| d.get_temp::<usize>(cii_filter_id))
        .unwrap_or(0);
    let mut flight_filter = ui
        .ctx()
        .data_mut(|d| d.get_temp::<usize>(flt_filter_id))
        .unwrap_or(0);
    let mut sub = ui
        .ctx()
        .data_mut(|d| d.get_temp::<usize>(sub_id))
        .unwrap_or(0);

    let mil_flight_cnt = st.air_targets.iter().filter(|a| a.is_military).count();

    pane_toolbar(ui, p, |ui| {
        if icon_button(ui, Icon::Globe, t("CII-32 Endeks", "CII-32 Index"), p.cyan, sub == 0)
            .clicked()
        {
            sub = 0;
            ui.ctx().data_mut(|d| d.insert_temp(sub_id, sub));
        }
        if icon_button(
            ui,
            Icon::Radar,
            t("Diplomatik / Askerî Uçuş", "Diplomatic / Mil Flights"),
            p.cyan,
            sub == 1,
        )
        .clicked()
        {
            sub = 1;
            ui.ctx().data_mut(|d| d.insert_temp(sub_id, sub));
        }
        ui.separator();

        let sw = if avail_w < 540.0 { 84.0 } else { 120.0 };
        let (srect, _) = ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
        draw_icon(ui.painter(), srect.center(), 11.5, Icon::Search, p.fg_muted);
        if ui
            .add(
                TextEdit::singleline(&mut search)
                    .hint_text(t("Ara...", "Filter..."))
                    .desired_width(sw),
            )
            .changed()
        {
            ui.ctx().data_mut(|d| d.insert_temp(search_id, search.clone()));
        }

        if sub == 0 {
            let lbl = match cii_filter {
                1 => t("Kritik/Yüksek", "Critical/High"),
                2 => t("Artmış", "Elevated"),
                3 => t("Normal", "Stable"),
                _ => t("Tüm Riskler", "All Tiers"),
            };
            egui::ComboBox::from_id_salt("v4_cii_pane_combo")
                .width(100.0)
                .selected_text(RichText::new(lbl).size(11.0).color(p.fg_primary))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut cii_filter, 0, t("Tüm Riskler", "All Tiers"));
                    ui.selectable_value(&mut cii_filter, 1, t("Kritik/Yüksek", "Critical/High"));
                    ui.selectable_value(&mut cii_filter, 2, t("Artmış", "Elevated"));
                    ui.selectable_value(&mut cii_filter, 3, t("Normal", "Stable"));
                });
            ui.ctx()
                .data_mut(|d| d.insert_temp(cii_filter_id, cii_filter));
        } else {
            let lbl = match flight_filter {
                1 => "VIP / Gov",
                2 => "Tanker / ISR",
                3 => "AAR & Airspace",
                _ => t("Tüm Askerî/Dip", "All Gov/Mil"),
            };
            egui::ComboBox::from_id_salt("v4_flt_pane_combo")
                .width(108.0)
                .selected_text(RichText::new(lbl).size(11.0).color(p.fg_primary))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut flight_filter, 0, t("Tüm Askerî/Dip", "All Gov/Mil"));
                    ui.selectable_value(&mut flight_filter, 1, "VIP / Gov");
                    ui.selectable_value(&mut flight_filter, 2, "Tanker / ISR");
                    ui.selectable_value(&mut flight_filter, 3, "AAR & Airspace");
                });
            ui.ctx()
                .data_mut(|d| d.insert_temp(flt_filter_id, flight_filter));
        }

        if avail_w >= 620.0 {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if sub == 0 {
                    inline_stat(ui, "CII", &format!("{}", st.cii_rankings.len()), p.cyan, p);
                } else {
                    inline_stat(ui, "MIL", &format!("{}", mil_flight_cnt), p.cyan, p);
                }
            });
        }
    });

    ui.add_space(3.0);
    let mut map_focus: Option<(f64, f64, f64)> = None;
    let mut select_air_id: Option<String> = None;
    if sub == 0 {
        render_cii_index(ui, st, &search, cii_filter, p, &mut map_focus);
    } else {
        render_diplomatic_flights(
            ui,
            st,
            &search,
            flight_filter,
            p,
            &mut map_focus,
            &mut select_air_id,
        );
    }

    if let Some(id) = select_air_id {
        st.selected_target_id = Some(id);
        st.selected_domain = 0;
        ArgusController::focus_selected_on_map(st);
        local.request_harita_jump = true;
    } else if let Some((lat, lon, zoom)) = map_focus {
        st.map_center_lat = lat;
        st.map_center_lon = lon;
        st.map_zoom = zoom;
        st.active_view = ActiveView::Geoint;
        local.request_harita_jump = true;
    }
}

fn render_telegram_channel_pills(
    ui: &mut egui::Ui,
    st: &AppState,
    channel_filter: &mut String,
    p: &GuiPalette,
) {
    let mut counts: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for post in st.telegram_posts.iter() {
        let ch = post.channel.trim();
        if !ch.is_empty() {
            *counts.entry(ch.to_string()).or_insert(0) += 1;
        }
    }
    let mut ranked: Vec<(String, usize)> = counts.into_iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let bar_bg = Color32::from_rgba_unmultiplied(p.bg_panel.r(), p.bg_panel.g(), p.bg_panel.b(), 205);
    egui::Frame::new()
        .fill(bar_bg)
        .inner_margin(egui::Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
                muted_badge(
                    ui,
                    &format!(
                        "{}: {}",
                        t("TG Kanal", "TG Channels"),
                        ranked.len().max(36)
                    ),
                    p.yellow,
                    p,
                );

                let all_active = channel_filter == "ALL";
                let all_btn = egui::Button::new(
                    RichText::new(format!("{} ({})", t("Tümü", "All"), st.telegram_posts.len()))
                        .size(10.5)
                        .strong()
                        .color(if all_active { p.cyan } else { p.fg_secondary }),
                )
                .fill(if all_active {
                    Color32::from_rgba_unmultiplied(p.cyan.r(), p.cyan.g(), p.cyan.b(), 34)
                } else {
                    p.bg_surface
                })
                .stroke(Stroke::new(
                    1.0,
                    if all_active { p.cyan } else { p.border_dim },
                ))
                .corner_radius(egui::CornerRadius::same(10));
                if ui.add(all_btn).clicked() {
                    *channel_filter = "ALL".to_string();
                }

                for (ch, cnt) in ranked.iter().take(14) {
                    let is_act = channel_filter == ch;
                    let btn = egui::Button::new(
                        RichText::new(format!("@{} ({})", ch, cnt))
                            .monospace()
                            .size(10.0)
                            .color(if is_act { p.cyan } else { p.fg_secondary }),
                    )
                    .fill(if is_act {
                        Color32::from_rgba_unmultiplied(p.cyan.r(), p.cyan.g(), p.cyan.b(), 34)
                    } else {
                        p.bg_surface
                    })
                    .stroke(Stroke::new(
                        1.0,
                        if is_act { p.cyan } else { p.border_dim },
                    ))
                    .corner_radius(egui::CornerRadius::same(10));
                    if ui.add(btn).clicked() {
                        *channel_filter = if is_act {
                            "ALL".to_string()
                        } else {
                            ch.clone()
                        };
                    }
                }
            });
        });
}

pub fn render_osint_view(
    ui: &mut egui::Ui,
    st: &mut AppState,
    local: &mut GuiLocalState,
    p: &GuiPalette,
) {
    let avail_w = ui.available_width();
    if local.osint_sub_tab > 2 {
        local.osint_sub_tab = 0;
    }

    let search_id = egui::Id::unique("v3_osint_search");
    let cii_filter_id = egui::Id::unique("v3_osint_cii_filter");
    let wire_filter_id = egui::Id::unique("v3_osint_wire_filter");
    let flight_filter_id = egui::Id::unique("v3_osint_flight_filter");
    let tg_channel_id = egui::Id::unique("v4_osint_tg_channel");

    let mut search = ui
        .ctx()
        .data_mut(|d| d.get_temp::<String>(search_id))
        .unwrap_or_default();
    let mut cii_filter = ui
        .ctx()
        .data_mut(|d| d.get_temp::<usize>(cii_filter_id))
        .unwrap_or(0);
    let mut wire_filter = ui
        .ctx()
        .data_mut(|d| d.get_temp::<usize>(wire_filter_id))
        .unwrap_or(0);
    let mut flight_filter = ui
        .ctx()
        .data_mut(|d| d.get_temp::<usize>(flight_filter_id))
        .unwrap_or(0);
    let mut tg_channel = ui
        .ctx()
        .data_mut(|d| d.get_temp::<String>(tg_channel_id))
        .unwrap_or_else(|| "ALL".to_string());

    let mil_flight_cnt = st.air_targets.iter().filter(|a| a.is_military).count();

    // Single 28px toolbar
    pane_toolbar(ui, p, |ui| {
        if icon_button(
            ui,
            Icon::Globe,
            t("CII-32", "CII-32 Index"),
            p.cyan,
            local.osint_sub_tab == 0,
        )
        .clicked()
        {
            local.osint_sub_tab = 0;
        }
        if icon_button(
            ui,
            Icon::Osint,
            t("Haber Akışı", "News Wire"),
            p.cyan,
            local.osint_sub_tab == 1,
        )
        .clicked()
        {
            local.osint_sub_tab = 1;
        }
        if icon_button(
            ui,
            Icon::Radar,
            if avail_w < 540.0 {
                t("Dip/Uçuş", "Dip/Flt")
            } else {
                t("Diplomatik/Uçuş", "Diplomatic/Flight")
            },
            p.cyan,
            local.osint_sub_tab == 2,
        )
        .clicked()
        {
            local.osint_sub_tab = 2;
        }

        ui.separator();

        let sw = if avail_w < 540.0 { 78.0 } else { 108.0 };
        let (srect, _) = ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
        draw_icon(ui.painter(), srect.center(), 11.5, Icon::Search, p.fg_muted);
        if ui
            .add(
                TextEdit::singleline(&mut search)
                    .hint_text(t("Ara...", "Filter..."))
                    .desired_width(sw),
            )
            .changed()
        {
            ui.ctx()
                .data_mut(|d| d.insert_temp(search_id, search.clone()));
        }
        if !search.is_empty()
            && ui
                .add(egui::Button::new(RichText::new("x").size(10.5).color(p.fg_muted)).frame(false))
                .clicked()
        {
            search.clear();
            ui.ctx().data_mut(|d| d.insert_temp(search_id, search.clone()));
        }

        match local.osint_sub_tab {
            0 => {
                let lbl = match cii_filter {
                    1 => t("Kritik/Yüksek", "Critical/High"),
                    2 => t("Artmış", "Elevated"),
                    3 => t("Normal", "Stable"),
                    _ => t("Tüm Riskler", "All Tiers"),
                };
                egui::ComboBox::from_id_salt("v3_osint_cii_combo")
                    .width(96.0)
                    .selected_text(RichText::new(lbl).size(11.0).color(p.fg_primary))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut cii_filter, 0, t("Tüm Riskler", "All Tiers"));
                        ui.selectable_value(
                            &mut cii_filter,
                            1,
                            t("Kritik/Yüksek", "Critical/High"),
                        );
                        ui.selectable_value(&mut cii_filter, 2, t("Artmış", "Elevated"));
                        ui.selectable_value(&mut cii_filter, 3, t("Normal", "Stable"));
                    });
                ui.ctx()
                    .data_mut(|d| d.insert_temp(cii_filter_id, cii_filter));
            }
            1 => {
                let lbl = match wire_filter {
                    1 => "Crisis RSS",
                    2 => "Telegram",
                    3 => "GDELT/ACLED",
                    4 => t("Yakınsama", "Convergence"),
                    5 => t("Piyasa/Makro", "Markets/Macro"),
                    _ => t("Tüm Akış", "All Wires"),
                };
                egui::ComboBox::from_id_salt("v3_osint_wire_combo")
                    .width(102.0)
                    .selected_text(RichText::new(lbl).size(11.0).color(p.fg_primary))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut wire_filter, 0, t("Tüm Akış", "All Wires"));
                        ui.selectable_value(&mut wire_filter, 1, "Crisis RSS");
                        ui.selectable_value(&mut wire_filter, 2, "Telegram");
                        ui.selectable_value(&mut wire_filter, 3, "GDELT/ACLED");
                        ui.selectable_value(&mut wire_filter, 4, t("Yakınsama", "Convergence"));
                        ui.selectable_value(&mut wire_filter, 5, t("Piyasa/Makro", "Markets/Macro"));
                    });
                ui.ctx()
                    .data_mut(|d| d.insert_temp(wire_filter_id, wire_filter));
            }
            _ => {
                let lbl = match flight_filter {
                    1 => "VIP / Gov",
                    2 => "Tanker / ISR",
                    3 => "AAR & Airspace",
                    _ => t("Tüm Askerî/Dip", "All Gov/Mil"),
                };
                egui::ComboBox::from_id_salt("v3_osint_flt_combo")
                    .width(104.0)
                    .selected_text(RichText::new(lbl).size(11.0).color(p.fg_primary))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut flight_filter,
                            0,
                            t("Tüm Askerî/Dip", "All Gov/Mil"),
                        );
                        ui.selectable_value(&mut flight_filter, 1, "VIP / Gov");
                        ui.selectable_value(&mut flight_filter, 2, "Tanker / ISR");
                        ui.selectable_value(&mut flight_filter, 3, "AAR & Airspace");
                    });
                ui.ctx()
                    .data_mut(|d| d.insert_temp(flight_filter_id, flight_filter));
            }
        }

        if avail_w >= 620.0 {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| match local.osint_sub_tab {
                0 => inline_stat(ui, "CII", &format!("{}", st.cii_rankings.len()), p.cyan, p),
                1 => inline_stat(
                    ui,
                    "WIRE",
                    &format!("{}", st.news.len() + st.telegram_posts.len() + st.acled_events.len()),
                    p.yellow,
                    p,
                ),
                _ => inline_stat(ui, "MIL", &format!("{}", mil_flight_cnt), p.cyan, p),
            });
        }
    });

    ui.add_space(3.0);

    let mut map_focus: Option<(f64, f64, f64)> = None;
    let mut select_air_id: Option<String> = None;

    match local.osint_sub_tab {
        0 => render_cii_index(ui, st, &search, cii_filter, p, &mut map_focus),
        1 => {
            if wire_filter == 0 || wire_filter == 2 {
                render_telegram_channel_pills(ui, st, &mut tg_channel, p);
                ui.ctx()
                    .data_mut(|d| d.insert_temp(tg_channel_id, tg_channel.clone()));
            }
            render_news_wire_inner(
                ui,
                st,
                &search,
                wire_filter,
                &tg_channel,
                false,
                p,
                &mut map_focus,
            );
        }
        _ => render_diplomatic_flights(
            ui,
            st,
            &search,
            flight_filter,
            p,
            &mut map_focus,
            &mut select_air_id,
        ),
    }

    if let Some(id) = select_air_id {
        st.selected_target_id = Some(id);
        st.selected_domain = 0;
        ArgusController::focus_selected_on_map(st);
        local.request_harita_jump = true;
    } else if let Some((lat, lon, zoom)) = map_focus {
        st.map_center_lat = lat;
        st.map_center_lon = lon;
        st.map_zoom = zoom;
        st.active_view = ActiveView::Geoint;
        local.request_harita_jump = true;
    }
}

fn render_cii_index(
    ui: &mut egui::Ui,
    st: &AppState,
    search: &str,
    tier_filter: usize,
    p: &GuiPalette,
    map_focus: &mut Option<(f64, f64, f64)>,
) {
    if st.cii_rankings.is_empty() {
        ui.centered_and_justified(|ui| {
            ui.label(
                RichText::new(t(
                    "CII-32 ülke istikrarsızlık verileri hesaplanıyor...",
                    "Computing CII-32 country instability rankings...",
                ))
                .size(12.5)
                .color(p.fg_muted),
            );
        });
        return;
    }

    let sel_id = egui::Id::unique("v3_cii_selected_iso");
    let sort_col_id = egui::Id::unique("v3_cii_sort_col");
    let sort_asc_id = egui::Id::unique("v3_cii_sort_asc");
    let narrow_chart_id = egui::Id::unique("v3_cii_narrow_chart_open");

    let mut selected_iso = ui.ctx().data_mut(|d| d.get_temp::<String>(sel_id));
    if selected_iso
        .as_ref()
        .is_none_or(|iso| !st.cii_rankings.iter().any(|c| &c.iso2 == iso))
    {
        selected_iso = st.cii_rankings.first().map(|c| c.iso2.clone());
        if let Some(ref iso) = selected_iso {
            ui.ctx().data_mut(|d| d.insert_temp(sel_id, iso.clone()));
        }
    }

    let mut sort_col = ui
        .ctx()
        .data_mut(|d| d.get_temp::<usize>(sort_col_id))
        .unwrap_or(0); // 0=Score, 1=Country, 2=Delta
    let mut sort_asc = ui
        .ctx()
        .data_mut(|d| d.get_temp::<bool>(sort_asc_id))
        .unwrap_or(false);

    let q = search.trim().to_lowercase();
    let mut rows: Vec<&CountryCii> = st
        .cii_rankings
        .iter()
        .filter(|c| {
            let tier_ok = match tier_filter {
                1 => matches!(c.band, CiiBand::Critical | CiiBand::High),
                2 => matches!(c.band, CiiBand::Elevated),
                3 => matches!(c.band, CiiBand::Stable),
                _ => true,
            };
            if !tier_ok {
                return false;
            }
            if q.is_empty() {
                true
            } else {
                c.name.to_lowercase().contains(&q)
                    || c.iso2.to_lowercase().contains(&q)
                    || c.driver_summary.to_lowercase().contains(&q)
            }
        })
        .collect();

    rows.sort_by(|a, b| {
        let ord = match sort_col {
            1 => a.name.cmp(&b.name),
            2 => a.delta.cmp(&b.delta),
            _ => a.score.cmp(&b.score),
        };
        if sort_asc { ord } else { ord.reverse() }
    });

    let avail_w = ui.available_width();
    let avail_h = ui.available_height().max(220.0);

    let draw_top10_plot = |ui: &mut egui::Ui, height: f32| {
        let top10: Vec<&CountryCii> = st.cii_rankings.iter().take(10).collect();
        let n = top10.len();
        let isos: Vec<String> = top10.iter().map(|c| c.iso2.clone()).collect();

        let conflict_bars: Vec<Bar> = top10
            .iter()
            .enumerate()
            .map(|(i, c)| Bar::new(i as f64, c.conflict_pts as f64).name(&c.name).width(0.56))
            .collect();
        let mil_bars: Vec<Bar> = top10
            .iter()
            .enumerate()
            .map(|(i, c)| Bar::new(i as f64, c.military_pts as f64).name(&c.name).width(0.56))
            .collect();
        let cyber_bars: Vec<Bar> = top10
            .iter()
            .enumerate()
            .map(|(i, c)| Bar::new(i as f64, c.cyber_cens_pts as f64).name(&c.name).width(0.56))
            .collect();
        let gnss_bars: Vec<Bar> = top10
            .iter()
            .enumerate()
            .map(|(i, c)| Bar::new(i as f64, c.gnss_thermal_pts as f64).name(&c.name).width(0.56))
            .collect();
        let news_bars: Vec<Bar> = top10
            .iter()
            .enumerate()
            .map(|(i, c)| Bar::new(i as f64, c.news_pts as f64).name(&c.name).width(0.56))
            .collect();

        let c_chart = BarChart::new(t("Çatışma", "Conflict"), conflict_bars)
            .color(p.red)
            .width(0.56);
        let m_chart = BarChart::new(t("Askerî", "Military"), mil_bars)
            .color(p.yellow)
            .width(0.56)
            .stack_on(&[&c_chart]);
        let cy_chart = BarChart::new(t("Siber", "Cyber"), cyber_bars)
            .color(p.magenta)
            .width(0.56)
            .stack_on(&[&c_chart, &m_chart]);
        let g_chart = BarChart::new("GNSS/Thm", gnss_bars)
            .color(p.cyan)
            .width(0.56)
            .stack_on(&[&c_chart, &m_chart, &cy_chart]);
        let n_chart = BarChart::new(t("Haber", "News"), news_bars)
            .color(p.green)
            .width(0.56)
            .stack_on(&[&c_chart, &m_chart, &cy_chart, &g_chart]);

        Plot::new("v3_cii_top10_plot")
            .height(height)
            .allow_zoom(false)
            .allow_drag(false)
            .allow_scroll(false)
            .allow_boxed_zoom(false)
            .include_x(-0.6)
            .include_x((n as f64) - 0.4)
            .include_y(0.0)
            .include_y(100.0)
            .y_axis_min_width(28.0)
            .x_grid_spacer(move |_| {
                (0..n)
                    .map(|i| GridMark {
                        value: i as f64,
                        step_size: 1.0,
                    })
                    .collect()
            })
            .x_axis_formatter(move |mark, _| {
                let idx = mark.value.round() as isize;
                if (mark.value - idx as f64).abs() < 0.05 && idx >= 0 && (idx as usize) < isos.len() {
                    isos[idx as usize].clone()
                } else {
                    String::new()
                }
            })
            .show(ui, |plot_ui| {
                plot_ui.bar_chart(c_chart);
                plot_ui.bar_chart(m_chart);
                plot_ui.bar_chart(cy_chart);
                plot_ui.bar_chart(g_chart);
                plot_ui.bar_chart(n_chart);
            });
    };

    let draw_cii_table = |ui: &mut egui::Ui,
                          rows: &[&CountryCii],
                          selected_iso: &mut Option<String>,
                          sort_col: &mut usize,
                          sort_asc: &mut bool| {
        let mut clicked_iso: Option<String> = None;
        TableBuilder::new(ui)
            .striped(true)
            .resizable(true)
            .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
            .column(Column::initial(38.0).at_least(32.0))  // ISO
            .column(Column::initial(118.0).at_least(86.0)) // Country
            .column(Column::initial(112.0).at_least(88.0)) // Score bar + val
            .column(Column::remainder().at_least(48.0))    // Risk tier
            .header(22.0, |mut header| {
                header.col(|ui| {
                    ui.label(RichText::new("ISO").strong().size(11.0).color(p.fg_muted));
                });
                header.col(|ui| {
                    let lbl = if *sort_col == 1 {
                        if *sort_asc { "COUNTRY ^" } else { "COUNTRY v" }
                    } else {
                        t("ÜLKE", "COUNTRY")
                    };
                    if ui
                        .add(
                            Label::new(RichText::new(lbl).strong().size(11.0).color(p.fg_muted))
                                .sense(Sense::click()),
                        )
                        .clicked()
                    {
                        if *sort_col == 1 {
                            *sort_asc = !*sort_asc;
                        } else {
                            *sort_col = 1;
                            *sort_asc = true;
                        }
                    }
                });
                header.col(|ui| {
                    let lbl = if *sort_col == 0 {
                        if *sort_asc { "SCORE ^" } else { "SCORE v" }
                    } else {
                        t("SKOR", "SCORE")
                    };
                    if ui
                        .add(
                            Label::new(RichText::new(lbl).strong().size(11.0).color(p.fg_muted))
                                .sense(Sense::click()),
                        )
                        .clicked()
                    {
                        if *sort_col == 0 {
                            *sort_asc = !*sort_asc;
                        } else {
                            *sort_col = 0;
                            *sort_asc = false;
                        }
                    }
                });
                header.col(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let lbl = if *sort_col == 2 {
                            if *sort_asc { "TIER/D ^" } else { "TIER/D v" }
                        } else {
                            t("SEVİYE", "TIER")
                        };
                        if ui
                            .add(
                                Label::new(RichText::new(lbl).strong().size(11.0).color(p.fg_muted))
                                    .sense(Sense::click()),
                            )
                            .clicked()
                        {
                            if *sort_col == 2 {
                                *sort_asc = !*sort_asc;
                            } else {
                                *sort_col = 2;
                                *sort_asc = false;
                            }
                        }
                    });
                });
            })
            .body(|body| {
                body.rows(22.0, rows.len(), |mut row| {
                    let c = rows[row.index()];
                    let col = cii_color(c.score, p);
                    let is_sel = selected_iso.as_deref() == Some(c.iso2.as_str());
                    row.set_selected(is_sel);

                    row.col(|ui| {
                        let (drect, _) = ui.allocate_exact_size(Vec2::new(8.0, 14.0), Sense::hover());
                        ui.painter().circle_filled(drect.center(), 3.0, col);
                        if ui
                            .add(
                                Label::new(
                                    RichText::new(&c.iso2)
                                        .monospace()
                                        .size(11.0)
                                        .color(p.fg_muted),
                                )
                                .sense(Sense::click()),
                            )
                            .clicked()
                        {
                            clicked_iso = Some(c.iso2.clone());
                        }
                    });
                    row.col(|ui| {
                        let lbl = ui.add(
                            Label::new(
                                RichText::new(&c.name)
                                    .size(11.5)
                                    .strong()
                                    .color(if is_sel { p.yellow } else { p.fg_primary }),
                            )
                            .sense(Sense::click())
                            .truncate(),
                        );
                        if lbl.clicked() {
                            clicked_iso = Some(c.iso2.clone());
                        }
                    });
                    row.col(|ui| {
                        draw_bar_gauge(
                            ui,
                            c.score as f32 / 100.0,
                            Vec2::new(56.0, 6.0),
                            col,
                            p.bg_primary,
                            p.border_dim,
                        );
                        ui.label(
                            RichText::new(format!("{:>3}", c.score))
                                .monospace()
                                .strong()
                                .size(11.5)
                                .color(col),
                        );
                        if c.delta != 0 {
                            let d_col = if c.delta > 0 { p.red } else { p.green };
                            ui.label(
                                RichText::new(format!("{:+}", c.delta))
                                    .monospace()
                                    .size(10.0)
                                    .color(d_col),
                            );
                        }
                    });
                    row.col(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(cii_tier_tag(c.band))
                                    .monospace()
                                    .size(10.5)
                                    .color(col),
                            );
                        });
                    });
                });
            });

        if let Some(iso) = clicked_iso {
            *selected_iso = Some(iso);
        }
    };

    if avail_w >= 620.0 {
        let left_w = ((avail_w - 8.0) * 0.5).floor();
        let right_w = (avail_w - left_w - 8.0).max(200.0);

        ui.horizontal_top(|ui| {
            // Left 50%: Top-10 CII Bar Breakdown + selected country breakdown
            ui.allocate_ui_with_layout(
                Vec2::new(left_w, avail_h),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_max_width(left_w);
                    let plot_h = (avail_h - 54.0).clamp(100.0, 250.0);
                    draw_top10_plot(ui, plot_h);
                    if let Some(c) = selected_iso
                        .as_deref()
                        .and_then(|iso| st.cii_rankings.iter().find(|x| x.iso2 == iso))
                        .or_else(|| st.cii_rankings.first())
                    {
                        let col = cii_color(c.score, p);
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new(format!("{} ({})", c.name, c.iso2))
                                    .strong()
                                    .size(12.0)
                                    .color(col),
                            );
                            inline_stat(ui, "CNF", &format!("{}/28", c.conflict_pts), p.red, p);
                            inline_stat(ui, "MIL", &format!("{}/20", c.military_pts), p.yellow, p);
                            inline_stat(ui, "CYB", &format!("{}/18", c.cyber_cens_pts), p.magenta, p);
                            inline_stat(ui, "GNS", &format!("{}/22", c.gnss_thermal_pts), p.cyan, p);
                            if icon_button(ui, Icon::Target, "", p.cyan, false)
                                .on_hover_text(t("Haritada Odakla", "Focus Map"))
                                .clicked()
                            {
                                *map_focus = Some((c.lat, c.lon, 5.0));
                            }
                        });
                    }
                },
            );

            ui.add_space(4.0);

            // Right 50%: Sortable 32-nation score table
            ui.allocate_ui_with_layout(
                Vec2::new(right_w, avail_h),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_max_width(right_w);
                    draw_cii_table(
                        ui,
                        &rows,
                        &mut selected_iso,
                        &mut sort_col,
                        &mut sort_asc,
                    );
                },
            );
        });
    } else {
        // Narrow pane (< 620px): Collapsible Top-10 bar + full-width table
        let mut chart_open = ui
            .ctx()
            .data_mut(|d| d.get_temp::<bool>(narrow_chart_id))
            .unwrap_or(false);
        ui.horizontal(|ui| {
            if icon_button(
                ui,
                Icon::Spectrum,
                t("İlk 10 CII Grafiği", "Top-10 CII Chart"),
                p.cyan,
                chart_open,
            )
            .clicked()
            {
                chart_open = !chart_open;
                ui.ctx()
                    .data_mut(|d| d.insert_temp(narrow_chart_id, chart_open));
            }
        });
        if chart_open {
            draw_top10_plot(ui, 110.0);
        }
        draw_cii_table(
            ui,
            &rows,
            &mut selected_iso,
            &mut sort_col,
            &mut sort_asc,
        );
    }

    if let Some(iso) = selected_iso {
        ui.ctx().data_mut(|d| d.insert_temp(sel_id, iso));
    }
    ui.ctx().data_mut(|d| {
        d.insert_temp(sort_col_id, sort_col);
        d.insert_temp(sort_asc_id, sort_asc);
    });
}

#[allow(clippy::too_many_arguments)]
fn render_news_wire_inner(
    ui: &mut egui::Ui,
    st: &AppState,
    search: &str,
    wire_filter: usize,
    tg_channel: &str,
    breaking_only: bool,
    p: &GuiPalette,
    map_focus: &mut Option<(f64, f64, f64)>,
) {
    let q = search.trim().to_lowercase();

    ScrollArea::vertical()
        .id_salt("v3_osint_wire_scroll")
        .show(ui, |ui| {
            let mut rendered_any = false;

            // 1. Live Telegram OSINT (35+ Channels)
            if wire_filter == 0 || wire_filter == 2 {
                for post in st.telegram_posts.iter().rev() {
                    if breaking_only && !post.is_breaking {
                        continue;
                    }
                    if tg_channel != "ALL" && !post.channel.eq_ignore_ascii_case(tg_channel) {
                        continue;
                    }
                    if !q.is_empty()
                        && !post.headline.to_lowercase().contains(&q)
                        && !post.text.to_lowercase().contains(&q)
                        && !post.channel.to_lowercase().contains(&q)
                        && !post
                            .location_name
                            .as_deref()
                            .unwrap_or("")
                            .to_lowercase()
                            .contains(&q)
                    {
                        continue;
                    }
                    rendered_any = true;
                    let dot_col = if post.is_breaking { p.red } else { p.cyan };
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        let (drect, _) = ui.allocate_exact_size(Vec2::new(8.0, 14.0), Sense::hover());
                        ui.painter().circle_filled(drect.center(), 3.0, dot_col);
                        ui.label(
                            RichText::new(&post.published_at)
                                .monospace()
                                .size(10.5)
                                .color(p.fg_muted),
                        );
                        muted_badge(
                            ui,
                            if post.is_breaking {
                                t("ACİL", "BREAKING")
                            } else {
                                "OSINT"
                            },
                            dot_col,
                            p,
                        );
                        muted_badge(ui, &format!("@{}", post.channel), p.cyan, p);

                        if post.location_name.is_some() || post.country_code.is_some() {
                            let loc_txt = match (&post.location_name, &post.country_code) {
                                (Some(n), Some(cc)) => format!("{} ({})", n, cc),
                                (Some(n), None) => n.clone(),
                                (None, Some(cc)) => cc.clone(),
                                _ => String::new(),
                            };
                            if !loc_txt.is_empty() {
                                muted_badge(ui, &loc_txt, p.green, p);
                            }
                        }
                        if let Some(v) = post.views {
                            ui.label(
                                RichText::new(format!("{} views", format_views(v)))
                                    .monospace()
                                    .size(10.0)
                                    .color(p.fg_muted),
                            );
                        }
                        if let (Some(lat), Some(lon)) = (post.lat, post.lon) {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if icon_button(
                                    ui,
                                    Icon::Target,
                                    t("Haritada Merkezle", "Center Map"),
                                    p.cyan,
                                    false,
                                )
                                .clicked()
                                {
                                    *map_focus = Some((lat, lon, 7.0));
                                }
                            });
                        }
                    });
                    let headline = if !post.headline.is_empty() {
                        &post.headline
                    } else {
                        &post.text
                    };
                    if post.url.is_empty() {
                        ui.label(RichText::new(headline).size(13.0).color(p.fg_primary));
                    } else {
                        ui.hyperlink_to(
                            RichText::new(headline).size(13.0).color(p.fg_primary),
                            &post.url,
                        );
                    }
                    if !post.headline.is_empty() && !post.text.is_empty() && post.text != post.headline {
                        let snippet: String = post.text.chars().take(260).collect();
                        ui.label(RichText::new(snippet).size(11.5).color(p.fg_secondary));
                    }
                    ui.add_space(4.0);
                    editorial_divider(ui, p);
                }
            }

            // 2. Crisis RSS
            if wire_filter == 0 || wire_filter == 1 {
                for n in st.news.iter() {
                    if breaking_only
                        && !matches!(
                            n.severity,
                            argus_core::types::ThreatSeverity::Critical
                                | argus_core::types::ThreatSeverity::Emergency
                        )
                    {
                        continue;
                    }
                    if !q.is_empty()
                        && !n.title.to_lowercase().contains(&q)
                        && !n.source.to_lowercase().contains(&q)
                    {
                        continue;
                    }
                    rendered_any = true;
                    let sev_col = p.severity_color(n.severity);
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        let (drect, _) = ui.allocate_exact_size(Vec2::new(8.0, 14.0), Sense::hover());
                        ui.painter().circle_filled(drect.center(), 3.0, sev_col);
                        ui.label(
                            RichText::new(n.published.format("%m-%d %H:%MZ").to_string())
                                .monospace()
                                .size(10.5)
                                .color(p.fg_muted),
                        );
                        muted_badge(ui, &n.source, p.fg_secondary, p);
                        if !n.category.is_empty() {
                            ui.label(
                                RichText::new(&n.category)
                                    .monospace()
                                    .size(10.0)
                                    .color(p.fg_muted),
                            );
                        }
                    });
                    if n.link.is_empty() {
                        ui.label(RichText::new(&n.title).size(13.0).color(p.fg_primary));
                    } else {
                        ui.hyperlink_to(
                            RichText::new(&n.title).size(13.0).color(p.fg_primary),
                            &n.link,
                        );
                    }
                    ui.add_space(4.0);
                    editorial_divider(ui, p);
                }
            }

            // 3. GDELT / ACLED
            if wire_filter == 0 || wire_filter == 3 {
                for ev in st.acled_events.iter() {
                    let line = format!("{} vs {} — {}", ev.actor1, ev.actor2.as_deref().unwrap_or("-"), ev.sub_event_type);
                    if !q.is_empty()
                        && !line.to_lowercase().contains(&q)
                        && !ev.location.to_lowercase().contains(&q)
                        && !ev.country.to_lowercase().contains(&q)
                    {
                        continue;
                    }
                    rendered_any = true;
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        let (drect, _) = ui.allocate_exact_size(Vec2::new(8.0, 14.0), Sense::hover());
                        ui.painter().circle_filled(drect.center(), 3.0, p.red);
                        ui.label(
                            RichText::new(&ev.event_date)
                                .monospace()
                                .size(10.5)
                                .color(p.fg_muted),
                        );
                        muted_badge(ui, &ev.event_type, p.fg_secondary, p);
                        ui.label(
                            RichText::new(format!("{}, {}", ev.location, ev.country))
                                .size(10.5)
                                .color(p.fg_muted),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if icon_button(ui, Icon::Target, "", p.cyan, false).clicked() {
                                *map_focus = Some((ev.lat, ev.lon, 8.0));
                            }
                        });
                    });
                    ui.label(RichText::new(line).size(13.0).color(p.fg_primary));
                    ui.add_space(4.0);
                    editorial_divider(ui, p);
                }
            }

            // 4. Convergence
            if wire_filter == 4 {
                for card in &st.convergence_cards {
                    if !q.is_empty() && !card.title.to_lowercase().contains(&q) {
                        continue;
                    }
                    rendered_any = true;
                    let col = if card.score >= 70 { p.red } else { p.yellow };
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        muted_badge(ui, &format!("CONV {}", card.score), col, p);
                        muted_badge(ui, card.trend.label(), p.cyan, p);
                        if let (Some(lat), Some(lon)) = (card.lat, card.lon) {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if icon_button(ui, Icon::Target, "", p.cyan, false).clicked() {
                                    *map_focus = Some((lat, lon, 6.0));
                                }
                            });
                        }
                    });
                    ui.label(RichText::new(&card.title).size(13.0).color(p.fg_primary));
                    for ev in card.evidence_summary.iter().take(2) {
                        ui.label(RichText::new(format!("- {}", ev)).size(11.5).color(p.fg_secondary));
                    }
                    ui.add_space(4.0);
                    editorial_divider(ui, p);
                }
            }

            // 5. Markets / Macro
            if wire_filter == 5 {
                for mk in &st.geo_markets {
                    if !q.is_empty() && !mk.question.to_lowercase().contains(&q) {
                        continue;
                    }
                    rendered_any = true;
                    let col = if mk.yes_prob_pct >= 60.0 {
                        p.red
                    } else if mk.yes_prob_pct >= 30.0 {
                        p.yellow
                    } else {
                        p.cyan
                    };
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        muted_badge(ui, &format!("YES {:.1}%", mk.yes_prob_pct), col, p);
                        ui.label(
                            RichText::new(format!("24h {:+.1}% | Vol ${:.0}k", mk.change_24h_pct, mk.volume_usd / 1000.0))
                                .monospace()
                                .size(10.5)
                                .color(p.fg_muted),
                        );
                    });
                    ui.label(RichText::new(&mk.question).size(13.0).color(p.fg_primary));
                    ui.add_space(4.0);
                    editorial_divider(ui, p);
                }
                for mq in &st.macro_quotes {
                    if !q.is_empty()
                        && !mq.symbol.to_lowercase().contains(&q)
                        && !mq.name.to_lowercase().contains(&q)
                    {
                        continue;
                    }
                    rendered_any = true;
                    let col = if mq.change_pct >= 0.0 { p.green } else { p.red };
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        muted_badge(ui, &mq.symbol, p.yellow, p);
                        ui.label(RichText::new(&mq.name).size(12.5).color(p.fg_primary));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!("{:.2} {} ({:+.2}%)", mq.price, mq.currency, mq.change_pct))
                                    .monospace()
                                    .size(11.5)
                                    .color(col),
                            );
                        });
                    });
                    ui.add_space(4.0);
                    editorial_divider(ui, p);
                }
            }

            if !rendered_any {
                ui.add_space(16.0);
                ui.label(
                    RichText::new(t(
                        "Bu filtre için canlı haber akışı bekleniyor...",
                        "Waiting for live intelligence wire matching filter...",
                    ))
                    .size(12.0)
                    .color(p.fg_muted),
                );
            }
        });
}

fn render_diplomatic_flights(
    ui: &mut egui::Ui,
    st: &AppState,
    search: &str,
    flight_filter: usize,
    p: &GuiPalette,
    map_focus: &mut Option<(f64, f64, f64)>,
    select_air_id: &mut Option<String>,
) {
    let q = search.trim().to_lowercase();

    if flight_filter == 3 {
        // AAR Pairs & Airspace Warnings
        ScrollArea::vertical()
            .id_salt("v3_osint_aar_airspace_scroll")
            .show(ui, |ui| {
                for pair in &st.aar_pairs {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        muted_badge(ui, "AAR", p.yellow, p);
                        ui.label(
                            RichText::new(format!(
                                "{} <-> {}",
                                pair.tanker_callsign, pair.receiver_callsign
                            ))
                            .monospace()
                            .strong()
                            .size(12.0)
                            .color(p.fg_primary),
                        );
                        ui.label(
                            RichText::new(format!("FL{:.0} | {:.1}km", pair.alt_ft / 100.0, pair.dist_km))
                                .monospace()
                                .size(11.0)
                                .color(p.cyan),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if icon_button(ui, Icon::Target, "", p.cyan, false).clicked() {
                                *map_focus = Some((pair.lat, pair.lon, 6.0));
                            }
                        });
                    });
                    editorial_divider(ui, p);
                }
                for aw in &st.airspace_warnings {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        muted_badge(ui, &aw.kind, p.red, p);
                        ui.label(
                            RichText::new(&aw.fir_or_zone)
                                .strong()
                                .size(12.0)
                                .color(p.fg_primary),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if icon_button(ui, Icon::Target, "", p.cyan, false).clicked() {
                                *map_focus = Some((aw.center_lat, aw.center_lon, 5.5));
                            }
                        });
                    });
                    if !aw.summary.is_empty() {
                        ui.label(RichText::new(&aw.summary).size(11.5).color(p.fg_secondary));
                    }
                    editorial_divider(ui, p);
                }
                if st.aar_pairs.is_empty() && st.airspace_warnings.is_empty() {
                    ui.add_space(16.0);
                    ui.label(
                        RichText::new(t(
                            "Aktif AAR veya hava sahası uyarısı yok.",
                            "No active AAR pairs or airspace advisories.",
                        ))
                        .size(12.0)
                        .color(p.fg_muted),
                    );
                }
            });
        return;
    }

    let rows: Vec<_> = st
        .air_targets
        .iter()
        .filter(|tr| {
            let cls = tr.airframe_or_vessel_class.as_deref().unwrap_or("");
            let branch = tr.operator_branch.as_deref().unwrap_or("");
            let dip = is_diplomatic_or_gov_flight(&tr.callsign, cls, branch);
            let tkr = is_tanker_or_isr(&tr.callsign, cls);
            let keep = match flight_filter {
                1 => dip,
                2 => tkr,
                _ => tr.is_military || dip || tkr,
            };
            if !keep {
                return false;
            }
            if q.is_empty() {
                true
            } else {
                tr.callsign.to_lowercase().contains(&q)
                    || tr.id.to_lowercase().contains(&q)
                    || cls.to_lowercase().contains(&q)
                    || tr
                        .operator_country
                        .as_deref()
                        .unwrap_or("")
                        .to_lowercase()
                        .contains(&q)
            }
        })
        .collect();

    if rows.is_empty() {
        ui.centered_and_justified(|ui| {
            ui.label(
                RichText::new(t(
                    "Eşleşen diplomatik / askeri uçuş bulunamadı.",
                    "No matching diplomatic or military flights in live feed.",
                ))
                .size(12.0)
                .color(p.fg_muted),
            );
        });
        return;
    }

    TableBuilder::new(ui)
        .striped(true)
        .resizable(true)
        .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
        .column(Column::initial(104.0).at_least(80.0)) // Callsign
        .column(Column::initial(120.0).at_least(86.0)) // Type / Operator
        .column(Column::initial(96.0).at_least(70.0))  // Route / Origin
        .column(Column::initial(100.0).at_least(82.0)) // Alt / Spd
        .column(Column::remainder().at_least(58.0))    // Role / Squawk
        .header(22.0, |mut header| {
            let lh = |col: &mut egui::Ui, lbl: &str| {
                col.label(RichText::new(lbl).strong().size(11.0).color(p.fg_muted));
            };
            let rh = |col: &mut egui::Ui, lbl: &str| {
                col.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(lbl).strong().size(11.0).color(p.fg_muted));
                });
            };
            header.col(|ui| lh(ui, t("ÇAĞRI", "CALLSIGN")));
            header.col(|ui| lh(ui, t("TİP / OPERATÖR", "TYPE / OP")));
            header.col(|ui| lh(ui, t("ROTA", "ROUTE")));
            header.col(|ui| rh(ui, t("İRT / HIZ", "ALT / SPD")));
            header.col(|ui| rh(ui, t("ROL", "ROLE")));
        })
        .body(|body| {
            body.rows(22.0, rows.len(), |mut row| {
                let tr = rows[row.index()];
                let is_sel = st.selected_target_id.as_deref() == Some(tr.id.as_str());
                let cls = tr.airframe_or_vessel_class.as_deref().unwrap_or("-");
                let branch = tr.operator_branch.as_deref().unwrap_or("");
                let is_dip = is_diplomatic_or_gov_flight(&tr.callsign, cls, branch);
                let is_tkr = is_tanker_or_isr(&tr.callsign, cls);
                let role_col = if is_dip {
                    p.yellow
                } else if is_tkr {
                    p.cyan
                } else {
                    p.green
                };

                row.set_selected(is_sel);

                row.col(|ui| {
                    let (drect, _) = ui.allocate_exact_size(Vec2::new(10.0, 14.0), Sense::hover());
                    ui.painter().circle_filled(drect.center(), 3.0, role_col);
                    if ui
                        .add(
                            Label::new(
                                RichText::new(&tr.callsign)
                                    .monospace()
                                    .strong()
                                    .size(11.5)
                                    .color(if is_sel { p.yellow } else { p.fg_primary }),
                            )
                            .sense(Sense::click())
                            .truncate(),
                        )
                        .clicked()
                    {
                        *select_air_id = Some(tr.id.clone());
                    }
                });
                row.col(|ui| {
                    let op = tr.operator_country.as_deref().unwrap_or("");
                    let txt = if op.is_empty() {
                        cls.to_string()
                    } else {
                        format!("{} ({})", cls, op)
                    };
                    if ui
                        .add(
                            Label::new(RichText::new(txt).size(11.0).color(p.fg_secondary))
                                .sense(Sense::click())
                                .truncate(),
                        )
                        .clicked()
                    {
                        *select_air_id = Some(tr.id.clone());
                    }
                });
                row.col(|ui| {
                    let route = match (tr.origin.as_deref(), tr.destination.as_deref()) {
                        (Some(o), Some(d)) => format!("{} -> {}", o, d),
                        (Some(o), None) => o.to_string(),
                        (None, Some(d)) => format!("-> {}", d),
                        _ => "-".to_string(),
                    };
                    ui.add(Label::new(RichText::new(route).monospace().size(10.5).color(p.fg_muted)).truncate());
                });
                row.col(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let alt = tr
                            .geo
                            .alt_m
                            .map(|m| format!("FL{:03.0}", (m * 3.28084).max(0.0) / 100.0))
                            .unwrap_or_else(|| "-".to_string());
                        let spd = tr
                            .speed_kts
                            .map(|s| format!("{:.0}k", s))
                            .unwrap_or_else(|| "-".to_string());
                        ui.label(
                            RichText::new(format!("{} {}", alt, spd))
                                .monospace()
                                .size(11.5)
                                .color(p.cyan),
                        );
                    });
                });
                row.col(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let role = if is_dip {
                            "GOV/VIP"
                        } else if is_tkr {
                            "ISR/TKR"
                        } else {
                            "MIL"
                        };
                        ui.label(RichText::new(role).monospace().size(10.5).color(role_col));
                    });
                });
            });
        });
}
