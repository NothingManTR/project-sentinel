use crate::icons::{icon_button, Icon};
use crate::theme::GuiPalette;
use crate::widgets::sparkline::{draw_bar_gauge, draw_sparkline};
use crate::widgets::{inline_stat, pane_toolbar, pill};
use argus_core::i18n::t;
use argus_core::pol::TemporalSeverity;
use argus_core::state::AppState;
use argus_core::types::FeedStatus;
use chrono::Utc;
use eframe::egui::{self, Color32, RichText, ScrollArea, Sense, Vec2};
use egui_extras::{Column, TableBuilder};
use egui_plot::{Bar, BarChart, Corner, Legend, Line, Plot, PlotPoints};

pub fn render_system_ops_view(ui: &mut egui::Ui, st: &mut AppState, p: &GuiPalette) {
    let tab_id = egui::Id::unique("sysops_sub_tab");
    let mut tab = ui.ctx().data_mut(|d| d.get_temp::<u8>(tab_id).unwrap_or(0));
    let (ok_cnt, tot_cnt) = st.feed_health_counts();

    pane_toolbar(ui, p, |ui| {
        if icon_button(
            ui,
            Icon::Cpu,
            t("Sensor Sagligi", "Feeds Health"),
            p.cyan,
            tab == 0,
        )
        .clicked()
        {
            tab = 0;
        }
        if icon_button(
            ui,
            Icon::Alert,
            t("PoL & Playbooks", "PoL & Playbooks"),
            p.yellow,
            tab == 1,
        )
        .clicked()
        {
            tab = 1;
        }

        ui.separator();

        if icon_button(
            ui,
            Icon::Refresh,
            t("Tumunu Yenile", "Refresh All"),
            p.cyan,
            false,
        )
        .clicked()
        {
            let names: Vec<String> = st.feed_health.keys().cloned().collect();
            for n in names {
                st.refresh_requested_feeds.insert(n);
            }
        }
        if icon_button(
            ui,
            Icon::Play,
            t("Devam", "Resume"),
            p.green,
            false,
        )
        .on_hover_text(t("Duraklatilanlari Devam Ettir", "Resume All Paused"))
        .clicked()
        {
            st.paused_feeds.clear();
        }

        if ui.available_width() > 140.0 {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                inline_stat(
                    ui,
                    "SURGES",
                    &format!("{}", st.pol_state.active_surges.len()),
                    if st.pol_state.active_surges.is_empty() {
                        p.fg_secondary
                    } else {
                        p.red
                    },
                    p,
                );
                inline_stat(ui, "VAULT", &st.vault_stats_summary, p.cyan, p);
                inline_stat(
                    ui,
                    "FEEDS",
                    &format!("{}/{}", ok_cnt, tot_cnt),
                    p.green,
                    p,
                );
            });
        }
    });

    ui.ctx().data_mut(|d| d.insert_temp(tab_id, tab));
    ui.add_space(4.0);

    if tab == 0 {
        render_feeds_health_table(ui, st, p);
    } else {
        render_pol_playbooks_tab(ui, st, p);
    }
}

