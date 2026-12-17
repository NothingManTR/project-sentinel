use crate::icons::{icon_button, Icon};
use crate::theme::GuiPalette;
use crate::widgets::{inline_stat, pane_toolbar, pill};
use argus_core::geo::{haversine_km, haversine_nm, initial_bearing_deg, radar_horizon_km};
use argus_core::i18n::t;
use argus_core::state::AppState;
use argus_core::tradecraft::{chronolocate_by_shadow, solar_position_utc};
use chrono::{NaiveDate, TimeZone, Timelike, Utc};
use eframe::egui::{
    self, Align2, CornerRadius, FontId, Frame, Margin, Pos2, RichText, ScrollArea, Sense, Stroke,
    TextEdit, Vec2,
};
use egui_plot::{Corner, HLine, Legend, Line, LineStyle, MarkerShape, Plot, PlotPoints, Points, VLine};

#[derive(Clone, Copy)]
struct GeoLosInputs {
    lat_a: f64,
    lon_a: f64,
    alt_a_m: f64,
    lat_b: f64,
    lon_b: f64,
    alt_b_m: f64,
}

#[derive(Clone, Copy)]
struct RfBudgetInputs {
    freq_mhz: f64,
    tx_dbm: f64,
    tx_gain_dbi: f64,
    rx_gain_dbi: f64,
    dist_km: f64,
    bw_khz: f64,
}

pub fn render_calculator_view(ui: &mut egui::Ui, st: &mut AppState, p: &GuiPalette) {
    let tab = st.suncalc.tab_mode.min(2);
    let now_utc = Utc::now();
    let now_solar = solar_position_utc(st.map_center_lat, st.map_center_lon, now_utc);

    pane_toolbar(ui, p, |ui| {
        if icon_button(
            ui,
            Icon::Compass,
            t("Gunes Efemeris", "Solar Ephemeris"),
            p.yellow,
            tab == 0,
        )
        .clicked()
        {
            st.suncalc.tab_mode = 0;
        }
        if icon_button(
            ui,
            Icon::Target,
            t("Buyuk Daire / LOS", "Great-Circle / LOS"),
            p.cyan,
            tab == 1,
        )
        .clicked()
        {
            st.suncalc.tab_mode = 1;
        }
        if icon_button(
            ui,
            Icon::Spectrum,
            t("RF Hat Butcesi", "RF Link Budget"),
            p.green,
            tab == 2,
        )
        .clicked()
        {
            st.suncalc.tab_mode = 2;
        }

        if ui.available_width() > 130.0 {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                inline_stat(
                    ui,
                    "SUN",
                    &format!(
                        "EL {:.1} AZ {:.1}",
                        now_solar.elevation_deg, now_solar.azimuth_deg
                    ),
                    p.yellow,
                    p,
                );
                if ui.available_width() > 95.0 {
                    inline_stat(
                        ui,
                        "POS",
                        &format!("{:.2}, {:.2}", st.map_center_lat, st.map_center_lon),
                        p.cyan,
                        p,
                    );
                }
            });
        }
    });

    ui.add_space(4.0);

    match tab {
        0 => render_solar_ephemeris_tab(ui, st, p),
        1 => render_great_circle_los_tab(ui, st, p),
        _ => render_rf_link_budget_tab(ui, st, p),
    }
}

