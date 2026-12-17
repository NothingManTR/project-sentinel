use crate::icons::{icon_button, Icon};
use crate::theme::GuiPalette;
use crate::views::GuiLocalState;
use crate::widgets::{inline_stat, pane_toolbar, pill};
use argus_core::i18n::t;
use argus_core::state::AppState;
use argus_runtime::ArgusController;
use eframe::egui::{self, Color32, CornerRadius, Frame, Margin, RichText, ScrollArea, Stroke, TextEdit};
use egui_extras::{Column, TableBuilder};
use egui_plot::{Bar, BarChart, Corner, GridMark, Legend, Plot};

pub fn render_cyberint_view(
    ui: &mut egui::Ui,
    ctrl: &ArgusController,
    st: &mut AppState,
    local: &mut GuiLocalState,
    p: &GuiPalette,
) {
    let tab = local.cyber_sub_tab.min(3);
    let avail_w = ui.available_width();
    let input_w = (avail_w * 0.20).clamp(88.0, 130.0);

    pane_toolbar(ui, p, |ui| {
        for (idx, icon, lbl) in [
            (0, Icon::Graph, t("Ag/BGP", "Net/BGP")),
            (1, Icon::Briefcase, "GLEIF"),
            (2, Icon::Shield, t("Cuzdan", "Wallet")),
            (3, Icon::Alert, t("CVE/OONI", "CVE/OONI")),
        ] {
            if icon_button(ui, icon, lbl, p.cyan, tab == idx).clicked() {
                local.cyber_sub_tab = idx;
            }
        }

        ui.separator();

        match tab {
            0 => {
                let resp = ui.add(
                    TextEdit::singleline(&mut local.cyber_input)
                        .hint_text("IP / domain...")
                        .desired_width(input_w),
                );
                let enter =
                    resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if icon_button(ui, Icon::Search, t("Kesif", "Recon"), p.cyan, false).clicked()
                    || enter
                {
                    let target = local.cyber_input.trim().to_string();
                    if !target.is_empty() {
                        st.shodan_input_ip = target.clone();
                        let state_arc = ctrl.state.clone();
                        let api_key = st.config.api_keys.shodan_key.clone();
                        tokio::spawn(async move {
                            let client = argus_ingest::shodan::ShodanClient::new(api_key);
                            if let Ok(info) = client.lookup_host(&target).await {
                                let mut w = state_arc.write();
                                w.shodan_recon_cache.insert(target, info);
                                w.total_events_received = w.total_events_received.wrapping_add(1);
                            }
                        });
                    }
                }
                if icon_button(
                    ui,
                    Icon::Graph,
                    "Pivot",
                    p.magenta,
                    st.cyber_pivot_running,
                )
                .clicked()
                {
                    let target = local.cyber_input.trim().to_string();
                    if !target.is_empty() {
                        st.shodan_input_ip = target;
                        ctrl.spawn_cyber_pivot(st);
                    }
                }
            }
            1 => {
                let resp = ui.add(
                    TextEdit::singleline(&mut local.gleif_input)
                        .hint_text(t("Sirket / armatör...", "Company / shipowner..."))
                        .desired_width(input_w),
                );
                let enter =
                    resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if icon_button(
                    ui,
                    Icon::Search,
                    t("Ara", "Lookup"),
                    p.yellow,
                    st.gleif_running,
                )
                .clicked()
                    || enter
                {
                    let q = local.gleif_input.trim().to_string();
                    if !q.is_empty() {
                        st.shodan_input_ip = q;
                        ctrl.spawn_gleif_lookup(st);
                    }
                }
            }
            2 => {
                let resp = ui.add(
                    TextEdit::singleline(&mut local.wallet_input)
                        .hint_text("bc1... / 0x...")
                        .desired_width(input_w),
                );
                let enter =
                    resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if icon_button(
                    ui,
                    Icon::Shield,
                    t("Izle", "Trace"),
                    p.green,
                    st.crypto_wallet_running,
                )
                .clicked()
                    || enter
                {
                    let addr = local.wallet_input.trim().to_string();
                    if !addr.is_empty() {
                        st.crypto_wallet_running = true;
                        let state_arc = ctrl.state.clone();
                        tokio::spawn(async move {
                            let ofac =
                                argus_ingest::chain_intel::fetch_or_load_ofac_crypto_set().await;
                            let res =
                                argus_ingest::chain_intel::trace_crypto_wallet(&addr, &ofac).await;
                            let mut w = state_arc.write();
                            w.crypto_wallet_running = false;
                            w.ofac_crypto_count = ofac.len();
                            if let Ok(rep) = res {
                                w.crypto_wallet_report = Some(rep);
                                w.total_events_received = w.total_events_received.wrapping_add(1);
                            }
                        });
                    }
                }
            }
            _ => {
                ui.add(
                    TextEdit::singleline(&mut local.cyber_input)
                        .hint_text(t("CVE / ulke...", "Filter CVE / ctry..."))
                        .desired_width(input_w),
                );
            }
        }

        if ui.available_width() > 165.0 {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                inline_stat(
                    ui,
                    "CVE",
                    &format!("{}", st.cyber_incidents.len()),
                    p.red,
                    p,
                );
                inline_stat(
                    ui,
                    "BGP",
                    &format!("{}", st.bgp_live_events.len()),
                    p.cyan,
                    p,
                );
                inline_stat(
                    ui,
                    "OONI",
                    &format!("{}", st.censorship_events.len()),
                    p.yellow,
                    p,
                );
            });
        }
    });

    ui.add_space(4.0);

    match tab {
        0 => render_network_bgp_tab(ui, st, p),
        1 => render_gleif_tab(ui, st, p),
        2 => render_wallet_sanctions_tab(ui, st, p),
        _ => render_cve_outages_tab(ui, st, local, p),
    }
}

