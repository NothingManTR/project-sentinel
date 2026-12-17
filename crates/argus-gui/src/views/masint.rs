use crate::icons::{icon_button, Icon};
use crate::theme::GuiPalette;
use crate::widgets::{inline_stat, pane_toolbar};
use argus_core::i18n::t;
use argus_core::state::AppState;
use argus_core::thermal_escalation::ThermalStatus;
use eframe::egui::{self, Color32, RichText, Sense, Vec2};
use egui_extras::{Column, TableBuilder};
use egui_plot::{Bar, BarChart, GridMark, HLine, Legend, MarkerShape, Plot, PlotPoints, Points};

#[derive(Clone, Copy)]
enum SevLevel {
    Critical,
    Warning,
    Advisory,
    Normal,
}

impl SevLevel {
    fn color(self, p: &GuiPalette) -> Color32 {
        match self {
            SevLevel::Critical => p.red,
            SevLevel::Warning => p.yellow,
            SevLevel::Advisory => p.cyan,
            SevLevel::Normal => p.green,
        }
    }
}

struct MasintRow {
    time: String,
    event_region: String,
    metric: String,
    sev: SevLevel,
    coords: Option<(f64, f64, f64)>,
}

pub fn render_masint_view(ui: &mut egui::Ui, st: &mut AppState, p: &GuiPalette) {
    if st.masint_tab == 5 {
        let ctx = ui.ctx().clone();
        crate::views::cctv_wall::render_cctv_wall_view(ui, &ctx, st, p);
        return;
    }

    let active_tab = if st.masint_tab <= 2 { st.masint_tab } else { 2 };

    // Single 28px Micro-Toolbar
    pane_toolbar(ui, p, |ui| {
        let avail_w = ui.available_width();
        if icon_button(
            ui,
            Icon::Seismic,
            t("Sismik/Termal", "Seismic/Thermal"),
            p.cyan,
            active_tab == 0,
        )
        .clicked()
        {
            st.masint_tab = 0;
        }
        if icon_button(
            ui,
            Icon::Shield,
            t("CBRN/Şebeke", "CBRN/Grid"),
            p.green,
            active_tab == 1,
        )
        .clicked()
        {
            st.masint_tab = 1;
        }
        if icon_button(
            ui,
            Icon::Alert,
            t("Afet/Hava", "Disasters/Gaps"),
            p.yellow,
            active_tab == 2,
        )
        .clicked()
        {
            st.masint_tab = 2;
        }

        if avail_w >= 540.0 {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                match active_tab {
                    0 => {
                        inline_stat(
                            ui,
                            "THM",
                            &(st.thermal_clusters.len() + st.firms_fires.len()).to_string(),
                            p.yellow,
                            p,
                        );
                        inline_stat(ui, "EQ", &st.earthquakes.len().to_string(), p.cyan, p);
                    }
                    1 => {
                        if let Some(ref sw) = st.solar_weather {
                            inline_stat(
                                ui,
                                "KP",
                                &format!("{:.1}", sw.kp_index),
                                if sw.kp_index >= 5.0 { p.red } else { p.green },
                                p,
                            );
                        }
                        inline_stat(ui, "GNSS", &st.gnss_grid.len().to_string(), p.yellow, p);
                        inline_stat(
                            ui,
                            "CBRN",
                            &st.radiation_measurements.len().to_string(),
                            p.green,
                            p,
                        );
                    }
                    _ => {
                        inline_stat(ui, "METAR", &st.metar_reports.len().to_string(), p.cyan, p);
                        inline_stat(
                            ui,
                            "EVT",
                            &(st.cyclones.len()
                                + st.natural_events.len()
                                + st.airspace_warnings.len())
                            .to_string(),
                            p.yellow,
                            p,
                        );
                    }
                }
            });
        }
    });

    match active_tab {
        0 => render_seismic_thermal_view(ui, st, p),
        1 => render_cbrn_grid_view(ui, st, p),
        _ => render_disasters_gaps_view(ui, st, p),
    }
}

