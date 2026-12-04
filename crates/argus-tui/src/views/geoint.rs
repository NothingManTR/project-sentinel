use crate::widgets::{inspector::render_inspector_panel, p100_map::render_p100_map};
use argus_core::geo::{haversine_km, initial_bearing_deg, radar_horizon_km};
use argus_core::mouse::HitTarget;
use argus_core::state::AppState;
use argus_core::theme::*;
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph},
    Frame,
};

pub fn render_geoint_view(frame: &mut Frame, area: Rect, state: &mut AppState) {
    let sidebar_w = if area.width >= 108 { 27 } else { 25 };
    if area.width >= 104 {
        if state.show_inspector {
            let cols = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([
                    Constraint::Length(sidebar_w),
                    Constraint::Min(48),
                    Constraint::Percentage(22),
                ])
                .split(area);

            render_geoint_sidebar(frame, cols[0], state);

            let map_block = Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(BORDER_ACTIVE))
                .title(" [ GEOINT // TAKTIK HARITA (T:Optik │ Y:Yakin │ K:Kokpit │ X:Ciz │ ::Sorgu │ V:Stil │ P:Simge) ] ")
                .style(Style::default().bg(BG_PRIMARY));
            let map_inner = map_block.inner(cols[1]);
            frame.render_widget(map_block, cols[1]);
            render_p100_map(frame, map_inner, state);

            render_inspector_panel(frame, cols[2], state);
        } else {
            let cols = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Length(sidebar_w), Constraint::Min(48)])
                .split(area);

            render_geoint_sidebar(frame, cols[0], state);

            let map_block = Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(BORDER_ACTIVE))
                .title(" [ GEOINT // GENIS TAKTIK HARITA (I:Denetci Ac │ V:Stil │ P:Simge │ N:Gece/Gunduz │ Shift+W:Web) ] ")
                .style(Style::default().bg(BG_PRIMARY));
            let map_inner = map_block.inner(cols[1]);
            frame.render_widget(map_block, cols[1]);
            render_p100_map(frame, map_inner, state);
        }
    } else if state.show_inspector && area.width >= 60 {
        let main_chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(72), Constraint::Percentage(28)])
            .split(area);

        let map_block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(BORDER_ACTIVE))
            .title(" [ GEOINT // TAKTIK HARITA (I:Genislet │ V:Stil │ Shift+W:Web │ +/-:Zoom) ] ")
            .style(Style::default().bg(BG_PRIMARY));
        let map_inner = map_block.inner(main_chunks[0]);
        frame.render_widget(map_block, main_chunks[0]);
        render_p100_map(frame, map_inner, state);

        render_inspector_panel(frame, main_chunks[1], state);
    } else {
        let map_block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(BORDER_ACTIVE))
            .title(" [ GEOINT // TAM EKRAN HARITA (I:Denetci │ V:Stil │ Shift+W:Web │ +/-:Zoom) ] ")
            .style(Style::default().bg(BG_PRIMARY));
        let map_inner = map_block.inner(area);
        frame.render_widget(map_block, area);
        render_p100_map(frame, map_inner, state);
    }
}

fn fmt_compact(n: usize) -> String {
    if n >= 1000 {
        format!("{:.1}k", (n as f64) / 1000.0)
    } else {
        n.to_string()
    }
}

