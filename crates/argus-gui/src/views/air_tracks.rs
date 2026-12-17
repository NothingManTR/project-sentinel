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

fn air_dot_color(tr: &TargetTrack, is_emerg: bool, is_watched: bool, p: &GuiPalette) -> Color32 {
    if is_emerg {
        return p.red;
    }
    if is_watched {
        return p.yellow;
    }
    if tr.is_military {
        let country = tr
            .operator_country
            .as_deref()
            .unwrap_or("")
            .to_ascii_uppercase();
        if matches!(
            country.as_str(),
            "RU" | "RUS" | "RUSSIA" | "IR" | "IRN" | "IRAN" | "KP" | "PRK" | "SY" | "SYR" | "BY" | "BLR"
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

pub fn render_air_tracks_view(
    ui: &mut egui::Ui,
    st: &mut AppState,
    local: &mut GuiLocalState,
    p: &GuiPalette,
) {
    let avail_size = ui.available_size();
    let avail_w = avail_size.x;
    let avail_h = avail_size.y;

    let chart_id = egui::Id::unique("v3_air_show_chart");
    let watched_id = egui::Id::unique("v3_air_watched_only");
    let mut show_chart = ui
        .ctx()
        .data_mut(|d| d.get_temp::<bool>(chart_id))
        .unwrap_or(avail_h > 520.0);
    let mut watched_only = ui
        .ctx()
        .data_mut(|d| d.get_temp::<bool>(watched_id))
        .unwrap_or(false);

    let mil_cnt = st.air_targets.iter().filter(|a| a.is_military).count();

    // Filtered rows computed before toolbar so inline stats reflect active view
    let q = local.air_search.trim().to_lowercase();
    let all_idx: Vec<usize> = st.ensure_air_indices().to_vec();
    let rows: Vec<TargetTrack> = all_idx
        .into_iter()
        .filter_map(|i| st.air_targets.get(i))
        .filter(|tr| {
            if watched_only
                && !st.watchlist.contains(&tr.id)
                && !st.watchlist.contains(&tr.callsign)
            {
                return false;
            }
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
                        .airframe_or_vessel_class
                        .as_deref()
                        .unwrap_or("")
                        .to_lowercase()
                        .contains(&q)
            }
        })
        .cloned()
        .collect();

    let (alt_sum, alt_cnt) = rows
        .iter()
        .filter_map(|tr| tr.geo.alt_m)
        .filter(|a| a.is_finite())
        .fold((0.0_f64, 0usize), |(s, c), a| (s + a * 3.28084, c + 1));
    let avg_fl = if alt_cnt > 0 {
        format!("FL{:03.0}", (alt_sum / alt_cnt as f64) / 100.0)
    } else {
        "-".to_string()
    };

    // Single 28px studio toolbar
    pane_toolbar(ui, p, |ui| {
        let search_w = if avail_w < 430.0 { 92.0 } else { 118.0 };
        let (srect, _) = ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
        draw_icon(ui.painter(), srect.center(), 11.5, Icon::Search, p.fg_muted);
        ui.add(
            TextEdit::singleline(&mut local.air_search)
                .hint_text(t("Ara...", "Search..."))
                .desired_width(search_w),
        );
        if !local.air_search.is_empty()
            && ui
                .add(egui::Button::new(RichText::new("x").size(10.5).color(p.fg_muted)).frame(false))
                .clicked()
        {
            local.air_search.clear();
        }

        let current_mode = if watched_only {
            3usize
        } else {
            match st.air_filter {
                3 => 1,
                5 => 2,
                _ => 0,
            }
        };
        let mode_label = match current_mode {
            1 => t("Askeri", "Military"),
            2 => t("Acil 7700", "Emergency"),
            3 => t("İzlenen", "Watched"),
            _ => t("Tümü", "All"),
        };
        let mut next_mode = current_mode;
        egui::ComboBox::from_id_salt("v3_air_filter_combo")
            .width(88.0)
            .selected_text(RichText::new(mode_label).size(11.0).color(p.fg_primary))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut next_mode, 0, t("Tümü", "All"));
                ui.selectable_value(&mut next_mode, 1, t("Askeri", "Military"));
                ui.selectable_value(&mut next_mode, 2, t("Acil 7700", "Emergency"));
                ui.selectable_value(&mut next_mode, 3, t("İzlenen", "Watched"));
            });
        if next_mode != current_mode {
            match next_mode {
                1 => {
                    watched_only = false;
                    ArgusController::apply_air_filter(st, 3);
                }
                2 => {
                    watched_only = false;
                    ArgusController::apply_air_filter(st, 5);
                }
                3 => {
                    watched_only = true;
                    ArgusController::apply_air_filter(st, 0);
                }
                _ => {
                    watched_only = false;
                    ArgusController::apply_air_filter(st, 0);
                }
            }
            ui.ctx().data_mut(|d| d.insert_temp(watched_id, watched_only));
        }

        inline_stat(ui, "TRK", &format!("{}", rows.len()), p.cyan, p);
        inline_stat(ui, "MIL", &format!("{}", mil_cnt), p.red, p);
        if avail_w >= 460.0 {
            inline_stat(ui, "AVG", &avg_fl, p.fg_secondary, p);
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let chart_lbl = if avail_w >= 500.0 { "Chart" } else { "" };
            if icon_button(ui, Icon::Spectrum, chart_lbl, p.cyan, show_chart)
                .on_hover_text(t("İrtifa Profili", "Altitude Profile"))
                .clicked()
            {
                show_chart = !show_chart;
                ui.ctx().data_mut(|d| d.insert_temp(chart_id, show_chart));
            }
        });
    });

    // Optional compact 95px altitude histogram
    if show_chart {
        ui.add_space(3.0);
        let mut civ_bins = [0u32; 6];
        let mut mil_bins = [0u32; 6];
        let src_iter: Vec<&TargetTrack> = if rows.is_empty() {
            st.air_targets.iter().collect()
        } else {
            rows.iter().collect()
        };
        for tr in src_iter {
            let Some(alt_m) = tr.geo.alt_m else {
                continue;
            };
            let alt_ft = (alt_m * 3.28084).max(0.0);
            let bin = if alt_ft < 5_000.0 {
                0
            } else if alt_ft < 15_000.0 {
                1
            } else if alt_ft < 25_000.0 {
                2
            } else if alt_ft < 35_000.0 {
                3
            } else if alt_ft < 45_000.0 {
                4
            } else {
                5
            };
            if tr.is_military {
                mil_bins[bin] += 1;
            } else {
                civ_bins[bin] += 1;
            }
        }

        const BAND_NAMES: [&str; 6] = ["<5k", "5-15k", "15-25k", "25-35k", "35-45k", "45k+"];
        let civ_bars: Vec<Bar> = (0..6)
            .map(|i| Bar::new(i as f64, civ_bins[i] as f64).name(BAND_NAMES[i]).width(0.55))
            .collect();
        let mil_bars: Vec<Bar> = (0..6)
            .map(|i| Bar::new(i as f64, mil_bins[i] as f64).name(BAND_NAMES[i]).width(0.55))
            .collect();

        let civ_chart = BarChart::new(t("Sivil", "Civil"), civ_bars)
            .color(p.cyan)
            .width(0.55);
        let mil_chart = BarChart::new(t("Askeri", "Mil"), mil_bars)
            .color(p.red)
            .width(0.55)
            .stack_on(&[&civ_chart]);

        Plot::new("v3_air_altitude_band_plot")
            .height(95.0)
            .allow_zoom(false)
            .allow_drag(false)
            .allow_scroll(false)
            .allow_boxed_zoom(false)
            .include_x(-0.6)
            .include_x(5.6)
            .include_y(0.0)
            .y_axis_min_width(28.0)
            .x_grid_spacer(|_| {
                (0..6)
                    .map(|i| GridMark {
                        value: i as f64,
                        step_size: 1.0,
                    })
                    .collect()
            })
            .x_axis_formatter(|mark, _| {
                let idx = mark.value.round() as isize;
                if (mark.value - idx as f64).abs() < 0.05 && (0..6).contains(&idx) {
                    BAND_NAMES[idx as usize].to_string()
                } else {
                    String::new()
                }
            })
            .show(ui, |plot_ui| {
                plot_ui.bar_chart(civ_chart);
                plot_ui.bar_chart(mil_chart);
            });
    }

    ui.add_space(2.0);

    let mut select_and_center: Option<String> = None;

    TableBuilder::new(ui)
        .striped(true)
        .resizable(true)
        .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
        .column(Column::initial(104.0).at_least(78.0)) // Callsign
        .column(Column::initial(60.0).at_least(50.0))  // ICAO
        .column(Column::initial(92.0).at_least(66.0))  // Type/Flag
        .column(Column::initial(106.0).at_least(84.0)) // Alt/Spd
        .column(Column::initial(42.0).at_least(36.0))  // Hdg
        .column(Column::remainder().at_least(58.0))    // Squawk/Status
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
            header.col(|ui| lh(ui, "ICAO"));
            header.col(|ui| lh(ui, t("TİP/ÜLKE", "TYPE/FLAG")));
            header.col(|ui| rh(ui, t("İRT/HIZ", "ALT/SPD")));
            header.col(|ui| rh(ui, t("BAŞ", "HDG")));
            header.col(|ui| rh(ui, t("SQK/DRM", "SQK/STS")));
        })
        .body(|body| {
            body.rows(22.0, rows.len(), |mut row| {
                let tr = &rows[row.index()];
                let is_sel = st.selected_target_id.as_deref() == Some(tr.id.as_str());
                let is_emerg = matches!(tr.squawk.as_deref(), Some("7500" | "7600" | "7700"));
                let is_watched = st.watchlist.contains(&tr.id) || st.watchlist.contains(&tr.callsign);
                let dot_col = air_dot_color(tr, is_emerg, is_watched, p);
                let text_col = if is_sel {
                    p.yellow
                } else if is_emerg {
                    p.red
                } else {
                    p.fg_primary
                };

                row.set_selected(is_sel);

                row.col(|ui| {
                    let (drect, _) = ui.allocate_exact_size(Vec2::new(10.0, 14.0), Sense::hover());
                    ui.painter().circle_filled(drect.center(), 3.2, dot_col);
                    let lbl = ui.add(
                        Label::new(
                            RichText::new(&tr.callsign)
                                .monospace()
                                .strong()
                                .size(11.5)
                                .color(text_col),
                        )
                        .sense(Sense::click())
                        .truncate(),
                    );
                    if lbl.clicked() {
                        select_and_center = Some(tr.id.clone());
                    }
                });

                row.col(|ui| {
                    let lbl = ui.add(
                        Label::new(
                            RichText::new(&tr.id)
                                .monospace()
                                .size(11.0)
                                .color(p.fg_muted),
                        )
                        .sense(Sense::click())
                        .truncate(),
                    );
                    if lbl.clicked() {
                        select_and_center = Some(tr.id.clone());
                    }
                });

                row.col(|ui| {
                    let cls = tr.airframe_or_vessel_class.as_deref().unwrap_or("-");
                    let flag = tr.operator_country.as_deref().unwrap_or("");
                    let tf = if flag.is_empty() {
                        cls.to_string()
                    } else {
                        format!("{} {}", cls, flag)
                    };
                    let lbl = ui.add(
                        Label::new(RichText::new(tf).size(11.0).color(p.fg_secondary))
                            .sense(Sense::click())
                            .truncate(),
                    );
                    if lbl.clicked() {
                        select_and_center = Some(tr.id.clone());
                    }
                });

                row.col(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let spd_s = tr
                            .speed_kts
                            .map(|s| format!("{:.0}k", s))
                            .unwrap_or_else(|| "-".to_string());
                        let alt_s = tr
                            .geo
                            .alt_m
                            .map(|m| {
                                let ft = (m * 3.28084).max(0.0);
                                if ft >= 10_000.0 {
                                    format!("FL{:03.0}", ft / 100.0)
                                } else {
                                    format!("{:.0}ft", ft)
                                }
                            })
                            .unwrap_or_else(|| "-".to_string());
                        let lbl = ui.add(
                            Label::new(
                                RichText::new(format!("{} {}", alt_s, spd_s))
                                    .monospace()
                                    .size(11.5)
                                    .color(p.cyan),
                            )
                            .sense(Sense::click())
                            .truncate(),
                        );
                        if lbl.clicked() {
                            select_and_center = Some(tr.id.clone());
                        }
                    });
                });

                row.col(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let hdg = tr
                            .heading_deg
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
                            select_and_center = Some(tr.id.clone());
                        }
                    });
                });

                row.col(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let sqk = tr.squawk.as_deref().unwrap_or("-");
                        let tag = if is_emerg {
                            format!("{} EMR", sqk)
                        } else if tr.is_military {
                            format!("{} MIL", sqk)
                        } else {
                            sqk.to_string()
                        };
                        let scol = if is_emerg {
                            p.red
                        } else if tr.is_military {
                            p.cyan
                        } else {
                            p.fg_muted
                        };
                        let lbl = ui.add(
                            Label::new(RichText::new(tag).monospace().size(11.5).color(scol))
                                .sense(Sense::click())
                                .truncate(),
                        );
                        if lbl.clicked() {
                            select_and_center = Some(tr.id.clone());
                        }
                    });
                });
            });
        });

    if let Some(id) = select_and_center {
        st.selected_target_id = Some(id);
        st.selected_domain = 0;
        ArgusController::focus_selected_on_map(st);
    }
}