fn render_feeds_health_table(ui: &mut egui::Ui, st: &mut AppState, p: &GuiPalette) {
    render_v5_telemetry_strip(ui, st, p);
    ui.add_space(6.0);

    let feeds: Vec<_> = st.feed_health.values().cloned().collect();
    if feeds.is_empty() {
        ui.centered_and_justified(|ui| {
            ui.label(
                RichText::new(t("Sensor telemetrisi bekleniyor...", "Waiting for feed telemetry..."))
                    .size(12.0)
                    .color(p.fg_muted),
            );
        });
        return;
    }

    if ui.available_height() > 340.0 {
        let series_colors = [
            p.cyan,
            p.yellow,
            p.green,
            p.red,
            p.magenta,
            Color32::from_rgb(120, 190, 255),
        ];
        let mut hist_feeds: Vec<_> = feeds
            .iter()
            .filter(|f| f.latency_history.len() >= 2)
            .collect();
        hist_feeds.sort_by_key(|f| std::cmp::Reverse(f.latency_ms));
        hist_feeds.truncate(6);

        Plot::new("sysops_latency_plot_v3")
            .height(92.0)
            .allow_zoom(false)
            .allow_drag(false)
            .allow_scroll(false)
            .y_axis_label("ms")
            .include_y(0.0)
            .legend(Legend::default().position(Corner::RightTop))
            .show(ui, |plot_ui| {
                if !hist_feeds.is_empty() {
                    for (idx, fh) in hist_feeds.iter().enumerate() {
                        let col = series_colors[idx % series_colors.len()];
                        let pts: Vec<[f64; 2]> = fh
                            .latency_history
                            .iter()
                            .enumerate()
                            .map(|(i, &ms)| [i as f64, ms as f64])
                            .collect();
                        plot_ui.line(
                            Line::new(format!("{} ({}ms)", fh.name, fh.latency_ms), PlotPoints::new(pts))
                                .color(col)
                                .width(1.6),
                        );
                    }
                } else {
                    let mut snap: Vec<_> = feeds.iter().collect();
                    snap.sort_by_key(|f| std::cmp::Reverse(f.latency_ms));
                    snap.truncate(12);
                    let bars: Vec<Bar> = snap
                        .iter()
                        .enumerate()
                        .map(|(i, fh)| {
                            let col = match fh.status {
                                FeedStatus::Ok => p.green,
                                FeedStatus::Degraded => p.yellow,
                                FeedStatus::Error => p.red,
                                FeedStatus::NoKey => p.fg_muted,
                            };
                            Bar::new(i as f64, fh.latency_ms as f64)
                                .name(&fh.name)
                                .fill(col)
                        })
                        .collect();
                    plot_ui.bar_chart(BarChart::new("Latency (ms)", bars).width(0.6));
                }
            });
        ui.add_space(4.0);
    }

    let mut toggle_pause: Option<String> = None;
    let mut trigger_refresh: Option<String> = None;
    let now = Utc::now();

    TableBuilder::new(ui)
        .striped(true)
        .resizable(true)
        .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
        .column(Column::initial(160.0).at_least(110.0)) // Provider
        .column(Column::initial(138.0).at_least(108.0)) // Latency ms + sparkline
        .column(Column::initial(70.0).at_least(54.0))   // Items
        .column(Column::initial(96.0).at_least(76.0))   // Status dot + label
        .column(Column::remainder().at_least(56.0))     // Controls
        .header(22.0, |mut header| {
            let h = |col: &mut egui::Ui, txt: &str| {
                col.label(RichText::new(txt).strong().size(10.5).color(p.fg_muted));
            };
            header.col(|ui| h(ui, t("SAGLAYICI", "PROVIDER")));
            header.col(|ui| h(ui, t("GECIKME (ms)", "LATENCY (ms)")));
            header.col(|ui| h(ui, t("OGE", "ITEMS")));
            header.col(|ui| h(ui, t("DURUM", "STATUS")));
            header.col(|ui| h(ui, t("KONTROL", "CTRL")));
        })
        .body(|body| {
            body.rows(22.0, feeds.len(), |mut row| {
                let fh = &feeds[row.index()];
                let is_paused = fh.paused || st.paused_feeds.contains(&fh.name);
                let breaker_open = fh
                    .circuit_open_until
                    .is_some_and(|until| until > now)
                    || fh.fail_streak >= 3;
                let status_col = if is_paused {
                    p.fg_muted
                } else {
                    match fh.status {
                        FeedStatus::Ok => p.green,
                        FeedStatus::Degraded => p.yellow,
                        FeedStatus::Error => p.red,
                        FeedStatus::NoKey => p.fg_secondary,
                    }
                };
                let status_txt = if breaker_open {
                    "CB OPEN"
                } else if is_paused {
                    "PAUSED"
                } else {
                    fh.status.as_str()
                };

                row.col(|ui| {
                    let resp = ui.add(
                        egui::Label::new(
                            RichText::new(&fh.name)
                                .strong()
                                .size(11.5)
                                .color(p.fg_primary),
                        )
                        .truncate(),
                    );
                    if let Some(ref err) = fh.last_error {
                        resp.on_hover_text(format!("Streak {}: {}", fh.fail_streak, err));
                    }
                });

                row.col(|ui| {
                    ui.horizontal(|ui| {
                        ui.allocate_ui(Vec2::new(48.0, 18.0), |ui| {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new(format!("{} ms", fh.latency_ms))
                                            .monospace()
                                            .size(11.0)
                                            .color(p.fg_secondary),
                                    );
                                },
                            );
                        });
                        let hist: Vec<u64> = fh.latency_history.iter().copied().collect();
                        draw_sparkline(
                            ui,
                            &hist,
                            Vec2::new(64.0, 14.0),
                            status_col,
                            p.bg_primary,
                        );
                    });
                });

                row.col(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("{}", fh.record_count))
                                .monospace()
                                .size(11.0)
                                .color(p.cyan),
                        );
                    });
                });

                row.col(|ui| {
                    ui.horizontal(|ui| {
                        let (dot_r, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                        ui.painter()
                            .circle_filled(dot_r.center(), 3.2, status_col);
                        ui.label(
                            RichText::new(status_txt)
                                .monospace()
                                .strong()
                                .size(10.5)
                                .color(status_col),
                        );
                    });
                });

                row.col(|ui| {
                    ui.horizontal(|ui| {
                        if icon_button(
                            ui,
                            if is_paused { Icon::Play } else { Icon::Pause },
                            "",
                            if is_paused { p.green } else { p.yellow },
                            false,
                        )
                        .on_hover_text(if is_paused {
                            t("Devam Ettir", "Resume")
                        } else {
                            t("Duraklat", "Pause")
                        })
                        .clicked()
                        {
                            toggle_pause = Some(fh.name.clone());
                        }
                        if icon_button(ui, Icon::Refresh, "", p.cyan, false)
                            .on_hover_text(t("Simdi Yenile", "Refresh Now"))
                            .clicked()
                        {
                            trigger_refresh = Some(fh.name.clone());
                        }
                    });
                });
            });
        });

    if let Some(name) = toggle_pause {
        if st.paused_feeds.contains(&name) {
            st.paused_feeds.remove(&name);
        } else {
            st.paused_feeds.insert(name);
        }
    }
    if let Some(name) = trigger_refresh {
        st.refresh_requested_feeds.insert(name);
    }
}