fn render_geoint_sidebar(frame: &mut Frame, area: Rect, state: &mut AppState) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(5),  // Koordinata Git (Go-To Lat,Lon)
            Constraint::Length(1),  // OSM Overpass Taktik POI Tarama Tetikleyici
            Constraint::Min(10),    // Katman Istatistikleri (Tiklanabilir)
            Constraint::Length(10), // Taktik Cetvel & DVR Ozeti
        ])
        .split(area);

    // 1. Koordinata Git (Go-To Lat,Lon)
    let goto_border = if state.geoint_goto_active {
        TELETEXT_YELLOW
    } else {
        BORDER_DIM
    };
    let goto_box = if state.geoint_goto_active {
        format!(" [ {}_ ]", state.geoint_goto_input)
    } else if state.geoint_goto_input.is_empty() {
        format!(" {:.3}, {:.3}", state.map_center_lat, state.map_center_lon)
    } else {
        format!(" {}", state.geoint_goto_input)
    };
    let goto_p = Paragraph::new(vec![
        Line::from(Span::styled(
            "Ornek: 39.92, 32.85",
            Style::default().fg(FG_MUTED),
        )),
        Line::from(Span::styled(
            goto_box,
            Style::default()
                .fg(if state.geoint_goto_active { TELETEXT_BLACK } else { TELETEXT_CYAN })
                .bg(if state.geoint_goto_active { TELETEXT_YELLOW } else { BG_SURFACE })
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(
            if state.geoint_goto_active {
                "Enter: Git │ Esc: Iptal"
            } else {
                "Tikla / [G] Koord Gir"
            },
            Style::default().fg(FG_SECONDARY),
        )),
    ])
    .block(
        Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(goto_border))
            .title(" [ KOORDINATA GIT ] ")
            .style(Style::default().bg(BG_PANEL)),
    );
    frame.render_widget(goto_p, chunks[0]);
    state.hit_tester.register(chunks[0], HitTarget::GeoGoToInput);

    use argus_core::i18n::t;
    // 1.5 OSM Overpass Taktik POI Tarama Düğmesi
    let poi_lbl = if state.overpass_running {
        t(" [OSM POI TARANIYOR...] ", " [SCANNING OSM POIs...] ").to_string()
    } else {
        format!(" [{} ({})] ", t("OSM POI Tara", "Scan OSM POIs"), state.tactical_pois.len())
    };
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            poi_lbl,
            Style::default()
                .fg(TELETEXT_BLACK)
                .bg(if state.overpass_running { TELETEXT_YELLOW } else { TELETEXT_GREEN })
                .add_modifier(Modifier::BOLD),
        )))
        .style(Style::default().bg(BG_PRIMARY)),
        chunks[1],
    );
    state.hit_tester.register(chunks[1], HitTarget::OverpassScanTrigger);

    // 2. Canli Katman Istatistikleri & Hizli Anahtarlar
    let layers_area = chunks[2];
    let ruler_area = chunks[3];
    let mil_air = state.air_targets.iter().filter(|t| t.is_military).count();
    let mil_sea = state.sea_targets.iter().filter(|t| t.is_military).count();
    let wx_total = state.weather_points.len() + usize::from(state.station_weather.is_some());
    let layer_items: [(&str, usize, String, ratatui::style::Color); 21] = [
        ("Hava ADS-B", 0, format!("{}/{}M", fmt_compact(state.air_targets.len()), mil_air), TELETEXT_CYAN),
        ("Deniz AIS", 1, format!("{}/{}W", fmt_compact(state.sea_targets.len()), mil_sea), TELETEXT_GREEN),
        ("Uydu SGP4", 2, format!("{}", state.satellites.len()), TELETEXT_MAGENTA),
        ("Termal", 3, format!("{}", state.firms_fires.len()), TELETEXT_YELLOW),
        ("Deprem/Cat", 4, format!("{}/{}", state.earthquakes.len(), state.acled_events.len()), TELETEXT_RED),
        ("EW GPS-JAM", 5, format!("{}", state.gps_jamming_zones.len()), TELETEXT_MAGENTA),
        ("CBRN Radyo", 6, format!("{}", state.radiation_measurements.len()), TELETEXT_GREEN),
        ("KiwiSDR HF", 7, format!("{}", state.sdr_nodes.len()), TELETEXT_GREEN),
        ("Deniz Kbl", 8, format!("{}", state.subsea_cables.len()), TELETEXT_CYAN),
        ("Hava Dur.", 9, format!("{}", wx_total), TELETEXT_CYAN),
        ("K-4 Fuzyon", 10, format!("{}", state.fusion_clusters.len()), TELETEXT_RED),
        ("NOTAM/SIG", 11, format!("{}", state.airspace_warnings.len()), TELETEXT_YELLOW),
        ("Gece/Gund", 12, "SOLAR".to_string(), TELETEXT_YELLOW),
        ("Us/Cph/Rkt", 13, format!("{}/{}/{}", state.military_bases.len(), state.frontline_zones.len(), state.rocket_launches.len()), TELETEXT_RED),
        ("Bln/APR/NV", 14, format!("{}/{}/{}", state.strat_balloons.len(), state.aprs_tracks.len(), state.maritime_warnings.len()), TELETEXT_CYAN),
        ("Afet/METAR", 15, format!("{}/{}", state.natural_events.len(), state.metar_reports.len()), TELETEXT_GREEN),
        ("GNSS Izgr", 16, format!("{}", state.gnss_grid.len()), TELETEXT_MAGENTA),
        ("Skl/Yangin", 17, format!("{}/{}", state.cyclones.len(), state.fire_perimeters.len()), TELETEXT_RED),
        ("Altyapi", 18, format!("{}", state.infra_sites.len()), TELETEXT_CYAN),
        ("Ciz/Geofnc", 19, format!("{}", state.whiteboard.annotations.len()), TELETEXT_YELLOW),
        ("Dunya Rdy", 20, format!("{}", state.world_radios.len()), TELETEXT_GREEN),
    ];

    let max_l = layers_area.height.saturating_sub(2) as usize;
    let mut layer_lines = Vec::new();
    for (row_i, (name, bit, cnt, col)) in layer_items.iter().take(max_l).enumerate() {
        let on = (state.geoint_layers & (1u32 << *bit)) != 0;
        let mark = if on { "[x]" } else { "[ ]" };
        layer_lines.push(Line::from(vec![
            Span::styled(
                format!("{} ", mark),
                Style::default()
                    .fg(if on { TELETEXT_GREEN } else { FG_MUTED })
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("{:<11}", name),
                Style::default().fg(if on { FG_PRIMARY } else { FG_MUTED }),
            ),
            Span::styled(
                cnt.clone(),
                Style::default()
                    .fg(if on { *col } else { FG_MUTED })
                    .add_modifier(if on { Modifier::BOLD } else { Modifier::empty() }),
            ),
        ]));
        state.hit_tester.register(
            Rect {
                x: layers_area.x + 1,
                y: layers_area.y + 1 + row_i as u16,
                width: layers_area.width.saturating_sub(2),
                height: 1,
            },
            HitTarget::GeointLayer(*bit),
        );
    }

    let layers_p = Paragraph::new(layer_lines).block(
        Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(BORDER_DIM))
            .title(" [ KATMANLAR (TIKLA) ] ")
            .style(Style::default().bg(BG_PANEL)),
    );
    frame.render_widget(layers_p, layers_area);

    // 3. Taktik Cetvel, Radar Ufku & DVR Ozeti
    let mut sum_lines = Vec::new();
    if let Some(r) = &state.tactical_ruler {
        let (la, loa, lbl_a) = &r.pin_a;
        sum_lines.push(Line::from(vec![
            Span::styled("PinA: ", Style::default().fg(TELETEXT_YELLOW)),
            Span::styled(format!("{} ({:.1},{:.1})", lbl_a, la, loa), Style::default().fg(FG_PRIMARY)),
        ]));
        if let Some((lb, lob, lbl_b)) = &r.pin_b {
            let d_km = haversine_km(*la, *loa, *lb, *lob);
            let brg = initial_bearing_deg(*la, *loa, *lb, *lob);
            sum_lines.push(Line::from(vec![
                Span::styled("PinB: ", Style::default().fg(TELETEXT_CYAN)),
                Span::styled(lbl_b.clone(), Style::default().fg(FG_PRIMARY)),
            ]));
            sum_lines.push(Line::from(Span::styled(
                format!("Mes: {:.0}km ({:.0}NM) {:03.0}°", d_km, d_km / 1.852, brg),
                Style::default().fg(TELETEXT_GREEN).add_modifier(Modifier::BOLD),
            )));
        }
        if let Some(rk) = r.threat_ring_km {
            sum_lines.push(Line::from(Span::styled(
                format!("Halka: {:.0} km │ LOS(10km): {:.0}km", rk, radar_horizon_km(50.0, 10000.0)),
                Style::default().fg(TELETEXT_RED),
            )));
        }
    } else {
        sum_lines.push(Line::from(Span::styled(
            "Cetvel: Kapali (PinA/PinB)",
            Style::default().fg(FG_MUTED),
        )));
    }

    sum_lines.push(Line::from(Span::styled(
        format!(
            "DVR: {} │ {} Kare",
            if state.dvr.replay_offset_mins == 0 && state.dvr.active_archive.is_none() {
                "CANLI".to_string()
            } else if state.dvr.active_archive.is_some() && state.dvr.replay_offset_mins == 0 {
                format!("ARSIV ({}x)", state.dvr.play_speed)
            } else {
                format!("-{}dk ({}x)", state.dvr.replay_offset_mins, state.dvr.play_speed)
            },
            state.dvr.snapshots.len()
        ),
        Style::default().fg(if state.dvr.is_playing { TELETEXT_YELLOW } else { TELETEXT_CYAN }),
    )));
    sum_lines.push(Line::from(Span::styled(
        format!("Dark-Ship: {} │ AAR: {}", state.dark_ships.len(), state.aar_pairs.len()),
        Style::default().fg(TELETEXT_MAGENTA),
    )));
    sum_lines.push(Line::from(Span::styled(
        format!("Stil: {}", state.map_style.label()),
        Style::default().fg(FG_SECONDARY),
    )));

    let sum_p = Paragraph::new(sum_lines).block(
        Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(BORDER_DIM))
            .title(" [ CETVEL & DVR ] ")
            .style(Style::default().bg(BG_PANEL)),
    );
    frame.render_widget(sum_p, ruler_area);
}