fn render_solar_ephemeris_tab(ui: &mut egui::Ui, st: &mut AppState, p: &GuiPalette) {
    let lat = st.map_center_lat;
    let lon = st.map_center_lon;
    let now_utc = Utc::now();
    let now_solar = solar_position_utc(lat, lon, now_utc);
    let now_hr = now_utc.hour() as f64 + now_utc.minute() as f64 / 60.0;

    let date = NaiveDate::parse_from_str(st.suncalc.date_ymd.trim(), "%Y-%m-%d")
        .unwrap_or_else(|_| now_utc.date_naive());
    let matches = chronolocate_by_shadow(
        lat,
        lon,
        date,
        st.suncalc.object_height_m,
        st.suncalc.shadow_length_m,
        st.suncalc.shadow_azimuth_deg,
    );

    let base_ndt = date.and_hms_opt(0, 0, 0);
    let curve_pts: Vec<[f64; 2]> = (0..=1440_i64)
        .step_by(10)
        .filter_map(|mins| {
            let ndt = base_ndt? + chrono::Duration::minutes(mins);
            let dt = Utc.from_utc_datetime(&ndt);
            let pos = solar_position_utc(lat, lon, dt);
            Some([mins as f64 / 60.0, pos.elevation_deg])
        })
        .collect();

    let match_pts: Vec<[f64; 2]> = matches
        .iter()
        .filter_map(|m| parse_hhmm_utc_hours(&m.utc_hhmm).map(|hr| [hr, m.elevation_deg]))
        .collect();

    let wide = ui.available_width() >= 600.0;
    let avail_h = ui.available_height().max(220.0);

    if wide {
        ui.columns(2, |cols| {
            render_solar_controls(&mut cols[0], st, &matches, p);
            render_solar_plot_and_compass(
                &mut cols[1],
                &curve_pts,
                &match_pts,
                now_hr,
                now_solar,
                avail_h,
                p,
            );
        });
    } else {
        ScrollArea::vertical()
            .id_salt("suncalc_narrow_scroll")
            .show(ui, |ui| {
                render_solar_plot_and_compass(
                    ui,
                    &curve_pts,
                    &match_pts,
                    now_hr,
                    now_solar,
                    220.0,
                    p,
                );
                ui.add_space(6.0);
                render_solar_controls(ui, st, &matches, p);
            });
    }
}

