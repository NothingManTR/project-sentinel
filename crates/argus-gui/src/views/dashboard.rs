use crate::icons::{draw_icon, icon_button, Icon};
use crate::map::HybridMapWidget;
use crate::theme::GuiPalette;
use crate::widgets::sparkline::draw_bar_gauge;
use crate::widgets::{kpi_box, pill, section_header, PhotoTextureCache};
use argus_core::i18n::t;
use argus_core::state::AppState;
use argus_core::types::{ActiveView, DashboardLayout};
use argus_runtime::ArgusController;
use eframe::egui::{self, RichText, ScrollArea, Vec2};

pub fn render_dashboard_view(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    ctrl: &ArgusController,
    st: &mut AppState,
    map: &mut HybridMapWidget,
    photos: &mut PhotoTextureCache,
    p: &GuiPalette,
) {
    // Top Command Controls
    ui.horizontal_wrapped(|ui| {
        let (icon_rect, _) = ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
        draw_icon(ui.painter(), icon_rect.center(), 14.0, Icon::Compass, p.yellow);
        ui.label(
            RichText::new(t("KOMUTA MASASI", "COMMAND DECK"))
                .strong()
                .size(13.0)
                .color(p.yellow),
        );
        ui.separator();
        for (lay, lbl) in [
            (DashboardLayout::OpsDeck, t("Ops Kokpit", "Ops Deck")),
            (DashboardLayout::FocusMap, t("Harita Odak", "Focus Map")),
            (DashboardLayout::ClassicGrid, t("İstihbarat Izgara", "Intel Grid")),
        ] {
            if ui.selectable_label(st.dashboard_layout == lay, lbl).clicked() {
                st.dashboard_layout = lay;
            }
        }
        ui.separator();
        for (idx, lbl) in [
            (0, "TR"),
            (1, "IST"),
            (2, t("D.Akd", "E.Med")),
            (3, t("Karad", "BlackSea")),
            (5, "CENTCOM"),
            (4, t("Küresel", "Global")),
        ] {
            if ui.small_button(lbl).clicked() {
                ArgusController::apply_region_preset(st, idx);
            }
        }
        ui.separator();
        if icon_button(
            ui,
            Icon::Sparkles,
            t("AI Sitrep", "AI Sitrep"),
            p.magenta,
            false,
        )
        .clicked()
        {
            ArgusController::spawn_ai_sitrep(&ctrl.state, st, false);
        }
        if icon_button(
            ui,
            Icon::Radar,
            t("Yakınlık Halkası (Y)", "Nearby Ring (Y)"),
            p.cyan,
            st.nearby_radius_km.is_some(),
        )
        .clicked()
        {
            ArgusController::cycle_nearby_radius(st);
        }
    });
    ui.add_space(4.0);

    // KPI Strip
    ui.horizontal_wrapped(|ui| {
        let mil_air = st.air_targets.iter().filter(|a| a.is_military).count();
        let mil_sea = st.sea_targets.iter().filter(|s| s.is_military).count();
        kpi_box(
            ui,
            t("HAVA (ADS-B)", "AIR (ADS-B)"),
            &format!("{} ({}M)", st.air_targets.len(), mil_air),
            p.cyan,
            p,
        );
        kpi_box(
            ui,
            t("DENİZ (AIS)", "SEA (AIS)"),
            &format!("{} ({}M)", st.sea_targets.len(), mil_sea),
            p.green,
            p,
        );
        kpi_box(
            ui,
            t("UYDU (SGP4)", "SAT (SGP4)"),
            &format!("{}", st.satellites.len()),
            p.magenta,
            p,
        );
        kpi_box(
            ui,
            t("FÜZYON / YAKINSAMA", "FUSION / CONV"),
            &format!("{} / {}", st.fusion_clusters.len(), st.convergence_cards.len()),
            p.yellow,
            p,
        );
        kpi_box(
            ui,
            t("TERMAL / SİSMİK", "THERMAL / EQ"),
            &format!("{} / {}", st.firms_fires.len(), st.earthquakes.len()),
            p.red,
            p,
        );
        if let Some(ref d) = st.latest_delta {
            kpi_box(
                ui,
                "SWEEP DELTA",
                &format!("+{} / -{}", d.escalated.len(), d.deescalated.len()),
                p.yellow,
                p,
            );
        }
    });
    ui.add_space(6.0);

    match st.dashboard_layout {
        DashboardLayout::FocusMap => {
            map.render_with_photos(ui, ctx, st, photos, p);
        }
        DashboardLayout::OpsDeck => {
            let total_h = ui.available_height().max(300.0);
            let map_h = (total_h * 0.62).max(200.0);
            ui.allocate_ui(Vec2::new(ui.available_width(), map_h), |ui| {
                map.render_with_photos(ui, ctx, st, photos, p);
            });
            ui.add_space(6.0);
            render_bottom_intel_dock(ui, st, p);
        }
        DashboardLayout::ClassicGrid => {
            let total_h = ui.available_height().max(320.0);
            let top_h = (total_h * 0.54).max(180.0);
            ui.allocate_ui(Vec2::new(ui.available_width(), top_h), |ui| {
                ui.columns(2, |cols| {
                    map.render_with_photos(&mut cols[0], ctx, st, photos, p);
                    render_convergence_and_cii_panel(&mut cols[1], st, p);
                });
            });
            ui.add_space(6.0);
            render_bottom_intel_dock(ui, st, p);
        }
    }
}

