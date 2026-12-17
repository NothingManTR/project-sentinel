use crate::widgets::{inspector::render_inspector_panel, p100_map::render_p100_map};
use argus_core::mouse::HitTarget;
use argus_core::state::AppState;
use argus_core::theme::*;
use argus_core::types::ThreatSeverity;
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{
        Block, BorderType, Borders, Cell, Clear, Paragraph, Row, Scrollbar, ScrollbarOrientation,
        ScrollbarState, Table,
    },
    Frame,
};

pub fn render_osint_view(frame: &mut Frame, area: Rect, state: &mut AppState) {
    if area.width < 24 || area.height < 8 {
        return;
    }
    frame.render_widget(Clear, area);

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(68), Constraint::Percentage(32)])
        .split(area);

    let has_evi = !state.escalation_metrics.is_empty();
    let has_pm = !state.geo_markets.is_empty();
    let evi_h = if (has_evi || has_pm) && area.height >= 24 { 7 } else { 0 };
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(4),     // 3'lu Taktik HUD Ozet Kartlari
            Constraint::Length(evi_h), // Y-6 EVI + W-3 Polymarket Jeopolitik Risk Paneli
            Constraint::Length(3),     // Tiklanabilir Sekme & Filtre Cubugu
            Constraint::Min(8),        // Ana Tablo (Ajans Haberleri veya GDELT/ACLED Catisma)
        ])
        .split(cols[0]);

    render_osint_hud(frame, chunks[0], state);
    if evi_h > 0 {
        if has_evi && has_pm && chunks[1].width >= 64 {
            let split = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Percentage(48), Constraint::Percentage(52)])
                .split(chunks[1]);
            render_osint_evi_chart(frame, split[0], state);
            render_polymarket_panel(frame, split[1], state);
        } else if has_pm && !has_evi {
            render_polymarket_panel(frame, chunks[1], state);
        } else {
            render_osint_evi_chart(frame, chunks[1], state);
        }
    }
    render_osint_filter_bar(frame, chunks[2], state);

    if state.news_filter == 5 {
        render_conflict_table(frame, chunks[3], state);
    } else if state.news_filter == 6 {
        render_telegram_osint_table(frame, chunks[3], state);
    } else if state.news_filter == 7 {
        render_macro_markets_table(frame, chunks[3], state);
    } else {
        render_news_table(frame, chunks[3], state);
    }

    // Sag Sutun: Bolgesel & Catisma Mini-Haritasi + Denetci
    let right_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(42), Constraint::Percentage(58)])
        .split(cols[1]);

    let mb = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(BORDER_ACTIVE))
        .title(argus_core::i18n::t(
            " [ BOLGESEL & CATISMA HARITASI ] ",
            " [ REGIONAL & CONFLICT MAP ] ",
        ))
        .style(Style::default().bg(BG_PRIMARY));
    let mi = mb.inner(right_chunks[0]);
    frame.render_widget(mb, right_chunks[0]);
    render_p100_map(frame, mi, state);

    render_inspector_panel(frame, right_chunks[1], state);
}