fn dem_cache_dir_path() -> std::path::PathBuf {
    if let Ok(xdg) = std::env::var("XDG_CACHE_HOME") {
        let trimmed = xdg.trim();
        if !trimmed.is_empty() {
            return std::path::PathBuf::from(trimmed)
                .join("argus-osint")
                .join("dem");
        }
    }
    std::env::var("HOME")
        .ok()
        .map(|h| h.trim().to_string())
        .filter(|h| !h.is_empty())
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join(".cache")
        .join("argus-osint")
        .join("dem")
}

fn scan_dem_disk_cache(ctx: &egui::Context) -> (usize, u64) {
    let cache_id = egui::Id::unique("sysops_dem_disk_stats");
    let now_epoch = Utc::now().timestamp();
    if let Some((last_ts, cnt, bytes)) =
        ctx.data(|d| d.get_temp::<(i64, usize, u64)>(cache_id))
    {
        if (now_epoch - last_ts).abs() < 5 {
            return (cnt, bytes);
        }
    }
    let root = dem_cache_dir_path();
    let mut cnt = 0usize;
    let mut bytes = 0u64;
    let mut stack = vec![root];
    while let Some(dir) = stack.pop() {
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for ent in rd.flatten() {
                if let Ok(ft) = ent.file_type() {
                    if ft.is_dir() {
                        stack.push(ent.path());
                    } else if ft.is_file() {
                        cnt += 1;
                        if let Ok(meta) = ent.metadata() {
                            bytes = bytes.saturating_add(meta.len());
                        }
                    }
                }
            }
        }
    }
    ctx.data_mut(|d| d.insert_temp(cache_id, (now_epoch, cnt, bytes)));
    (cnt, bytes)
}