fn render_convergence_and_cii_panel(ui: &mut egui::Ui, st: &mut AppState, p: &GuiPalette) {
    section_header(
        ui,
        t("YAKINSAMA & CII-32 LİDERLERİ", "CONVERGENCE & TOP CII-32"),
        None,
        p,
    );
    ScrollArea::vertical().id_salt("dash_conv_scroll").show(ui, |ui| {
        if !st.convergence_cards.is_empty() {
            for card in st.convergence_cards.iter().take(4) {
                ui.horizontal(|ui| {
                    pill(
                        ui,
                        &format!("SCORE {}", card.score),
                        p.bg_primary,
                        if card.score >= 70 { p.red } else { p.yellow },
                    );
                    ui.label(
                        RichText::new(&card.title)
                            .strong()
                            .size(12.0)
                            .color(p.fg_primary),
                    );
                });
                ui.label(
                    RichText::new(card.evidence_summary.join(" | "))
                        .size(11.0)
                        .color(p.fg_secondary),
                );
                ui.separator();
            }
        }
        ui.add_space(4.0);
        for c in st.cii_rankings.iter().take(8) {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{:<3} {:<14}", c.iso2, c.name))
                        .monospace()
                        .size(11.0)
                        .color(p.fg_primary),
                );
                let col = if c.score >= 70 {
                    p.red
                } else if c.score >= 45 {
                    p.yellow
                } else {
                    p.green
                };
                draw_bar_gauge(
                    ui,
                    (c.score as f32) / 100.0,
                    Vec2::new(90.0, 10.0),
                    col,
                    p.bg_primary,
                    p.border_dim,
                );
                ui.label(
                    RichText::new(format!("{:>3}", c.score))
                        .monospace()
                        .strong()
                        .size(11.0)
                        .color(col),
                );
            });
        }
    });
}