fn render_osint_hud(frame: &mut Frame, area: Rect, state: &mut AppState) {
    let hud_cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(34),
            Constraint::Percentage(36),
            Constraint::Percentage(30),
        ])
        .split(area);

    let (mode_val, mode_col) = if state.news_filter == 5 {
        ("GDELT / ACLED Catisma", TELETEXT_RED)
    } else {
        ("Canli Ajans Haberleri", TELETEXT_YELLOW)
    };

    let (evi_str, evi_col) = if let Some(top) = state.escalation_metrics.iter().max_by_key(|m| m.evi_score) {
        let col = if top.evi_score >= 70 || top.delta_pct >= 30 {
            TELETEXT_RED
        } else if top.evi_score >= 40 {
            TELETEXT_YELLOW
        } else {
            TELETEXT_GREEN
        };
        (
            format!("{} EVI:{} ({:+}%)", top.country_code, top.evi_score, top.delta_pct),
            col,
        )
    } else {
        ("EVI: Hesaplaniyor...".to_string(), FG_MUTED)
    };

    let cards = [
        (
            "KURESEL AJANS AKISI",
            format!("{} Haber Bulteni", state.news.len()),
            TELETEXT_CYAN,
            "BBC / DefNews / AJ".to_string(),
            FG_SECONDARY,
            BORDER_DIM,
        ),
        (
            "SAHA CATISMA / GDELT",
            format!("{} Kinetik Catisma", state.acled_events.len()),
            TELETEXT_RED,
            "[5: Catisma Tablosu]".to_string(),
            FG_SECONDARY,
            if state.news_filter == 5 {
                TELETEXT_RED
            } else {
                BORDER_DIM
            },
        ),
        (
            "AKTIF MOD & EVI",
            mode_val.to_string(),
            mode_col,
            evi_str,
            evi_col,
            BORDER_DIM,
        ),
    ];

    for (idx, (title, val, fg_col, sub_val, sub_col, border_col)) in cards.iter().enumerate() {
        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(*border_col))
            .title(format!(" {} ", title))
            .style(Style::default().bg(BG_PANEL));
        let inner = block.inner(hud_cols[idx]);
        frame.render_widget(block, hud_cols[idx]);

        let p = Paragraph::new(vec![
            Line::from(Span::styled(
                val.as_str(),
                Style::default().fg(*fg_col).add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(
                sub_val.as_str(),
                Style::default().fg(*sub_col).add_modifier(Modifier::BOLD),
            )),
        ]);
        frame.render_widget(p, inner);
    }

    state
        .hit_tester
        .register(hud_cols[1], HitTarget::OsintCategory(5));
}

fn render_polymarket_panel(frame: &mut Frame, area: Rect, state: &AppState) {
    let max_rows = area.height.saturating_sub(2) as usize;
    let max_q = (area.width as usize).saturating_sub(18).max(12);
    let mut lines = Vec::new();
    for m in state.geo_markets.iter().take(max_rows) {
        let p_col = if m.yes_prob_pct >= 65.0 {
            TELETEXT_RED
        } else if m.yes_prob_pct >= 35.0 {
            TELETEXT_YELLOW
        } else {
            TELETEXT_CYAN
        };
        let d_col = if m.change_24h_pct >= 1.0 {
            TELETEXT_RED
        } else if m.change_24h_pct <= -1.0 {
            TELETEXT_GREEN
        } else {
            FG_MUTED
        };
        let q: String = m.question.chars().take(max_q).collect();
        lines.push(Line::from(vec![
            Span::styled(
                format!(" {:4.0}% ", m.yes_prob_pct),
                Style::default().fg(p_col).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("{:+4.0}% ", m.change_24h_pct),
                Style::default().fg(d_col),
            ),
            Span::styled(q, Style::default().fg(FG_PRIMARY)),
        ]));
    }
    let p = Paragraph::new(lines).block(
        Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(BORDER_DIM))
            .title(format!(" [ W-3: POLYMARKET JEOPOLITIK RISK ({}) ] ", state.geo_markets.len()))
            .style(Style::default().bg(BG_PANEL)),
    );
    frame.render_widget(p, area);
}

