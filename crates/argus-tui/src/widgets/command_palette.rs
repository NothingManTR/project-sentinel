use argus_core::mouse::HitTarget;
use argus_core::state::AppState;
use argus_core::theme::*;
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph},
    Frame,
};

pub use argus_runtime::palette::build_palette_entries;

pub fn render_command_palette(frame: &mut Frame, screen: Rect, state: &mut AppState) {
    if !state.command_palette.is_open || screen.width < 44 || screen.height < 12 {
        return;
    }

    let entries = build_palette_entries(state);
    let total = entries.len();
    if total > 0 && state.command_palette.selected_idx >= total {
        state.command_palette.selected_idx = total - 1;
    } else if total == 0 {
        state.command_palette.selected_idx = 0;
    }

    let w = screen.width.saturating_sub(8).clamp(44, 78);
    let h = screen.height.saturating_sub(6).clamp(10, 18);
    let area = Rect {
        x: screen.x + (screen.width.saturating_sub(w)) / 2,
        y: screen.y + (screen.height.saturating_sub(h)) / 3,
        width: w,
        height: h,
    };

    frame.render_widget(Clear, area);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(TELETEXT_CYAN).add_modifier(Modifier::BOLD))
        .title(argus_core::i18n::t(
            " [ KOMUT PALETI (Ctrl+K) │ Sekme, Aksiyon veya Hedef Ara │ Enter: Calistir │ Esc: Kapat ] ",
            " [ COMMAND PALETTE (Ctrl+K) │ Search Views, Actions or Targets │ Enter: Run │ Esc: Close ] ",
        ))
        .style(Style::default().bg(BG_PANEL));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(3)])
        .split(inner);

    let input_line = Line::from(vec![
        Span::styled(
            " > ",
            Style::default()
                .fg(TELETEXT_BLACK)
                .bg(TELETEXT_CYAN)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!(" {}_", state.command_palette.query),
            Style::default()
                .fg(TELETEXT_YELLOW)
                .bg(BG_SURFACE)
                .add_modifier(Modifier::BOLD),
        ),
    ]);
    frame.render_widget(
        Paragraph::new(input_line).style(Style::default().bg(BG_SURFACE)),
        chunks[0],
    );

    let list_h = chunks[1].height as usize;
    let sel = state.command_palette.selected_idx;
    let start = if list_h > 0 && sel >= list_h {
        sel + 1 - list_h
    } else {
        0
    };

    let mut lines = Vec::new();
    for (vis_i, (idx, entry)) in entries.iter().enumerate().skip(start).take(list_h).enumerate() {
        let is_sel = idx == sel;
        let bg = if is_sel { BG_HIGHLIGHT } else { BG_PANEL };
        let cat_col = match entry.category {
            "AI" => TELETEXT_YELLOW,
            "HEDEF" => TELETEXT_GREEN,
            "DVR" => TELETEXT_MAGENTA,
            "SISTEM" => TELETEXT_RED,
            _ => TELETEXT_CYAN,
        };
        let prefix = if is_sel { "▸ " } else { "  " };
        let cat_str = format!("[{:^6}] ", entry.category);
        let hint_str = format!(" ({})", entry.hint);
        let avail_lbl = (chunks[1].width as usize)
            .saturating_sub(prefix.chars().count() + cat_str.chars().count() + hint_str.chars().count());
        let clipped_lbl: String = entry.label.chars().take(avail_lbl).collect();
        let pad = avail_lbl.saturating_sub(clipped_lbl.chars().count());

        lines.push(Line::from(vec![
            Span::styled(prefix, Style::default().fg(TELETEXT_YELLOW).bg(bg).add_modifier(Modifier::BOLD)),
            Span::styled(cat_str, Style::default().fg(cat_col).bg(bg).add_modifier(Modifier::BOLD)),
            Span::styled(
                clipped_lbl,
                Style::default()
                    .fg(if is_sel { TELETEXT_YELLOW } else { FG_PRIMARY })
                    .bg(bg)
                    .add_modifier(if is_sel { Modifier::BOLD } else { Modifier::empty() }),
            ),
            Span::styled(" ".repeat(pad), Style::default().bg(bg)),
            Span::styled(hint_str, Style::default().fg(FG_MUTED).bg(bg)),
        ]));
        state.hit_tester.register(
            Rect {
                x: chunks[1].x,
                y: chunks[1].y + vis_i as u16,
                width: chunks[1].width,
                height: 1,
            },
            HitTarget::CommandPaletteItem(idx),
        );
    }

    if lines.is_empty() {
        lines.push(Line::from(Span::styled(
            argus_core::i18n::t(
                "  Eslesen komut veya canli hedef bulunamadi.",
                "  No matching commands or live targets found.",
            ),
            Style::default().fg(FG_MUTED),
        )));
    }
    frame.render_widget(Paragraph::new(lines), chunks[1]);
}
