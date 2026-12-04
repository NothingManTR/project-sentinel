use argus_core::mouse::HitTarget;
use argus_core::state::AppState;
use argus_core::theme::*;
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph},
    Frame,
};

pub fn render_calculator_view(frame: &mut Frame, area: Rect, state: &mut AppState) {
    if area.width < 10 || area.height < 6 {
        return;
    }

    frame.render_widget(Clear, area);
    frame.render_widget(Block::default().style(Style::default().bg(BG_PRIMARY)), area);

    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(5)])
        .split(area);

    use argus_core::i18n::t;
    let t0 = t(" [1: Taktik Hesap Makinesi & Cevirici] ", " [1: Tactical Calculator & Converter] ");
    let t1 = t(" [2: SunCalc Gunes/Golge Kronolokasyon (Bellingcat)] ", " [2: SunCalc Solar/Shadow Chronolocation (Bellingcat)] ");
    let w0 = t0.chars().count() as u16;
    let w1 = t1.chars().count() as u16;
    state.hit_tester.register(
        Rect { x: root[0].x, y: root[0].y, width: w0.min(root[0].width), height: 1 },
        HitTarget::CalcSubTab(0),
    );
    if w0 + 1 < root[0].width {
        state.hit_tester.register(
            Rect {
                x: root[0].x + w0 + 1,
                y: root[0].y,
                width: w1.min(root[0].width.saturating_sub(w0 + 1)),
                height: 1,
            },
            HitTarget::CalcSubTab(1),
        );
    }
    let st_btn = |active: bool| {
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
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(t0, st_btn(state.suncalc.tab_mode == 0)),
            Span::raw(" "),
            Span::styled(t1, st_btn(state.suncalc.tab_mode == 1)),
        ]))
        .style(Style::default().bg(BG_PANEL)),
        root[0],
    );

    if state.suncalc.tab_mode == 1 {
        render_suncalc_chronolocation(frame, root[1], state);
        return;
    }

    let area = root[1];
    let main_chunks = if area.width >= 76 {
        Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Length(44), Constraint::Min(30)])
            .split(area)
    } else {
        Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(46), Constraint::Percentage(54)])
            .split(area)
    };

    // 1. Sol: Taktik Hesap Makinesi
    let calc_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(6)])
        .split(main_chunks[0]);

    let disp_w = calc_chunks[0].width.saturating_sub(4) as usize;
    let display_str = format!(" {:>width$} ", state.calculator.display, width = disp_w);
    let display_p = Paragraph::new(display_str).block(
        Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(BORDER_ACTIVE))
            .style(Style::default().bg(BG_SURFACE).fg(TELETEXT_CYAN).add_modifier(Modifier::BOLD)),
    );
    frame.render_widget(display_p, calc_chunks[0]);

    let pad_area = calc_chunks[1];
    let pad_block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(BORDER_DIM))
        .title(" [ TUS TAKIMI (TIKLANABILIR) ] ")
        .style(Style::default().bg(BG_PANEL).fg(FG_PRIMARY));
    let pad_inner = pad_block.inner(pad_area);
    frame.render_widget(pad_block, pad_area);

    let row_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2),
            Constraint::Length(2),
            Constraint::Length(2),
            Constraint::Length(2),
            Constraint::Length(2),
            Constraint::Min(1),
        ])
        .split(pad_inner);

    let button_rows = [
        vec![
            ("C", 'C', TELETEXT_RED, 2),
            ("/", '/', TELETEXT_YELLOW, 1),
            ("*", '*', TELETEXT_YELLOW, 1),
            ("-", '-', TELETEXT_YELLOW, 1),
        ],
        vec![
            ("7", '7', FG_PRIMARY, 1),
            ("8", '8', FG_PRIMARY, 1),
            ("9", '9', FG_PRIMARY, 1),
            ("+", '+', TELETEXT_YELLOW, 1),
        ],
        vec![
            ("4", '4', FG_PRIMARY, 1),
            ("5", '5', FG_PRIMARY, 1),
            ("6", '6', FG_PRIMARY, 1),
            ("=", '=', TELETEXT_GREEN, 1),
        ],
        vec![
            ("1", '1', FG_PRIMARY, 1),
            ("2", '2', FG_PRIMARY, 1),
            ("3", '3', FG_PRIMARY, 1),
            (".", '.', TELETEXT_CYAN, 1),
        ],
        vec![
            ("0", '0', FG_PRIMARY, 2),
            ("MOD (TAB)", '\t', TELETEXT_CYAN, 2),
        ],
    ];

    for (r_idx, r_btns) in button_rows.iter().enumerate() {
        if r_idx >= row_layout.len() {
            break;
        }
        let row_rect = row_layout[r_idx];
        if row_rect.height == 0 || row_rect.width == 0 {
            continue;
        }
        let total_weight: u32 = r_btns.iter().map(|b| b.3).sum();
        let col_w = row_rect.width / total_weight.max(1) as u16;
        if col_w == 0 {
            continue;
        }

        let mut current_x = row_rect.x;
        let row_right = row_rect.x.saturating_add(row_rect.width);
        for (label, ch, col, weight) in r_btns.iter() {
            let btn_w = col_w.saturating_mul(*weight as u16);
            let draw_w = btn_w.saturating_sub(1).min(row_right.saturating_sub(current_x));
            if draw_w == 0 {
                current_x = current_x.saturating_add(btn_w);
                continue;
            }
            let btn_rect = Rect {
                x: current_x,
                y: row_rect.y,
                width: draw_w,
                height: 1,
            };
            state.hit_tester.register(btn_rect, HitTarget::CalcKey(*ch));

            let btn_text = format!(" {:^width$} ", label, width = btn_rect.width.saturating_sub(2) as usize);
            let btn_p = Paragraph::new(btn_text).style(
                Style::default()
                    .fg(*col)
                    .bg(BG_SURFACE)
                    .add_modifier(Modifier::BOLD),
            );
            frame.render_widget(btn_p, btn_rect);
            current_x = current_x.saturating_add(btn_w);
        }
    }

    // 2. Sağ: Taktik OSINT / SIGINT Birim Çevirici
    let conv_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(11), Constraint::Min(8)])
        .split(main_chunks[1]);

    let modes = [
        ("1. Hiz: Knots -> km/h / mph", 0),
        ("2. Mesafe: Deniz Mili (NM) -> Kilometre", 1),
        ("3. Irtifa: Feet (FL) -> Metre", 2),
        ("4. SIGINT: Frekans (MHz) -> Dalga Boyu (m)", 3),
    ];

    let mut conv_lines = vec![Line::from(Span::styled(
        "TAKTIK OSINT / SIGINT BIRIM CEVIRICI:",
        Style::default().fg(TELETEXT_CYAN).add_modifier(Modifier::BOLD),
    ))];

    for (i, (m_label, m_idx)) in modes.iter().enumerate() {
        let is_active = state.calculator.conv_mode == *m_idx;
        let prefix = if is_active { " > [*] " } else { "   [ ] " };
        let style = if is_active {
            Style::default().fg(TELETEXT_GREEN).bg(BG_HIGHLIGHT).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(FG_PRIMARY)
        };
        conv_lines.push(Line::from(vec![
            Span::styled(prefix, Style::default().fg(TELETEXT_YELLOW).add_modifier(Modifier::BOLD)),
            Span::styled(format!("(Mod {}) {}", i + 1, m_label), style),
        ]));
    }

    conv_lines.push(Line::from(""));
    conv_lines.push(Line::from(vec![
        Span::styled("Girdi: ", Style::default().fg(FG_MUTED).add_modifier(Modifier::BOLD)),
        Span::styled(
            format!(" [ {} ] ", state.calculator.conv_input),
            Style::default().fg(TELETEXT_BLACK).bg(TELETEXT_CYAN).add_modifier(Modifier::BOLD),
        ),
        Span::styled("   Sonuc: ", Style::default().fg(FG_MUTED).add_modifier(Modifier::BOLD)),
        Span::styled(
            format!(" {} ", state.calculator.conv_result),
            Style::default().fg(TELETEXT_GREEN).bg(Color::Rgb(16, 36, 26)).add_modifier(Modifier::BOLD),
        ),
    ]));

    let conv_p = Paragraph::new(conv_lines).block(
        Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(BORDER_DIM))
            .title(" [ TAKTIK CEVIRICI (TAB / TIKLA SEC) ] ")
            .style(Style::default().bg(BG_PANEL).fg(FG_PRIMARY)),
    );
    frame.render_widget(conv_p, conv_chunks[0]);

    let conv_bottom = conv_chunks[0].y.saturating_add(conv_chunks[0].height.saturating_sub(1));
    for i in 0..4 {
        let my = conv_chunks[0].y.saturating_add(2 + i as u16);
        if my >= conv_bottom {
            break;
        }
        let m_rect = Rect {
            x: conv_chunks[0].x + 1,
            y: my,
            width: conv_chunks[0].width.saturating_sub(2),
            height: 1,
        };
        let ch = match i {
            0 => '!',
            1 => '@',
            2 => '#',
            _ => '$',
        };
        state.hit_tester.register(m_rect, HitTarget::CalcKey(ch));
    }

    let hist_cap = conv_chunks[1].height.saturating_sub(2) as usize;
    let history_lines: Vec<Line> = state
        .calculator
        .history
        .iter()
        .rev()
        .take(hist_cap)
        .map(|h| {
            Line::from(vec![
                Span::styled(" > ", Style::default().fg(TELETEXT_YELLOW)),
                Span::styled(h, Style::default().fg(FG_PRIMARY)),
            ])
        })
        .collect();

    let hist_p = Paragraph::new(history_lines).block(
        Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(BORDER_DIM))
            .title(" [ HESAPLAMA GECMISI ] ")
            .style(Style::default().bg(BG_PRIMARY).fg(FG_PRIMARY)),
    );
    frame.render_widget(hist_p, conv_chunks[1]);
}