fn render_osint_evi_chart(frame: &mut Frame, area: Rect, state: &mut AppState) {
    let mut sorted: Vec<(usize, &argus_core::types::EscalationMetric)> = state
        .escalation_metrics
        .iter()
        .enumerate()
        .collect();
    sorted.sort_by(|a, b| {
        b.1.evi_score
            .cmp(&a.1.evi_score)
            .then_with(|| b.1.event_count.cmp(&a.1.event_count))
    });

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(BORDER_DIM))
        .title(" [ GDELT EVI KURESEL GERILIM GRAFIGI (Tikla: Ulke Catismalarini Filtrele) ] ")
        .style(Style::default().bg(BG_PANEL));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let rows_avail = inner.height as usize;
    if rows_avail == 0 || inner.width < 30 {
        return;
    }

    // 2 sutunlu kompakt bar grafigi (en yuksek 8 kriz ulkesi)
    let two_cols = inner.width >= 68;
    let col_areas = if two_cols {
        Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(inner)
    } else {
        Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(100)])
            .split(inner)
    };

    let per_col = rows_avail.min(4);
    for (c_idx, col_rect) in col_areas.iter().enumerate() {
        let mut lines = Vec::new();
        let slice_start = c_idx * per_col;
        for (r_off, &(orig_idx, m)) in sorted.iter().skip(slice_start).take(per_col).enumerate() {
            let col = if m.evi_score >= 70 || m.delta_pct >= 30 {
                TELETEXT_RED
            } else if m.evi_score >= 40 {
                TELETEXT_YELLOW
            } else {
                TELETEXT_GREEN
            };
            let name_clip: String = m.country_name.chars().take(10).collect();
            let bar_w = (col_rect.width as usize).saturating_sub(28).clamp(6, 18);
            let filled = ((m.evi_score.min(100) as usize) * bar_w) / 100;
            let bar = format!("{}{}", "█".repeat(filled), "░".repeat(bar_w.saturating_sub(filled)));
            lines.push(Line::from(vec![
                Span::styled(
                    format!(" {:<10} ", name_clip),
                    Style::default().fg(FG_PRIMARY).add_modifier(Modifier::BOLD),
                ),
                Span::styled(bar, Style::default().fg(col)),
                Span::styled(
                    format!(" {:>3} ({:+}% │{})", m.evi_score, m.delta_pct, m.event_count),
                    Style::default().fg(col).add_modifier(Modifier::BOLD),
                ),
            ]));
            state.hit_tester.register(
                Rect {
                    x: col_rect.x,
                    y: col_rect.y + r_off as u16,
                    width: col_rect.width,
                    height: 1,
                },
                HitTarget::OsintEviCountry(orig_idx),
            );
        }
        frame.render_widget(Paragraph::new(lines), *col_rect);
    }
}