fn render_seismic_thermal_view(ui: &mut egui::Ui, st: &mut AppState, p: &GuiPalette) {
    let avail_h = ui.available_height().max(180.0);
    let plot_h = (avail_h * 0.42).clamp(110.0, 230.0);

    let mut major_pts: Vec<[f64; 2]> = Vec::new();
    let mut mod_pts: Vec<[f64; 2]> = Vec::new();
    let mut minor_pts: Vec<[f64; 2]> = Vec::new();
    for eq in st.earthquakes.iter() {
        let pt = [eq.depth_km.max(0.0), eq.mag];
        if eq.mag >= 5.0 {
            major_pts.push(pt);
        } else if eq.mag >= 4.0 {
            mod_pts.push(pt);
        } else {
            minor_pts.push(pt);
        }
    }

    Plot::new("masint_seismic_scatter")
        .height(plot_h)
        .x_axis_label(t("Derinlik (km)", "Depth (km)"))
        .y_axis_label(t("Büyüklük (M)", "Magnitude (M)"))
        .legend(Legend::default())
        .include_x(0.0)
        .include_y(2.0)
        .include_y(7.0)
        .show(ui, |plot_ui| {
            plot_ui.hline(
                HLine::new("M5.0", 5.0)
                    .color(Color32::from_rgba_unmultiplied(
                        p.red.r(),
                        p.red.g(),
                        p.red.b(),
                        150,
                    ))
                    .width(1.0),
            );
            if !minor_pts.is_empty() {
                plot_ui.points(
                    Points::new("M < 4.0", PlotPoints::new(minor_pts))
                        .color(p.cyan)
                        .radius(3.6)
                        .shape(MarkerShape::Circle)
                        .filled(true),
                );
            }
            if !mod_pts.is_empty() {
                plot_ui.points(
                    Points::new("M 4.0-4.9", PlotPoints::new(mod_pts))
                        .color(p.yellow)
                        .radius(4.8)
                        .shape(MarkerShape::Circle)
                        .filled(true),
                );
            }
            if !major_pts.is_empty() {
                plot_ui.points(
                    Points::new("M >= 5.0", PlotPoints::new(major_pts))
                        .color(p.red)
                        .radius(6.5)
                        .shape(MarkerShape::Diamond)
                        .filled(true),
                );
            }
        });

    ui.add_space(4.0);

    let mut rows: Vec<MasintRow> = Vec::with_capacity(
        st.earthquakes.len() + st.thermal_clusters.len() + st.firms_fires.len().min(30),
    );
    for eq in st.earthquakes.iter() {
        let sev = if eq.mag >= 5.0 {
            SevLevel::Critical
        } else if eq.mag >= 4.0 {
            SevLevel::Warning
        } else {
            SevLevel::Advisory
        };
        rows.push(MasintRow {
            time: eq.time.format("%H:%M").to_string(),
            event_region: eq.place.clone(),
            metric: format!("M{:.1} / {:.0}km", eq.mag, eq.depth_km),
            sev,
            coords: Some((eq.lat, eq.lon, 7.0)),
        });
    }
    for cl in &st.thermal_clusters {
        let sev = match cl.status {
            ThermalStatus::Spike => SevLevel::Critical,
            ThermalStatus::Persistent | ThermalStatus::Elevated => SevLevel::Warning,
            ThermalStatus::Normal => SevLevel::Advisory,
        };
        rows.push(MasintRow {
            time: "THERM".to_string(),
            event_region: format!("{} ({})", cl.region_label, cl.context.label()),
            metric: format!("{:.0}MW Z{:.1}", cl.total_frp_mw, cl.z_score),
            sev,
            coords: Some((cl.lat, cl.lon, 8.0)),
        });
    }
    for f in st.firms_fires.iter().take(30) {
        let sev = if f.brightness >= 360.0 {
            SevLevel::Critical
        } else {
            SevLevel::Warning
        };
        rows.push(MasintRow {
            time: f.acq_time.clone(),
            event_region: format!("FIRMS {} ({:.2}, {:.2})", f.satellite, f.lat, f.lon),
            metric: format!("{:.0}K ({})", f.brightness, f.confidence),
            sev,
            coords: Some((f.lat, f.lon, 9.0)),
        });
    }

    render_masint_table(ui, st, &rows, p);
}

