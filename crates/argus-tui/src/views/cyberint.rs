use argus_core::mouse::HitTarget;
use argus_core::state::AppState;
use argus_core::theme::*;
use argus_core::types::ThreatSeverity;
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Cell, Clear, Paragraph, Row, Scrollbar, ScrollbarOrientation, ScrollbarState, Table},
    Frame,
};

pub fn render_cyberint_view(frame: &mut Frame, area: Rect, state: &mut AppState) {
    if area.width < 20 || area.height < 8 {
        return;
    }
    frame.render_widget(Clear, area);

    let live_strip_h = if area.height >= 24 { 7 } else { 0 };
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(4),            // Shodan Canlı Sorgu Terminali & Hızlı Hedefler
            Constraint::Length(6),            // Shodan Host Recon Önbellek Sonucu
            Constraint::Min(8),               // CISA KEV & IODA Siber Olaylar
            Constraint::Length(live_strip_h), // S-5 RIPE RIS Live BGP + W-4 OONI Sansür
        ])
        .split(area);

    // 1. Shodan Sorgu Terminali
    let presets = ["1.1.1.1", "8.8.8.8", "9.9.9.9"];
    let mut line2 = vec![
        Span::styled("Hedef IP / Host: ", Style::default().fg(FG_SECONDARY).add_modifier(Modifier::BOLD)),
        Span::styled(
            format!(" [ {}_ ] ", state.shodan_input_ip),
            Style::default().fg(TELETEXT_BLACK).bg(TELETEXT_CYAN).add_modifier(Modifier::BOLD),
        ),
        Span::styled("  [Enter: Tara]  Hizli: ", Style::default().fg(FG_MUTED)),
    ];

    let mut px = chunks[0]
        .x
        .saturating_add(1)
        .saturating_add(line2.iter().map(|s| s.content.chars().count() as u16).sum::<u16>());
    let right_limit = chunks[0].x.saturating_add(chunks[0].width.saturating_sub(1));
    for (idx, ip) in presets.iter().enumerate() {
        let lbl = format!("[{}]", ip);
        let w = lbl.chars().count() as u16;
        if px.saturating_add(w) <= right_limit {
            state.hit_tester.register(
                Rect {
                    x: px,
                    y: chunks[0].y + 2,
                    width: w,
                    height: 1,
                },
                HitTarget::ShodanPreset(idx),
            );
            line2.push(Span::styled(
                lbl,
                Style::default().fg(TELETEXT_YELLOW).bg(BG_SURFACE).add_modifier(Modifier::BOLD),
            ));
            line2.push(Span::raw(" "));
            px = px.saturating_add(w).saturating_add(1);
        }
    }
    let pivot_lbl = if state.cyber_pivot_running {
        " [PIVOT TARANIYOR...] "
    } else {
        " [Ctrl+P: Graph Pivot] "
    };
    let pw = pivot_lbl.chars().count() as u16;
    if px.saturating_add(pw) <= right_limit {
        state.hit_tester.register(
            Rect { x: px, y: chunks[0].y + 2, width: pw, height: 1 },
            HitTarget::CyberPivotTrigger,
        );
        line2.push(Span::styled(
            pivot_lbl,
            Style::default()
                .fg(TELETEXT_BLACK)
                .bg(if state.cyber_pivot_running { TELETEXT_YELLOW } else { TELETEXT_MAGENTA })
                .add_modifier(Modifier::BOLD),
        ));
        line2.push(Span::raw(" "));
        px = px.saturating_add(pw).saturating_add(1);
    }
    let gleif_lbl = if state.gleif_running {
        " [LEI..] "
    } else {
        " [GLEIF LEI] "
    };
    let gw = gleif_lbl.chars().count() as u16;
    if px.saturating_add(gw) <= right_limit {
        state.hit_tester.register(
            Rect { x: px, y: chunks[0].y + 2, width: gw, height: 1 },
            HitTarget::GleifLookupTrigger,
        );
        line2.push(Span::styled(
            gleif_lbl,
            Style::default()
                .fg(TELETEXT_BLACK)
                .bg(if state.gleif_running { TELETEXT_YELLOW } else { TELETEXT_GREEN })
                .add_modifier(Modifier::BOLD),
        ));
    }

    use argus_core::i18n::t;
    let query_p = Paragraph::new(vec![
        Line::from(vec![
            Span::styled(
                t(
                    "SHODAN + RIPE BGP + CANLI PORT KESIF TERMINALI ",
                    "SHODAN + RIPE BGP + LIVE PORT RECON TERMINAL ",
                ),
                Style::default().fg(TELETEXT_CYAN).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                t(
                    "│ [HIBRIT ALTYAPI, ASN & TCP/BANNER TARAMA]",
                    "│ [HYBRID INFRA, ASN, GRAPH PIVOT & GLEIF LEI]",
                ),
                Style::default().fg(TELETEXT_GREEN),
            ),
        ]),
        Line::from(line2),
    ])
    .block(
        Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(BORDER_ACTIVE))
            .title(t(
                " [ CYBERINT // HIBRIT ALTYAPI, BGP & CANLI PORT KESIF TERMINALI ] ",
                " [ CYBERINT // HYBRID RECON, BGP PIVOT & CORPORATE LEI TERMINAL ] ",
            ))
            .style(Style::default().bg(BG_PANEL).fg(FG_PRIMARY)),
    );
    frame.render_widget(query_p, chunks[0]);

    // 2. Taranan Host / Kripto / Hudson Rock Detayı
    let host_info_lines = if let Some(ref w) = state.crypto_wallet_report {
        let sdn_span = if w.ofac_sanctioned {
            Span::styled(
                " [SANCTIONED — US OFAC SDN] ",
                Style::default()
                    .fg(TELETEXT_WHITE)
                    .bg(TELETEXT_RED)
                    .add_modifier(Modifier::BOLD),
            )
        } else {
            Span::styled(
                " [OFAC SDN: CLEAN] ",
                Style::default()
                    .fg(TELETEXT_BLACK)
                    .bg(TELETEXT_GREEN)
                    .add_modifier(Modifier::BOLD),
            )
        };
        let tx_line = if w.recent_txs.is_empty() {
            "-".to_string()
        } else {
            w.recent_txs.join(" | ")
        };
        vec![
            Line::from(vec![
                Span::styled(
                    format!("{} WALLET: ", w.chain),
                    Style::default().fg(TELETEXT_CYAN).add_modifier(Modifier::BOLD),
                ),
                Span::styled(&w.address, Style::default().fg(TELETEXT_YELLOW)),
                Span::raw(" "),
                sdn_span,
            ]),
            Line::from(vec![
                Span::styled(t("Bakiye: ", "Balance: "), Style::default().fg(FG_MUTED)),
                Span::styled(
                    format!("{:.6} {}", w.balance_native, w.chain),
                    Style::default().fg(TELETEXT_GREEN).add_modifier(Modifier::BOLD),
                ),
                Span::styled(" │ TX: ", Style::default().fg(FG_MUTED)),
                Span::styled(format!("{}", w.tx_count), Style::default().fg(FG_PRIMARY)),
                Span::styled(
                    format!(" │ OFAC DB: {} addr", state.ofac_crypto_count),
                    Style::default().fg(FG_MUTED),
                ),
            ]),
            Line::from(vec![
                Span::styled(t("Son Islemler: ", "Recent TXs: "), Style::default().fg(FG_MUTED)),
                Span::styled(tx_line, Style::default().fg(FG_SECONDARY)),
            ]),
        ]
    } else if let Some(info) = state
        .shodan_recon_cache
        .get(&state.shodan_input_ip)
        .or_else(|| state.shodan_recon_cache.get(state.shodan_input_ip.trim()))
    {
        let hostnames_str = if info.hostnames.is_empty() { "-".to_string() } else { info.hostnames.join(", ") };
        let ports_str = if info.ports.is_empty() { "-".to_string() } else { info.ports.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(", ") };
        let tags_str = if info.tags.is_empty() { "-".to_string() } else { info.tags.join(", ") };
        let cpes_str = if info.cpes.is_empty() { "-".to_string() } else { info.cpes.join(", ") };
        let vulns_str = if info.vulns.is_empty() { "Bilinen CVE yok".to_string() } else { info.vulns.join(", ") };
        let hr_note = state
            .hudson_rock_summary
            .as_ref()
            .map(|h| format!(" │ HudsonRock: {}", h.summary))
            .unwrap_or_default();
        vec![
            Line::from(vec![
                Span::styled("IP: ", Style::default().fg(FG_MUTED)),
                Span::styled(&info.ip, Style::default().fg(TELETEXT_YELLOW).add_modifier(Modifier::BOLD)),
                Span::styled(" │ Host: ", Style::default().fg(FG_MUTED)),
                Span::styled(hostnames_str, Style::default().fg(FG_PRIMARY).add_modifier(Modifier::BOLD)),
                Span::styled(" │ ISP: ", Style::default().fg(FG_MUTED)),
                Span::styled(info.isp.as_deref().unwrap_or("-"), Style::default().fg(TELETEXT_CYAN)),
                Span::styled(" │ Konum: ", Style::default().fg(FG_MUTED)),
                Span::styled(format!("{}, {}", info.city.as_deref().unwrap_or("-"), info.country.as_deref().unwrap_or("-")), Style::default().fg(FG_PRIMARY)),
            ]),
            Line::from(vec![
                Span::styled("Acik Portlar: ", Style::default().fg(FG_MUTED)),
                Span::styled(ports_str, Style::default().fg(TELETEXT_GREEN).add_modifier(Modifier::BOLD)),
                Span::styled(" │ Etiketler: ", Style::default().fg(FG_MUTED)),
                Span::styled(tags_str, Style::default().fg(TELETEXT_CYAN)),
            ]),
            Line::from(vec![
                Span::styled("CPE: ", Style::default().fg(FG_MUTED)),
                Span::styled(cpes_str, Style::default().fg(FG_SECONDARY)),
                Span::styled(" │ CVE: ", Style::default().fg(FG_MUTED)),
                Span::styled(vulns_str, Style::default().fg(TELETEXT_RED).add_modifier(Modifier::BOLD)),
                Span::styled(hr_note, Style::default().fg(TELETEXT_MAGENTA)),
            ]),
        ]
    } else if !state.gleif_results.is_empty() {
        let mut glines = vec![Line::from(Span::styled(
            format!("GLEIF LEI KURUMSAL SAHIPLIK SONUCLARI ({} kayit — Ontolojiye eklendi):", state.gleif_results.len()),
            Style::default().fg(TELETEXT_GREEN).add_modifier(Modifier::BOLD),
        ))];
        for g in state.gleif_results.iter().take(3) {
            glines.push(Line::from(vec![
                Span::styled(format!("{} ", g.lei), Style::default().fg(TELETEXT_CYAN).add_modifier(Modifier::BOLD)),
                Span::styled(format!("│ {} ", g.legal_name), Style::default().fg(TELETEXT_YELLOW).add_modifier(Modifier::BOLD)),
                Span::styled(format!("│ {}, {} [{}]", g.city, g.country, g.status), Style::default().fg(FG_PRIMARY)),
            ]));
        }
        glines
    } else {
        vec![Line::from(Span::styled(
            t(
                "IP, Domain, BTC/ETH Cuzdan veya MAC yazin: [Enter] Akilli Tara (Shodan/Kripto+OFAC/MAC) | [Ctrl+P] Pivot | [GLEIF LEI]",
                "Enter IP, Domain, BTC/ETH Wallet, or MAC: [Enter] Smart Recon (Shodan/Crypto+OFAC/MAC) | [Ctrl+P] Pivot | [GLEIF LEI]",
            ),
            Style::default().fg(FG_SECONDARY),
        ))]
    };

    let host_p = Paragraph::new(host_info_lines).block(
        Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(BORDER_DIM))
            .title(" [ HOST KESIF DOSYASI ] ")
            .style(Style::default().bg(BG_PRIMARY).fg(FG_PRIMARY)),
    );
    frame.render_widget(host_p, chunks[1]);

    // 3. CISA KEV & IODA Tablosu
    let header_cells = ["TUR", "CVE / ASN", "BASLIK / HEDEF SISTEM", "DETAY VE ETKI"]
        .into_iter()
        .map(|h| Cell::from(h).style(Style::default().fg(TELETEXT_YELLOW).add_modifier(Modifier::BOLD)));
    let header = Row::new(header_cells).height(1).style(Style::default().bg(BG_SURFACE));

    let mut rows = Vec::new();
    let q_lower = state.search_query.trim().to_lowercase();
    let matched_indices: Vec<usize> = state
        .cyber_incidents
        .iter()
        .enumerate()
        .filter(|(_, inc)| {
            q_lower.is_empty()
                || inc.event_type.to_lowercase().contains(&q_lower)
                || inc.title.to_lowercase().contains(&q_lower)
                || inc.target.to_lowercase().contains(&q_lower)
                || inc.cve.as_deref().unwrap_or("").to_lowercase().contains(&q_lower)
                || inc.asn.as_deref().unwrap_or("").to_lowercase().contains(&q_lower)
        })
        .map(|(i, _)| i)
        .collect();
    let total = matched_indices.len();
    let visible_rows = chunks[2].height.saturating_sub(3) as usize;
    let max_scroll = total.saturating_sub(1);
    if state.cyber_scroll > max_scroll {
        state.cyber_scroll = max_scroll;
    }
    let start_idx = state.cyber_scroll;

    for (row_offset, &actual_idx) in matched_indices.iter().skip(start_idx).take(visible_rows).enumerate() {
        let Some(inc) = state.cyber_incidents.get(actual_idx) else {
            continue;
        };
        let is_sel = (state.selected_domain == 4 && state.selected_row == actual_idx)
            || (state.selected_domain != 4 && row_offset == 0);
        let zebra_bg = if row_offset % 2 == 0 {
            BG_PANEL
        } else {
            BG_PRIMARY
        };
        let row_style = if is_sel {
            Style::default()
                .fg(TELETEXT_YELLOW)
                .bg(BG_HIGHLIGHT)
                .add_modifier(Modifier::BOLD)
        } else {
            match inc.severity {
                ThreatSeverity::Critical | ThreatSeverity::Emergency => Style::default()
                    .fg(TELETEXT_RED)
                    .bg(zebra_bg)
                    .add_modifier(Modifier::BOLD),
                ThreatSeverity::Warning => Style::default().fg(TELETEXT_YELLOW).bg(zebra_bg),
                _ => Style::default().fg(TELETEXT_CYAN).bg(zebra_bg),
            }
        };

        let tag = inc.cve.clone().or_else(|| inc.asn.clone()).unwrap_or_else(|| "-".to_string());
        let ev_prefix = if is_sel {
            format!("> {}", inc.event_type)
        } else {
            format!("  {}", inc.event_type)
        };

        rows.push(
            Row::new(vec![
                Cell::from(ev_prefix),
                Cell::from(tag),
                Cell::from(inc.title.as_str()),
                Cell::from(inc.target.as_str()),
            ])
            .style(row_style),
        );

        let row_area = Rect {
            x: chunks[2].x + 1,
            y: chunks[2].y + 2 + row_offset as u16,
            width: chunks[2].width.saturating_sub(2),
            height: 1,
        };
        state.hit_tester.register(row_area, HitTarget::TableRow(4, actual_idx));
    }

    let widths = [
        Constraint::Length(14),
        Constraint::Length(18),
        Constraint::Length(34),
        Constraint::Min(25),
    ];

    let table = Table::new(rows, widths).header(header).block(
        Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(BORDER_DIM))
            .title(format!(" [ CISA KEV & IODA BGP KESINTILERI ({}/{}) ] ", (start_idx + 1).min(total), total))
            .style(Style::default().bg(BG_PRIMARY).fg(FG_PRIMARY)),
    );
    frame.render_widget(table, chunks[2]);

    if total > visible_rows {
        let mut sb_state = ScrollbarState::new(total).position(start_idx);
        let sb = Scrollbar::new(ScrollbarOrientation::VerticalRight)
            .style(Style::default().fg(TELETEXT_CYAN).bg(BG_SURFACE));
        frame.render_stateful_widget(sb, chunks[2], &mut sb_state);
    }

    // 4. S-5 RIPE RIS Live BGP Anomalileri + W-4 OONI Küresel Sansür Ölçümleri
    if live_strip_h > 0 {
        let bot_cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(52), Constraint::Percentage(48)])
            .split(chunks[3]);

        let mut bgp_lines = Vec::new();
        if state.bgp_live_events.is_empty() {
            bgp_lines.push(Line::from(Span::styled(
                "RIPE RIS Live WebSocket (rrc00) canli BGP prefix/origin izleniyor...",
                Style::default().fg(FG_MUTED),
            )));
        } else {
            for ev in state.bgp_live_events.iter().rev().take(5) {
                let col = if ev.event_kind == "ORIGIN-CHANGE" {
                    TELETEXT_RED
                } else {
                    TELETEXT_YELLOW
                };
                bgp_lines.push(Line::from(vec![
                    Span::styled(
                        format!("{} ", ev.timestamp.format("%H:%M:%S")),
                        Style::default().fg(FG_MUTED),
                    ),
                    Span::styled(
                        format!("[{}] ", ev.event_kind),
                        Style::default().fg(col).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        format!("{} ({})", ev.prefix, ev.asn),
                        Style::default().fg(FG_PRIMARY),
                    ),
                ]));
            }
        }
        let bgp_p = Paragraph::new(bgp_lines).block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(BORDER_DIM))
                .title(format!(" [ S-5: RIPE RIS LIVE BGP ({}) ] ", state.bgp_live_events.len()))
                .style(Style::default().bg(BG_PANEL)),
        );
        frame.render_widget(bgp_p, bot_cols[0]);

        let mut ooni_lines = Vec::new();
        if state.censorship_events.is_empty() {
            ooni_lines.push(Line::from(Span::styled(
                "OONI kuresel internet sansuru/engelleme olcumleri bekleniyor...",
                Style::default().fg(FG_MUTED),
            )));
        } else {
            for c in state.censorship_events.iter().take(5) {
                let (tag, col) = if c.confirmed_blocked {
                    ("ENGEL", TELETEXT_RED)
                } else {
                    ("ANOM ", TELETEXT_YELLOW)
                };
                ooni_lines.push(Line::from(vec![
                    Span::styled(
                        format!("[{}] ", c.country_code),
                        Style::default().fg(TELETEXT_CYAN).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(format!("{} ", tag), Style::default().fg(col).add_modifier(Modifier::BOLD)),
                    Span::styled(
                        format!("{:<14} ({} olcum)", c.target, c.anomaly_count),
                        Style::default().fg(FG_PRIMARY),
                    ),
                ]));
            }
        }
        let ooni_p = Paragraph::new(ooni_lines).block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(BORDER_DIM))
                .title(format!(" [ W-4: OONI SANSUR / ERISIM ({}) ] ", state.censorship_events.len()))
                .style(Style::default().bg(BG_PANEL)),
        );
        frame.render_widget(ooni_p, bot_cols[1]);
    }
}