fn render_osint_filter_bar(frame: &mut Frame, area: Rect, state: &mut AppState) {
    let cats = [
        ("[0:TUMU]", 0usize, FG_PRIMARY),
        ("[1:KURESEL]", 1usize, TELETEXT_GREEN),
        ("[2:ASKERI]", 2usize, TELETEXT_YELLOW),
        ("[3:SIBER]", 3usize, TELETEXT_CYAN),
        ("[4:ENERJI]", 4usize, TELETEXT_MAGENTA),
    ];

    let mut cat_spans = Vec::new();
    let mut cat_x = area.x + 1;
    let cat_y = area.y + 1;
    let max_x = area.x + area.width.saturating_sub(1);

    for (idx, (label, cat_id, color)) in cats.iter().enumerate() {
        if idx > 0 {
            if cat_x >= max_x {
                break;
            }
            cat_spans.push(Span::raw(" "));
            cat_x += 1;
        }

        let width = label.chars().count() as u16;
        if cat_x + width > max_x {
            break;
        }

        let is_active = state.news_filter == *cat_id;
        let style = if is_active {
            Style::default()
                .fg(TELETEXT_BLACK)
                .bg(*color)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default()
                .fg(*color)
                .bg(BG_SURFACE)
                .add_modifier(Modifier::BOLD)
        };

        state.hit_tester.register(
            Rect {
                x: cat_x,
                y: cat_y,
                width,
                height: 1,
            },
            HitTarget::OsintCategory(*cat_id),
        );
        cat_x += width;
        cat_spans.push(Span::styled(*label, style));
    }

    let sep = " │ ";
    let sep_w = sep.chars().count() as u16;
    if cat_x + sep_w <= max_x {
        cat_spans.push(Span::styled(sep, Style::default().fg(FG_MUTED)));
        cat_x += sep_w;

        let conflict_lbl = format!("[5:CATISMA/GDELT({})]", state.acled_events.len());
        let conflict_style = if state.news_filter == 5 {
            Style::default()
                .fg(TELETEXT_BLACK)
                .bg(TELETEXT_YELLOW)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default()
                .fg(TELETEXT_RED)
                .bg(BG_SURFACE)
                .add_modifier(Modifier::BOLD)
        };

        let avail = max_x.saturating_sub(cat_x);
        let cw = conflict_lbl.chars().count() as u16;
        if cw <= avail {
            state.hit_tester.register(
                Rect {
                    x: cat_x,
                    y: cat_y,
                    width: cw,
                    height: 1,
                },
                HitTarget::OsintCategory(5),
            );
            cat_spans.push(Span::styled(conflict_lbl, conflict_style));
            cat_x += cw;
        } else if avail >= 4 {
            let clipped: String = conflict_lbl.chars().take(avail as usize).collect();
            let clipped_w = clipped.chars().count() as u16;
            state.hit_tester.register(
                Rect {
                    x: cat_x,
                    y: cat_y,
                    width: clipped_w,
                    height: 1,
                },
                HitTarget::OsintCategory(5),
            );
            cat_spans.push(Span::styled(clipped, conflict_style));
            cat_x += clipped_w;
        }

        // Sentinel v3: [6:TG] Telegram OSINT + [7:MAKRO] Piyasa Radarı sekmeleri
        for (tab_id, lbl, col) in [
            (
                6usize,
                format!("[6:TG({})]", state.telegram_posts.len()),
                TELETEXT_CYAN,
            ),
            (
                7usize,
                format!(
                    "[7:{}({})]",
                    argus_core::i18n::t("MAKRO", "MACRO"),
                    state.macro_quotes.len()
                ),
                TELETEXT_GREEN,
            ),
        ] {
            let w = lbl.chars().count() as u16;
            if cat_x + 1 + w <= max_x {
                cat_spans.push(Span::raw(" "));
                cat_x += 1;
                let st_tab = if state.news_filter == tab_id {
                    Style::default()
                        .fg(TELETEXT_BLACK)
                        .bg(col)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default()
                        .fg(col)
                        .bg(BG_SURFACE)
                        .add_modifier(Modifier::BOLD)
                };
                state.hit_tester.register(
                    Rect { x: cat_x, y: cat_y, width: w, height: 1 },
                    HitTarget::OsintCategory(tab_id),
                );
                cat_spans.push(Span::styled(lbl, st_tab));
                cat_x += w;
            }
        }
    }

    let header_p = Paragraph::new(Line::from(cat_spans)).block(
        Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(BORDER_DIM))
            .title(" [ KURESEL ACIK KAYNAK & CATISMA FILTRESI ] ")
            .style(Style::default().bg(BG_PANEL).fg(FG_PRIMARY)),
    );
    frame.render_widget(header_p, area);
}

