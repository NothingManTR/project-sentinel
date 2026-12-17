use crate::icons::{icon_button, Icon};
use crate::theme::GuiPalette;
use crate::views::GuiLocalState;
use crate::widgets::{card_frame, inline_stat, pane_toolbar, pill};
use argus_core::i18n::t;
use argus_core::state::AppState;
use argus_core::types::SatellitePass;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Mesh, Pos2, Rect, RichText, ScrollArea, Sense,
    Shape, Stroke, TextEdit, Vec2,
};
use egui_extras::{Column, TableBuilder};

const REGIME_LABELS: [&str; 6] = ["All", "LEO", "MEO", "GEO", "Starlink", "Mil/Recon"];

fn is_mil_recon_sat(sat: &SatellitePass, st: &AppState) -> bool {
    if st.recon_windows.iter().any(|rw| rw.norad_id == sat.norad_id) {
        return true;
    }
    let up = sat.name.to_ascii_uppercase();
    [
        "USA ",
        "USA-",
        "NROL",
        "COSMOS",
        "YAOGAN",
        "LACROSSE",
        "KEYHOLE",
        "IGS",
        "OFEQ",
        "SAR-",
        "MENTOR",
        "ORION",
        "NOSS",
        "DSP ",
        "SBIRS",
        "MUOS",
        "AEHF",
        "MILSTAR",
        "SJ-",
        "RECON",
    ]
    .iter()
    .any(|kw| up.contains(kw))
}

fn matches_regime(sat: &SatellitePass, regime_idx: usize, st: &AppState) -> bool {
    match regime_idx {
        1 => sat.alt_km < 2000.0,
        2 => (2000.0..30_000.0).contains(&sat.alt_km),
        3 => sat.alt_km >= 30_000.0,
        4 => sat.name.to_ascii_uppercase().contains("STARLINK"),
        5 => is_mil_recon_sat(sat, st),
        _ => true,
    }
}

pub fn render_satint_view(
    ui: &mut egui::Ui,
    st: &mut AppState,
    local: &mut GuiLocalState,
    p: &GuiPalette,
) {
    let regime_id = egui::Id::unique("satint_regime_filter");
    let mut regime_idx = ui
        .ctx()
        .data(|d| d.get_temp::<usize>(regime_id))
        .unwrap_or(0)
        .min(REGIME_LABELS.len() - 1);

    let q = local.sat_search.trim().to_lowercase();
    let filtered: Vec<SatellitePass> = st
        .satellites
        .iter()
        .filter(|s| {
            matches_regime(s, regime_idx, st)
                && (q.is_empty()
                    || s.name.to_lowercase().contains(&q)
                    || s.norad_id.to_string().contains(&q))
        })
        .cloned()
        .collect();
    let visible_cnt = filtered.iter().filter(|s| s.el_deg > 0.0).count();

    // Single 28px Micro-Toolbar
    pane_toolbar(ui, p, |ui| {
        let avail_w = ui.available_width();
        ui.add(
            TextEdit::singleline(&mut local.sat_search)
                .hint_text(t("Uydu / NORAD...", "Search sat / NORAD..."))
                .desired_width(if avail_w < 500.0 { 98.0 } else { 130.0 }),
        );

        egui::ComboBox::from_id_salt("satint_regime_combo")
            .selected_text(REGIME_LABELS[regime_idx])
            .width(86.0)
            .show_ui(ui, |ui| {
                for (idx, lbl) in REGIME_LABELS.iter().enumerate() {
                    if ui.selectable_label(regime_idx == idx, *lbl).clicked() {
                        regime_idx = idx;
                        ui.ctx().data_mut(|d| d.insert_temp(regime_id, regime_idx));
                    }
                }
            });

        if icon_button(
            ui,
            Icon::Radar,
            t("Polar", "Orbital Polar"),
            p.green,
            local.sat_sub_tab == 0,
        )
        .clicked()
        {
            local.sat_sub_tab = 0;
        }
        if icon_button(
            ui,
            Icon::Satellite,
            t("Katalog", "Catalog Table"),
            p.cyan,
            local.sat_sub_tab == 1,
        )
        .clicked()
        {
            local.sat_sub_tab = 1;
        }
        if avail_w >= 620.0
            && icon_button(
                ui,
                Icon::Compass,
                t("Keşif/DSN", "Recon/DSN"),
                p.magenta,
                local.sat_sub_tab == 2,
            )
            .clicked()
        {
            local.sat_sub_tab = 2;
        }

        if avail_w >= 520.0 {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                inline_stat(ui, "VIS", &visible_cnt.to_string(), p.green, p);
                inline_stat(ui, "SAT", &filtered.len().to_string(), p.cyan, p);
            });
        }
    });

    match local.sat_sub_tab {
        0 => render_polar_observatory(ui, st, &filtered, p),
        1 => render_catalog_table(ui, st, &filtered, p),
        _ => render_recon_and_dsn_tab(ui, st, p),
    }
}

