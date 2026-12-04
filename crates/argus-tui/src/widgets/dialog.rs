use crate::widgets::inspector::render_aircraft_photo_box;
use argus_core::mouse::HitTarget;
use argus_core::state::AppState;
use argus_core::theme::*;
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph, Wrap},
    Frame,
};

pub fn render_dialog(frame: &mut Frame, screen_area: Rect, state: &mut AppState) {
    if !state.is_dialog_open || screen_area.width < 16 || screen_area.height < 10 {
        return;
    }

    let has_photo = state.dialog_aircraft_icao.is_some();
    let is_ai_dialog =
        state.dialog_title.contains("AI ANALIZ") || state.dialog_title.contains("GEMINI AI");
    let is_long_report = state.dialog_content.len() > 14;
    let max_w = if has_photo {
        114
    } else if is_long_report || is_ai_dialog {
        116
    } else {
        86
    };
    let max_h = if has_photo {
        30
    } else if is_long_report {
        38
    } else {
        26
    };
    let dialog_w = max_w.min(screen_area.width.saturating_sub(4));
    let dialog_h = max_h.min(screen_area.height.saturating_sub(4));
    let dialog_x = screen_area.x + (screen_area.width.saturating_sub(dialog_w)) / 2;
    let dialog_y = screen_area.y + (screen_area.height.saturating_sub(dialog_h)) / 2;

    let dialog_area = Rect {
        x: dialog_x,
        y: dialog_y,
        width: dialog_w,
        height: dialog_h,
    };

    frame.render_widget(Clear, dialog_area);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(BORDER_ACTIVE).bg(BG_PANEL))
        .style(Style::default().bg(BG_PANEL));
    frame.render_widget(block, dialog_area);

    let title_area = Rect {
        x: dialog_area.x + 1,
        y: dialog_area.y,
        width: dialog_area.width.saturating_sub(2),
        height: 1,
    };

    let max_title_chars = title_area.width.saturating_sub(4) as usize;
    let raw_title = format!(" // {} ", state.dialog_title);
    let clipped_title: String = raw_title.chars().take(max_title_chars).collect();
    let clipped_len = clipped_title.chars().count() as u16;
    let title_spaces = " ".repeat(title_area.width.saturating_sub(clipped_len + 3) as usize);

    let title_line = Line::from(vec![
        Span::styled(
            clipped_title,
            Style::default().fg(TELETEXT_BLACK).bg(TELETEXT_CYAN).add_modifier(Modifier::BOLD),
        ),
        Span::styled(title_spaces, Style::default().bg(BG_SURFACE)),
        Span::styled("[X]", Style::default().fg(TELETEXT_RED).bg(BG_SURFACE).add_modifier(Modifier::BOLD)),
    ]);
    frame.render_widget(Paragraph::new(title_line), title_area);

    state.hit_tester.register(
        Rect {
            x: title_area.x + title_area.width.saturating_sub(3),
            y: title_area.y,
            width: 3,
            height: 1,
        },
        HitTarget::DialogClose,
    );

    let content_area = Rect {
        x: dialog_area.x + 2,
        y: dialog_area.y + 2,
        width: dialog_area.width.saturating_sub(4),
        height: dialog_area.height.saturating_sub(5),
    };

    let content_block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(BORDER_DIM).bg(BG_PRIMARY))
        .style(Style::default().bg(BG_PRIMARY));
    frame.render_widget(content_block, content_area);

    let show_ai_bar = is_ai_dialog && content_area.height > 4;
    let top_reserve = if show_ai_bar {
        if state.ai_prompt_input_active || state.ai_followup_input_active {
            2
        } else {
            1
        }
    } else {
        0
    };

    let text_area = Rect {
        x: content_area.x + 1,
        y: content_area.y + 1 + top_reserve,
        width: content_area.width.saturating_sub(2),
        height: content_area.height.saturating_sub(2 + top_reserve),
    };

    if show_ai_bar {
        let mode_row = Rect {
            x: content_area.x + 1,
            y: content_area.y + 1,
            width: content_area.width.saturating_sub(2),
            height: 1,
        };
        let modes = [
            ("[1:Flashpoint]", 0usize),
            ("[2:Hedef]", 1),
            ("[3:Bolge]", 2),
            ("[4:Ozel]", 3),
            ("[5:OPFOR]", 4),
            ("[6:Delta]", 5),
        ];
        let mut mx = mode_row.x;
        let mut spans = Vec::new();
        for (lbl, mid) in modes {
            let w = lbl.chars().count() as u16;
            if mx + w < mode_row.x + mode_row.width.saturating_sub(24) {
                let active = state.ai_mode == mid;
                let accent = match mid {
                    4 => TELETEXT_RED,
                    5 => TELETEXT_GREEN,
                    _ => TELETEXT_CYAN,
                };
                spans.push(Span::styled(
                    lbl,
                    Style::default()
                        .fg(if active { TELETEXT_BLACK } else { accent })
                        .bg(if active { accent } else { BG_SURFACE })
                        .add_modifier(Modifier::BOLD),
                ));
                spans.push(Span::raw(" "));
                state.hit_tester.register(
                    Rect { x: mx, y: mode_row.y, width: w, height: 1 },
                    HitTarget::AiMode(mid),
                );
                mx += w + 1;
            }
        }
        let fu_lbl = "[F:Takip Sor]";
        let fw = fu_lbl.chars().count() as u16;
        if mx + fw <= mode_row.x + mode_row.width.saturating_sub(11) {
            spans.push(Span::styled(
                fu_lbl,
                Style::default()
                    .fg(TELETEXT_BLACK)
                    .bg(if state.ai_followup_input_active {
                        TELETEXT_GREEN
                    } else {
                        TELETEXT_CYAN
                    })
                    .add_modifier(Modifier::BOLD),
            ));
            spans.push(Span::raw(" "));
            state.hit_tester.register(
                Rect { x: mx, y: mode_row.y, width: fw, height: 1 },
                HitTarget::AiFollowUpToggle,
            );
            mx += fw + 1;
        }
        let ref_lbl = "[R:Yenile]";
        let rw = ref_lbl.chars().count() as u16;
        if mx + rw <= mode_row.x + mode_row.width {
            spans.push(Span::styled(
                ref_lbl,
                Style::default()
                    .fg(TELETEXT_BLACK)
                    .bg(TELETEXT_YELLOW)
                    .add_modifier(Modifier::BOLD),
            ));
            state.hit_tester.register(
                Rect { x: mx, y: mode_row.y, width: rw, height: 1 },
                HitTarget::AiRefresh,
            );
        }
        frame.render_widget(Paragraph::new(Line::from(spans)), mode_row);

        if state.ai_prompt_input_active {
            let prompt_row = Rect {
                x: content_area.x + 1,
                y: content_area.y + 2,
                width: content_area.width.saturating_sub(2),
                height: 1,
            };
            let prefix = " OZEL SORU (Enter=Gonder, Esc=Iptal): ";
            let max_in = (prompt_row.width as usize).saturating_sub(prefix.chars().count() + 1);
            let total_in = state.ai_custom_prompt.chars().count();
            let visible_in: String = state
                .ai_custom_prompt
                .chars()
                .skip(total_in.saturating_sub(max_in))
                .collect();
            let q_line = format!("{}{}_", prefix, visible_in);
            frame.render_widget(
                Paragraph::new(Span::styled(
                    q_line,
                    Style::default()
                        .fg(TELETEXT_BLACK)
                        .bg(TELETEXT_YELLOW)
                        .add_modifier(Modifier::BOLD),
                )),
                prompt_row,
            );
        } else if state.ai_followup_input_active {
            let prompt_row = Rect {
                x: content_area.x + 1,
                y: content_area.y + 2,
                width: content_area.width.saturating_sub(2),
                height: 1,
            };
            let prefix = " TAKIP SORUSU (Enter=Sor, Esc=Iptal): ";
            let max_in = (prompt_row.width as usize).saturating_sub(prefix.chars().count() + 1);
            let total_in = state.ai_followup_input.chars().count();
            let visible_in: String = state
                .ai_followup_input
                .chars()
                .skip(total_in.saturating_sub(max_in))
                .collect();
            let q_line = format!("{}{}_", prefix, visible_in);
            frame.render_widget(
                Paragraph::new(Span::styled(
                    q_line,
                    Style::default()
                        .fg(TELETEXT_BLACK)
                        .bg(TELETEXT_GREEN)
                        .add_modifier(Modifier::BOLD),
                )),
                prompt_row,
            );
        }
    }

    let mut lines: Vec<Line> = state
        .dialog_content
        .iter()
        .map(|s| {
            let trimmed = s.trim_start();
            if s.starts_with("---") || s.starts_with("===") || trimmed.starts_with('#') {
                Line::from(Span::styled(
                    s.clone(),
                    Style::default().fg(TELETEXT_CYAN).add_modifier(Modifier::BOLD),
                ))
            } else if s.starts_with("[!]")
                || s.contains("KRITIK")
                || s.contains("KRİTİK")
                || s.contains("ACIL")
                || s.contains("ACİL")
            {
                Line::from(Span::styled(
                    s.clone(),
                    Style::default().fg(TELETEXT_RED).add_modifier(Modifier::BOLD),
                ))
            } else if trimmed.contains("[NOKTA") || s.contains("Risk Skoru:") {
                Line::from(Span::styled(
                    s.clone(),
                    Style::default().fg(TELETEXT_YELLOW).add_modifier(Modifier::BOLD),
                ))
            } else if s.starts_with("[*]") || s.starts_with(">") {
                Line::from(Span::styled(
                    s.clone(),
                    Style::default().fg(TELETEXT_GREEN).add_modifier(Modifier::BOLD),
                ))
            } else {
                Line::from(Span::styled(s.clone(), Style::default().fg(FG_PRIMARY)))
            }
        })
        .collect();

    if let Some(icao) = state.dialog_aircraft_icao.clone() {
        let key = icao.to_lowercase();
        if let Some(entry) = state.aircraft_photo_cache.get(&key) {
            if entry.registration.is_some()
                || entry.aircraft_type.is_some()
                || entry.registered_owner.is_some()
            {
                lines.push(Line::from(Span::styled(
                    "--- TESCIL & SPOTTER VERITABANI ---",
                    Style::default().fg(TELETEXT_CYAN).add_modifier(Modifier::BOLD),
                )));
                if let Some(reg) = &entry.registration {
                    lines.push(Line::from(Span::styled(
                        format!("Kuyruk Tescili (Reg)  : {}", reg),
                        Style::default().fg(TELETEXT_YELLOW),
                    )));
                }
                if let Some(typ) = &entry.aircraft_type {
                    lines.push(Line::from(Span::styled(
                        format!("Dogrulanmis Govde     : {}", typ),
                        Style::default().fg(FG_PRIMARY),
                    )));
                }
                if let Some(own) = &entry.registered_owner {
                    lines.push(Line::from(Span::styled(
                        format!("Kayitli Isletmeci     : {}", own),
                        Style::default().fg(FG_PRIMARY),
                    )));
                }
            }
        }
        if let Some(t) = state
            .inspected_target()
            .filter(|t| t.id.eq_ignore_ascii_case(&icao))
            .or_else(|| {
                state
                    .air_targets
                    .iter()
                    .find(|t| t.id.eq_ignore_ascii_case(&icao))
                    .cloned()
            })
        {
            let cs_key = t.callsign.trim().to_uppercase();
            if let Some(sched) = state.flight_schedule_cache.get(&cs_key) {
                lines.push(Line::from(Span::styled(
                    format!("--- UCUS ROTASI & PROGRAM ({}) ---", sched.source),
                    Style::default().fg(TELETEXT_CYAN).add_modifier(Modifier::BOLD),
                )));
                lines.push(Line::from(Span::styled(
                    format!(
                        "Kalkis                : {} ({})",
                        sched.origin_code.as_deref().unwrap_or("-"),
                        sched.origin_name.as_deref().unwrap_or("Meydan")
                    ),
                    Style::default().fg(TELETEXT_YELLOW),
                )));
                lines.push(Line::from(Span::styled(
                    format!(
                        "Varis                 : {} ({})",
                        sched.dest_code.as_deref().unwrap_or("-"),
                        sched.dest_name.as_deref().unwrap_or("Meydan")
                    ),
                    Style::default().fg(TELETEXT_GREEN),
                )));
                if let (Some(dlon), Some(dlat)) = (sched.dest_lon, sched.dest_lat) {
                    let rem_km = argus_core::geo::haversine_km(t.geo.lat, t.geo.lon, dlat, dlon);
                    let spd_kmh = t.speed_kts.unwrap_or(0.0) * 1.852;
                    let eta_str = if spd_kmh > 80.0 {
                        let mins = ((rem_km / spd_kmh) * 60.0).round() as u64;
                        format!("~{} sa {} dk", mins / 60, mins % 60)
                    } else {
                        "-".to_string()
                    };
                    lines.push(Line::from(Span::styled(
                        format!("Kalan Mesafe / ETA    : {:.0} km | {}", rem_km, eta_str),
                        Style::default().fg(TELETEXT_CYAN),
                    )));
                }
                if let Some(st_txt) = &sched.status {
                    lines.push(Line::from(Span::styled(
                        format!("Ucus Durumu           : {}", st_txt),
                        Style::default().fg(FG_PRIMARY),
                    )));
                }
                if sched.scheduled_off.is_some() || sched.estimated_on.is_some() {
                    lines.push(Line::from(Span::styled(
                        format!(
                            "Planli / Tahmini      : {} -> {}",
                            sched.scheduled_off.as_deref().unwrap_or("-"),
                            sched.estimated_on.as_deref().unwrap_or("-")
                        ),
                        Style::default().fg(FG_SECONDARY),
                    )));
                }
            }
        }
        if text_area.width >= 56 && text_area.height >= 8 {
            let split = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Percentage(55), Constraint::Percentage(45)])
                .split(text_area);
            let text_p = Paragraph::new(lines)
                .wrap(Wrap { trim: false })
                .scroll((state.dialog_scroll, 0));
            frame.render_widget(text_p, split[0]);
            render_aircraft_photo_box(frame, split[1], state, &icao);
        } else {
            let text_p = Paragraph::new(lines)
                .wrap(Wrap { trim: false })
                .scroll((state.dialog_scroll, 0));
            frame.render_widget(text_p, text_area);
        }
    } else {
        let text_p = Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .scroll((state.dialog_scroll, 0));
        frame.render_widget(text_p, text_area);
    }

    let btns = [
        (" [K: .md Kaydet] ", HitTarget::DialogSaveFile, TELETEXT_BLACK, TELETEXT_GREEN),
        (" [H: HTML Brifing] ", HitTarget::DialogExportHtml, TELETEXT_BLACK, TELETEXT_CYAN),
        (" [E: Notlara Ekle] ", HitTarget::DialogExportNote, TELETEXT_BLACK, TELETEXT_YELLOW),
        (" [Esc: Kapat] ", HitTarget::DialogClose, FG_PRIMARY, BG_SURFACE),
    ];
    let total_btn_w: u16 = btns
        .iter()
        .map(|b| b.0.chars().count() as u16)
        .sum::<u16>()
        .saturating_add(btns.len().saturating_sub(1) as u16);
    let inner_w = dialog_area.width.saturating_sub(2);
    let mut bx = dialog_area
        .x
        .saturating_add(1)
        .saturating_add(inner_w.saturating_sub(total_btn_w) / 2);
    let right_limit = dialog_area
        .x
        .saturating_add(dialog_area.width.saturating_sub(1));
    let by = dialog_area.y + dialog_area.height.saturating_sub(2);
    for (lbl, target, fg, bg) in btns {
        let w = lbl.chars().count() as u16;
        if bx.saturating_add(w) <= right_limit {
            let rect = Rect { x: bx, y: by, width: w, height: 1 };
            frame.render_widget(
                Paragraph::new(Span::styled(lbl, Style::default().fg(fg).bg(bg).add_modifier(Modifier::BOLD))),
                rect,
            );
            state.hit_tester.register(rect, target);
            bx = bx.saturating_add(w).saturating_add(1);
        }
    }
}