fn render_network_bgp_tab(ui: &mut egui::Ui, st: &AppState, p: &GuiPalette) {
    let mut has_recon = false;

    if let Some(ref piv) = st.last_cyber_pivot {
        has_recon = true;
        Frame::new()
            .fill(p.bg_surface)
            .stroke(Stroke::new(1.0, p.border_dim))
            .corner_radius(CornerRadius::same(4))
            .inner_margin(Margin::symmetric(8, 5))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    pill(ui, "PIVOT", p.bg_primary, p.magenta);
                    ui.label(
                        RichText::new(&piv.indicator)
                            .monospace()
                            .strong()
                            .size(11.5)
                            .color(p.yellow),
                    );
                    if let Some(ref asn) = piv.asn {
                        pill(ui, asn, p.bg_primary, p.cyan);
                    }
                    if let Some(org) = piv.rdap_org.as_deref().or(piv.holder.as_deref()) {
                        ui.label(RichText::new(org).size(11.0).color(p.fg_secondary));
                    }
                    for ip in piv.resolved_ips.iter().take(4) {
                        pill(ui, ip, p.bg_primary, p.green);
                    }
                    inline_stat(ui, "NODES", &format!("+{}", piv.nodes_added), p.cyan, p);
                    inline_stat(ui, "LINKS", &format!("+{}", piv.links_added), p.magenta, p);
                });
            });
        ui.add_space(4.0);
    }

    if let Some(ref hr) = st.hudson_rock_summary {
        has_recon = true;
        ui.horizontal_wrapped(|ui| {
            pill(
                ui,
                "INFOSTEALER",
                p.bg_primary,
                if hr.stealer_count > 0 { p.red } else { p.green },
            );
            ui.label(RichText::new(&hr.domain).monospace().strong().color(p.yellow));
            inline_stat(ui, "STEALERS", &format!("{}", hr.stealer_count), p.red, p);
            inline_stat(ui, "EMPLOYEES", &format!("{}", hr.employee_count), p.yellow, p);
            inline_stat(ui, "USERS", &format!("{}", hr.user_count), p.cyan, p);
        });
        ui.add_space(4.0);
    }

    if !st.shodan_recon_cache.is_empty() {
        has_recon = true;
        for (ip, info) in st.shodan_recon_cache.iter().take(4) {
            Frame::new()
                .fill(p.bg_surface)
                .stroke(Stroke::new(1.0, p.border_dim))
                .corner_radius(CornerRadius::same(4))
                .inner_margin(Margin::symmetric(8, 4))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        pill(ui, "SHODAN", p.bg_primary, p.cyan);
                        ui.label(RichText::new(ip).monospace().strong().size(11.5).color(p.yellow));
                        ui.label(
                            RichText::new(format!(
                                "{} | {}",
                                info.isp.as_deref().unwrap_or("-"),
                                info.country.as_deref().unwrap_or("-")
                            ))
                            .size(11.0)
                            .color(p.fg_secondary),
                        );
                        for port in info.ports.iter().take(10) {
                            pill(ui, &format!(":{}", port), p.bg_primary, p.cyan);
                        }
                        for cve in info.vulns.iter().take(5) {
                            pill(ui, cve, p.bg_primary, p.red);
                        }
                    });
                });
            ui.add_space(2.0);
        }
    }

    if st.bgp_live_events.is_empty() {
        if !has_recon {
            ui.centered_and_justified(|ui| {
                ui.label(
                    RichText::new(t(
                        "RIPE RIS BGP anomali akisi bekleniyor — yukaridan IP/domain sorgulayabilirsiniz.",
                        "Waiting for RIPE RIS BGP stream — or enter an IP/domain above for Shodan/Pivot.",
                    ))
                    .size(12.0)
                    .color(p.fg_muted),
                );
            });
        }
        return;
    }

    let events: Vec<_> = st.bgp_live_events.iter().rev().cloned().collect();

    if ui.available_height() > 260.0 {
        let top_n = events.iter().take(10).collect::<Vec<_>>();
        let bars: Vec<Bar> = top_n
            .iter()
            .enumerate()
            .map(|(i, ev)| {
                Bar::new(i as f64, ev.peer_count as f64)
                    .name(format!("AS{} {}", ev.asn, ev.prefix))
                    .fill(match ev.event_kind.as_str() {
                        "WITHDRAWAL-STORM" => p.red,
                        "ORIGIN-CHANGE" => p.yellow,
                        _ => p.cyan,
                    })
                    .width(0.6)
            })
            .collect();

        Plot::new("cyber_bgp_peers_plot")
            .height(98.0)
            .allow_zoom(false)
            .allow_drag(false)
            .allow_scroll(false)
            .include_y(0.0)
            .y_axis_min_width(32.0)
            .x_grid_spacer(|_| {
                (0..top_n.len())
                    .map(|i| GridMark {
                        value: i as f64,
                        step_size: 1.0,
                    })
                    .collect()
            })
            .x_axis_formatter(|mark, _| {
                let idx = mark.value.round() as isize;
                if (mark.value - idx as f64).abs() < 0.05
                    && idx >= 0
                    && (idx as usize) < top_n.len()
                {
                    format!("AS{}", top_n[idx as usize].asn)
                } else {
                    String::new()
                }
            })
            .legend(Legend::default().position(Corner::RightTop))
            .show(ui, |plot_ui| {
                plot_ui.bar_chart(BarChart::new("BGP Peers", bars).width(0.6));
            });
        ui.add_space(4.0);
    }

    TableBuilder::new(ui)
        .striped(true)
        .resizable(true)
        .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
        .column(Column::initial(64.0).at_least(56.0))
        .column(Column::initial(126.0).at_least(90.0))
        .column(Column::initial(74.0).at_least(58.0))
        .column(Column::initial(138.0).at_least(96.0))
        .column(Column::initial(54.0).at_least(44.0))
        .column(Column::remainder().at_least(120.0))
        .header(22.0, |mut header| {
            let h = |col: &mut egui::Ui, txt: &str| {
                col.label(RichText::new(txt).strong().size(10.5).color(p.fg_muted));
            };
            header.col(|ui| h(ui, "UTC"));
            header.col(|ui| h(ui, t("TUR", "EVENT")));
            header.col(|ui| h(ui, "ASN"));
            header.col(|ui| h(ui, "PREFIX"));
            header.col(|ui| h(ui, "PEERS"));
            header.col(|ui| h(ui, t("OZET", "SUMMARY")));
        })
        .body(|body| {
            body.rows(22.0, events.len(), |mut row| {
                let ev = &events[row.index()];
                let kind_col = match ev.event_kind.as_str() {
                    "WITHDRAWAL-STORM" => p.red,
                    "ORIGIN-CHANGE" => p.yellow,
                    _ => p.cyan,
                };
                row.col(|ui| {
                    ui.label(
                        RichText::new(ev.timestamp.format("%H:%M:%SZ").to_string())
                            .monospace()
                            .size(10.5)
                            .color(p.fg_muted),
                    );
                });
                row.col(|ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(&ev.event_kind)
                                .monospace()
                                .strong()
                                .size(11.0)
                                .color(kind_col),
                        )
                        .truncate(),
                    );
                });
                row.col(|ui| {
                    ui.label(
                        RichText::new(format!("AS{}", ev.asn))
                            .monospace()
                            .size(11.0)
                            .color(p.yellow),
                    );
                });
                row.col(|ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(&ev.prefix)
                                .monospace()
                                .size(11.0)
                                .color(p.cyan),
                        )
                        .truncate(),
                    );
                });
                row.col(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("{}", ev.peer_count))
                                .monospace()
                                .size(11.0)
                                .color(p.fg_primary),
                        );
                    });
                });
                row.col(|ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(&ev.summary)
                                .size(11.0)
                                .color(p.fg_secondary),
                        )
                        .truncate(),
                    );
                });
            });
        });
}