fn render_bottom_intel_dock(ui: &mut egui::Ui, st: &mut AppState, p: &GuiPalette) {
    ui.horizontal_wrapped(|ui| {
        let tabs = [
            (0, t("Yakınlık & Füzyon", "Proximity & Fusion")),
            (1, t("CII-32 Endeksi", "CII-32 Index")),
            (2, t("OSINT & Çatışma", "OSINT & Conflicts")),
            (3, t("SIGINT & EAM", "SIGINT & EAM")),
            (4, t("Uydu / Sismik / Siber", "Sat / Seismic / Cyber")),
        ];
        for (idx, lbl) in tabs {
            if ui.selectable_label(st.dashboard_dock_tab == idx, lbl).clicked() {
                st.dashboard_dock_tab = idx;
            }
        }
    });
    ui.separator();

    ScrollArea::vertical().id_salt("dash_dock_scroll").show(ui, |ui| match st.dashboard_dock_tab {
        0 => {
            if !st.nearby_contacts_cache.is_empty() {
                let mut picked_nearby = None;
                for (i, c) in st.nearby_contacts_cache.iter().take(20).enumerate() {
                    ui.horizontal(|ui| {
                        pill(ui, &c.kind_tag, p.bg_primary, p.cyan);
                        if ui
                            .link(
                                RichText::new(format!(
                                    "{} — {:.1} km ({:.0}°)",
                                    c.label, c.dist_km, c.bearing_deg
                                ))
                                .monospace()
                                .size(11.0),
                            )
                            .clicked()
                        {
                            picked_nearby = Some(i);
                        }
                    });
                }
                if let Some(i) = picked_nearby {
                    ArgusController::select_nearby_contact(st, i);
                }
            } else {
                for fc in st.fusion_clusters.iter().take(12) {
                    ui.horizontal(|ui| {
                        pill(ui, &format!("K-4:{}", fc.score), p.bg_primary, p.red);
                        ui.label(
                            RichText::new(format!(
                                "[{}] {} ({:.2}°, {:.2}°)",
                                fc.domains.join("+"),
                                fc.summary,
                                fc.lat,
                                fc.lon
                            ))
                            .size(11.5)
                            .color(p.fg_primary),
                        );
                    });
                }
                if st.fusion_clusters.is_empty() {
                    ui.label(
                        RichText::new(t(
                            "Yakınlık halkası için [Y] tuşuna basın veya canlı füzyon bekleniyor...",
                            "Press [Y] for nearby radar ring or waiting for live fusion clusters...",
                        ))
                        .color(p.fg_muted),
                    );
                }
            }
        }
        1 => {
            for c in st.cii_rankings.iter().take(20) {
                ui.horizontal(|ui| {
                    let col = if c.score >= 70 { p.red } else if c.score >= 45 { p.yellow } else { p.green };
                    ui.label(RichText::new(format!("{:<3} {:<16}", c.iso2, c.name)).monospace().size(11.0));
                    draw_bar_gauge(ui, (c.score as f32) / 100.0, Vec2::new(120.0, 10.0), col, p.bg_panel, p.border_dim);
                    ui.label(RichText::new(format!("{} {}", c.score, c.band.label())).monospace().size(11.0).color(col));
                });
            }
        }
        2 => {
            for n in st.news.iter().take(18) {
                ui.horizontal(|ui| {
                    pill(ui, &n.source, p.bg_primary, p.yellow);
                    ui.label(RichText::new(&n.title).size(11.5).color(p.fg_primary));
                });
            }
        }
        3 => {
            for eam in st.eam_messages.iter().take(14) {
                ui.horizontal(|ui| {
                    pill(ui, "HFGCS EAM", p.bg_primary, p.red);
                    ui.label(
                        RichText::new(format!(
                            "{} [{:.0}kHz] {} — {}",
                            eam.timestamp.format("%H:%MZ"),
                            eam.frequency_khz,
                            eam.preamble,
                            eam.content
                        ))
                        .monospace()
                        .size(11.0)
                        .color(p.fg_primary),
                    );
                });
            }
            if st.eam_messages.is_empty()
                && ui
                    .button(t("SIGINT / KiwiSDR Ekranını Aç (F5)", "Open SIGINT / KiwiSDR View (F5)"))
                    .clicked()
            {
                st.active_view = ActiveView::Sigint;
            }
        }
        _ => {
            ui.columns(3, |cols| {
                cols[0].label(RichText::new(t("UYDU (SGP4)", "SATELLITES")).strong().color(p.magenta));
                for s in st.satellites.iter().take(8) {
                    cols[0].label(
                        RichText::new(format!("{}  {:.1}°N {:.1}°E  {:.0}km", s.name, s.lat, s.lon, s.alt_km))
                            .monospace()
                            .size(10.5),
                    );
                }
                cols[1].label(RichText::new(t("DEPREM", "SEISMIC")).strong().color(p.yellow));
                for eq in st.earthquakes.iter().take(8) {
                    cols[1].label(
                        RichText::new(format!("M{:.1} {}", eq.mag, eq.place))
                            .size(11.0),
                    );
                }
                cols[2].label(RichText::new(t("SİBER (KEV/IODA)", "CYBER")).strong().color(p.cyan));
                for cy in st.cyber_incidents.iter().take(8) {
                    cols[2].label(
                        RichText::new(format!("[{}] {}", cy.event_type, cy.title))
                            .size(11.0),
                    );
                }
            });
        }
    });
}