fn render_conflict_table(frame: &mut Frame, table_area: Rect, state: &mut AppState) {
    let q_lower = state.search_query.to_lowercase();
    let filtered: Vec<(usize, _)> = state
        .acled_events
        .iter()
        .enumerate()
        .filter(|(_, ev)| {
            if q_lower.is_empty() {
                true
            } else {
                ev.country.to_lowercase().contains(&q_lower)
                    || ev.location.to_lowercase().contains(&q_lower)
                    || ev.event_type.to_lowercase().contains(&q_lower)
                    || ev.actor1.to_lowercase().contains(&q_lower)
                    || ev.notes.to_lowercase().contains(&q_lower)
            }
        })
        .collect();

    let total_items = filtered.len();
    let visible_rows = table_area.height.saturating_sub(3) as usize;
    let scroll = state.news_scroll.min(total_items.saturating_sub(1));
    state.news_scroll = scroll;

    let header = Row::new(
        ["TARIH", "ULKE / KONUM", "OLAY TURU", "TARAFLAR", "NOT / DETAY"]
            .into_iter()
            .map(|h| {
                Cell::from(h).style(
                    Style::default()
                        .fg(TELETEXT_YELLOW)
                        .add_modifier(Modifier::BOLD),
                )
            }),
    )
    .height(1)
    .style(Style::default().bg(BG_SURFACE));

    let mut rows = Vec::new();
    for (offset, (orig_idx, ev)) in filtered.iter().skip(scroll).take(visible_rows).enumerate() {
        let is_sel = (state.selected_domain == 52 && state.selected_row == *orig_idx)
            || (state.selected_domain != 52 && offset == 0);
        let zebra_bg = if offset.is_multiple_of(2) {
            BG_PANEL
        } else {
            BG_PRIMARY
        };
        let row_style = if is_sel {
            Style::default()
                .fg(TELETEXT_YELLOW)
                .bg(BG_HIGHLIGHT)
                .add_modifier(Modifier::BOLD)
        } else if ev.fatalities > 0 {
            Style::default()
                .fg(TELETEXT_RED)
                .bg(zebra_bg)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(TELETEXT_CYAN).bg(zebra_bg)
        };

        let date_str = if is_sel {
            format!("> {}", ev.event_date)
        } else {
            format!("  {}", ev.event_date)
        };
        let loc_str = format!("{}, {}", ev.country, ev.location);
        let type_str = format!("{} ({})", ev.event_type, ev.fatalities);
        let actors = match ev.actor2.as_deref() {
            Some(a2) if !a2.is_empty() => format!("{} vs {}", ev.actor1, a2),
            _ => ev.actor1.clone(),
        };

        rows.push(
            Row::new(vec![
                Cell::from(date_str),
                Cell::from(loc_str),
                Cell::from(type_str),
                Cell::from(actors),
                Cell::from(ev.notes.as_str()),
            ])
            .style(row_style),
        );

        state.hit_tester.register(
            Rect {
                x: table_area.x + 1,
                y: table_area.y + 2 + offset as u16,
                width: table_area.width.saturating_sub(2),
                height: 1,
            },
            HitTarget::TableRow(52, *orig_idx),
        );
    }

    let tbl = Table::new(
        rows,
        [
            Constraint::Length(13),
            Constraint::Length(24),
            Constraint::Length(22),
            Constraint::Length(24),
            Constraint::Min(20),
        ],
    )
    .header(header)
    .block(
        Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(BORDER_DIM))
            .title(format!(
                " [ GDELT / ACLED KINETIK CATISMA & KRIZ OLAYLARI ({}/{}) ] ",
                (scroll + 1).min(total_items),
                total_items
            ))
            .style(Style::default().bg(BG_PRIMARY).fg(FG_PRIMARY)),
    );
    frame.render_widget(tbl, table_area);
    render_table_scrollbar(frame, table_area, total_items, visible_rows, scroll);
}