fn render_polar_observatory(
    ui: &mut egui::Ui,
    st: &mut AppState,
    filtered: &[SatellitePass],
    p: &GuiPalette,
) {
    let avail_w = ui.available_width();
    if avail_w >= 600.0 {
        let polar_w = (avail_w * 0.46).clamp(240.0, 440.0);
        let table_w = (avail_w - polar_w - 8.0).max(220.0);
        let avail_h = ui.available_height().max(220.0);
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(polar_w, avail_h),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    draw_polar_scope(ui, st, filtered, p);
                },
            );
            ui.add_space(6.0);
            ui.allocate_ui_with_layout(
                Vec2::new(table_w, avail_h),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    render_catalog_table(ui, st, filtered, p);
                },
            );
        });
    } else {
        draw_polar_scope(ui, st, filtered, p);
    }
}

fn render_catalog_table(
    ui: &mut egui::Ui,
    st: &mut AppState,
    filtered: &[SatellitePass],
    p: &GuiPalette,
) {
    if filtered.is_empty() {
        ui.centered_and_justified(|ui| {
            ui.label(
                RichText::new(t("Eşleşen uydu yok.", "No matching satellites."))
                    .size(12.0)
                    .color(p.fg_muted),
            );
        });
        return;
    }

    let mut pick: Option<(String, f64, f64)> = None;
    TableBuilder::new(ui)
        .striped(true)
        .resizable(true)
        .column(Column::initial(64.0).at_least(54.0))
        .column(Column::initial(150.0).at_least(100.0))
        .column(Column::initial(68.0))
        .column(Column::initial(68.0))
        .column(Column::remainder())
        .header(22.0, |mut h| {
            h.col(|ui| {
                ui.label(RichText::new("NORAD").size(10.5).color(p.fg_muted));
            });
            h.col(|ui| {
                ui.label(RichText::new(t("Ad", "Name")).size(10.5).color(p.fg_muted));
            });
            h.col(|ui| {
                ui.label(RichText::new("Alt km").size(10.5).color(p.fg_muted));
            });
            h.col(|ui| {
                ui.label(RichText::new("Vel km/s").size(10.5).color(p.fg_muted));
            });
            h.col(|ui| {
                ui.label(RichText::new("El / Az").size(10.5).color(p.fg_muted));
            });
        })
        .body(|body| {
            body.rows(22.0, filtered.len(), |mut row| {
                let s = &filtered[row.index()];
                let sel = st.selected_target_id.as_deref() == Some(s.name.as_str());
                row.set_selected(sel);

                row.col(|ui| {
                    ui.label(
                        RichText::new(s.norad_id.to_string())
                            .monospace()
                            .size(11.0)
                            .color(p.fg_muted),
                    );
                });
                row.col(|ui| {
                    let name_col = if sel {
                        p.yellow
                    } else if s.el_deg > 0.0 {
                        p.green
                    } else {
                        p.fg_primary
                    };
                    if ui
                        .add(
                            egui::Button::new(RichText::new(&s.name).size(11.5).color(name_col))
                                .frame(false)
                                .truncate(),
                        )
                        .clicked()
                    {
                        pick = Some((s.name.clone(), s.lat, s.lon));
                    }
                });
                row.col(|ui| {
                    ui.label(
                        RichText::new(format!("{:.0}", s.alt_km))
                            .monospace()
                            .size(11.0)
                            .color(p.cyan),
                    );
                });
                row.col(|ui| {
                    ui.label(
                        RichText::new(format!("{:.2}", s.velocity_kms))
                            .monospace()
                            .size(11.0)
                            .color(p.fg_secondary),
                    );
                });
                row.col(|ui| {
                    let el_col = if s.el_deg > 10.0 {
                        p.green
                    } else if s.el_deg > 0.0 {
                        p.cyan
                    } else {
                        p.fg_muted
                    };
                    ui.label(
                        RichText::new(format!("{:+.0}° / {:.0}°", s.el_deg, s.az_deg))
                            .monospace()
                            .size(11.0)
                            .color(el_col),
                    );
                });
            });
        });

    if let Some((name, lat, lon)) = pick {
        st.selected_target_id = Some(name);
        st.map_center_lat = lat;
        st.map_center_lon = lon;
        st.map_zoom = st.map_zoom.max(3.5);
    }
}