/// SENTINEL v2: Bellingcat SunCalc Güneş & Gölge Kronolokasyon Aracı (Tamamen Yerel Astronomi Matematiği)
fn render_suncalc_chronolocation(frame: &mut Frame, area: Rect, state: &mut AppState) {
    use argus_core::i18n::t;
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(46), Constraint::Percentage(54)])
        .split(area);

    let lat = state.map_center_lat;
    let lon = state.map_center_lon;
    let now = chrono::Utc::now();
    let sol_now = argus_core::tradecraft::solar_position_utc(lat, lon, now);

    let h_m = state.suncalc.object_height_m.max(0.1);
    let s_m = state.suncalc.shadow_length_m.max(0.1);
    let obs_el_deg = (h_m / s_m).atan().to_degrees();
    let date = chrono::NaiveDate::parse_from_str(&state.suncalc.date_ymd, "%Y-%m-%d")
        .unwrap_or_else(|_| now.date_naive());
    let matches = argus_core::tradecraft::chronolocate_by_shadow(
        lat,
        lon,
        date,
        h_m,
        s_m,
        state.suncalc.shadow_azimuth_deg,
    );

    let left_lines = vec![
        Line::from(Span::styled(
            t("HARITA MERKEZI ANLIK GUNES TELEMETRISI (UTC):", "MAP CENTER LIVE SOLAR TELEMETRY (UTC):"),
            Style::default().fg(TELETEXT_CYAN).add_modifier(Modifier::BOLD),
        )),
        Line::from(format!("  {} : {:.4}° N, {:.4}° E", t("Koordinat     ", "Coordinates   "), lat, lon)),
        Line::from(format!("  {} : {}", t("Tarih / Saat  ", "Date / Time   "), now.format("%Y-%m-%d %H:%M:%S UTC"))),
        Line::from(vec![
            Span::raw(format!("  {}: ", t("Gunes Yukseklik", "Solar Elevation"))),
            Span::styled(
                format!("{:.2}°", sol_now.elevation_deg),
                Style::default()
                    .fg(if sol_now.elevation_deg > 0.0 { TELETEXT_YELLOW } else { FG_MUTED })
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(format!("  │  {}: {:.1}°", t("Azimut", "Azimuth"), sol_now.azimuth_deg)),
        ]),
        Line::from(format!(
            "  {}: {:.1}°  │  {}: {}",
            t("Golge Yonu    ", "Shadow Bearing"),
            sol_now.shadow_azimuth_deg,
            t("1m Cisim Golgesi", "1m Object Shadow"),
            sol_now
                .shadow_ratio
                .map(|r| format!("{:.2} m", r))
                .unwrap_or_else(|| t("Gece / Ufuk Alti", "Night / Below Horizon").into())
        )),
        Line::from(""),
        Line::from(Span::styled(
            t("BELLINGCAT GOLGE KRONOLOKASYON GIRDISI:", "BELLINGCAT SHADOW CHRONOLOCATION INPUT:"),
            Style::default().fg(TELETEXT_GREEN).add_modifier(Modifier::BOLD),
        )),
        Line::from(format!("  {} : {}", t("Tarih         ", "Date          "), date.format("%Y-%m-%d"))),
        Line::from(format!("  {} : {:.1} m   ({})", t("Cisim Boyu (H)", "Object Hgt (H)"), h_m, t("[+] / [-] ile ayarla", "adjust with [+] / [-]"))),
        Line::from(format!("  {} : {:.1} m   ({})", t("Golge Boyu (S)", "Shadow Len (S)"), s_m, t("[*] / [/] ile ayarla", "adjust with [*] / [/]"))),
        Line::from(format!("  {} : {:.2}° (atan(H/S))", t("Olculen Aci   ", "Measured Angle"), obs_el_deg)),
        Line::from(""),
        Line::from(Span::styled(
            t(
                "Kullanim: Haritada dogrulamak istediginiz goruntunun konumuna odaklanin (F2),",
                "Usage: Center map (F2) on the photo/video location you want to chronolocate,",
            ),
            Style::default().fg(FG_MUTED),
        )),
        Line::from(Span::styled(
            t(
                "cisim ve golge uzunlugunu ayarlayin; sagda goruntunun cekildigi olasi UTC saatleri listelenir.",
                "adjust object & shadow lengths; candidate capture UTC timestamps appear on the right.",
            ),
            Style::default().fg(FG_MUTED),
        )),
    ];

    let left_p = Paragraph::new(left_lines).block(
        Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(BORDER_ACTIVE))
            .title(t(
                " [ SUNCALC // GUNES POZISYONU & GOLGE PARAMETRELERI ] ",
                " [ SUNCALC // SOLAR POSITION & SHADOW PARAMETERS ] ",
            ))
            .style(Style::default().bg(BG_PANEL).fg(FG_PRIMARY)),
    );
    frame.render_widget(left_p, cols[0]);

    let mut right_lines = vec![Line::from(Span::styled(
        format!(
            "{} ({} UTC — +/-1.5°):",
            t("ESLESEN OLASI CEKIM ZAMANLARI", "MATCHING CANDIDATE CAPTURE TIMES"),
            matches.len()
        ),
        Style::default().fg(TELETEXT_YELLOW).add_modifier(Modifier::BOLD),
    ))];
    if matches.is_empty() {
        right_lines.push(Line::from(Span::styled(
            t(
                "  Bu tarih ve enlemde bu golge oranina uyan gunes acisi olusmuyor.",
                "  No solar elevation matches this shadow ratio on this date/latitude.",
            ),
            Style::default().fg(TELETEXT_RED),
        )));
    } else {
        for m in matches.iter().take(cols[1].height.saturating_sub(4) as usize) {
            right_lines.push(Line::from(vec![
                Span::styled(
                    format!("  {} UTC ", m.utc_hhmm),
                    Style::default().fg(TELETEXT_GREEN).add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!(
                        "│ {}: {:5.1}° │ {}: {:5.1}° │ {}: {:5.2}m ({}:{:.1}%)",
                        t("El", "El"),
                        m.elevation_deg,
                        t("Golge Az", "Shadow Az"),
                        m.shadow_azimuth_deg,
                        t("Beklenen", "Expected"),
                        m.expected_shadow_m,
                        t("Hata", "Err"),
                        m.error_pct
                    ),
                    Style::default().fg(FG_PRIMARY),
                ),
            ]));
        }
    }
    let right_p = Paragraph::new(right_lines).block(
        Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(BORDER_DIM))
            .title(t(" [ KRONOLOKASYON SONUCLARI (UTC) ] ", " [ CHRONOLOCATION RESULTS (UTC) ] "))
            .style(Style::default().bg(BG_PRIMARY).fg(FG_PRIMARY)),
    );
    frame.render_widget(right_p, cols[1]);
}