fn render_news_table(frame: &mut Frame, table_area: Rect, state: &mut AppState) {
    let q_lower = state.search_query.to_lowercase();
    let news_items: Vec<(usize, _)> = state
        .news
        .iter()
        .enumerate()
        .filter(|(_, item)| {
            let cat_ok = match state.news_filter {
                1 => item.category.starts_with("P201"),
                2 => item.category.starts_with("P202"),
                3 => item.category.starts_with("P203"),
                4 => item.category.starts_with("P204"),
                _ => true,
            };
            let search_ok = if q_lower.is_empty() {
                true
            } else {
                item.title.to_lowercase().contains(&q_lower)
                    || item.source.to_lowercase().contains(&q_lower)
            };
            cat_ok && search_ok
        })
        .collect();

    let total_items = news_items.len();
    let visible_rows = table_area.height.saturating_sub(3) as usize;
    let scroll = state.news_scroll.min(total_items.saturating_sub(1));
    state.news_scroll = scroll;

    let header = Row::new(
        ["SAAT", "ONEM", "AJANS", "HABER BASLIGI"]
            .into_iter()
            .map(|h| {
                Cell::from(h).style(
                    Style::default()
                        .fg(TELETEXT_YELLOW)
                        .add_modifier(Modifier::BOLD),
                )
            }),
    )
    .height(1)
    .style(Style::default().bg(BG_SURFACE));

    let mut rows = Vec::new();
    for (row_offset, (orig_idx, item)) in news_items
        .iter()
        .skip(scroll)
        .take(visible_rows)
        .enumerate()
    {
        let is_sel = (state.selected_domain == 1 && state.selected_row == *orig_idx)
            || (state.selected_domain != 1 && row_offset == 0);
        let zebra_bg = if row_offset.is_multiple_of(2) {
            BG_PANEL
        } else {
            BG_PRIMARY
        };
        let sev_color = match item.severity {
            ThreatSeverity::Critical | ThreatSeverity::Emergency => TELETEXT_RED,
            ThreatSeverity::Warning => TELETEXT_YELLOW,
            ThreatSeverity::Advisory => TELETEXT_CYAN,
            ThreatSeverity::Low => TELETEXT_GREEN,
        };

        let time_str = item.published.format("%H:%M").to_string();
        let time_cell = if is_sel {
            format!("> {}", time_str)
        } else {
            format!("  {}", time_str)
        };
        let sev_tag = format!("[{}]", item.severity.as_str());

        let (row_style, time_c, sev_c, src_c) = if is_sel {
            (
                Style::default()
                    .fg(TELETEXT_YELLOW)
                    .bg(BG_HIGHLIGHT)
                    .add_modifier(Modifier::BOLD),
                Cell::from(time_cell),
                Cell::from(sev_tag),
                Cell::from(item.source.as_str()),
            )
        } else {
            (
                Style::default().fg(FG_PRIMARY).bg(zebra_bg),
                Cell::from(time_cell).style(Style::default().fg(TELETEXT_CYAN)),
                Cell::from(sev_tag)
                    .style(Style::default().fg(sev_color).add_modifier(Modifier::BOLD)),
                Cell::from(item.source.as_str()).style(Style::default().fg(TELETEXT_YELLOW)),
            )
        };

        rows.push(
            Row::new(vec![time_c, sev_c, src_c, Cell::from(item.title.as_str())]).style(row_style),
        );

        state.hit_tester.register(
            Rect {
                x: table_area.x + 1,
                y: table_area.y + 2 + row_offset as u16,
                width: table_area.width.saturating_sub(2),
                height: 1,
            },
            HitTarget::TableRow(1, *orig_idx),
        );
    }

    let filter_title = match state.news_filter {
        1 => "P201 KURESEL",
        2 => "P202 ASKERI/KRIZ",
        3 => "P203 SIBER",
        4 => "P204 ENERJI",
        _ => "TUMU",
    };

    let tbl = Table::new(
        rows,
        [
            Constraint::Length(9),
            Constraint::Length(11),
            Constraint::Length(18),
            Constraint::Min(30),
        ],
    )
    .header(header)
    .block(
        Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(BORDER_DIM))
            .title(format!(
                " [ CANLI AJANS AKISI - {} ({}/{}) ] ",
                filter_title,
                (scroll + 1).min(total_items),
                total_items
            ))
            .style(Style::default().bg(BG_PRIMARY).fg(FG_PRIMARY)),
    );
    frame.render_widget(tbl, table_area);
    render_table_scrollbar(frame, table_area, total_items, visible_rows, scroll);
}