fn render_cbrn_grid_view(ui: &mut egui::Ui, st: &mut AppState, p: &GuiPalette) {
    let avail_h = ui.available_height().max(180.0);
    let plot_h = (avail_h * 0.40).clamp(105.0, 210.0);

    let mut rad_bins = [0u32; 4]; // <60, 60-120, 120-250, >250
    for r in st.radiation_measurements.iter() {
        let idx = if r.value < 60.0 {
            0
        } else if r.value < 120.0 {
            1
        } else if r.value < 250.0 {
            2
        } else {
            3
        };
        rad_bins[idx] += 1;
    }

    const RAD_LABELS: [&str; 4] = ["<60", "60-120", "120-250", "250+"];
    let bars: Vec<Bar> = (0..4)
        .map(|i| Bar::new(i as f64, rad_bins[i] as f64).name(RAD_LABELS[i]).width(0.55))
        .collect();
    let chart = BarChart::new(t("Radyasyon CPM/nSv", "Radiation Levels"), bars)
        .color(p.green)
        .width(0.55);

    Plot::new("masint_cbrn_bars")
        .height(plot_h)
        .allow_zoom(false)
        .allow_drag(false)
        .allow_scroll(false)
        .include_x(-0.6)
        .include_x(3.6)
        .include_y(0.0)
        .x_grid_spacer(|_| {
            (0..4)
                .map(|i| GridMark {
                    value: i as f64,
                    step_size: 1.0,
                })
                .collect()
        })
        .x_axis_formatter(|mark, _| {
            let idx = mark.value.round() as isize;
            if (0..4).contains(&idx) && (mark.value - idx as f64).abs() < 0.05 {
                RAD_LABELS[idx as usize].to_string()
            } else {
                String::new()
            }
        })
        .show(ui, |plot_ui| {
            plot_ui.bar_chart(chart);
        });

    ui.add_space(4.0);

    let mut rows: Vec<MasintRow> = Vec::new();
    if let Some(ref sw) = st.solar_weather {
        rows.push(MasintRow {
            time: sw.updated.format("%H:%M").to_string(),
            event_region: format!("NOAA SWPC ({})", sw.storm_level),
            metric: format!("Kp {:.1} | {}", sw.kp_index, sw.flare_class),
            sev: if sw.kp_index >= 5.0 {
                SevLevel::Critical
            } else if sw.kp_index >= 4.0 {
                SevLevel::Warning
            } else {
                SevLevel::Normal
            },
            coords: None,
        });
    }
    for r in st.radiation_measurements.iter().take(60) {
        let sev = if r.value > 180.0 {
            SevLevel::Critical
        } else if r.value > 120.0 {
            SevLevel::Warning
        } else {
            SevLevel::Normal
        };
        rows.push(MasintRow {
            time: r
                .captured_at
                .map(|ts| ts.format("%H:%M").to_string())
                .unwrap_or_else(|| "LIVE".to_string()),
            event_region: r
                .location_name
                .clone()
                .unwrap_or_else(|| format!("{:.2}, {:.2}", r.lat, r.lon)),
            metric: format!("{:.1} {}", r.value, r.unit),
            sev,
            coords: Some((r.lat, r.lon, 8.0)),
        });
    }
    for g in st.gnss_grid.iter().take(40) {
        let sev = match g.severity {
            3 => SevLevel::Critical,
            2 => SevLevel::Warning,
            _ => SevLevel::Advisory,
        };
        rows.push(MasintRow {
            time: "GNSS".to_string(),
            event_region: format!("NIC/NACp Cell {:.1}°, {:.1}°", g.lat, g.lon),
            metric: format!("{:.0}% ({}/{})", g.degraded_pct, g.degraded_aircraft, g.total_aircraft),
            sev,
            coords: Some((g.lat, g.lon, 6.0)),
        });
    }
    for inf in st.infra_sites.iter().take(25) {
        rows.push(MasintRow {
            time: inf.kind.clone(),
            event_region: format!("{} ({})", inf.name, inf.country),
            metric: inf.capacity_note.clone(),
            sev: SevLevel::Advisory,
            coords: Some((inf.lat, inf.lon, 9.0)),
        });
    }

    render_masint_table(ui, st, &rows, p);
}