fn render_v5_telemetry_strip(ui: &mut egui::Ui, st: &mut AppState, p: &GuiPalette) {
    let v5_feeds: [(&str, &[&str], usize); 7] = [
        ("STAC EO", &["STAC EO", "STAC-EO"], st.stac_scenes.len()),
        ("Digitraffic AIS", &["Digitraffic AIS"], st.sea_targets.len()),
        ("WSPR.Live", &["WSPR.Live"], st.wspr_spots.len()),
        (
            "Open-Meteo Wind/Marine",
            &["Open-Meteo Wind/Marine"],
            st.wind_grid.len() + st.marine_grid.len(),
        ),
        ("RainViewer", &["RainViewer"], st.rainviewer_frames.len()),
        (
            "NOAA D-RAP/Aurora",
            &["NOAA D-RAP/Aurora"],
            st.drap_grid.len() + st.aurora_points.len(),
        ),
        ("FeodoTracker", &["FeodoTracker"], st.feodo_c2s.len()),
    ];

    egui::Frame::new()
        .fill(p.bg_surface)
        .stroke(egui::Stroke::new(1.0, p.border_dim))
        .corner_radius(egui::CornerRadius::same(6))
        .inner_margin(egui::Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(t("SENTINEL v5 KEYLESS BESLEMELER", "SENTINEL v5 KEYLESS FEEDS"))
                        .strong()
                        .size(10.5)
                        .color(p.fg_muted),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let dem_ram = ui
                        .ctx()
                        .data(|d| d.get_temp::<(usize, usize, usize, usize)>(egui::Id::unique("dem_cache_stats")))
                        .unwrap_or((0, 0, 0, 0));
                    let (disk_tiles, disk_bytes) = scan_dem_disk_cache(ui.ctx());
                    let disk_mb = disk_bytes as f64 / (1024.0 * 1024.0);
                    inline_stat(
                        ui,
                        "VIEWSHED",
                        &format!("{}", st.viewshed_sites.len()),
                        if st.viewshed_sites.is_empty() { p.fg_secondary } else { p.green },
                        p,
                    );
                    inline_stat(
                        ui,
                        "DEM",
                        &format!(
                            "{} RAM / {} HS / {} DL / {} Disk ({:.1}MB)",
                            dem_ram.0, dem_ram.1, dem_ram.2, disk_tiles, disk_mb
                        ),
                        if dem_ram.3 > 0 { p.yellow } else { p.cyan },
                        p,
                    );
                });
            });

            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                for (canonical_name, aliases, state_cnt) in v5_feeds {
                    let fh_opt = aliases
                        .iter()
                        .find_map(|k| st.feed_health.get(*k));
                    let is_paused = st.paused_feeds.contains(canonical_name)
                        || fh_opt.is_some_and(|f| f.paused);
                    let (dot_col, status_lbl, rec_cnt, lat_ms) = if let Some(fh) = fh_opt {
                        let c = if is_paused {
                            p.fg_muted
                        } else {
                            match fh.status {
                                FeedStatus::Ok => p.green,
                                FeedStatus::Degraded => p.yellow,
                                FeedStatus::Error => p.red,
                                FeedStatus::NoKey => p.fg_secondary,
                            }
                        };
                        (c, fh.status.as_str(), fh.record_count.max(state_cnt), Some(fh.latency_ms))
                    } else if state_cnt > 0 {
                        (p.green, "LIVE", state_cnt, None)
                    } else {
                        (p.fg_muted, "INIT", 0, None)
                    };

                    let chip_resp = egui::Frame::new()
                        .fill(p.bg_primary)
                        .stroke(egui::Stroke::new(
                            1.0,
                            Color32::from_rgba_unmultiplied(dot_col.r(), dot_col.g(), dot_col.b(), 110),
                        ))
                        .corner_radius(egui::CornerRadius::same(4))
                        .inner_margin(egui::Margin::symmetric(6, 3))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                let (dr, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                                ui.painter().circle_filled(dr.center(), 2.8, dot_col);
                                ui.label(
                                    RichText::new(canonical_name)
                                        .strong()
                                        .size(10.5)
                                        .color(p.fg_primary),
                                );
                                ui.label(
                                    RichText::new(format!("{}", rec_cnt))
                                        .monospace()
                                        .size(10.5)
                                        .color(p.cyan),
                                );
                                if let Some(ms) = lat_ms {
                                    ui.label(
                                        RichText::new(format!("{}ms", ms))
                                            .monospace()
                                            .size(9.5)
                                            .color(p.fg_muted),
                                    );
                                } else {
                                    ui.label(
                                        RichText::new(status_lbl)
                                            .monospace()
                                            .size(9.5)
                                            .color(dot_col),
                                    );
                                }
                            });
                        })
                        .response
                        .interact(Sense::click());
                    if chip_resp
                        .on_hover_text(t(
                            "Yenilemek için tıklayın",
                            "Click to request feed refresh",
                        ))
                        .clicked()
                    {
                        st.refresh_requested_feeds.insert(canonical_name.to_string());
                    }
                }
            });
        });
}