fn render_telegram_osint_table(frame: &mut Frame, table_area: Rect, state: &mut AppState) {
    use argus_core::i18n::t;
    let q = state.search_query.trim().to_lowercase();
    let posts: Vec<_> = state
        .telegram_posts
        .iter()
        .rev()
        .filter(|p| {
            q.is_empty()
                || p.channel.to_lowercase().contains(&q)
                || p.text.to_lowercase().contains(&q)
                || p.location_name
                    .as_deref()
                    .unwrap_or("")
                    .to_lowercase()
                    .contains(&q)
        })
        .cloned()
        .collect();

    let total = posts.len();
    let visible = table_area.height.saturating_sub(3) as usize;
    let scroll = state.telegram_scroll.min(total.saturating_sub(1));
    state.telegram_scroll = scroll;
    let offset = if scroll >= visible && visible > 0 {
        scroll + 1 - visible
    } else {
        0
    };

    let header = Row::new([
        Cell::from(t("KANAL", "CHANNEL")).style(Style::default().fg(TELETEXT_CYAN).add_modifier(Modifier::BOLD)),
        Cell::from(t("KONUM", "LOC")).style(Style::default().fg(TELETEXT_YELLOW).add_modifier(Modifier::BOLD)),
        Cell::from(t("GOR.", "VIEWS")).style(Style::default().fg(FG_MUTED)),
        Cell::from(t("MESAJ (t.me/s/ SIFIR-ANAHTAR)", "POST (t.me/s/ ZERO-KEY)")).style(Style::default().fg(FG_PRIMARY).add_modifier(Modifier::BOLD)),
    ])
    .height(1)
    .style(Style::default().bg(BG_SURFACE));

    let rows: Vec<Row> = posts
        .iter()
        .skip(offset)
        .take(visible.max(1))
        .enumerate()
        .map(|(i, p)| {
            let abs = offset + i;
            let sel = abs == scroll;
            let bg = if sel { BG_SURFACE } else if p.is_breaking { BG_PANEL } else { BG_PRIMARY };
            let loc = p
                .location_name
                .as_deref()
                .or(p.country_code.as_deref())
                .unwrap_or("-");
            let views = p
                .views
                .map(|v| if v >= 1000 { format!("{:.1}K", v as f64 / 1000.0) } else { v.to_string() })
                .unwrap_or_else(|| "-".to_string());
            let prefix = if p.is_breaking { "[BREAKING] " } else { "" };
            let head = format!("{}{}", prefix, p.headline);
            Row::new([
                Cell::from(format!("@{}", p.channel)).style(Style::default().fg(TELETEXT_CYAN)),
                Cell::from(loc.to_string()).style(Style::default().fg(TELETEXT_YELLOW)),
                Cell::from(views).style(Style::default().fg(FG_MUTED)),
                Cell::from(head).style(Style::default().fg(if p.is_breaking { TELETEXT_RED } else { FG_PRIMARY })),
            ])
            .style(Style::default().bg(bg))
        })
        .collect();

    let tbl = Table::new(
        rows,
        [
            Constraint::Length(16),
            Constraint::Length(14),
            Constraint::Length(7),
            Constraint::Min(28),
        ],
    )
    .header(header)
    .block(
        Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(BORDER_ACTIVE))
            .title(format!(
                " [ PUBLIC TELEGRAM OSINT ({}/{}) ] ",
                (scroll + 1).min(total),
                total
            ))
            .style(Style::default().bg(BG_PRIMARY).fg(FG_PRIMARY)),
    );
    frame.render_widget(tbl, table_area);
    render_table_scrollbar(frame, table_area, total, visible, scroll);
}