/// Projects sub-satellite (lon, lat) at altitude alt_km into observer (az_deg, el_deg).
fn project_lonlat_to_az_el(
    obs_lat_deg: f64,
    obs_lon_deg: f64,
    sat_lon_deg: f64,
    sat_lat_deg: f64,
    alt_km: f64,
) -> Option<(f32, f32)> {
    const RE_KM: f64 = 6371.0;
    let lat1 = obs_lat_deg.to_radians();
    let lat2 = sat_lat_deg.to_radians();
    let dlon = (sat_lon_deg - obs_lon_deg).to_radians();

    let cos_gamma =
        (lat1.sin() * lat2.sin() + lat1.cos() * lat2.cos() * dlon.cos()).clamp(-1.0, 1.0);
    let r_s = RE_KM + alt_km.max(120.0);
    let slant = (RE_KM * RE_KM + r_s * r_s - 2.0 * RE_KM * r_s * cos_gamma)
        .max(1.0)
        .sqrt();
    let sin_el = ((r_s * cos_gamma - RE_KM) / slant).clamp(-1.0, 1.0);
    let el_deg = sin_el.asin().to_degrees();

    if el_deg <= 0.0 {
        return None;
    }

    let y = dlon.sin() * lat2.cos();
    let x = lat1.cos() * lat2.sin() - lat1.sin() * lat2.cos() * dlon.cos();
    let az_deg = y.atan2(x).to_degrees().rem_euclid(360.0);
    Some((az_deg as f32, el_deg as f32))
}

fn polar_to_screen(center: Pos2, radius: f32, az_deg: f32, el_deg: f32) -> Pos2 {
    let r = radius * (1.0 - (el_deg / 90.0).clamp(0.0, 1.0));
    let az = az_deg.to_radians();
    Pos2::new(center.x + r * az.sin(), center.y - r * az.cos())
}

