use crate::widgets::p100_map::render_p100_map;
use argus_core::mouse::HitTarget;
use argus_core::state::AppState;
use argus_core::theme::*;
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    symbols::Marker,
    text::{Line, Span},
    widgets::{
        canvas::{Canvas, Circle, Line as CanvasLine},
        Block, BorderType, Borders, Cell, Clear, Paragraph, Row, Scrollbar, ScrollbarOrientation,
        ScrollbarState, Table,
    },
    Frame,
};

pub fn render_satint_view(frame: &mut Frame, area: Rect, state: &mut AppState) {
    if area.width < 24 || area.height < 10 {
        return;
    }
    frame.render_widget(Clear, area);

    let main_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(46), Constraint::Percentage(54)])
        .split(area);

    // Sol: Ust Polar Radar Skobu (%55) + Alt Kuresel Yorunge Izi Haritasi (%45)
    let left_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(55), Constraint::Percentage(45)])
        .split(main_chunks[0]);

    use argus_core::i18n::t;
    let radar_block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(BORDER_ACTIVE))
        .title(t(
            " [ POLAR RADAR SKOBU (AZ/EL - SGP4) ] ",
            " [ POLAR RADAR SCOPE (AZ/EL - SGP4) ] ",
        ))
        .style(Style::default().bg(BG_PRIMARY).fg(TELETEXT_CYAN));

    let radar_canvas = Canvas::default()
        .marker(Marker::Braille)
        .x_bounds([-100.0, 100.0])
        .y_bounds([-100.0, 100.0])
        .block(radar_block)
        .paint(|ctx| {
            ctx.draw(&Circle { x: 0.0, y: 0.0, radius: 90.0, color: Color::Rgb(44, 56, 72) });
            ctx.draw(&Circle { x: 0.0, y: 0.0, radius: 60.0, color: Color::Rgb(36, 46, 60) });
            ctx.draw(&Circle { x: 0.0, y: 0.0, radius: 30.0, color: Color::Rgb(28, 36, 48) });
            ctx.draw(&CanvasLine { x1: 0.0, y1: -95.0, x2: 0.0, y2: 95.0, color: Color::Rgb(44, 56, 72) });
            ctx.draw(&CanvasLine { x1: -95.0, y1: 0.0, x2: 95.0, y2: 0.0, color: Color::Rgb(44, 56, 72) });

            for (idx, sat) in state.satellites.iter().enumerate() {
                let az_rad = (sat.az_deg - 90.0).to_radians();
                let r = 90.0 - sat.el_deg.clamp(0.0, 90.0);
                let x = r * az_rad.cos();
                let y = -r * az_rad.sin();

                let is_sel = state.selected_domain == 3 && state.selected_row == idx;
                let col = if is_sel {
                    TELETEXT_YELLOW
                } else if sat.el_deg > 10.0 {
                    TELETEXT_GREEN
                } else if sat.next_pass_secs < 600 {
                    TELETEXT_CYAN
                } else {
                    TELETEXT_MAGENTA
                };

                ctx.draw(&Circle {
                    x,
                    y,
                    radius: if is_sel { 4.0 } else { 2.4 },
                    color: col,
                });
            }
        });
    frame.render_widget(radar_canvas, left_chunks[0]);

    let sat_map_block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(BORDER_DIM))
        .title(" [ UYDU YORUNGE IZI (GROUND TRACK - 90 DK) ] ")
        .style(Style::default().bg(BG_PRIMARY));
    let sat_map_inner = sat_map_block.inner(left_chunks[1]);
    frame.render_widget(sat_map_block, left_chunks[1]);
    render_p100_map(frame, sat_map_inner, state);

    // Sag: Uydu Tablosu + Secili Uydu Telemetri, Kesif, Roket Firlatma (S-4a) & NASA DSN (S-4b)
    let right_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(10), Constraint::Length(13)])
        .split(main_chunks[1]);

    let header_cells = [
        t("UYDU", "SATELLITE"),
        "NORAD",
        t("IRTIFA", "ALT"),
        t("HIZ", "VEL"),
        "AZ / EL",
        t("GECIS", "PASS"),
    ]
        .into_iter()
        .map(|h| Cell::from(h).style(Style::default().fg(TELETEXT_YELLOW).add_modifier(Modifier::BOLD)));
    let header = Row::new(header_cells).height(1).style(Style::default().bg(BG_SURFACE));

    let mut rows = Vec::new();
    let q_lower = state.search_query.trim().to_lowercase();
    let matched_sats: Vec<usize> = state
        .satellites
        .iter()
        .enumerate()
        .filter(|(_, sat)| {
            q_lower.is_empty()
                || sat.name.to_lowercase().contains(&q_lower)
                || sat.norad_id.to_string().contains(&q_lower)
        })
        .map(|(i, _)| i)
        .collect();
    let total_sats = matched_sats.len();
    let visible_rows = right_chunks[0].height.saturating_sub(3) as usize;
    let max_scroll = total_sats.saturating_sub(1);
    if state.sat_scroll > max_scroll {
        state.sat_scroll = max_scroll;
    }
    let start_idx = state.sat_scroll;

    for (row_offset, &idx) in matched_sats.iter().skip(start_idx).take(visible_rows).enumerate() {
        let Some(sat) = state.satellites.get(idx) else {
            continue;
        };
        let is_sel = (state.selected_domain == 3 && state.selected_row == idx)
            || (state.selected_domain != 3 && row_offset == 0);
        let is_visible = sat.el_deg > 0.0;
        let zebra_bg = if row_offset % 2 == 0 {
            BG_PANEL
        } else {
            BG_PRIMARY
        };
        let row_style = if is_sel {
            Style::default().fg(TELETEXT_YELLOW).bg(BG_HIGHLIGHT).add_modifier(Modifier::BOLD)
        } else if is_visible {
            Style::default().fg(TELETEXT_GREEN).bg(zebra_bg).add_modifier(Modifier::BOLD)
        } else if sat.next_pass_secs < 300 {
            Style::default().fg(TELETEXT_CYAN).bg(zebra_bg)
        } else {
            Style::default().fg(TELETEXT_MAGENTA).bg(zebra_bg)
        };

        let countdown_str = if sat.el_deg > 0.0 {
            "UFUKTA (AKTIF)".to_string()
        } else {
            format!("T-{:02}:{:02} dk", sat.next_pass_secs / 60, sat.next_pass_secs % 60)
        };
        let prefix_name = if is_sel {
            format!("> {}", sat.name)
        } else {
            format!("  {}", sat.name)
        };

        rows.push(
            Row::new(vec![
                Cell::from(prefix_name),
                Cell::from(sat.norad_id.to_string()),
                Cell::from(format!("{:.0}km", sat.alt_km)),
                Cell::from(format!("{:.1}k/s", sat.velocity_kms)),
                Cell::from(format!("{:.0}°/{:+.0}°", sat.az_deg, sat.el_deg)),
                Cell::from(countdown_str),
            ])
            .style(row_style),
        );

        let row_area = Rect {
            x: right_chunks[0].x + 1,
            y: right_chunks[0].y + 2 + row_offset as u16,
            width: right_chunks[0].width.saturating_sub(2),
            height: 1,
        };
        state.hit_tester.register(row_area, HitTarget::TableRow(3, idx));
    }

    let widths = [
        Constraint::Length(18),
        Constraint::Length(8),
        Constraint::Length(9),
        Constraint::Length(9),
        Constraint::Length(13),
        Constraint::Min(14),
    ];

    let table = Table::new(rows, widths).header(header).block(
        Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(BORDER_DIM))
            .title(format!(
                " [ CELESTRAK & SGP4 YORUNGE TAKIBI ({}/{}) ] ",
                (start_idx + 1).min(total_sats),
                total_sats
            ))
            .style(Style::default().bg(BG_PRIMARY).fg(FG_PRIMARY)),
    );
    frame.render_widget(table, right_chunks[0]);

    if total_sats > visible_rows {
        let mut sb_state = ScrollbarState::new(total_sats).position(start_idx);
        let sb = Scrollbar::new(ScrollbarOrientation::VerticalRight)
            .style(Style::default().fg(TELETEXT_CYAN).bg(BG_SURFACE));
        frame.render_stateful_widget(sb, right_chunks[0], &mut sb_state);
    }

    let sel_sat = if state.selected_domain == 3 {
        state.satellites.get(state.selected_row)
    } else {
        matched_sats
            .get(start_idx)
            .and_then(|&i| state.satellites.get(i))
    }
    .or_else(|| state.satellites.first());
    let mut detail_lines = if let Some(s) = sel_sat {
        vec![
            Line::from(vec![
                Span::styled("SECILI UYDU : ", Style::default().fg(FG_MUTED)),
                Span::styled(
                    format!("{} (NORAD #{})", s.name, s.norad_id),
                    Style::default().fg(TELETEXT_YELLOW).add_modifier(Modifier::BOLD),
                ),
                Span::styled(" │ Konum: ", Style::default().fg(FG_MUTED)),
                Span::styled(
                    format!("{:.2}°N, {:.2}°E", s.lat, s.lon),
                    Style::default().fg(TELETEXT_CYAN),
                ),
            ]),
            Line::from(vec![
                Span::styled("Yorunge     : ", Style::default().fg(FG_MUTED)),
                Span::styled(
                    format!("{:.1} km | {:.2} km/s | Ileri Iz: {} nokta (90 dk)", s.alt_km, s.velocity_kms, s.ground_track.len()),
                    Style::default().fg(TELETEXT_GREEN),
                ),
            ]),
            Line::from(vec![
                Span::styled("Model       : ", Style::default().fg(FG_MUTED)),
                Span::styled("CelesTrak GP + SGP4 WGS-84 + SatNOGS DB", Style::default().fg(FG_SECONDARY)),
            ]),
        ]
    } else {
        vec![Line::from(Span::styled("CelesTrak uydu verisi yukleniyor...", Style::default().fg(FG_MUTED)))]
    };

    // SENTINEL v2: Secili uydunun canli SatNOGS transponder/frekans listesi
    if let Some(s) = sel_sat {
        if let Some(txs) = state.satnogs_transmitters.get(&s.norad_id) {
            if !txs.is_empty() {
                detail_lines.push(Line::from(Span::styled(
                    format!("--- SATNOGS CANLI TRANSPONDERLER ({}) ---", txs.len()),
                    Style::default().fg(TELETEXT_GREEN).add_modifier(Modifier::BOLD),
                )));
                for tx in txs.iter().take(2) {
                    let dl = tx
                        .downlink_mhz
                        .map(|m| format!("{:.3}MHz", m))
                        .unwrap_or_else(|| "-".into());
                    let ul = tx
                        .uplink_mhz
                        .map(|m| format!(" UL:{:.3}", m))
                        .unwrap_or_default();
                    detail_lines.push(Line::from(vec![
                        Span::styled(
                            format!("[TX:{}] ", tx.mode),
                            Style::default().fg(TELETEXT_YELLOW).add_modifier(Modifier::BOLD),
                        ),
                        Span::styled(
                            format!("DL:{}{} │ ", dl, ul),
                            Style::default().fg(TELETEXT_CYAN),
                        ),
                        Span::styled(
                            tx.description.chars().take(34).collect::<String>(),
                            Style::default().fg(FG_PRIMARY),
                        ),
                    ]));
                }
            }
        }
    }

    let mut recon: Vec<_> = state.recon_windows.iter().collect();
    recon.sort_by_key(|r| r.aos_secs);
    if recon.is_empty() {
        detail_lines.push(Line::from(vec![
            Span::styled(
                "[RECON]     : ",
                Style::default().fg(TELETEXT_MAGENTA).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                "Kesif penceresi hesaplaniyor (SGP4 + Bulut)...",
                Style::default().fg(FG_MUTED),
            ),
        ]));
    } else {
        detail_lines.push(Line::from(Span::styled(
            "--- YAKLASAN KESIF UYDUSU PENCERELERI (EO/SAR/SIGINT) ---",
            Style::default().fg(BORDER_ACTIVE).add_modifier(Modifier::BOLD),
        )));
        for rw in recon.into_iter().take(3) {
            let aos_str = if rw.aos_secs == 0 {
                "AKTIF".to_string()
            } else if rw.aos_secs < 60 {
                format!("{}sn", rw.aos_secs)
            } else {
                format!("{}dk", rw.aos_secs / 60)
            };
            let cloud_str = if rw.cloud_blocked {
                "BULUT:KAPALI"
            } else {
                "BULUT:ACIK"
            };
            detail_lines.push(Line::from(vec![
                Span::styled(
                    "[RECON] ",
                    Style::default().fg(TELETEXT_MAGENTA).add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("{} {} -> ", rw.sat_name, rw.sensor_type),
                    Style::default().fg(TELETEXT_CYAN).add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("AOS:{} El:{:.0}° ", aos_str, rw.max_el_deg),
                    Style::default().fg(if rw.aos_secs <= 300 { TELETEXT_YELLOW } else { FG_PRIMARY }),
                ),
                Span::styled(
                    format!("({})", cloud_str),
                    Style::default().fg(if rw.cloud_blocked { TELETEXT_RED } else { TELETEXT_GREEN }),
                ),
            ]));
        }
    }

    if !state.rocket_launches.is_empty() {
        detail_lines.push(Line::from(Span::styled(
            format!("--- YAKLASAN ROKET FIRLATMALARI (LL2: {}) ---", state.rocket_launches.len()),
            Style::default().fg(TELETEXT_YELLOW).add_modifier(Modifier::BOLD),
        )));
        for ln in state.rocket_launches.iter().take(2) {
            detail_lines.push(Line::from(vec![
                Span::styled(format!("[{}] ", ln.status), Style::default().fg(TELETEXT_GREEN).add_modifier(Modifier::BOLD)),
                Span::styled(ln.name.chars().take(28).collect::<String>(), Style::default().fg(FG_PRIMARY)),
                Span::styled(format!(" │ {} │ {}", ln.orbit, ln.net_utc.chars().take(16).collect::<String>()), Style::default().fg(TELETEXT_CYAN)),
            ]));
        }
    }
    if !state.dsn_links.is_empty() {
        let dsn_summary: String = state
            .dsn_links
            .iter()
            .take(4)
            .map(|d| format!("{}:{}({} {:.0}k)", d.dish, d.spacecraft, d.signal_band, d.down_rate_kbps))
            .collect::<Vec<_>>()
            .join(" │ ");
        detail_lines.push(Line::from(vec![
            Span::styled("[DSN-70M] ", Style::default().fg(TELETEXT_MAGENTA).add_modifier(Modifier::BOLD)),
            Span::styled(dsn_summary, Style::default().fg(FG_SECONDARY)),
        ]));
    }

    let aos_p = Paragraph::new(detail_lines).block(
        Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(BORDER_DIM))
            .title(" [ YER ISTASYONU, RECON, ROKET (S-4) & NASA DSN ] ")
            .style(Style::default().bg(BG_PANEL).fg(FG_PRIMARY)),
    );
    frame.render_widget(aos_p, right_chunks[1]);
}