fn render_macro_markets_table(frame: &mut Frame, table_area: Rect, state: &mut AppState) {
    use argus_core::i18n::t;
    let split = if !state.health_alerts.is_empty() && table_area.height >= 14 {
        Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Percentage(62), Constraint::Percentage(38)])
            .split(table_area)
    } else {
        Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Percentage(100), Constraint::Length(0)])
            .split(table_area)
    };

    let header = Row::new([
        Cell::from(t("SEMBOL", "SYMBOL")).style(Style::default().fg(TELETEXT_CYAN).add_modifier(Modifier::BOLD)),
        Cell::from(t("VARLIK", "ASSET")).style(Style::default().fg(FG_PRIMARY).add_modifier(Modifier::BOLD)),
        Cell::from(t("KAT.", "CAT")).style(Style::default().fg(FG_MUTED)),
        Cell::from(t("FIYAT", "PRICE")).style(Style::default().fg(TELETEXT_YELLOW).add_modifier(Modifier::BOLD)),
        Cell::from(t("DEGISIM", "CHANGE")).style(Style::default().fg(TELETEXT_GREEN).add_modifier(Modifier::BOLD)),
    ])
    .height(1)
    .style(Style::default().bg(BG_SURFACE));

    let rows: Vec<Row> = state
        .macro_quotes
        .iter()
        .map(|q| {
            let ch_col = if q.change_pct >= 1.5 {
                TELETEXT_GREEN
            } else if q.change_pct <= -1.5 {
                TELETEXT_RED
            } else {
                TELETEXT_YELLOW
            };
            Row::new([
                Cell::from(q.symbol.clone()).style(Style::default().fg(TELETEXT_CYAN).add_modifier(Modifier::BOLD)),
                Cell::from(q.name.clone()).style(Style::default().fg(FG_PRIMARY)),
                Cell::from(q.category.clone()).style(Style::default().fg(FG_MUTED)),
                Cell::from(format!("{:.2} {}", q.price, q.currency)).style(Style::default().fg(TELETEXT_YELLOW)),
                Cell::from(format!("{:+.2}%", q.change_pct)).style(Style::default().fg(ch_col).add_modifier(Modifier::BOLD)),
            ])
        })
        .collect();

    let tbl = Table::new(
        rows,
        [
            Constraint::Length(12),
            Constraint::Min(18),
            Constraint::Length(11),
            Constraint::Length(14),
            Constraint::Length(10),
        ],
    )
    .header(header)
    .block(
        Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(BORDER_ACTIVE))
            .title(format!(
                " [ {} ({}) — YAHOO FINANCE v8 / FRED ] ",
                t("MAKRO & PIYASA JEOPOLITIK RADARI", "MACRO & MARKET GEOPOLITICAL RADAR"),
                state.macro_quotes.len()
            ))
            .style(Style::default().bg(BG_PRIMARY).fg(FG_PRIMARY)),
    );
    frame.render_widget(tbl, split[0]);

    if split[1].height >= 4 {
        let h_lines: Vec<Line> = state
            .health_alerts
            .iter()
            .take(split[1].height.saturating_sub(2) as usize)
            .map(|h| {
                Line::from(vec![
                    Span::styled(
                        format!("[{}] ", h.source),
                        Style::default().fg(TELETEXT_MAGENTA).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(format!("{} — ", h.region), Style::default().fg(TELETEXT_YELLOW)),
                    Span::styled(h.title.clone(), Style::default().fg(FG_PRIMARY)),
                ])
            })
            .collect();
        let hp = Paragraph::new(h_lines).block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(BORDER_DIM))
                .title(format!(
                    " [ {} ({}) ] ",
                    t("INSANI KRIZ & SAGLIK UYARILARI (WHO / RELIEFWEB)", "HUMANITARIAN & HEALTH ALERTS (WHO / RELIEFWEB)"),
                    state.health_alerts.len()
                ))
                .style(Style::default().bg(BG_PANEL)),
        );
        frame.render_widget(hp, split[1]);
    }
}

fn render_table_scrollbar(
    frame: &mut Frame,
    area: Rect,
    total_items: usize,
    visible_rows: usize,
    scroll: usize,
) {
    if total_items > visible_rows {
        let mut scrollbar_state = ScrollbarState::new(total_items).position(scroll);
        let scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight)
            .style(Style::default().fg(BORDER_ACTIVE).bg(BG_PANEL));
        frame.render_stateful_widget(scrollbar, area, &mut scrollbar_state);
    }
}