fn draw_polar_scope(
    ui: &mut egui::Ui,
    st: &mut AppState,
    filtered: &[SatellitePass],
    p: &GuiPalette,
) {
    ui.ctx().request_repaint();

    let avail = ui.available_size();
    let alloc_w = avail.x.max(220.0);
    let alloc_h = avail.y.max(220.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(alloc_w, alloc_h), Sense::click());
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, CornerRadius::same(4), p.bg_primary);
    let center = rect.center();
    let radius = (alloc_w.min(alloc_h) * 0.42).max(68.0);

    // Subtle radar disc
    painter.circle_filled(
        center,
        radius,
        Color32::from_rgba_unmultiplied(p.cyan.r(), p.cyan.g(), p.cyan.b(), 8),
    );

    // Subtle animated radar sweep sector
    let t_sec = ui.input(|i| i.time) as f32;
    let sweep_az = (t_sec * 0.75) % std::f32::consts::TAU;
    let wedge_span = 0.65_f32;
    let wedge_steps = 20usize;
    let mut sweep_mesh = Mesh::default();
    let center_col = Color32::from_rgba_unmultiplied(p.green.r(), p.green.g(), p.green.b(), 28);
    sweep_mesh.colored_vertex(center, center_col);
    for i in 0..=wedge_steps {
        let frac = (i as f32) / (wedge_steps as f32);
        let a = sweep_az - wedge_span * (1.0 - frac);
        let alpha = (frac * frac * 54.0) as u8;
        let rim_col = Color32::from_rgba_unmultiplied(p.green.r(), p.green.g(), p.green.b(), alpha);
        let rim_pt = Pos2::new(center.x + radius * a.sin(), center.y - radius * a.cos());
        sweep_mesh.colored_vertex(rim_pt, rim_col);
    }
    for i in 1..=wedge_steps {
        sweep_mesh.add_triangle(0, i as u32, (i + 1) as u32);
    }
    painter.add(Shape::mesh(sweep_mesh));

    let beam_tip = Pos2::new(
        center.x + radius * sweep_az.sin(),
        center.y - radius * sweep_az.cos(),
    );
    painter.line_segment(
        [center, beam_tip],
        Stroke::new(
            1.3,
            Color32::from_rgba_unmultiplied(p.green.r(), p.green.g(), p.green.b(), 175),
        ),
    );

    // 0 / 30 / 60 degree elevation rings
    for (el, lbl) in [(0.0_f32, "0°"), (30.0, "30°"), (60.0, "60°")] {
        let r = radius * (1.0 - el / 90.0);
        painter.circle_stroke(
            center,
            r,
            Stroke::new(
                1.0,
                Color32::from_rgba_unmultiplied(p.border_active.r(), p.border_active.g(), p.border_active.b(), 85),
            ),
        );
        painter.text(
            Pos2::new(center.x + 3.0, center.y - r + 2.0),
            Align2::LEFT_TOP,
            lbl,
            FontId::monospace(8.5),
            p.fg_muted,
        );
    }

    // Crosshairs
    let cross_col = Color32::from_rgba_unmultiplied(p.border_dim.r(), p.border_dim.g(), p.border_dim.b(), 150);
    painter.line_segment(
        [
            Pos2::new(center.x - radius, center.y),
            Pos2::new(center.x + radius, center.y),
        ],
        Stroke::new(0.8, cross_col),
    );
    painter.line_segment(
        [
            Pos2::new(center.x, center.y - radius),
            Pos2::new(center.x, center.y + radius),
        ],
        Stroke::new(0.8, cross_col),
    );

    let mut placed_labels: Vec<Rect> = Vec::new();
    for (dx, dy, lbl) in [(0.0, -1.0, "N"), (1.0, 0.0, "E"), (0.0, 1.0, "S"), (-1.0, 0.0, "W")] {
        let pos = Pos2::new(center.x + dx * (radius + 11.0), center.y + dy * (radius + 11.0));
        painter.text(pos, Align2::CENTER_CENTER, lbl, FontId::monospace(10.0), p.yellow);
        placed_labels.push(Rect::from_center_size(pos, Vec2::new(14.0, 14.0)));
    }

    // Trajectory arcs for visible/selected satellites
    for sat in filtered {
        let sel = st.selected_target_id.as_deref() == Some(sat.name.as_str());
        if !(sel || sat.el_deg > 0.0) || sat.ground_track.len() < 2 {
            continue;
        }
        let arc_pts: Vec<Pos2> = sat
            .ground_track
            .iter()
            .filter_map(|&(lon, lat)| {
                project_lonlat_to_az_el(st.station_lat, st.station_lon, lon, lat, sat.alt_km)
                    .map(|(az, el)| polar_to_screen(center, radius, az, el))
            })
            .collect();
        if arc_pts.len() >= 2 {
            let arc_col = if sel {
                Color32::from_rgba_unmultiplied(p.yellow.r(), p.yellow.g(), p.yellow.b(), 180)
            } else {
                Color32::from_rgba_unmultiplied(p.cyan.r(), p.cyan.g(), p.cyan.b(), 70)
            };
            painter.add(Shape::line(arc_pts, Stroke::new(if sel { 1.5 } else { 0.9 }, arc_col)));
        }
    }

    // Visible satellite blips sorted by priority (selected first, then highest elevation)
    let mut visible: Vec<&SatellitePass> =
        filtered.iter().filter(|s| s.el_deg > 0.0).collect();
    visible.sort_by(|a, b| {
        let a_sel = st.selected_target_id.as_deref() == Some(a.name.as_str());
        let b_sel = st.selected_target_id.as_deref() == Some(b.name.as_str());
        b_sel
            .cmp(&a_sel)
            .then_with(|| b.el_deg.total_cmp(&a.el_deg))
    });

    let click_pos = if resp.clicked() {
        resp.interact_pointer_pos()
    } else {
        None
    };
    let mut clicked_sat: Option<(String, f64, f64)> = None;
    let mut best_click_dist = 14.0_f32;

    for sat in &visible {
        let pt = polar_to_screen(center, radius, sat.az_deg as f32, sat.el_deg as f32);
        let sel = st.selected_target_id.as_deref() == Some(sat.name.as_str());
        let col = if sel {
            p.yellow
        } else if sat.el_deg >= 25.0 {
            p.green
        } else {
            p.cyan
        };

        if let Some(cp) = click_pos {
            let d = pt.distance(cp);
            if d < best_click_dist {
                best_click_dist = d;
                clicked_sat = Some((sat.name.clone(), sat.lat, sat.lon));
            }
        }

        if sel {
            painter.circle_stroke(pt, 7.5, Stroke::new(1.3, p.yellow));
        }
        painter.circle_filled(
            pt,
            if sel { 5.5 } else { 4.2 },
            Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 45),
        );
        painter.circle_filled(pt, if sel { 3.6 } else { 2.5 }, col);

        // Collision-culled label placement
        let galley = painter.layout_no_wrap(sat.name.clone(), FontId::monospace(8.5), col);
        let lsz = galley.size();
        let candidates = [
            Pos2::new(pt.x + 6.0, pt.y - lsz.y * 0.5),
            Pos2::new(pt.x - lsz.x - 6.0, pt.y - lsz.y * 0.5),
            Pos2::new(pt.x - lsz.x * 0.5, pt.y - lsz.y - 6.0),
            Pos2::new(pt.x - lsz.x * 0.5, pt.y + 6.0),
        ];
        for cand in candidates {
            let lrect = Rect::from_min_size(cand, lsz);
            if !rect.shrink(4.0).contains_rect(lrect) {
                continue;
            }
            let padded = lrect.expand(2.0);
            if placed_labels.iter().any(|r| r.intersects(padded)) {
                continue;
            }
            painter.galley(cand, galley, col);
            placed_labels.push(padded);
            break;
        }
    }

    if let Some((name, lat, lon)) = clicked_sat {
        st.selected_target_id = Some(name);
        st.map_center_lat = lat;
        st.map_center_lon = lon;
        st.map_zoom = st.map_zoom.max(3.5);
    }

    painter.text(
        Pos2::new(rect.left() + 8.0, rect.bottom() - 6.0),
        Align2::LEFT_BOTTOM,
        format!("{:.2}N, {:.2}E  |  VIS {}", st.station_lat, st.station_lon, visible.len()),
        FontId::monospace(9.5),
        p.fg_muted,
    );
    painter.rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(1.0, p.border_dim),
        egui::StrokeKind::Inside,
    );
}