fn render_pol_playbooks_tab(ui: &mut egui::Ui, st: &AppState, p: &GuiPalette) {
    ScrollArea::vertical()
        .id_salt("sysops_pol_playbooks_scroll")
        .show(ui, |ui| {
            ui.label(
                RichText::new(t(
                    "PATTERN-OF-LIFE (PoL) ANOMALILERI",
                    "PATTERN-OF-LIFE (PoL) SURGES & ANOMALIES",
                ))
                .strong()
                .size(11.0)
                .color(p.fg_muted),
            );
            ui.add_space(3.0);

            if st.pol_state.active_surges.is_empty()
                && st.pol_state.active_temporal_anomalies.is_empty()
            {
                ui.label(
                    RichText::new(t(
                        "Aktif us yogunlugu veya akis Z-skor sapmasi yok.",
                        "No active base surges or stream Z-score spikes.",
                    ))
                    .size(11.5)
                    .color(p.fg_muted),
                );
            } else {
                for (code, name, cnt, mean, z) in &st.pol_state.active_surges {
                    let frac = (*z as f32 / 6.0).clamp(0.1, 1.0);
                    ui.horizontal_wrapped(|ui| {
                        pill(ui, code, p.bg_primary, p.red);
                        pill(ui, &format!("Z={:.2}", z), p.bg_primary, p.yellow);
                        ui.label(RichText::new(name).strong().size(11.5).color(p.fg_primary));
                        draw_bar_gauge(
                            ui,
                            frac,
                            Vec2::new(110.0, 8.0),
                            p.red,
                            p.bg_primary,
                            p.border_dim,
                        );
                        ui.label(
                            RichText::new(format!("{} ac (mean {:.1})", cnt, mean))
                                .monospace()
                                .size(11.0)
                                .color(p.fg_secondary),
                        );
                    });
                    ui.add_space(2.0);
                }
                for anom in &st.pol_state.active_temporal_anomalies {
                    let col = match anom.severity {
                        TemporalSeverity::Critical => p.red,
                        TemporalSeverity::High => p.yellow,
                        TemporalSeverity::Medium => p.cyan,
                    };
                    let frac = (anom.z_score as f32 / 6.0).clamp(0.1, 1.0);
                    ui.horizontal_wrapped(|ui| {
                        pill(ui, anom.severity.as_str(), p.bg_primary, col);
                        pill(ui, &anom.region, p.bg_primary, p.cyan);
                        ui.label(RichText::new(anom.stream.label()).strong().size(11.5));
                        draw_bar_gauge(
                            ui,
                            frac,
                            Vec2::new(96.0, 8.0),
                            col,
                            p.bg_primary,
                            p.border_dim,
                        );
                        ui.label(
                            RichText::new(format!("Z={:.2} | {}", anom.z_score, anom.message))
                                .size(11.0)
                                .color(p.fg_secondary),
                        );
                    });
                    ui.add_space(2.0);
                }
            }

            ui.add_space(8.0);
            ui.label(
                RichText::new(t("ES-SEYIR / KONVOY CIFTELERI", "CO-TRAVELER / CONVOY PAIRS"))
                    .strong()
                    .size(11.0)
                    .color(p.fg_muted),
            );
            ui.add_space(3.0);
            if st.pol_state.active_cotravelers.is_empty() {
                ui.label(
                    RichText::new(t("Aktif es-seyir cifti yok.", "No active co-traveler pairs."))
                        .size(11.5)
                        .color(p.fg_muted),
                );
            } else {
                for ct in st.pol_state.active_cotravelers.iter().take(10) {
                    ui.horizontal(|ui| {
                        pill(ui, &format!("{}x", ct.streak), p.bg_primary, p.yellow);
                        ui.label(
                            RichText::new(format!(
                                "{} <-> {} ({:.1} km)",
                                ct.callsign_a, ct.callsign_b, ct.dist_km
                            ))
                            .monospace()
                            .size(11.0)
                            .color(p.fg_primary),
                        );
                    });
                }
            }

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("AIP PLAYBOOKS (playbooks.toml)")
                        .strong()
                        .size(11.0)
                        .color(p.fg_muted),
                );
                if icon_button(
                    ui,
                    Icon::Shield,
                    t("Kurallari Duzenle", "Edit Rules"),
                    p.cyan,
                    false,
                )
                .clicked()
                {
                    ui.ctx()
                        .data_mut(|d| d.insert_temp(egui::Id::unique("modal_playbooks_open"), true));
                }
            });
            ui.add_space(3.0);
            for pb in &st.playbooks {
                ui.horizontal_wrapped(|ui| {
                    pill(
                        ui,
                        if pb.enabled { "ACTIVE" } else { "OFF" },
                        p.bg_primary,
                        if pb.enabled { p.green } else { p.fg_muted },
                    );
                    pill(ui, &pb.domain.to_uppercase(), p.bg_primary, p.cyan);
                    ui.label(RichText::new(&pb.name).strong().size(11.5).color(p.fg_primary));
                    if pb.military_only {
                        pill(ui, "MIL", p.bg_primary, p.red);
                    }
                    if pb.sanctioned_only {
                        pill(ui, "SANCTIONED", p.bg_primary, p.red);
                    }
                    for act in &pb.actions {
                        pill(ui, act, p.bg_primary, p.magenta);
                    }
                });
                ui.add_space(2.0);
            }
        });
}