fn render_solar_plot_and_compass(
    ui: &mut egui::Ui,
    curve_pts: &[[f64; 2]],
    match_pts: &[[f64; 2]],
    now_hr: f64,
    now_solar: argus_core::tradecraft::SolarPosition,
    avail_h: f32,
    p: &GuiPalette,
) {
    // Hairline Ephemeris Telemetry Readouts
    ui.horizontal_wrapped(|ui| {
        inline_stat(
            ui,
            "ELEVATION",
            &format!("{:.2} deg", now_solar.elevation_deg),
            p.yellow,
            p,
        );
        inline_stat(
            ui,
            "SOLAR AZ",
            &format!("{:.1} deg", now_solar.azimuth_deg),
            p.fg_primary,
            p,
        );
        inline_stat(
            ui,
            "SHADOW AZ",
            &format!("{:.1} deg", now_solar.shadow_azimuth_deg),
            p.cyan,
            p,
        );
        inline_stat(
            ui,
            "RATIO",
            &now_solar
                .shadow_ratio
                .map_or_else(|| "NIGHT".to_string(), |r| format!("{:.2}x", r)),
            p.green,
            p,
        );
    });
    ui.add_space(4.0);

    let plot_h = (avail_h - 145.0).clamp(155.0, 280.0);
    Plot::new("suncalc_solar_elevation_plot_v3")
        .height(plot_h)
        .default_x_bounds(0.0, 24.0)
        .include_y(-15.0)
        .include_y(75.0)
        .x_axis_label("UTC Hour")
        .y_axis_label("Solar Elevation (deg)")
        .legend(Legend::default().position(Corner::RightTop))
        .show(ui, |plot_ui| {
            plot_ui.hline(
                HLine::new("Horizon (0 deg)", 0.0)
                    .color(p.border_active)
                    .style(LineStyle::dashed_loose()),
            );
            plot_ui.line(
                Line::new("Solar Elevation", PlotPoints::new(curve_pts.to_vec()))
                    .color(p.yellow)
                    .width(2.0)
                    .fill(0.0)
                    .fill_alpha(0.12),
            );
            plot_ui.vline(
                VLine::new("Now UTC", now_hr)
                    .color(p.green)
                    .style(LineStyle::dashed_dense()),
            );
            plot_ui.points(
                Points::new(
                    "Current Sun",
                    PlotPoints::new(vec![[now_hr, now_solar.elevation_deg]]),
                )
                .color(p.green)
                .radius(4.5)
                .shape(MarkerShape::Circle),
            );
            if !match_pts.is_empty() {
                plot_ui.points(
                    Points::new("Shadow Matches", PlotPoints::new(match_pts.to_vec()))
                        .color(p.cyan)
                        .radius(4.5)
                        .shape(MarkerShape::Diamond),
                );
            }
        });

    ui.add_space(4.0);

    // Compact Solar / Shadow Azimuth Dial
    let dial_h = 98.0;
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width().max(180.0), dial_h),
        Sense::hover(),
    );
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, CornerRadius::same(4), p.bg_primary);
    painter.rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(1.0, p.border_dim),
        egui::StrokeKind::Inside,
    );

    let c = Pos2::new(rect.left() + 56.0, rect.center().y);
    let r = 34.0;
    painter.circle_stroke(c, r, Stroke::new(1.0, p.border_active));
    painter.circle_stroke(c, r * 0.5, Stroke::new(0.8, p.border_dim));
    for (dx, dy, lbl) in [(0.0, -1.0, "N"), (1.0, 0.0, "E"), (0.0, 1.0, "S"), (-1.0, 0.0, "W")] {
        painter.text(
            Pos2::new(c.x + dx * (r + 8.0), c.y + dy * (r + 8.0)),
            Align2::CENTER_CENTER,
            lbl,
            FontId::monospace(8.5),
            p.fg_muted,
        );
    }
    let sun_rad = (now_solar.azimuth_deg as f32).to_radians();
    let sun_pt = Pos2::new(
        c.x + r * 0.86 * sun_rad.sin(),
        c.y - r * 0.86 * sun_rad.cos(),
    );
    painter.line_segment([c, sun_pt], Stroke::new(1.8, p.yellow));
    painter.circle_filled(sun_pt, 4.5, p.yellow);

    let sh_rad = (now_solar.shadow_azimuth_deg as f32).to_radians();
    let sh_pt = Pos2::new(
        c.x + r * 0.72 * sh_rad.sin(),
        c.y - r * 0.72 * sh_rad.cos(),
    );
    painter.line_segment([c, sh_pt], Stroke::new(2.0, p.cyan));

    let info_x = rect.left() + 112.0;
    painter.text(
        Pos2::new(info_x, rect.top() + 16.0),
        Align2::LEFT_CENTER,
        "SOLAR / SHADOW VECTOR",
        FontId::monospace(10.0),
        p.fg_muted,
    );
    painter.text(
        Pos2::new(info_x, rect.top() + 36.0),
        Align2::LEFT_CENTER,
        format!("SUN BRG : {:05.1} deg", now_solar.azimuth_deg),
        FontId::monospace(11.0),
        p.yellow,
    );
    painter.text(
        Pos2::new(info_x, rect.top() + 54.0),
        Align2::LEFT_CENTER,
        format!("SHADOW  : {:05.1} deg", now_solar.shadow_azimuth_deg),
        FontId::monospace(11.0),
        p.cyan,
    );
    painter.text(
        Pos2::new(info_x, rect.top() + 72.0),
        Align2::LEFT_CENTER,
        format!(
            "ALT/EL  : {:+05.2} deg",
            now_solar.elevation_deg
        ),
        FontId::monospace(11.0),
        p.fg_primary,
    );
}