fn render_gleif_tab(ui: &mut egui::Ui, st: &AppState, p: &GuiPalette) {
    if st.gleif_results.is_empty() {
        ui.centered_and_justified(|ui| {
            ui.label(
                RichText::new(t(
                    "Kurumsal LEI kaydi sorgulamak icin yukariya sirket veya armatör adi girin.",
                    "Enter a company or shipowner name above to query GLEIF LEI registry.",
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
        .column(Column::initial(72.0).at_least(58.0))
        .column(Column::initial(54.0).at_least(44.0))
        .column(Column::initial(220.0).at_least(120.0))
        .column(Column::initial(168.0).at_least(120.0))
        .column(Column::initial(100.0).at_least(70.0))
        .column(Column::remainder().at_least(80.0))
        .header(22.0, |mut header| {
            let h = |col: &mut egui::Ui, txt: &str| {
                col.label(RichText::new(txt).strong().size(10.5).color(p.fg_muted));
            };
            header.col(|ui| h(ui, t("DURUM", "STATUS")));
            header.col(|ui| h(ui, t("ULKE", "CTRY")));
            header.col(|ui| h(ui, t("UNVAN", "LEGAL NAME")));
            header.col(|ui| h(ui, "LEI"));
            header.col(|ui| h(ui, t("KATEGORI", "CATEGORY")));
            header.col(|ui| h(ui, t("SEHIR", "CITY")));
        })
        .body(|body| {
            body.rows(22.0, st.gleif_results.len(), |mut row| {
                let g = &st.gleif_results[row.index()];
                let active = g.status.eq_ignore_ascii_case("ACTIVE");
                let col = if active { p.green } else { p.yellow };
                row.col(|ui| {
                    ui.label(RichText::new(&g.status).monospace().strong().size(11.0).color(col));
                });
                row.col(|ui| {
                    ui.label(RichText::new(&g.country).monospace().size(11.0).color(p.cyan));
                });
                row.col(|ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(&g.legal_name)
                                .strong()
                                .size(11.5)
                                .color(p.fg_primary),
                        )
                        .truncate(),
                    );
                });
                row.col(|ui| {
                    ui.label(
                        RichText::new(&g.lei)
                            .monospace()
                            .size(10.5)
                            .color(p.fg_secondary),
                    );
                });
                row.col(|ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(&g.category)
                                .size(11.0)
                                .color(p.fg_secondary),
                        )
                        .truncate(),
                    );
                });
                row.col(|ui| {
                    ui.label(RichText::new(&g.city).size(11.0).color(p.fg_muted));
                });
            });
        });
}

