use argus_core::mouse::HitTarget;
use argus_core::state::AppState;
use argus_core::theme::*;
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{
        Block, Borders, Cell, Paragraph, Row, Scrollbar, ScrollbarOrientation, ScrollbarState,
        Table,
    },
    Frame,
};

pub fn render_sigint_view(frame: &mut Frame, area: Rect, state: &mut AppState) {
    if area.width < 20 || area.height < 8 {
        return;
    }

    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(7)])
        .split(area);

    use argus_core::i18n::t;
    // Ust Alt-Sekme Seridi: KiwiSDR HF <-> Dunya Radyosu FM/Haber <-> DF/TDoA Konum Kestirme
    let tab0_lbl = format!(" [1: KiwiSDR HF ({})] ", state.sdr_nodes.len());
    let tab1_lbl = format!(" [2: {} ({})] ", t("Dunya Radyosu", "World Radio"), state.world_radios.len());
    let tab2_lbl = format!(" [3: {} ({})] ", t("DF/TDoA Kestirme", "DF/TDoA Locator"), state.df_fixes.len());
    let t0_w = tab0_lbl.chars().count() as u16;
    let t1_w = tab1_lbl.chars().count() as u16;
    let t2_w = tab2_lbl.chars().count() as u16;
    state.hit_tester.register(
        Rect { x: root[0].x, y: root[0].y, width: t0_w.min(root[0].width), height: 1 },
        HitTarget::SigintSubTab(0),
    );
    if t0_w + 1 < root[0].width {
        state.hit_tester.register(
            Rect {
                x: root[0].x + t0_w + 1,
                y: root[0].y,
                width: t1_w.min(root[0].width.saturating_sub(t0_w + 1)),
                height: 1,
            },
            HitTarget::SigintSubTab(1),
        );
    }
    if t0_w + t1_w + 2 < root[0].width {
        state.hit_tester.register(
            Rect {
                x: root[0].x + t0_w + t1_w + 2,
                y: root[0].y,
                width: t2_w.min(root[0].width.saturating_sub(t0_w + t1_w + 2)),
                height: 1,
            },
            HitTarget::SigintSubTab(2),
        );
    }
    let tab_style = |active: bool| {
        if active {
            Style::default()
                .fg(TELETEXT_BLACK)
                .bg(TELETEXT_CYAN)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default()
                .fg(FG_SECONDARY)
                .bg(BG_SURFACE)
                .add_modifier(Modifier::BOLD)
        }
    };
    let tab_line = Line::from(vec![
        Span::styled(tab0_lbl, tab_style(state.sigint_sub_tab == 0)),
        Span::raw(" "),
        Span::styled(tab1_lbl, tab_style(state.sigint_sub_tab == 1)),
        Span::raw(" "),
        Span::styled(tab2_lbl, tab_style(state.sigint_sub_tab == 2)),
        Span::styled(
            "   │  Sol/Sag: Kadran  │  S/Enter: Canli Yayin",
            Style::default().fg(FG_MUTED),
        ),
    ]);
    frame.render_widget(
        Paragraph::new(tab_line).style(Style::default().bg(BG_PRIMARY)),
        root[0],
    );

    if state.sigint_sub_tab == 1 {
        render_world_radio_tuner(frame, root[1], state);
        return;
    }
    if state.sigint_sub_tab == 2 {
        render_df_triangulation_tab(frame, root[1], state);
        return;
    }

    let area = root[1];
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(5),  // Frekans Tuneri, Presetler & Ayri Durum Seridi
            Constraint::Min(13),    // Gercek KiwiSDR DFT Selalesi & Canli SDR Alici Secici
            Constraint::Length(11), // Canli EAM Akisi Tablosu
        ])
        .split(area);

    // 1. Frekans Tuneri & Preset Butonları (Saf ASCII)
    let mut preset_spans = Vec::new();
    let prefix_str = "FREKANS SECIMI: ";
    preset_spans.push(Span::styled(
        prefix_str,
        Style::default().fg(TELETEXT_YELLOW).add_modifier(Modifier::BOLD),
    ));

    let mut preset_x = chunks[0].x + 1 + prefix_str.chars().count() as u16;
    for (idx, preset) in state.radio_presets.iter().enumerate() {
        let is_current = (state.current_frequency_khz - preset.frequency_khz).abs() < 0.1;
        let style = if is_current {
            Style::default()
                .fg(TELETEXT_BLACK)
                .bg(TELETEXT_GREEN)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default()
                .fg(FG_PRIMARY)
                .bg(BG_SURFACE)
                .add_modifier(Modifier::BOLD)
        };
        let label = format!(" [{}:{:.0}k {}] ", idx + 1, preset.frequency_khz, preset.mode);
        let btn_len = label.chars().count() as u16;

        if preset_x + btn_len < chunks[0].x + chunks[0].width {
            let btn_rect = Rect {
                x: preset_x,
                y: chunks[0].y + 2,
                width: btn_len,
                height: 1,
            };
            state.hit_tester.register(btn_rect, HitTarget::SigintPreset(idx));
            preset_x += btn_len + 1;

            preset_spans.push(Span::styled(label, style));
            preset_spans.push(Span::raw(" "));
        }
    }

    let active_mode = state.sdr_mode.clone();

    let hdr_prefix = "TUNER: ";
    let freq_str = if state.sdr_freq_input_active {
        format!(" [F: {}_ kHz] ", state.sdr_freq_input)
    } else {
        format!(" [F:{:.1}kHz] ", state.current_frequency_khz)
    };
    let mode_btn_label = format!(" [U:{}] ", active_mode);
    let audio_btn_label = if state.is_radio_playing {
        " [S:ACIK] "
    } else {
        " [S:KAPALI] "
    };
    let failover_btn_label = if state.sdr_auto_failover {
        " [L:OTO-GECIS] "
    } else {
        " [L:KILITLI] "
    };
    let rec_btn_label = if state.sdr_recording {
        " [V:KAYITTA] "
    } else {
        " [V:WAV] "
    };
    let scan_btn_label = if state.sdr_scanner_enabled && state.sdr_scan_locked {
        " [T:KILITLI] "
    } else if state.sdr_scanner_enabled {
        " [T:TARIYOR] "
    } else {
        " [T:TARAMA] "
    };
    let vox_btn_label = if state.sdr_vox_enabled {
        " [X:VOX-ACIK] "
    } else {
        " [X:VOX] "
    };
    let cw_btn_label = if state.sdr_cw_enabled {
        " [C:CW-ACIK] "
    } else {
        " [C:CW] "
    };

    let mut cur_x = chunks[0].x + 1 + hdr_prefix.chars().count() as u16;
    let tuner_right = chunks[0].x.saturating_add(chunks[0].width.saturating_sub(1));
    let register_tuner_btn = |state: &mut AppState, x: &mut u16, label: &str, target: HitTarget| {
        let w = label.chars().count() as u16;
        if *x < tuner_right {
            let aw = tuner_right.saturating_sub(*x).min(w);
            state.hit_tester.register(
                Rect { x: *x, y: chunks[0].y + 1, width: aw, height: 1 },
                target,
            );
        }
        *x = x.saturating_add(w).saturating_add(1);
    };

    register_tuner_btn(state, &mut cur_x, &freq_str, HitTarget::ToggleSdrFreqInput);
    register_tuner_btn(state, &mut cur_x, &mode_btn_label, HitTarget::CycleSdrMode);
    register_tuner_btn(state, &mut cur_x, audio_btn_label, HitTarget::ToggleRadioAudio);
    register_tuner_btn(state, &mut cur_x, failover_btn_label, HitTarget::ToggleSdrAutoFailover);
    register_tuner_btn(state, &mut cur_x, rec_btn_label, HitTarget::ToggleSdrRecord);
    cur_x += 4; // "  │  " ayirici genisligi (5 - 1)
    register_tuner_btn(state, &mut cur_x, scan_btn_label, HitTarget::ToggleSdrScanner);
    register_tuner_btn(state, &mut cur_x, vox_btn_label, HitTarget::ToggleSdrVox);
    register_tuner_btn(state, &mut cur_x, cw_btn_label, HitTarget::ToggleSdrCw);

    let audio_status = if state.is_radio_playing {
        Span::styled(
            audio_btn_label,
            Style::default()
                .fg(TELETEXT_BLACK)
                .bg(TELETEXT_GREEN)
                .add_modifier(Modifier::BOLD),
        )
    } else {
        Span::styled(
            audio_btn_label,
            Style::default()
                .fg(TELETEXT_YELLOW)
                .bg(BG_HIGHLIGHT)
                .add_modifier(Modifier::BOLD),
        )
    };

    let failover_status = if state.sdr_auto_failover {
        Span::styled(
            failover_btn_label,
            Style::default()
                .fg(TELETEXT_CYAN)
                .bg(BG_SURFACE)
                .add_modifier(Modifier::BOLD),
        )
    } else {
        Span::styled(
            failover_btn_label,
            Style::default()
                .fg(TELETEXT_BLACK)
                .bg(TELETEXT_YELLOW)
                .add_modifier(Modifier::BOLD),
        )
    };

    let rec_status = if state.sdr_recording {
        Span::styled(
            rec_btn_label,
            Style::default()
                .fg(TELETEXT_BLACK)
                .bg(TELETEXT_RED)
                .add_modifier(Modifier::BOLD),
        )
    } else {
        Span::styled(
            rec_btn_label,
            Style::default()
                .fg(FG_PRIMARY)
                .bg(BG_SURFACE)
                .add_modifier(Modifier::BOLD),
        )
    };

    let toggle_span = |lbl: &'static str, active: bool, active_bg: Color| {
        if active {
            Span::styled(
                lbl,
                Style::default()
                    .fg(TELETEXT_BLACK)
                    .bg(active_bg)
                    .add_modifier(Modifier::BOLD),
            )
        } else {
            Span::styled(
                lbl,
                Style::default()
                    .fg(FG_SECONDARY)
                    .bg(BG_SURFACE)
                    .add_modifier(Modifier::BOLD),
            )
        }
    };

    let scan_status = toggle_span(
        scan_btn_label,
        state.sdr_scanner_enabled,
        if state.sdr_scan_locked { TELETEXT_RED } else { TELETEXT_GREEN },
    );
    let vox_status = toggle_span(vox_btn_label, state.sdr_vox_enabled, TELETEXT_GREEN);
    let cw_status = toggle_span(cw_btn_label, state.sdr_cw_enabled, TELETEXT_CYAN);

    let extra_status = if !state.sdr_rec_path.is_empty() {
        format!("DURUM: {} [{}]", state.sdr_status, state.sdr_rec_path)
    } else {
        format!("DURUM: {}", state.sdr_status)
    };

    let tuner_p = Paragraph::new(vec![
        Line::from(vec![
            Span::styled(
                hdr_prefix,
                Style::default().fg(FG_PRIMARY).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                freq_str,
                Style::default()
                    .fg(if state.sdr_freq_input_active { TELETEXT_BLACK } else { TELETEXT_CYAN })
                    .bg(if state.sdr_freq_input_active { TELETEXT_YELLOW } else { BG_SURFACE })
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(" "),
            Span::styled(
                mode_btn_label,
                Style::default().fg(TELETEXT_CYAN).bg(BG_SURFACE).add_modifier(Modifier::BOLD),
            ),
            Span::raw(" "),
            audio_status,
            Span::raw(" "),
            failover_status,
            Span::raw(" "),
            rec_status,
            Span::raw("  │  "),
            scan_status,
            Span::raw(" "),
            vox_status,
            Span::raw(" "),
            cw_status,
        ]),
        Line::from(preset_spans),
        Line::from(Span::styled(extra_status, Style::default().fg(FG_SECONDARY))),
    ])
    .block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(BORDER_DIM))
            .title(" [GERCEK ZAMANLI KIWISDR WEBSOCKET (/SND) KISA DALGA ALICISI] ")
            .style(Style::default().bg(BG_PANEL).fg(FG_PRIMARY)),
    );
    frame.render_widget(tuner_p, chunks[0]);

    // 2. Orta Panel: Sol = Gercek DFT Spektrum Selalesi, Sag = Canli KiwiSDR Sunucu Listesi & S-Meter
    let mid_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(58), Constraint::Percentage(42)])
        .split(chunks[1]);

    let mut waterfall_lines = Vec::new();
    waterfall_lines.push(Line::from(vec![Span::styled(
        format!(
            " 300Hz        1000Hz      {:.1} kHz ({})      2200Hz       3300Hz",
            state.current_frequency_khz, active_mode
        ),
        Style::default().fg(TELETEXT_CYAN),
    )]));

    let wf_inner_h = mid_chunks[0].height.saturating_sub(2) as usize;
    let footer_lines_needed = usize::from(!state.hf_prop_spots.is_empty())
        + usize::from(state.sdr_cw_enabled)
        + if state.sdr_scanner_enabled || !state.sdr_scan_hits.is_empty() {
            1 + state.sdr_scan_hits.len().min(4)
        } else {
            0
        };
    let max_wf_rows = wf_inner_h
        .saturating_sub(1 + footer_lines_needed)
        .clamp(1, 14);

    if state.waterfall_data.is_empty() {
        waterfall_lines.push(Line::from(Span::styled(
            " [!] Canli DFT spektrumu icin 'S' tusuna basarak KiwiSDR baglantisini acin.",
            Style::default().fg(FG_MUTED),
        )));
    } else {
        for row in state.waterfall_data.iter().rev().take(max_wf_rows) {
            let mut row_spans = Vec::new();
            for val in row.iter() {
                let (ch, col) = if *val > 180 {
                    ("#", TELETEXT_RED)
                } else if *val > 130 {
                    ("=", TELETEXT_YELLOW)
                } else if *val > 80 {
                    ("+", TELETEXT_GREEN)
                } else if *val > 40 {
                    (":", TELETEXT_CYAN)
                } else {
                    (".", FG_MUTED)
                };
                row_spans.push(Span::styled(ch, Style::default().fg(col)));
            }
            waterfall_lines.push(Line::from(row_spans));
        }
    }

    if !state.hf_prop_spots.is_empty() {
        let mut band_counts: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
        for sp in state.hf_prop_spots.iter() {
            *band_counts.entry(sp.band.as_str()).or_insert(0) += 1;
        }
        let bands_str: String = band_counts
            .into_iter()
            .take(6)
            .map(|(b, c)| format!("{}:{}", b, c))
            .collect::<Vec<_>>()
            .join(" ");
        let last_dx = state
            .hf_prop_spots
            .iter()
            .last()
            .map(|s| format!("{} {:.1}kHz +{}dB", s.dx_call, s.freq_khz, s.snr_db))
            .unwrap_or_default();
        waterfall_lines.push(Line::from(vec![
            Span::styled(" [S-6 RBN HF] ", Style::default().fg(TELETEXT_MAGENTA).add_modifier(Modifier::BOLD)),
            Span::styled(format!("{} │ Son: {}", bands_str, last_dx), Style::default().fg(TELETEXT_CYAN)),
        ]));
    }

    if state.sdr_cw_enabled {
        let cw_text = if state.sdr_cw_text.is_empty() {
            "(600Hz ton bekleniyor...)".to_string()
        } else {
            state.sdr_cw_text.clone()
        };
        waterfall_lines.push(Line::from(vec![
            Span::styled(
                format!(" CW MORZE ({} WPM): ", state.sdr_cw_wpm),
                Style::default().fg(TELETEXT_BLACK).bg(TELETEXT_CYAN).add_modifier(Modifier::BOLD),
            ),
            Span::raw(" "),
            Span::styled(cw_text, Style::default().fg(TELETEXT_YELLOW).add_modifier(Modifier::BOLD)),
        ]));
    }

    if state.sdr_scanner_enabled || !state.sdr_scan_hits.is_empty() {
        waterfall_lines.push(Line::from(Span::styled(
            format!(
                " --- TARAMA YAKALAMALARI ({}) | Esik: >=11.0dB SNR ---",
                state.sdr_scan_hits.len()
            ),
            Style::default().fg(TELETEXT_GREEN).add_modifier(Modifier::BOLD),
        )));
        for hit in state.sdr_scan_hits.iter().rev().take(4) {
            let rec_tag = if hit.recorded_file.is_some() { " [WAV]" } else { "" };
            waterfall_lines.push(Line::from(vec![
                Span::styled(
                    format!(" {} ", hit.timestamp.format("%H:%M:%S")),
                    Style::default().fg(FG_MUTED),
                ),
                Span::styled(
                    format!("{:.1} kHz {} ", hit.frequency_khz, hit.mode),
                    Style::default().fg(TELETEXT_YELLOW).add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("+{:.1}dB ({:.0}dBm) @ {}{}", hit.snr_db, hit.rssi_dbm, hit.host_port, rec_tag),
                    Style::default().fg(TELETEXT_CYAN),
                ),
            ]));
        }
    }

    let waterfall_p = Paragraph::new(waterfall_lines).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(BORDER_DIM))
            .title(format!(
                " [CANLI PCM DFT SPEKTRUMU | S-METER: {:.1} dBm (+{:.1}dB SNR) | {} Hz] ",
                state.sdr_rssi_dbm, state.sdr_snr_db, state.sdr_sample_rate
            ))
            .style(Style::default().bg(BG_PRIMARY).fg(FG_PRIMARY)),
    );
    frame.render_widget(waterfall_p, mid_chunks[0]);

    // Sag: Canli KiwiSDR Sunucu Secici (rx.linkfanel.net uzerinden cekilen gercek alicilar)
    // Kaydirilabilir tablo: Yukari/Asagi/PgUp/PgDn/Home/End ile gezin, Enter/Tik ile baglan, Tab ile odak degistir
    let list_area = mid_chunks[1];
    let q_lower = state.search_query.to_lowercase();
    let visible_nodes: Vec<(usize, _)> = state
        .sdr_nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| {
            q_lower.is_empty()
                || n.host_port.to_lowercase().contains(&q_lower)
                || n.location.to_lowercase().contains(&q_lower)
                || n.name.to_lowercase().contains(&q_lower)
        })
        .collect();
    let total_nodes = visible_nodes.len();
    if total_nodes > 0 && state.sdr_scroll >= total_nodes {
        state.sdr_scroll = total_nodes - 1;
    }
    let focused = state.sigint_focus == 0;

    // Ic alan: kenarliklar (2) + baslik satiri (1)
    let visible = (list_area.height.saturating_sub(3) as usize).max(1);
    let cursor = state.sdr_scroll;
    let offset = if cursor >= visible { cursor + 1 - visible } else { 0 };

    state.hit_tester.register(list_area, HitTarget::SdrNodeList);

    let node_header = Row::new(
        ["#", "ALICI (HOST:PORT)", "KONUM", "SNR", "KANAL"]
            .into_iter()
            .map(|h| Cell::from(h).style(Style::default().fg(TELETEXT_YELLOW).add_modifier(Modifier::BOLD))),
    )
    .style(Style::default().bg(BG_SURFACE));

    let mut node_rows = Vec::new();
    if total_nodes == 0 {
        node_rows.push(Row::new(vec![
            Cell::from(""),
            Cell::from("rx.linkfanel.net alici dizini sorgulaniyor veya filtre bos..."),
        ]).style(Style::default().fg(FG_MUTED)));
    } else {
        for (row_off, (idx, node)) in visible_nodes
            .iter()
            .copied()
            .skip(offset)
            .take(visible)
            .enumerate()
        {
            let is_active = state.active_sdr_idx == idx;
            let is_cursor = cursor == offset + row_off;
            let marker = match (is_active, is_cursor) {
                (true, true) => ">*",
                (true, false) => " *",
                (false, true) => "> ",
                _ => "  ",
            };
            let free = node.users_max.saturating_sub(node.users);
            let snr_col = if node.snr >= 25 {
                TELETEXT_GREEN
            } else if node.snr >= 15 {
                TELETEXT_YELLOW
            } else {
                TELETEXT_RED
            };
            let style = if is_cursor && focused {
                Style::default().fg(TELETEXT_BLACK).bg(TELETEXT_CYAN).add_modifier(Modifier::BOLD)
            } else if is_active {
                Style::default().fg(TELETEXT_GREEN).bg(BG_HIGHLIGHT).add_modifier(Modifier::BOLD)
            } else if is_cursor {
                Style::default().fg(TELETEXT_YELLOW).bg(BG_HIGHLIGHT)
            } else {
                Style::default().fg(FG_PRIMARY)
            };
            node_rows.push(
                Row::new(vec![
                    Cell::from(format!("{}{:>3}", marker, idx + 1)),
                    Cell::from(node.host_port.clone()),
                    Cell::from(node.location.clone()),
                    Cell::from(format!("{}dB", node.snr)).style(Style::default().fg(snr_col)),
                    Cell::from(format!("{}/{} ({} bos)", node.users, node.users_max, free)),
                ])
                .style(style),
            );

            let ry = list_area.y + 2 + row_off as u16;
            if ry < list_area.y + list_area.height.saturating_sub(1) {
                state.hit_tester.register(
                    Rect {
                        x: list_area.x + 1,
                        y: ry,
                        width: list_area.width.saturating_sub(2),
                        height: 1,
                    },
                    HitTarget::SelectSdrNode(idx),
                );
            }
        }
    }

    let node_widths = [
        Constraint::Length(6),
        Constraint::Percentage(36),
        Constraint::Percentage(34),
        Constraint::Length(5),
        Constraint::Min(10),
    ];
    let focus_tag = if focused { "ODAK" } else { "Tab: Odakla" };
    let nodes_table = Table::new(node_rows, node_widths).header(node_header).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(if focused { BORDER_ACTIVE } else { BORDER_DIM }))
            .title(format!(
                " [KIWISDR ALICILARI {}/{} | {} | Ok/PgUp/PgDn: Gez  Enter/Tik: Baglan  N: Sonraki] ",
                if total_nodes == 0 { 0 } else { cursor + 1 },
                total_nodes,
                focus_tag
            ))
            .style(Style::default().bg(BG_PANEL).fg(FG_PRIMARY)),
    );
    frame.render_widget(nodes_table, list_area);

    if total_nodes > visible {
        let mut sb_state = ScrollbarState::new(total_nodes).position(cursor);
        let sb = Scrollbar::new(ScrollbarOrientation::VerticalRight)
            .style(Style::default().fg(TELETEXT_CYAN).bg(BG_SURFACE));
        frame.render_stateful_widget(sb, list_area, &mut sb_state);
    }

    // 3. Canlı EAM Akışı Tablosu
    let header_cells = [
        "ZAMAN (UTC)",
        "FREKANS",
        "ISTASYON",
        "PREAMBLE",
        "BOYUT",
        "MESAJ KOD BLOKLARI",
        "DURUM",
    ]
    .into_iter()
    .map(|h| Cell::from(h).style(Style::default().fg(TELETEXT_YELLOW).add_modifier(Modifier::BOLD)));
    let header = Row::new(header_cells).height(1).style(Style::default().bg(BG_SURFACE));

    let mut rows = Vec::new();
    let eam_total = state.eam_messages.len();
    let visible_rows = chunks[2].height.saturating_sub(3) as usize;
    let max_scroll = eam_total.saturating_sub(1);
    if state.eam_scroll > max_scroll {
        state.eam_scroll = max_scroll;
    }
    let start_idx = state.eam_scroll;
    let mut eam_hits: Vec<(u16, usize)> = Vec::with_capacity(visible_rows);

    for (row_offset, msg) in state
        .eam_messages
        .iter()
        .rev()
        .skip(start_idx)
        .take(visible_rows)
        .enumerate()
    {
        let actual_idx = start_idx + row_offset;
        let is_sel = (state.selected_domain == 30 && state.selected_row == actual_idx)
            || (state.selected_domain != 30 && row_offset == 0);
        let is_flash = msg.is_flash_override;
        let row_style = if is_sel {
            Style::default()
                .fg(TELETEXT_YELLOW)
                .bg(BG_HIGHLIGHT)
                .add_modifier(Modifier::BOLD)
        } else if is_flash {
            Style::default().fg(TELETEXT_RED).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(TELETEXT_CYAN)
        };

        let status_tag = if is_flash { "FLASH / SKYKING" } else { "STANDART EAM" };
        let time_prefix = if is_sel {
            format!("> {}", msg.timestamp.format("%H:%M:%S"))
        } else {
            format!("  {}", msg.timestamp.format("%H:%M:%S"))
        };

        let cells = vec![
            Cell::from(time_prefix),
            Cell::from(format!("{:.1} kHz", msg.frequency_khz)),
            Cell::from(msg.auth_station.clone()),
            Cell::from(msg.preamble.clone()),
            Cell::from(format!("{}B", msg.length_chars)),
            Cell::from(msg.content.clone()),
            Cell::from(status_tag),
        ];

        rows.push(Row::new(cells).style(row_style));
        eam_hits.push((chunks[2].y + 2 + row_offset as u16, actual_idx));
    }
    for (ry, actual_idx) in eam_hits {
        state.hit_tester.register(
            Rect {
                x: chunks[2].x + 1,
                y: ry,
                width: chunks[2].width.saturating_sub(2),
                height: 1,
            },
            HitTarget::TableRow(30, actual_idx),
        );
    }

    let widths = [
        Constraint::Length(12),
        Constraint::Length(12),
        Constraint::Length(16),
        Constraint::Length(10),
        Constraint::Length(7),
        Constraint::Min(30),
        Constraint::Length(16),
    ];

    let eam_focused = state.sigint_focus == 1;
    let eam_focus_tag = if eam_focused { "ODAK" } else { "Tab: Odakla" };
    let table = Table::new(rows, widths).header(header).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(if eam_focused { BORDER_ACTIVE } else { BORDER_DIM }))
            .title(format!(
                " [EAM.WATCH DOGRULANMIS HFGCS MESAJ AKISI ({}) | {}] ",
                eam_total, eam_focus_tag
            ))
            .style(Style::default().bg(BG_PRIMARY).fg(FG_PRIMARY)),
    );
    frame.render_widget(table, chunks[2]);
}

