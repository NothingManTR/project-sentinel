use crate::icons::{draw_icon, icon_button, Icon};
use crate::theme::GuiPalette;
use crate::views::GuiLocalState;
use crate::widgets::{inline_stat, pane_toolbar};
use argus_core::i18n::t;
use argus_core::state::AppState;
use argus_core::types::TargetTrack;
use argus_runtime::ArgusController;
use eframe::egui::{self, Color32, Label, RichText, Sense, TextEdit, Vec2};
use egui_extras::{Column, TableBuilder};
use egui_plot::{Bar, BarChart, GridMark, Plot};

#[derive(Clone)]
struct SeaRow {
    id: String,
    name: String,
    type_flag: String,
    spd_kts: Option<f64>,
    hdg_deg: Option<f64>,
    status: String,
    dot_col: Color32,
    is_dark: bool,
    dark_coords: Option<(f64, f64)>,
}

fn sea_dot_color(tr: &TargetTrack, is_dark: bool, p: &GuiPalette) -> Color32 {
    if is_dark {
        return p.red;
    }
    if tr.is_military {
        let country = tr
            .operator_country
            .as_deref()
            .unwrap_or("")
            .to_ascii_uppercase();
        if matches!(
            country.as_str(),
            "RU" | "RUS" | "RUSSIA" | "IR" | "IRN" | "IRAN" | "KP" | "PRK" | "SY" | "SYR"
        ) {
            p.red
        } else if country.is_empty() {
            p.yellow
        } else {
            p.cyan
        }
    } else {
        p.green
    }
}