fn render_wallet_sanctions_tab(ui: &mut egui::Ui, st: &AppState, p: &GuiPalette) {
    ScrollArea::vertical()
        .id_salt("cyber_wallet_scroll")
        .show(ui, |ui| {
            if let Some(ref rep) = st.crypto_wallet_report {
                let accent = if rep.ofac_sanctioned { p.red } else { p.green };
                Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(
                        accent.r(),
                        accent.g(),
                        accent.b(),
                        22,
                    ))
                    .stroke(Stroke::new(1.0, accent))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            pill(ui, &rep.chain, p.bg_primary, p.cyan);
                            pill(
                                ui,
                                if rep.ofac_sanctioned {
                                    "OFAC SDN SANCTIONED"
                                } else {
                                    "NO OFAC SDN MATCH"
                                },
                                p.bg_primary,
                                accent,
                            );
                            ui.label(
                                RichText::new(&rep.address)
                                    .monospace()
                                    .strong()
                                    .size(11.5)
                                    .color(p.yellow),
                            );
                        });
                        if let Some(ref note) = rep.ofac_note {
                            ui.label(RichText::new(note).strong().size(11.0).color(p.red));
                        }
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            inline_stat(
                                ui,
                                "BALANCE",
                                &format!("{:.6}", rep.balance_native),
                                p.cyan,
                                p,
                            );
                            inline_stat(ui, "TX", &format!("{}", rep.tx_count), p.yellow, p);
                            inline_stat(
                                ui,
                                "IN",
                                &format!("{:.4}", rep.total_received),
                                p.green,
                                p,
                            );
                            inline_stat(
                                ui,
                                "OUT",
                                &format!("{:.4}", rep.total_sent),
                                p.red,
                                p,
                            );
                        });
                        if !rep.recent_txs.is_empty() {
                            ui.add_space(4.0);
                            for tx in rep.recent_txs.iter().take(8) {
                                ui.label(
                                    RichText::new(tx)
                                        .monospace()
                                        .size(10.5)
                                        .color(p.fg_secondary),
                                );
                            }
                        }
                    });
                ui.add_space(6.0);
            } else {
                ui.label(
                    RichText::new(t(
                        "OFAC SDN kontrolu icin yukariya BTC veya ETH adresi girin.",
                        "Enter a BTC or ETH address above to screen against OFAC SDN.",
                    ))
                    .size(11.5)
                    .color(p.fg_muted),
                );
                ui.add_space(6.0);
            }

            if !st.sanctions_matches.is_empty() {
                ui.label(
                    RichText::new(format!(
                        "OPENSANCTIONS MATCHES ({} / {} indexed)",
                        st.sanctions_matches.len(),
                        st.sanctions_index_count
                    ))
                    .strong()
                    .size(11.0)
                    .color(p.red),
                );
                ui.add_space(2.0);
                for (id, m) in st.sanctions_matches.iter().take(24) {
                    ui.horizontal(|ui| {
                        pill(ui, id, p.bg_primary, p.red);
                        ui.label(
                            RichText::new(&m.entity_name)
                                .strong()
                                .size(11.5)
                                .color(p.fg_primary),
                        );
                        ui.label(
                            RichText::new(format!("({} | {})", m.program, m.match_reason))
                                .size(10.5)
                                .color(p.fg_secondary),
                        );
                    });
                }
            }
        });
}