fn render_solar_controls(
    ui: &mut egui::Ui,
    st: &mut AppState,
    matches: &[argus_core::tradecraft::ChronolocationMatch],
    p: &GuiPalette,
) {
    Frame::new()
        .fill(p.bg_surface)
        .stroke(Stroke::new(1.0, p.border_dim))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(8, 6))
        .show(ui, |ui| {
            egui::Grid::new("suncalc_grid_v3")
                .num_columns(2)
                .spacing([8.0, 5.0])
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(t("Tarih (UTC):", "Date (UTC):"))
                            .size(11.5)
                            .color(p.fg_secondary),
                    );
                    ui.add(TextEdit::singleline(&mut st.suncalc.date_ymd).desired_width(120.0));
                    ui.end_row();

                    ui.label(
                        RichText::new(t("Nesne Yuksekligi (m):", "Object Height (m):"))
                            .size(11.5)
                            .color(p.fg_secondary),
                    );
                    ui.add(
                        egui::DragValue::new(&mut st.suncalc.object_height_m)
                            .speed(0.2)
                            .range(0.2..=500.0),
                    );
                    ui.end_row();

                    ui.label(
                        RichText::new(t("Golge Uzunlugu (m):", "Shadow Length (m):"))
                            .size(11.5)
                            .color(p.fg_secondary),
                    );
                    ui.add(
                        egui::DragValue::new(&mut st.suncalc.shadow_length_m)
                            .speed(0.2)
                            .range(0.2..=1000.0),
                    );
                    ui.end_row();

                    ui.label(
                        RichText::new(t("Golge Azimutu:", "Shadow Azimuth:"))
                            .size(11.5)
                            .color(p.fg_secondary),
                    );
                    let mut use_az = st.suncalc.shadow_azimuth_deg.is_some();
                    ui.horizontal(|ui| {
                        if ui.checkbox(&mut use_az, "").changed() {
                            st.suncalc.shadow_azimuth_deg =
                                if use_az { Some(45.0) } else { None };
                        }
                        if let Some(ref mut az) = st.suncalc.shadow_azimuth_deg {
                            ui.add(egui::DragValue::new(az).speed(1.0).range(0.0..=359.9));
                        }
                    });
                    ui.end_row();
                });
        });

    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(t("OLASI CEKIM SAATLERI (UTC)", "CANDIDATE CAPTURE TIMES"))
                .strong()
                .size(11.0)
                .color(p.fg_muted),
        );
        inline_stat(ui, "MATCHES", &format!("{}", matches.len()), p.yellow, p);
    });
    ui.add_space(3.0);

    ScrollArea::vertical()
        .id_salt("suncalc_matches_scroll")
        .show(ui, |ui| {
            if matches.is_empty() {
                ui.label(
                    RichText::new(t(
                        "Bu parametrelerle eslesen gunes acisi yok.",
                        "No matching solar time for current shadow parameters.",
                    ))
                    .size(11.5)
                    .color(p.fg_muted),
                );
            }
            for m in matches.iter().take(12) {
                ui.horizontal(|ui| {
                    pill(ui, &format!("{} UTC", m.utc_hhmm), p.bg_primary, p.yellow);
                    ui.label(
                        RichText::new(format!(
                            "El {:.1} | ShAz {:.1} | Exp {:.2}m | Err {:.1}%",
                            m.elevation_deg, m.shadow_azimuth_deg, m.expected_shadow_m, m.error_pct
                        ))
                        .monospace()
                        .size(11.0)
                        .color(p.fg_primary),
                    );
                });
                ui.add_space(2.0);
            }
        });
}

