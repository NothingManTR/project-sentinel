//! SENTINEL v2: Profesyonel İstihbarat Analiz & Vaka Masası (`ActiveView::Workbench` — `W` tuşu)
//! NATO Admiralty Code (A1–F6) + Richards Heuer ACH (Çelişen Hipotezler Matrisi) + ICD 203 WEP Raporlama.

use crate::design::{admiralty_badge, card_block, pill};
use argus_core::mouse::HitTarget;
use argus_core::state::AppState;
use argus_core::theme::*;
use argus_core::tradecraft::AchRating;
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Cell, Clear, Paragraph, Row, Table, Wrap},
    Frame,
};

pub fn render_workbench_view(frame: &mut Frame, area: Rect, state: &mut AppState) {
    if area.width < 36 || area.height < 10 {
        return;
    }
    frame.render_widget(Clear, area);

    if state.ach_cases.is_empty() {
        state.ach_cases.push(argus_core::tradecraft::AchCase::default());
    }
    if state.active_ach_case_idx >= state.ach_cases.len() {
        state.active_ach_case_idx = 0;
    }

    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(8)])
        .split(area);

    use argus_core::i18n::t;
    // Üst Eylem Şeridi
    let new_lbl = t(" [N: Yeni Vaka] ", " [N: New Case] ");
    let add_lbl = t(" [Ctrl+B: Secili Hedefi Kanit Ekle] ", " [Ctrl+B: Add Selected Evidence] ");
    let exp_lbl = t(" [E: ICD 203 + STIX 2.1 Disa Aktar] ", " [E: Export ICD 203 + STIX 2.1] ");
    let mut bx = root[0].x;
    let right = root[0].x + root[0].width;
    for (lbl, tgt) in [
        (new_lbl, HitTarget::WorkbenchNewCase),
        (add_lbl, HitTarget::CaseAddSelected),
        (exp_lbl, HitTarget::WorkbenchExportIcd203),
    ] {
        let w = lbl.chars().count() as u16;
        if bx < right {
            state.hit_tester.register(
                Rect { x: bx, y: root[0].y, width: w.min(right - bx), height: 1 },
                tgt,
            );
        }
        bx = bx.saturating_add(w + 1);
    }

    frame.render_widget(
        Paragraph::new(Line::from(vec![
            pill(new_lbl, TELETEXT_BLACK, TELETEXT_CYAN),
            Span::raw(" "),
            pill(add_lbl, TELETEXT_BLACK, TELETEXT_GREEN),
            Span::raw(" "),
            pill(exp_lbl, TELETEXT_BLACK, TELETEXT_YELLOW),
            Span::styled(
                t(
                    "  │  Oklar: Hucre │ Space: Puan │ A/1: Admiralty │ V: Iddia Dogrula │ O: OI Tahmin",
                    "  │  Arrows: Cell │ Space: Rate │ A/1: Admiralty │ V: Verify Claim │ O: OI Forecast",
                ),
                Style::default().fg(FG_MUTED),
            ),
        ]))
        .style(Style::default().bg(BG_PANEL)),
        root[0],
    );

    let cols = if root[1].width >= 100 {
        Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Percentage(21),
                Constraint::Percentage(49),
                Constraint::Percentage(30),
            ])
            .split(root[1])
    } else {
        Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Percentage(24),
                Constraint::Percentage(76),
                Constraint::Length(0),
            ])
            .split(root[1])
    };

    // 1. SOL: Kalıcı Vaka Listesi
    let mut case_lines = Vec::new();
    let mut case_hits = Vec::new();
    for (i, c) in state.ach_cases.iter().enumerate() {
        let active = i == state.active_ach_case_idx;
        let bg = if active { BG_HIGHLIGHT } else { BG_PANEL };
        case_lines.push(Line::from(vec![
            Span::styled(
                if active { "▸ " } else { "  " },
                Style::default().fg(TELETEXT_YELLOW).bg(bg).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("{} ({})", c.id, c.evidence.len()),
                Style::default()
                    .fg(if active { TELETEXT_CYAN } else { FG_PRIMARY })
                    .bg(bg)
                    .add_modifier(if active { Modifier::BOLD } else { Modifier::empty() }),
            ),
        ]));
        case_hits.push((cols[0].y + 1 + i as u16, i));
    }
    for (ry, idx) in case_hits {
        if ry < cols[0].y + cols[0].height.saturating_sub(1) {
            state.hit_tester.register(
                Rect { x: cols[0].x + 1, y: ry, width: cols[0].width.saturating_sub(2), height: 1 },
                HitTarget::WorkbenchCaseRow(idx),
            );
        }
    }
    frame.render_widget(
        Paragraph::new(case_lines).block(card_block(
            format!("{} ({})", t("VAKALAR", "CASES"), state.ach_cases.len()),
            false,
        )),
        cols[0],
    );

    // 2. ORTA: Etkileşimli ACH (Çelişen Hipotezler) Matrisi
    let case = state.ach_cases[state.active_ach_case_idx].clone();
    let evals = case.evaluate_hypotheses();
    let leader = case.leading_hypothesis_idx();
    if !case.evidence.is_empty() && state.ach_cursor_row >= case.evidence.len() {
        state.ach_cursor_row = case.evidence.len() - 1;
    }
    if !case.hypotheses.is_empty() && state.ach_cursor_col >= case.hypotheses.len() {
        state.ach_cursor_col = case.hypotheses.len() - 1;
    }

    let mut hdr_cells = vec![
        Cell::from(t("KANIT / ADMIRALTY", "EVIDENCE / ADMIRALTY"))
            .style(Style::default().fg(TELETEXT_YELLOW).add_modifier(Modifier::BOLD)),
    ];
    for (hi, h) in case.hypotheses.iter().enumerate() {
        let is_lead = leader == Some(hi);
        hdr_cells.push(
            Cell::from(if is_lead {
                format!("★{}", h.short_code)
            } else {
                h.short_code.clone()
            })
            .style(
                Style::default()
                    .fg(if is_lead { TELETEXT_GREEN } else { TELETEXT_CYAN })
                    .add_modifier(Modifier::BOLD),
            ),
        );
    }
    let header = Row::new(hdr_cells).style(Style::default().bg(BG_SURFACE));

    let mut matrix_rows = Vec::new();
    let mut cell_hits: Vec<(u16, usize, usize)> = Vec::new();
    for (ei, ev) in case.evidence.iter().enumerate() {
        let row_sel = ei == state.ach_cursor_row;
        let label = format!(
            "{} [{}] {}",
            ev.id,
            ev.grade.code(),
            ev.summary.chars().take(28).collect::<String>()
        );
        let mut cells = vec![Cell::from(label).style(
            Style::default()
                .fg(if row_sel { TELETEXT_YELLOW } else { FG_PRIMARY })
                .add_modifier(if row_sel { Modifier::BOLD } else { Modifier::empty() }),
        )];
        for hi in 0..case.hypotheses.len() {
            let r = case.rating_at(ei, hi);
            let is_cur = row_sel && hi == state.ach_cursor_col;
            let col = match r {
                AchRating::StrongSupport | AchRating::Support => TELETEXT_GREEN,
                AchRating::Inconsistent | AchRating::StrongRefute => TELETEXT_RED,
                AchRating::Neutral => FG_MUTED,
            };
            let st = if is_cur {
                Style::default()
                    .fg(TELETEXT_BLACK)
                    .bg(TELETEXT_YELLOW)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(col).add_modifier(Modifier::BOLD)
            };
            cells.push(Cell::from(r.symbol()).style(st));
            cell_hits.push((cols[1].y + 2 + ei as u16, ei, hi));
        }
        matrix_rows.push(Row::new(cells));
    }

    // Alt özet satırı: Tutarsızlık Puanları (düşük = daha olası)
    let mut sum_cells = vec![
        Cell::from(t("TUTARSIZLIK SKORU (Dusuk=Iyi)", "INCONSISTENCY SCORE (Lower=Better)"))
            .style(Style::default().fg(TELETEXT_CYAN).add_modifier(Modifier::BOLD)),
    ];
    for (hi, ev) in evals.iter().enumerate() {
        let is_lead = leader == Some(hi);
        sum_cells.push(
            Cell::from(format!("{:.1}", ev.inconsistency)).style(
                Style::default()
                    .fg(if is_lead { TELETEXT_GREEN } else { TELETEXT_RED })
                    .add_modifier(Modifier::BOLD),
            ),
        );
    }
    matrix_rows.push(Row::new(sum_cells).style(Style::default().bg(BG_SURFACE)));

    let mut widths = vec![Constraint::Min(26)];
    for _ in &case.hypotheses {
        widths.push(Constraint::Length(7));
    }

    // Tıklanabilir matris hücreleri
    let label_col_w = cols[1].width.saturating_sub((case.hypotheses.len() as u16) * 8 + 2);
    for (ry, ei, hi) in cell_hits {
        if ry < cols[1].y + cols[1].height.saturating_sub(2) {
            let cx = cols[1].x + 1 + label_col_w + (hi as u16) * 8;
            if cx + 6 < cols[1].x + cols[1].width {
                state.hit_tester.register(
                    Rect { x: cx, y: ry, width: 6, height: 1 },
                    HitTarget::WorkbenchAchCell(ei, hi),
                );
            }
        }
    }

    let table = Table::new(matrix_rows, widths).header(header).block(card_block(
        format!(
            "◆ {} — {} ({})",
            t("ACH MATRISI", "ACH MATRIX"),
            case.title,
            t("Space/Tikla: ++/+/-/--", "Space/Click: ++/+/-/--")
        ),
        true,
    ));
    frame.render_widget(table, cols[1]);

    // 3. SAĞ: Seçili Kanıt Admiralty Düzenleyici + ICD 203 WEP Olasılık Özeti
    if cols[2].width >= 20 {
        let r_chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(10), Constraint::Min(6)])
            .split(cols[2]);

        let mut ev_lines = Vec::new();
        if let Some(ev) = case.evidence.get(state.ach_cursor_row) {
            let src_btn = t(" [A: Kaynak A-F] ", " [A: Source A-F] ");
            let inf_btn = t(" [1: Dogruluk 1-6] ", " [1: Credib 1-6] ");
            let by = r_chunks[0].y + 1;
            let mut rx = r_chunks[0].x + 1;
            let rlim = r_chunks[0].x + r_chunks[0].width.saturating_sub(1);
            for (lbl, tgt) in [
                (src_btn, HitTarget::WorkbenchCycleAdmiraltySource),
                (inf_btn, HitTarget::WorkbenchCycleAdmiraltyInfo),
            ] {
                let w = lbl.chars().count() as u16;
                if rx < rlim {
                    state.hit_tester.register(
                        Rect { x: rx, y: by, width: w.min(rlim - rx), height: 1 },
                        tgt,
                    );
                }
                rx = rx.saturating_add(w + 1);
            }
            ev_lines.push(Line::from(vec![
                pill(src_btn, TELETEXT_BLACK, TELETEXT_CYAN),
                Span::raw(" "),
                pill(inf_btn, TELETEXT_BLACK, TELETEXT_YELLOW),
            ]));
            ev_lines.push(Line::from(vec![
                Span::styled(t("Derece : ", "Grade  : "), Style::default().fg(FG_SECONDARY)),
                admiralty_badge(ev.grade),
                Span::styled(
                    format!("  ({}: {:.0}%)", t("Agirlik", "Weight"), ev.grade.weight() * 100.0),
                    Style::default().fg(TELETEXT_CYAN),
                ),
            ]));
            ev_lines.push(Line::from(vec![
                Span::styled(t("Kaynak : ", "Source : "), Style::default().fg(FG_SECONDARY)),
                Span::styled(ev.source.clone(), Style::default().fg(TELETEXT_GREEN)),
            ]));
            ev_lines.push(Line::from(Span::styled(ev.summary.clone(), Style::default().fg(FG_PRIMARY))));
        } else {
            ev_lines.push(Line::from(Span::styled(
                t(
                    "Henuz kanit eklenmedi. Herhangi bir hedefte [Ctrl+B] ile bu vakaya kanit ekleyin.",
                    "No evidence yet. Press [Ctrl+B] on any live target or graph entity to add evidence.",
                ),
                Style::default().fg(FG_MUTED),
            )));
        }
        frame.render_widget(
            Paragraph::new(ev_lines)
                .wrap(Wrap { trim: true })
                .block(card_block("NATO ADMIRALTY (A1-F6)", false)),
            r_chunks[0],
        );

        let mut hyp_lines = Vec::new();
        for ev in &evals {
            if let Some(h) = case.hypotheses.get(ev.hypothesis_idx) {
                let is_lead = leader == Some(ev.hypothesis_idx);
                hyp_lines.push(Line::from(vec![
                    Span::styled(
                        format!("{} ", h.short_code),
                        Style::default()
                            .fg(if is_lead { TELETEXT_GREEN } else { TELETEXT_CYAN })
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(h.title.clone(), Style::default().fg(FG_PRIMARY)),
                ]));
                hyp_lines.push(Line::from(Span::styled(
                    format!(
                        "   -> {} (Tut:{:.1} | Des:{:.1})",
                        ev.likelihood.label_tr(),
                        ev.inconsistency,
                        ev.support
                    ),
                    Style::default().fg(if is_lead { TELETEXT_GREEN } else { FG_SECONDARY }),
                )));
            }
        }
        frame.render_widget(
            Paragraph::new(hyp_lines)
                .wrap(Wrap { trim: true })
                .block(card_block("ICD 203 OLASILIK (WEP)", false)),
            r_chunks[1],
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use argus_core::config::AppConfig;
    use argus_core::tradecraft::{AdmiraltyGrade, InfoCredibility, SourceReliability};
    use ratatui::{backend::TestBackend, Terminal};

    #[test]
    fn test_workbench_and_system_ops_render_wide_and_narrow() {
        let mut st = AppState::new(AppConfig::default());
        st.ach_cases[0].add_evidence(
            "ADS-B",
            AdmiraltyGrade::new(SourceReliability::A, InfoCredibility::N1),
            Some("ae0411".into()),
            "FORTE11 ISR orbit",
        );
        st.record_feed_ok("ADS-B Hava", 420, 12000);
        for (w, h) in [(140u16, 40u16), (80u16, 24u16)] {
            let backend = TestBackend::new(w, h);
            let mut terminal = Terminal::new(backend).expect("term");
            terminal
                .draw(|f| {
                    let a = f.area();
                    render_workbench_view(f, a, &mut st);
                })
                .expect("draw workbench");
            terminal
                .draw(|f| {
                    let a = f.area();
                    crate::views::system_ops::render_system_ops_view(f, a, &mut st);
                })
                .expect("draw system_ops");
        }
    }
}