fn render_recon_and_dsn_tab(ui: &mut egui::Ui, st: &AppState, p: &GuiPalette) {
    ScrollArea::vertical()
        .id_salt("sat_recon_dsn_scroll")
        .show(ui, |ui| {
            ui.columns(2, |cols| {
                cols[0].label(
                    RichText::new(t("Keşif Pencereleri", "Recon Windows"))
                        .strong()
                        .size(11.5)
                        .color(p.yellow),
                );
                cols[0].add_space(4.0);
                for rw in &st.recon_windows {
                    card_frame(p, !rw.cloud_blocked).show(&mut cols[0], |ui| {
                        ui.horizontal_wrapped(|ui| {
                            pill(ui, &rw.sensor_type, p.bg_primary, p.magenta);
                            pill(
                                ui,
                                if rw.cloud_blocked {
                                    t("BULUTLU", "CLOUDED")
                                } else {
                                    t("AÇIK", "CLEAR")
                                },
                                p.bg_primary,
                                if rw.cloud_blocked { p.red } else { p.green },
                            );
                            ui.label(
                                RichText::new(format!("{} -> {}", rw.sat_name, rw.target_name))
                                    .strong()
                                    .size(11.5)
                                    .color(p.fg_primary),
                            );
                        });
                        ui.label(
                            RichText::new(format!("MaxEl {:.0}° | AOS {}s", rw.max_el_deg, rw.aos_secs))
                                .monospace()
                                .size(10.5)
                                .color(p.cyan),
                        );
                    });
                    cols[0].add_space(3.0);
                }

                cols[0].add_space(6.0);
                cols[0].label(
                    RichText::new("Launch Library 2")
                        .strong()
                        .size(11.5)
                        .color(p.cyan),
                );
                cols[0].add_space(3.0);
                for r in &st.rocket_launches {
                    card_frame(p, false).show(&mut cols[0], |ui| {
                        ui.horizontal_wrapped(|ui| {
                            pill(ui, &r.status, p.bg_primary, p.cyan);
                            pill(ui, &r.orbit, p.bg_primary, p.yellow);
                        });
                        ui.label(RichText::new(&r.name).strong().size(11.5).color(p.fg_primary));
                        ui.label(
                            RichText::new(format!("{} | {} | NET {}", r.provider, r.location, r.net_utc))
                                .size(10.5)
                                .color(p.fg_secondary),
                        );
                    });
                    cols[0].add_space(3.0);
                }

                cols[1].label(
                    RichText::new("NASA DSN & SatNOGS TX")
                        .strong()
                        .size(11.5)
                        .color(p.green),
                );
                cols[1].add_space(4.0);
                for d in &st.dsn_links {
                    card_frame(p, false).show(&mut cols[1], |ui| {
                        ui.horizontal_wrapped(|ui| {
                            pill(ui, &format!("{} {}", d.site, d.dish), p.bg_primary, p.green);
                            pill(ui, &d.signal_band, p.bg_primary, p.cyan);
                            ui.label(
                                RichText::new(&d.spacecraft)
                                    .strong()
                                    .size(11.5)
                                    .color(p.fg_primary),
                            );
                        });
                        ui.label(
                            RichText::new(format!(
                                "DL {:.1} kbps | Rx {:.1} dBm | RTT {:.1}s",
                                d.down_rate_kbps, d.power_dbm, d.rtt_secs
                            ))
                            .monospace()
                            .size(10.5)
                            .color(p.fg_secondary),
                        );
                    });
                    cols[1].add_space(3.0);
                }

                for (norad, txs) in st.satnogs_transmitters.iter().take(20) {
                    for tx in txs.iter().take(2) {
                        card_frame(p, false).show(&mut cols[1], |ui| {
                            ui.horizontal_wrapped(|ui| {
                                pill(ui, &format!("NORAD {}", norad), p.bg_primary, p.yellow);
                                pill(
                                    ui,
                                    if tx.alive { "ALIVE" } else { "OFF" },
                                    p.bg_primary,
                                    if tx.alive { p.green } else { p.red },
                                );
                                ui.label(RichText::new(&tx.description).strong().size(11.5));
                                ui.label(
                                    RichText::new(format!(
                                        "{} | DL {} MHz",
                                        tx.mode,
                                        tx.downlink_mhz
                                            .map(|f| format!("{:.3}", f))
                                            .unwrap_or_else(|| "-".to_string())
                                    ))
                                    .monospace()
                                    .size(10.5)
                                    .color(p.cyan),
                                );
                            });
                        });
                        cols[1].add_space(2.0);
                    }
                }
            });
        });
}