fn render_great_circle_los_tab(ui: &mut egui::Ui, st: &mut AppState, p: &GuiPalette) {
    let id = egui::Id::unique("calc_geo_los_inputs");
    let mut inp = ui.ctx().data_mut(|d| {
        d.get_temp::<GeoLosInputs>(id).unwrap_or(GeoLosInputs {
            lat_a: st.map_center_lat,
            lon_a: st.map_center_lon,
            alt_a_m: 120.0,
            lat_b: st.map_center_lat + 1.8,
            lon_b: st.map_center_lon + 2.4,
            alt_b_m: 10000.0,
        })
    });

    if let Some(ref r) = st.tactical_ruler {
        inp.lat_a = r.pin_a.0;
        inp.lon_a = r.pin_a.1;
        if let Some(b) = &r.pin_b {
            inp.lat_b = b.0;
            inp.lon_b = b.1;
        }
    }

    let dist_km = haversine_km(inp.lat_a, inp.lon_a, inp.lat_b, inp.lon_b);
    let dist_nm = haversine_nm(inp.lat_a, inp.lon_a, inp.lat_b, inp.lon_b);
    let brg_ab = initial_bearing_deg(inp.lat_a, inp.lon_a, inp.lat_b, inp.lon_b);
    let brg_ba = initial_bearing_deg(inp.lat_b, inp.lon_b, inp.lat_a, inp.lon_a);
    let horizon_km = radar_horizon_km(inp.alt_a_m, inp.alt_b_m);
    let los_clear = dist_km <= horizon_km;

    ui.columns(2, |cols| {
        // Left: Great-Circle & Radar Horizon LOS
        cols[0].vertical(|ui| {
            Frame::new()
                .fill(p.bg_surface)
                .stroke(Stroke::new(1.0, p.border_dim))
                .corner_radius(CornerRadius::same(4))
                .inner_margin(Margin::symmetric(8, 6))
                .show(ui, |ui| {
                    egui::Grid::new("geo_los_grid")
                        .num_columns(4)
                        .spacing([6.0, 5.0])
                        .show(ui, |ui| {
                            ui.label(RichText::new("PT A").monospace().strong().color(p.cyan));
                            ui.add(egui::DragValue::new(&mut inp.lat_a).speed(0.05).prefix("Lat "));
                            ui.add(egui::DragValue::new(&mut inp.lon_a).speed(0.05).prefix("Lon "));
                            ui.add(
                                egui::DragValue::new(&mut inp.alt_a_m)
                                    .speed(5.0)
                                    .range(0.0..=50000.0)
                                    .suffix("m"),
                            );
                            ui.end_row();

                            ui.label(RichText::new("PT B").monospace().strong().color(p.yellow));
                            ui.add(egui::DragValue::new(&mut inp.lat_b).speed(0.05).prefix("Lat "));
                            ui.add(egui::DragValue::new(&mut inp.lon_b).speed(0.05).prefix("Lon "));
                            ui.add(
                                egui::DragValue::new(&mut inp.alt_b_m)
                                    .speed(25.0)
                                    .range(0.0..=50000.0)
                                    .suffix("m"),
                            );
                            ui.end_row();
                        });
                });

            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                inline_stat(ui, "RANGE", &format!("{:.1} km", dist_km), p.cyan, p);
                inline_stat(ui, "NM", &format!("{:.1} NM", dist_nm), p.fg_primary, p);
                inline_stat(ui, "BRG A->B", &format!("{:05.1} deg", brg_ab), p.yellow, p);
                inline_stat(ui, "BACK AZ", &format!("{:05.1} deg", brg_ba), p.fg_secondary, p);
            });
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                inline_stat(
                    ui,
                    "4/3 LOS HORIZON",
                    &format!("{:.1} km", horizon_km),
                    p.green,
                    p,
                );
                pill(
                    ui,
                    if los_clear {
                        "WITHIN RADAR LOS"
                    } else {
                        "BEYOND HORIZON"
                    },
                    p.bg_primary,
                    if los_clear { p.green } else { p.red },
                );
            });

            // Radar LOS curve vs altitude
            ui.add_space(6.0);
            let pts: Vec<[f64; 2]> = (0..=40)
                .map(|i| {
                    let alt_m = (i as f64) * 400.0;
                    [alt_m, radar_horizon_km(inp.alt_a_m, alt_m)]
                })
                .collect();
            Plot::new("los_horizon_curve")
                .height(ui.available_height().clamp(120.0, 220.0))
                .x_axis_label("Target Altitude (m)")
                .y_axis_label("4/3 Horizon (km)")
                .show(ui, |plot_ui| {
                    plot_ui.line(
                        Line::new("Radar LOS (km)", PlotPoints::new(pts))
                            .color(p.cyan)
                            .width(2.0),
                    );
                    plot_ui.hline(
                        HLine::new("Path Range", dist_km)
                            .color(if los_clear { p.green } else { p.red })
                            .style(LineStyle::dashed_loose()),
                    );
                });
        });

        // Right: Tactical Numeric Calculator
        cols[1].vertical(|ui| {
            Frame::new()
                .fill(p.bg_primary)
                .stroke(Stroke::new(1.0, p.border_dim))
                .corner_radius(CornerRadius::same(4))
                .inner_margin(Margin::symmetric(8, 6))
                .show(ui, |ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(&st.calculator.display)
                                .monospace()
                                .strong()
                                .size(20.0)
                                .color(p.yellow),
                        );
                    });
                });
            ui.add_space(4.0);

            let rows = [
                ["7", "8", "9", "/"],
                ["4", "5", "6", "*"],
                ["1", "2", "3", "-"],
                ["0", ".", "=", "+"],
                ["C", "DEL", "+/-", "%"],
            ];
            for r in rows {
                ui.horizontal(|ui| {
                    for btn in r {
                        if ui
                            .add_sized(
                                Vec2::new(56.0, 28.0),
                                egui::Button::new(
                                    RichText::new(btn).monospace().strong().size(12.5),
                                ),
                            )
                            .clicked()
                        {
                            apply_calc_button(st, btn);
                        }
                    }
                });
            }
            ui.add_space(4.0);
            ScrollArea::vertical()
                .id_salt("calc_history_scroll_v3")
                .max_height(110.0)
                .show(ui, |ui| {
                    for h in st.calculator.history.iter().rev().take(10) {
                        ui.label(
                            RichText::new(h)
                                .monospace()
                                .size(10.5)
                                .color(p.fg_secondary),
                        );
                    }
                });
        });
    });

    ui.ctx().data_mut(|d| d.insert_temp(id, inp));
}