fn render_cve_outages_tab(
    ui: &mut egui::Ui,
    st: &AppState,
    local: &GuiLocalState,
    p: &GuiPalette,
) {
    let q = local.cyber_input.trim().to_ascii_lowercase();
    let incidents: Vec<_> = st
        .cyber_incidents
        .iter()
        .filter(|cy| {
            q.is_empty()
                || cy.title.to_ascii_lowercase().contains(&q)
                || cy.target.to_ascii_lowercase().contains(&q)
                || cy
                    .cve
                    .as_deref()
                    .is_some_and(|c| c.to_ascii_lowercase().contains(&q))
        })
        .collect();

    if !st.censorship_events.is_empty() && ui.available_height() > 260.0 {
        let ooni = &st.censorship_events;
        let top_n: Vec<_> = ooni.iter().take(10).collect();
        let bars: Vec<Bar> = top_n
            .iter()
            .enumerate()
            .map(|(i, c)| {
                Bar::new(i as f64, c.anomaly_count as f64)
                    .name(format!("{} {}", c.country_code, c.target))
                    .fill(if c.confirmed_blocked { p.red } else { p.yellow })
                    .width(0.6)
            })
            .collect();

        Plot::new("cyber_ooni_outage_plot")
            .height(94.0)
            .allow_zoom(false)
            .allow_drag(false)
            .allow_scroll(false)
            .include_y(0.0)
            .y_axis_min_width(32.0)
            .x_grid_spacer(|_| {
                (0..top_n.len())
                    .map(|i| GridMark {
                        value: i as f64,
                        step_size: 1.0,
                    })
                    .collect()
            })
            .x_axis_formatter(|mark, _| {
                let idx = mark.value.round() as isize;
                if (mark.value - idx as f64).abs() < 0.05
                    && idx >= 0
                    && (idx as usize) < top_n.len()
                {
                    format!(
                        "{}:{}",
                        top_n[idx as usize].country_code, top_n[idx as usize].target
                    )
                } else {
                    String::new()
                }
            })
            .show(ui, |plot_ui| {
                plot_ui.bar_chart(BarChart::new("OONI Anomalies", bars).width(0.6));
            });
        ui.add_space(4.0);
    }

    if incidents.is_empty() && st.censorship_events.is_empty() {
        ui.centered_and_justified(|ui| {
            ui.label(
                RichText::new(t(
                    "Canli CISA KEV / IODA / OONI olayi bekleniyor...",
                    "Waiting for live CISA KEV / IODA / OONI telemetry...",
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
        .column(Column::initial(92.0).at_least(72.0))
        .column(Column::initial(94.0).at_least(72.0))
        .column(Column::initial(110.0).at_least(80.0))
        .column(Column::initial(120.0).at_least(80.0))
        .column(Column::remainder().at_least(140.0))
        .header(22.0, |mut header| {
            let h = |col: &mut egui::Ui, txt: &str| {
                col.label(RichText::new(txt).strong().size(10.5).color(p.fg_muted));
            };
            header.col(|ui| h(ui, "UTC"));
            header.col(|ui| h(ui, t("TUR", "TYPE")));
            header.col(|ui| h(ui, "CVE / ASN"));
            header.col(|ui| h(ui, t("HEDEF", "TARGET")));
            header.col(|ui| h(ui, t("BASLIK", "TITLE")));
        })
        .body(|body| {
            body.rows(22.0, incidents.len(), |mut row| {
                let cy = incidents[row.index()];
                let sev_col = p.severity_color(cy.severity);
                row.col(|ui| {
                    ui.label(
                        RichText::new(cy.timestamp.format("%m-%d %H:%MZ").to_string())
                            .monospace()
                            .size(10.5)
                            .color(p.fg_muted),
                    );
                });
                row.col(|ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(&cy.event_type)
                                .monospace()
                                .strong()
                                .size(11.0)
                                .color(sev_col),
                        )
                        .truncate(),
                    );
                });
                row.col(|ui| {
                    let tag = cy
                        .cve
                        .as_deref()
                        .or(cy.asn.as_deref())
                        .unwrap_or("-");
                    ui.add(
                        egui::Label::new(
                            RichText::new(tag)
                                .monospace()
                                .size(11.0)
                                .color(p.yellow),
                        )
                        .truncate(),
                    );
                });
                row.col(|ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(&cy.target)
                                .monospace()
                                .size(11.0)
                                .color(p.cyan),
                        )
                        .truncate(),
                    );
                });
                row.col(|ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(&cy.title)
                                .size(11.0)
                                .color(p.fg_primary),
                        )
                        .truncate(),
                    )
                    .on_hover_text(&cy.title);
                });
            });
        });
}