fn render_world_radio_tuner(frame: &mut Frame, area: Rect, state: &mut AppState) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(10), Constraint::Min(6)])
        .split(area);

    let total = state.world_radios.len();
    if total > 0 && state.active_world_radio_idx >= total {
        state.active_world_radio_idx = total - 1;
    }
    let cur = state.world_radios.get(state.active_world_radio_idx).cloned();

    // Kontrol butonlari (satir 1)
    let prev_lbl = " [< ONCEKI] ";
    let play_lbl = if state.world_radio_playing {
        " [S: YAYINI DURDUR] "
    } else {
        " [S: CANLI DINLE (ffmpeg)] "
    };
    let next_lbl = " [SONRAKI >] ";
    let mut cx = chunks[0].x + 1;
    let cy = chunks[0].y + 1;
    let right = chunks[0].x.saturating_add(chunks[0].width.saturating_sub(1));
    for (lbl, target) in [
        (prev_lbl, HitTarget::WorldRadioStep(-1)),
        (play_lbl, HitTarget::ToggleRadioAudio),
        (next_lbl, HitTarget::WorldRadioStep(1)),
    ] {
        let w = lbl.chars().count() as u16;
        if cx < right {
            state.hit_tester.register(
                Rect { x: cx, y: cy, width: right.saturating_sub(cx).min(w), height: 1 },
                target,
            );
        }
        cx = cx.saturating_add(w + 1);
    }

    // Analog Kadran (Scale + Needle)
    let dial_w = (chunks[0].width.saturating_sub(4) as usize).clamp(16, 120);
    let needle_pos = if total > 1 {
        ((state.active_world_radio_idx as f64) / ((total - 1) as f64) * ((dial_w - 1) as f64))
            .round() as usize
    } else {
        dial_w / 2
    };
    let mut needle_line = vec![' '; dial_w];
    needle_line[needle_pos.min(dial_w - 1)] = '▼';
    let mut scale_line = String::with_capacity(dial_w);
    for i in 0..dial_w {
        if i == needle_pos {
            scale_line.push('█');
        } else if i % 10 == 0 {
            scale_line.push('|');
        } else if i % 5 == 0 {
            scale_line.push(':');
        } else {
            scale_line.push('─');
        }
    }

    let (st_title, st_meta, st_tags) = if let Some(ref s) = cur {
        (
            format!("{} [{}]", s.name, s.country_code),
            format!(
                "Codec: {} | {} kbps | Konum: {:.2}N, {:.2}E | Kanal {}/{}",
                s.codec,
                s.bitrate,
                s.lat,
                s.lon,
                state.active_world_radio_idx + 1,
                total
            ),
            format!("Etiketler: {}", if s.tags.is_empty() { "-" } else { &s.tags }),
        )
    } else {
        (
            "Radio Browser API istasyon dizini yukleniyor...".to_string(),
            "Anahtarsiz kuresel haber/acil durum radyo yayinlari".to_string(),
            String::new(),
        )
    };

    let tuner_lines = vec![
        Line::from(vec![
            Span::styled(
                prev_lbl,
                Style::default().fg(TELETEXT_CYAN).bg(BG_SURFACE).add_modifier(Modifier::BOLD),
            ),
            Span::raw(" "),
            Span::styled(
                play_lbl,
                Style::default()
                    .fg(TELETEXT_BLACK)
                    .bg(if state.world_radio_playing { TELETEXT_RED } else { TELETEXT_GREEN })
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(" "),
            Span::styled(
                next_lbl,
                Style::default().fg(TELETEXT_CYAN).bg(BG_SURFACE).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("  DURUM: {}", state.world_radio_status),
                Style::default().fg(TELETEXT_YELLOW),
            ),
        ]),
        Line::from(Span::styled(
            format!(" {}", needle_line.into_iter().collect::<String>()),
            Style::default().fg(TELETEXT_RED).add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(
            format!(" {}", scale_line),
            Style::default().fg(TELETEXT_GREEN),
        )),
        Line::from(Span::styled(
            " 88.0      92.0      96.0      100.0     104.0     108.0 MHz (KURESEL ANALOG KADRAN)",
            Style::default().fg(FG_MUTED),
        )),
        Line::from(Span::styled(
            format!(" ISTASYON : {}", st_title),
            Style::default().fg(TELETEXT_YELLOW).add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(
            format!(" TELEMETRI: {}", st_meta),
            Style::default().fg(TELETEXT_CYAN),
        )),
        Line::from(Span::styled(
            format!(" {}", st_tags),
            Style::default().fg(FG_SECONDARY),
        )),
    ];

    let dial_block = Paragraph::new(tuner_lines).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(BORDER_ACTIVE))
            .title(" [ DUNYA RADYOSU ANALOG TUNER (RADIO BROWSER API + FFMPEG PCM) ] ")
            .style(Style::default().bg(BG_PANEL).fg(FG_PRIMARY)),
    );
    frame.render_widget(dial_block, chunks[0]);

    // Alt Tablo: Tum Dunya Radyo Istasyonlari
    let q = state.search_query.trim().to_lowercase();
    let visible_list: Vec<(usize, _)> = state
        .world_radios
        .iter()
        .enumerate()
        .filter(|(_, s)| {
            q.is_empty()
                || s.name.to_lowercase().contains(&q)
                || s.country_code.to_lowercase().contains(&q)
                || s.tags.to_lowercase().contains(&q)
        })
        .collect();

    let vis_rows = (chunks[1].height.saturating_sub(3) as usize).max(1);
    let sel_pos = visible_list
        .iter()
        .position(|(orig_i, _)| *orig_i == state.active_world_radio_idx)
        .unwrap_or(0);
    let offset = if sel_pos >= vis_rows {
        sel_pos + 1 - vis_rows
    } else {
        0
    };

    let header = Row::new(
        ["#", "ULKE", "ISTASYON ADI", "CODEC", "BITRATE", "KOORDINAT", "ETIKETLER"]
            .into_iter()
            .map(|h| Cell::from(h).style(Style::default().fg(TELETEXT_YELLOW).add_modifier(Modifier::BOLD))),
    )
    .style(Style::default().bg(BG_SURFACE));

    let mut rows = Vec::new();
    let mut hits: Vec<(u16, usize)> = Vec::new();
    for (row_off, (orig_idx, stn)) in visible_list.iter().skip(offset).take(vis_rows).enumerate() {
        let is_sel = *orig_idx == state.active_world_radio_idx;
        let is_live = is_sel && state.world_radio_playing;
        let marker = if is_live {
            ">*"
        } else if is_sel {
            "> "
        } else {
            "  "
        };
        let style = if is_live {
            Style::default()
                .fg(TELETEXT_BLACK)
                .bg(TELETEXT_GREEN)
                .add_modifier(Modifier::BOLD)
        } else if is_sel {
            Style::default()
                .fg(TELETEXT_YELLOW)
                .bg(BG_HIGHLIGHT)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(FG_PRIMARY)
        };
        rows.push(
            Row::new(vec![
                Cell::from(format!("{}{:>3}", marker, orig_idx + 1)),
                Cell::from(stn.country_code.clone()),
                Cell::from(stn.name.chars().take(30).collect::<String>()),
                Cell::from(stn.codec.clone()),
                Cell::from(format!("{}k", stn.bitrate)),
                Cell::from(format!("{:.1}N,{:.1}E", stn.lat, stn.lon)),
                Cell::from(stn.tags.chars().take(28).collect::<String>()),
            ])
            .style(style),
        );
        let ry = chunks[1].y + 2 + row_off as u16;
        if ry < chunks[1].y + chunks[1].height.saturating_sub(1) {
            hits.push((ry, *orig_idx));
        }
    }
    for (ry, orig_idx) in hits {
        state.hit_tester.register(
            Rect {
                x: chunks[1].x + 1,
                y: ry,
                width: chunks[1].width.saturating_sub(2),
                height: 1,
            },
            HitTarget::SelectWorldRadio(orig_idx),
        );
    }

    if rows.is_empty() {
        rows.push(
            Row::new(vec![
                Cell::from(""),
                Cell::from("--"),
                Cell::from("Radio Browser API baglantisi bekleniyor..."),
            ])
            .style(Style::default().fg(FG_MUTED)),
        );
    }

    let widths = [
        Constraint::Length(6),
        Constraint::Length(6),
        Constraint::Percentage(30),
        Constraint::Length(7),
        Constraint::Length(8),
        Constraint::Length(14),
        Constraint::Min(14),
    ];
    let table = Table::new(rows, widths).header(header).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(BORDER_DIM))
            .title(format!(
                " [ KURESEL CANLI RADYO ISTASYONLARI ({}) │ Tikla/Enter: Cal │ Oklar: Kadran ] ",
                visible_list.len()
            ))
            .style(Style::default().bg(BG_PRIMARY).fg(FG_PRIMARY)),
    );
    frame.render_widget(table, chunks[1]);
}