fn render_rf_link_budget_tab(ui: &mut egui::Ui, st: &mut AppState, p: &GuiPalette) {
    let id = egui::Id::unique("calc_rf_budget_inputs");
    let mut rf = ui.ctx().data_mut(|d| {
        d.get_temp::<RfBudgetInputs>(id).unwrap_or(RfBudgetInputs {
            freq_mhz: 1575.42,
            tx_dbm: 43.0,
            tx_gain_dbi: 12.0,
            rx_gain_dbi: 3.0,
            dist_km: 120.0,
            bw_khz: 24.0,
        })
    });

    let f_mhz = rf.freq_mhz.max(0.001);
    let d_km = rf.dist_km.max(0.001);
    let wavelength_m = 299.792458 / f_mhz;
    let fspl_db = 32.44 + 20.0 * f_mhz.log10() + 20.0 * d_km.log10();
    let eirp_dbm = rf.tx_dbm + rf.tx_gain_dbi;
    let rx_dbm = eirp_dbm - fspl_db + rf.rx_gain_dbi;
    let noise_floor_dbm = -174.0 + 10.0 * (rf.bw_khz.max(0.1) * 1000.0).log10();
    let snr_db = rx_dbm - noise_floor_dbm;
    let fresnel_r1_m = 17.32 * (d_km / (4.0 * (f_mhz / 1000.0))).sqrt();

    ui.columns(2, |cols| {
        cols[0].vertical(|ui| {
            Frame::new()
                .fill(p.bg_surface)
                .stroke(Stroke::new(1.0, p.border_dim))
                .corner_radius(CornerRadius::same(4))
                .inner_margin(Margin::symmetric(8, 6))
                .show(ui, |ui| {
                    egui::Grid::new("rf_budget_grid")
                        .num_columns(2)
                        .spacing([8.0, 5.0])
                        .show(ui, |ui| {
                            ui.label(RichText::new("Freq (MHz):").size(11.5).color(p.fg_secondary));
                            ui.add(
                                egui::DragValue::new(&mut rf.freq_mhz)
                                    .speed(1.0)
                                    .range(0.1..=90000.0),
                            );
                            ui.end_row();

                            ui.label(RichText::new("Tx Power (dBm):").size(11.5).color(p.fg_secondary));
                            ui.add(
                                egui::DragValue::new(&mut rf.tx_dbm)
                                    .speed(0.5)
                                    .range(-30.0..=90.0),
                            );
                            ui.end_row();

                            ui.label(RichText::new("Tx / Rx Gain (dBi):").size(11.5).color(p.fg_secondary));
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::DragValue::new(&mut rf.tx_gain_dbi)
                                        .speed(0.5)
                                        .range(-10.0..=60.0),
                                );
                                ui.add(
                                    egui::DragValue::new(&mut rf.rx_gain_dbi)
                                        .speed(0.5)
                                        .range(-10.0..=60.0),
                                );
                            });
                            ui.end_row();

                            ui.label(RichText::new("Path Range (km):").size(11.5).color(p.fg_secondary));
                            ui.add(
                                egui::DragValue::new(&mut rf.dist_km)
                                    .speed(1.0)
                                    .range(0.05..=40000.0),
                            );
                            ui.end_row();

                            ui.label(RichText::new("IF Bandwidth (kHz):").size(11.5).color(p.fg_secondary));
                            ui.add(
                                egui::DragValue::new(&mut rf.bw_khz)
                                    .speed(0.5)
                                    .range(0.1..=20000.0),
                            );
                            ui.end_row();
                        });
                });

            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                inline_stat(ui, "LAMBDA", &format!("{:.4} m", wavelength_m), p.cyan, p);
                inline_stat(ui, "FSPL", &format!("{:.1} dB", fspl_db), p.yellow, p);
                inline_stat(ui, "RX PWR", &format!("{:.1} dBm", rx_dbm), p.fg_primary, p);
                inline_stat(
                    ui,
                    "SNR",
                    &format!("{:.1} dB", snr_db),
                    if snr_db >= 10.0 { p.green } else { p.red },
                    p,
                );
                inline_stat(ui, "FRESNEL R1", &format!("{:.1} m", fresnel_r1_m), p.magenta, p);
            });
        });

        // Right: FSPL vs Distance Curve + Unit Converter
        cols[1].vertical(|ui| {
            let fspl_pts: Vec<[f64; 2]> = (1..=40)
                .map(|i| {
                    let r = (i as f64) * (d_km * 2.0 / 40.0).max(1.0);
                    let loss = 32.44 + 20.0 * f_mhz.log10() + 20.0 * r.log10();
                    [r, eirp_dbm - loss + rf.rx_gain_dbi]
                })
                .collect();

            Plot::new("rf_rx_power_curve")
                .height(150.0)
                .x_axis_label("Distance (km)")
                .y_axis_label("Rx Power (dBm)")
                .show(ui, |plot_ui| {
                    plot_ui.line(
                        Line::new("Rx Power (dBm)", PlotPoints::new(fspl_pts))
                            .color(p.green)
                            .width(2.0),
                    );
                    plot_ui.hline(
                        HLine::new("Noise Floor", noise_floor_dbm)
                            .color(p.red)
                            .style(LineStyle::dashed_loose()),
                    );
                });

            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                for (idx, lbl) in [
                    (0, "kt -> km/h"),
                    (1, "NM -> km"),
                    (2, "ft -> m"),
                    (3, "MHz -> m"),
                    (4, "Ant m -> LOS"),
                ] {
                    if ui
                        .selectable_label(st.calculator.conv_mode == idx, lbl)
                        .clicked()
                    {
                        st.calculator.conv_mode = idx;
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.add(TextEdit::singleline(&mut st.calculator.conv_input).desired_width(110.0));
                if let Ok(v) = st
                    .calculator
                    .conv_input
                    .trim()
                    .replace(',', ".")
                    .parse::<f64>()
                {
                    let res = match st.calculator.conv_mode {
                        0 => format!("{:.2} kts = {:.2} km/h = {:.2} m/s", v, v * 1.852, v * 0.514444),
                        1 => format!("{:.2} NM = {:.2} km = {:.2} mi", v, v * 1.852, v * 1.15078),
                        2 => format!("{:.0} ft = {:.1} m (FL{:03.0})", v, v * 0.3048, v / 100.0),
                        3 => {
                            if v > 0.0 {
                                format!("{:.3} MHz -> {:.3} m", v, 299.792458 / v)
                            } else {
                                "MHz > 0".into()
                            }
                        }
                        _ => format!("h={:.1}m -> {:.1} km", v, 4.12 * v.max(0.0).sqrt()),
                    };
                    st.calculator.conv_result = res.clone();
                    ui.label(RichText::new(res).monospace().strong().size(11.5).color(p.green));
                }
            });
        });
    });

    ui.ctx().data_mut(|d| d.insert_temp(id, rf));
}

fn apply_calc_button(st: &mut AppState, btn: &str) {
    match btn {
        "C" => st.calc_input_char('c'),
        "DEL" => {
            st.calculator.display.pop();
            if st.calculator.display.is_empty() {
                st.calculator.display = "0".into();
            }
        }
        "+/-" => {
            if let Ok(v) = st.calculator.display.parse::<f64>() {
                st.calculator.display = format!("{}", -v);
            }
        }
        "%" => {
            if let Ok(v) = st.calculator.display.parse::<f64>() {
                st.calculator.display = format!("{}", v / 100.0);
            }
        }
        ch => {
            if let Some(c) = ch.chars().next() {
                st.calc_input_char(c);
            }
        }
    }
}

fn parse_hhmm_utc_hours(hhmm: &str) -> Option<f64> {
    let clean = hhmm.trim().trim_end_matches('Z');
    let (h_str, m_str) = clean.split_once(':')?;
    let h: f64 = h_str.parse().ok()?;
    let m: f64 = m_str.parse().ok()?;
    Some(h + m / 60.0)
}