fn render_disasters_gaps_view(ui: &mut egui::Ui, st: &mut AppState, p: &GuiPalette) {
    let avail_h = ui.available_height().max(180.0);
    let plot_h = (avail_h * 0.40).clamp(105.0, 210.0);

    let counts = [
        st.cyclones.len() as f64,
        st.natural_events.len() as f64,
        st.fire_perimeters.len() as f64,
        st.airspace_warnings.len() as f64,
        st.metar_reports.len() as f64,
    ];
    const CATS: [&str; 5] = ["Cyclones", "GDACS/EONET", "Wildfires", "NOTAM/SIGMET", "METAR"];
    let bars: Vec<Bar> = (0..5)
        .map(|i| Bar::new(i as f64, counts[i]).name(CATS[i]).width(0.55))
        .collect();
    let chart = BarChart::new(t("Aktif Olaylar", "Active Events"), bars)
        .color(p.yellow)
        .width(0.55);

    Plot::new("masint_disasters_bars")
        .height(plot_h)
        .allow_zoom(false)
        .allow_drag(false)
        .allow_scroll(false)
        .include_x(-0.6)
        .include_x(4.6)
        .include_y(0.0)
        .x_grid_spacer(|_| {
            (0..5)
                .map(|i| GridMark {
                    value: i as f64,
                    step_size: 1.0,
                })
                .collect()
        })
        .x_axis_formatter(|mark, _| {
            let idx = mark.value.round() as isize;
            if (0..5).contains(&idx) && (mark.value - idx as f64).abs() < 0.05 {
                CATS[idx as usize].to_string()
            } else {
                String::new()
            }
        })
        .show(ui, |plot_ui| {
            plot_ui.bar_chart(chart);
        });

    ui.add_space(4.0);

    let mut rows: Vec<MasintRow> = Vec::new();
    for cyc in &st.cyclones {
        rows.push(MasintRow {
            time: cyc.basin.clone(),
            event_region: format!("{} ({})", cyc.name, cyc.category),
            metric: format!("{} kts", cyc.max_wind_kts),
            sev: SevLevel::Critical,
            coords: Some((cyc.lat, cyc.lon, 5.5)),
        });
    }
    for ne in &st.natural_events {
        let sev = match ne.alert_level.as_str() {
            "RED" => SevLevel::Critical,
            "ORANGE" => SevLevel::Warning,
            _ => SevLevel::Advisory,
        };
        rows.push(MasintRow {
            time: ne.source.clone(),
            event_region: ne.title.clone(),
            metric: ne.category.clone(),
            sev,
            coords: Some((ne.lat, ne.lon, 6.0)),
        });
    }
    for fp in &st.fire_perimeters {
        rows.push(MasintRow {
            time: "FIRE".to_string(),
            event_region: fp.name.clone(),
            metric: format!("{:.0} ac", fp.acres),
            sev: SevLevel::Warning,
            coords: Some((fp.center_lat, fp.center_lon, 9.0)),
        });
    }
    for w in &st.airspace_warnings {
        rows.push(MasintRow {
            time: w.kind.clone(),
            event_region: format!("{} - {}", w.fir_or_zone, w.hazard),
            metric: w
                .top_fl
                .map(|fl| format!("FL{}", fl))
                .unwrap_or_else(|| "SIGMET".to_string()),
            sev: SevLevel::Warning,
            coords: Some((w.center_lat, w.center_lon, 6.0)),
        });
    }
    for m in &st.metar_reports {
        let sev = match m.flight_cat.as_str() {
            "LIFR" => SevLevel::Critical,
            "IFR" => SevLevel::Warning,
            "MVFR" => SevLevel::Advisory,
            _ => SevLevel::Normal,
        };
        rows.push(MasintRow {
            time: m.icao.clone(),
            event_region: m.name.clone(),
            metric: m.flight_cat.clone(),
            sev,
            coords: Some((m.lat, m.lon, 8.5)),
        });
    }

    render_masint_table(ui, st, &rows, p);
}

fn render_masint_table(
    ui: &mut egui::Ui,
    st: &mut AppState,
    rows: &[MasintRow],
    p: &GuiPalette,
) {
    if rows.is_empty() {
        ui.centered_and_justified(|ui| {
            ui.label(
                RichText::new(t(
                    "Bu sensör kategorisinde henüz canlı olay yok.",
                    "No live events in this sensor discipline yet.",
                ))
                .size(11.5)
                .color(p.fg_muted),
            );
        });
        return;
    }

    let mut focus: Option<(f64, f64, f64)> = None;
    TableBuilder::new(ui)
        .striped(true)
        .resizable(true)
        .column(Column::initial(64.0).at_least(50.0))
        .column(Column::remainder().at_least(120.0))
        .column(Column::initial(96.0).at_least(72.0))
        .column(Column::initial(26.0))
        .header(22.0, |mut h| {
            h.col(|ui| {
                ui.label(RichText::new(t("Zaman", "Time")).size(10.5).color(p.fg_muted));
            });
            h.col(|ui| {
                ui.label(RichText::new(t("Olay / Bölge", "Event / Region")).size(10.5).color(p.fg_muted));
            });
            h.col(|ui| {
                ui.label(RichText::new(t("Ölçüm", "Mag / Metric")).size(10.5).color(p.fg_muted));
            });
            h.col(|ui| {
                ui.label(RichText::new("Sev").size(10.5).color(p.fg_muted));
            });
        })
        .body(|body| {
            body.rows(22.0, rows.len(), |mut row| {
                let item = &rows[row.index()];
                let sev_col = item.sev.color(p);
                row.col(|ui| {
                    ui.label(
                        RichText::new(&item.time)
                            .monospace()
                            .size(10.5)
                            .color(p.fg_muted),
                    );
                });
                row.col(|ui| {
                    let resp = ui.add(
                        egui::Button::new(
                            RichText::new(&item.event_region)
                                .size(11.5)
                                .color(p.fg_primary),
                        )
                        .frame(false)
                        .truncate(),
                    );
                    if resp.clicked() {
                        if let Some(c) = item.coords {
                            focus = Some(c);
                        }
                    }
                });
                row.col(|ui| {
                    ui.label(
                        RichText::new(&item.metric)
                            .monospace()
                            .size(11.0)
                            .color(sev_col),
                    );
                });
                row.col(|ui| {
                    let (dot_rect, _) = ui.allocate_exact_size(Vec2::new(16.0, 18.0), Sense::hover());
                    ui.painter().circle_filled(dot_rect.center(), 4.0, sev_col);
                });
            });
        });

    if let Some((lat, lon, zoom)) = focus {
        st.map_center_lat = lat;
        st.map_center_lon = lon;
        st.map_zoom = zoom;
    }
}