/// SENTINEL v2: Çoklu-Alıcı KiwiSDR Sinyal Konum Kestirme (DF / RSSI Üçgenleme) Sekmesi
fn render_df_triangulation_tab(frame: &mut Frame, area: Rect, state: &mut AppState) {
    use argus_core::i18n::t;
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(4), Constraint::Min(6)])
        .split(area);

    let run_lbl = if state.df_scan_running {
        t(" [DF TARANIYOR...] ", " [SCANNING DF...] ")
    } else {
        t(" [3-Alici DF/TDoA Taramasi Baslat] ", " [Start 3-Receiver DF/TDoA Scan] ")
    };
    let rw = run_lbl.chars().count() as u16;
    state.hit_tester.register(
        Rect { x: chunks[0].x + 2, y: chunks[0].y + 2, width: rw.min(chunks[0].width.saturating_sub(3)), height: 1 },
        HitTarget::KiwiDfScanTrigger,
    );

    let hdr = Paragraph::new(vec![
        Line::from(vec![
            Span::styled(t("Hedef Frekans: ", "Target Freq: "), Style::default().fg(FG_MUTED)),
            Span::styled(
                format!("{:.1} kHz [{}]", state.current_frequency_khz, state.sdr_mode),
                Style::default().fg(TELETEXT_YELLOW).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(
                    " │ {}: {} │ {}",
                    t("Havuzdaki KiwiSDR", "Active KiwiSDR Pool"),
                    state.sdr_nodes.len(),
                    t("Sonuc haritada [DF-FIX] halkasi olarak cizilir", "Fix plots on map as [DF-FIX] uncertainty ring")
                ),
                Style::default().fg(FG_SECONDARY),
            ),
        ]),
        Line::from(vec![
            Span::raw(" "),
            Span::styled(
                run_lbl,
                Style::default()
                    .fg(TELETEXT_BLACK)
                    .bg(if state.df_scan_running { TELETEXT_YELLOW } else { TELETEXT_GREEN })
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
    ])
    .block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(BORDER_ACTIVE))
            .title(t(
                " [ COKLU-ALICI KIWISDR KONUM KESTIRME (DF / RSSI UCGENLEME) ] ",
                " [ MULTI-RECEIVER KIWISDR DIRECTION FINDING (DF / RSSI TRIANGULATION) ] ",
            ))
            .style(Style::default().bg(BG_PANEL)),
    );
    frame.render_widget(hdr, chunks[0]);

    let header = Row::new([
        t("ZAMAN", "TIME"),
        t("FREKANS", "FREQ"),
        t("MOD", "MODE"),
        t("TAHMINI KONUM", "ESTIMATED FIX"),
        t("BELIRSIZLIK", "UNCERTAINTY"),
        t("KATILAN ALICILAR (CANLI SNR)", "RECEIVERS (LIVE SNR)"),
    ])
    .style(Style::default().fg(TELETEXT_YELLOW).bg(BG_SURFACE).add_modifier(Modifier::BOLD));

    let mut rows = Vec::new();
    for (idx, fix) in state.df_fixes.iter().enumerate() {
        let rx_desc = fix
            .receivers
            .iter()
            .map(|(h, _, _, snr)| format!("{}({:.0}dB)", h.split(':').next().unwrap_or(h), snr))
            .collect::<Vec<_>>()
            .join(", ");
        let bg = if idx % 2 == 0 { BG_PANEL } else { BG_PRIMARY };
        rows.push(
            Row::new(vec![
                Cell::from(fix.timestamp.format("%H:%M:%S").to_string()),
                Cell::from(format!("{:.1} kHz", fix.frequency_khz)),
                Cell::from(fix.mode.clone()),
                Cell::from(format!("{:.2}N, {:.2}E", fix.est_lat, fix.est_lon)),
                Cell::from(format!("±{:.0} km", fix.radius_km)),
                Cell::from(rx_desc),
            ])
            .style(Style::default().fg(TELETEXT_GREEN).bg(bg)),
        );
    }
    if rows.is_empty() {
        rows.push(
            Row::new(vec![
                Cell::from("-"),
                Cell::from("-"),
                Cell::from("-"),
                Cell::from("Henuz DF kestirme yapilmadi"),
                Cell::from("-"),
                Cell::from("Yukaridaki [3-Alici DF/TDoA Taramasi Baslat] dugmesine tiklayin."),
            ])
            .style(Style::default().fg(FG_MUTED)),
        );
    }
    let widths = [
        Constraint::Length(10),
        Constraint::Length(12),
        Constraint::Length(6),
        Constraint::Length(18),
        Constraint::Length(12),
        Constraint::Min(20),
    ];
    let tbl = Table::new(rows, widths).header(header).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(BORDER_DIM))
            .title(format!(" [ DF KESTIRME GECMISI ({}) ] ", state.df_fixes.len()))
            .style(Style::default().bg(BG_PRIMARY)),
    );
    frame.render_widget(tbl, chunks[1]);
}