pub fn render_sea_tracks_view(
    ui: &mut egui::Ui,
    st: &mut AppState,
    local: &mut GuiLocalState,
    p: &GuiPalette,
) {
    let avail_size = ui.available_size();
    let avail_w = avail_size.x;
    let avail_h = avail_size.y;

    let chart_id = egui::Id::unique("v3_sea_show_chart");
    let shadow_id = egui::Id::unique("v3_sea_shadow_only");
    let mut show_chart = ui
        .ctx()
        .data_mut(|d| d.get_temp::<bool>(chart_id))
        .unwrap_or(avail_h > 520.0);
    let mut shadow_only = ui
        .ctx()
        .data_mut(|d| d.get_temp::<bool>(shadow_id))
        .unwrap_or(false);

    let mil_cnt = st.sea_targets.iter().filter(|s| s.is_military).count();
    let dark_cnt = st.dark_ships.len();

    let q = local.sea_search.trim().to_lowercase();
    let rows: Vec<SeaRow> = if shadow_only {
        st.dark_ships
            .iter()
            .filter(|ds| {
                if q.is_empty() {
                    true
                } else {
                    ds.callsign.to_lowercase().contains(&q)
                        || ds.id.to_lowercase().contains(&q)
                        || ds
                            .vessel_type
                            .as_deref()
                            .unwrap_or("")
                            .to_lowercase()
                            .contains(&q)
                }
            })
            .map(|ds| SeaRow {
                id: ds.id.clone(),
                name: ds.callsign.clone(),
                type_flag: ds
                    .vessel_type
                    .clone()
                    .unwrap_or_else(|| "DARK-DR".to_string()),
                spd_kts: Some(ds.sog_kts),
                hdg_deg: Some(ds.cog_deg),
                status: format!("DARK {}m", ds.silent_mins),
                dot_col: p.red,
                is_dark: true,
                dark_coords: Some((ds.dr_lat, ds.dr_lon)),
            })
            .collect()
    } else {
        let vis = ArgusController::visible_sea_indices(st);
        vis.iter()
            .filter_map(|&(_, idx)| st.sea_targets.get(idx))
            .filter(|tr| {
                if q.is_empty() {
                    true
                } else {
                    tr.callsign.to_lowercase().contains(&q)
                        || tr.id.to_lowercase().contains(&q)
                        || tr
                            .operator_country
                            .as_deref()
                            .unwrap_or("")
                            .to_lowercase()
                            .contains(&q)
                        || tr
                            .vessel_type
                            .as_deref()
                            .or(tr.airframe_or_vessel_class.as_deref())
                            .unwrap_or("")
                            .to_lowercase()
                            .contains(&q)
                }
            })
            .map(|tr| {
                let is_dark = st.dark_ships.iter().any(|ds| ds.id == tr.id);
                let vtype = tr
                    .vessel_type
                    .as_deref()
                    .or(tr.airframe_or_vessel_class.as_deref())
                    .unwrap_or("-");
                let flag = tr.operator_country.as_deref().unwrap_or("");
                let type_flag = if flag.is_empty() {
                    vtype.to_string()
                } else {
                    format!("{} {}", vtype, flag)
                };
                let status = if is_dark {
                    "DARK".to_string()
                } else if let Some(ref dest) = tr.destination {
                    dest.clone()
                } else if tr.is_military {
                    "NAVAL".to_string()
                } else {
                    "AIS".to_string()
                };
                SeaRow {
                    id: tr.id.clone(),
                    name: tr.callsign.clone(),
                    type_flag,
                    spd_kts: tr.speed_kts,
                    hdg_deg: tr.heading_deg,
                    status,
                    dot_col: sea_dot_color(tr, is_dark, p),
                    is_dark,
                    dark_coords: None,
                }
            })
            .collect()
    };

    // Single 28px studio toolbar
    pane_toolbar(ui, p, |ui| {
        let search_w = if avail_w < 430.0 { 92.0 } else { 118.0 };
        let (srect, _) = ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
        draw_icon(ui.painter(), srect.center(), 11.5, Icon::Search, p.fg_muted);
        ui.add(
            TextEdit::singleline(&mut local.sea_search)
                .hint_text(t("Ara...", "Search..."))
                .desired_width(search_w),
        );
        if !local.sea_search.is_empty()
            && ui
                .add(egui::Button::new(RichText::new("x").size(10.5).color(p.fg_muted)).frame(false))
                .clicked()
        {
            local.sea_search.clear();
        }

        let current_mode = if shadow_only {
            3usize
        } else {
            match st.sea_filter {
                3 => 1,
                1 => 2,
                _ => 0,
            }
        };
        let mode_label = match current_mode {
            1 => t("Tanker/Kargo", "Tanker/Cargo"),
            2 => t("Deniz Kuv.", "Naval"),
            3 => t("Karanlık", "Shadow/Dark"),
            _ => t("Tümü", "All"),
        };
        let mut next_mode = current_mode;
        egui::ComboBox::from_id_salt("v3_sea_filter_combo")
            .width(96.0)
            .selected_text(RichText::new(mode_label).size(11.0).color(p.fg_primary))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut next_mode, 0, t("Tümü", "All"));
                ui.selectable_value(&mut next_mode, 1, t("Tanker/Kargo", "Tanker/Cargo"));
                ui.selectable_value(&mut next_mode, 2, t("Deniz Kuv.", "Naval"));
                ui.selectable_value(&mut next_mode, 3, t("Karanlık", "Shadow/Dark"));
            });
        if next_mode != current_mode {
            match next_mode {
                1 => {
                    shadow_only = false;
                    st.sea_filter = 3;
                    ArgusController::sync_sea_selection(st);
                }
                2 => {
                    shadow_only = false;
                    st.sea_filter = 1;
                    ArgusController::sync_sea_selection(st);
                }
                3 => {
                    shadow_only = true;
                    st.sea_filter = 0;
                }
                _ => {
                    shadow_only = false;
                    st.sea_filter = 0;
                    ArgusController::sync_sea_selection(st);
                }
            }
            ui.ctx().data_mut(|d| d.insert_temp(shadow_id, shadow_only));
        }

        inline_stat(ui, "VSL", &format!("{}", rows.len()), p.green, p);
        inline_stat(ui, "NAV", &format!("{}", mil_cnt), p.cyan, p);
        if avail_w >= 460.0 || dark_cnt > 0 {
            inline_stat(
                ui,
                "DRK",
                &format!("{}", dark_cnt),
                if dark_cnt > 0 { p.red } else { p.fg_muted },
                p,
            );
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let chart_lbl = if avail_w >= 500.0 { "Chart" } else { "" };
            if icon_button(ui, Icon::Spectrum, chart_lbl, p.cyan, show_chart)
                .on_hover_text(t("6-Boğaz Geçiş Dengesi", "6-Strait Transit Balance"))
                .clicked()
            {
                show_chart = !show_chart;
                ui.ctx().data_mut(|d| d.insert_temp(chart_id, show_chart));
            }
        });
    });

    // Optional compact 95px 6-strait transit balance chart
    if show_chart && !st.strait_gates.is_empty() {
        ui.add_space(3.0);
        let gate_labels: Vec<String> = st.strait_gates.iter().map(|g| g.id.clone()).collect();
        let fwd_bars: Vec<Bar> = st
            .strait_gates
            .iter()
            .enumerate()
            .map(|(i, g)| {
                Bar::new(i as f64, g.fwd_count as f64)
                    .name(format!("{} {}", g.name, g.fwd_label))
                    .width(0.5)
            })
            .collect();
        let rev_bars: Vec<Bar> = st
            .strait_gates
            .iter()
            .enumerate()
            .map(|(i, g)| {
                Bar::new(i as f64, -(g.rev_count as f64))
                    .name(format!("{} {}", g.name, g.rev_label))
                    .width(0.5)
            })
            .collect();

        let fwd_chart = BarChart::new(t("Gidiş", "Fwd"), fwd_bars)
            .color(p.cyan)
            .width(0.5);
        let rev_chart = BarChart::new(t("Dönüş", "Rev"), rev_bars)
            .color(p.yellow)
            .width(0.5);

        let n = gate_labels.len();
        Plot::new("v3_sea_6strait_plot")
            .height(95.0)
            .allow_zoom(false)
            .allow_drag(false)
            .allow_scroll(false)
            .allow_boxed_zoom(false)
            .include_x(-0.6)
            .include_x((n as f64) - 0.4)
            .include_y(-1.0)
            .include_y(1.0)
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
                if (mark.value - idx as f64).abs() < 0.05 && idx >= 0 && (idx as usize) < n {
                    gate_labels[idx as usize].clone()
                } else {
                    String::new()
                }
            })
            .show(ui, |plot_ui| {
                plot_ui.bar_chart(fwd_chart);
                plot_ui.bar_chart(rev_chart);
            });
    }

    ui.add_space(2.0);

    let mut select_and_center: Option<(String, Option<(f64, f64)>)> = None;

    TableBuilder::new(ui)
        .striped(true)
        .resizable(true)
        .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
        .column(Column::initial(114.0).at_least(82.0)) // Vessel
        .column(Column::initial(74.0).at_least(60.0))  // MMSI
        .column(Column::initial(92.0).at_least(66.0))  // Type/Flag
        .column(Column::initial(56.0).at_least(46.0))  // Spd
        .column(Column::initial(42.0).at_least(36.0))  // Hdg
        .column(Column::remainder().at_least(64.0))    // Status / Dest
        .header(22.0, |mut header| {
            let lh = |col: &mut egui::Ui, lbl: &str| {
                col.label(RichText::new(lbl).strong().size(11.0).color(p.fg_muted));
            };
            let rh = |col: &mut egui::Ui, lbl: &str| {
                col.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(lbl).strong().size(11.0).color(p.fg_muted));
                });
            };
            header.col(|ui| lh(ui, t("GEMİ", "VESSEL")));
            header.col(|ui| lh(ui, "MMSI"));
            header.col(|ui| lh(ui, t("TİP/BAYRAK", "TYPE/FLAG")));
            header.col(|ui| rh(ui, t("HIZ", "SPD")));
            header.col(|ui| rh(ui, t("ROTA", "HDG")));
            header.col(|ui| rh(ui, t("DURUM", "STATUS")));
        })
        .body(|body| {
            body.rows(22.0, rows.len(), |mut row| {
                let r = &rows[row.index()];
                let is_sel = st.selected_target_id.as_deref() == Some(r.id.as_str());
                let name_col = if is_sel {
                    p.yellow
                } else if r.is_dark {
                    p.red
                } else {
                    p.fg_primary
                };

                row.set_selected(is_sel);

                row.col(|ui| {
                    let (drect, _) = ui.allocate_exact_size(Vec2::new(10.0, 14.0), Sense::hover());
                    ui.painter().circle_filled(drect.center(), 3.2, r.dot_col);
                    let lbl = ui.add(
                        Label::new(
                            RichText::new(&r.name)
                                .monospace()
                                .strong()
                                .size(11.5)
                                .color(name_col),
                        )
                        .sense(Sense::click())
                        .truncate(),
                    );
                    if lbl.clicked() {
                        select_and_center = Some((r.id.clone(), r.dark_coords));
                    }
                });

                row.col(|ui| {
                    let lbl = ui.add(
                        Label::new(
                            RichText::new(&r.id)
                                .monospace()
                                .size(11.0)
                                .color(p.fg_muted),
                        )
                        .sense(Sense::click())
                        .truncate(),
                    );
                    if lbl.clicked() {
                        select_and_center = Some((r.id.clone(), r.dark_coords));
                    }
                });

                row.col(|ui| {
                    let lbl = ui.add(
                        Label::new(
                            RichText::new(&r.type_flag)
                                .size(11.0)
                                .color(p.fg_secondary),
                        )
                        .sense(Sense::click())
                        .truncate(),
                    );
                    if lbl.clicked() {
                        select_and_center = Some((r.id.clone(), r.dark_coords));
                    }
                });

                row.col(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let spd = r
                            .spd_kts
                            .map(|s| format!("{:.1}kt", s))
                            .unwrap_or_else(|| "-".to_string());
                        let lbl = ui.add(
                            Label::new(RichText::new(spd).monospace().size(11.5).color(p.green))
                                .sense(Sense::click())
                                .truncate(),
                        );
                        if lbl.clicked() {
                            select_and_center = Some((r.id.clone(), r.dark_coords));
                        }
                    });
                });

                row.col(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let hdg = r
                            .hdg_deg
                            .map(|h| format!("{:03.0}", h))
                            .unwrap_or_else(|| "-".to_string());
                        let lbl = ui.add(
                            Label::new(
                                RichText::new(hdg)
                                    .monospace()
                                    .size(11.5)
                                    .color(p.fg_secondary),
                            )
                            .sense(Sense::click())
                            .truncate(),
                        );
                        if lbl.clicked() {
                            select_and_center = Some((r.id.clone(), r.dark_coords));
                        }
                    });
                });

                row.col(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let scol = if r.is_dark { p.red } else { p.fg_secondary };
                        let lbl = ui.add(
                            Label::new(RichText::new(&r.status).monospace().size(11.0).color(scol))
                                .sense(Sense::click())
                                .truncate(),
                        );
                        if lbl.clicked() {
                            select_and_center = Some((r.id.clone(), r.dark_coords));
                        }
                    });
                });
            });
        });

    if let Some((id, dark_coords)) = select_and_center {
        st.selected_target_id = Some(id);
        st.selected_domain = 2;
        if let Some((lat, lon)) = dark_coords {
            st.map_center_lat = lat;
            st.map_center_lon = lon;
            st.map_zoom = st.map_zoom.max(5.0);
        } else {
            ArgusController::focus_selected_on_map(st);
        }
    }
}
