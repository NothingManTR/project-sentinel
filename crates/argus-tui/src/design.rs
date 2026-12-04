//! SENTINEL v2 Merkezi Tasarım Sistemi (Palantir Gotham + btop++ görsel dili)
//! Tüm ekranlarda tutarlı kart çerçeveleri, sparkline gecikme grafikleri, ilerleme çubukları
//! ve NATO Admiralty (A1–F6) kaynak güvenilirlik rozetleri üretir.

use argus_core::theme::*;
use argus_core::tradecraft::{AdmiraltyGrade, SourceReliability};
use ratatui::{
    style::{Color, Modifier, Style},
    text::Span,
    widgets::{Block, BorderType, Borders},
};
use std::collections::VecDeque;

const SPARK_CHARS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];

/// Modern yuvarlatılmış Gotham kart çerçevesi.
pub fn card_block<'a>(title: impl Into<String>, active: bool) -> Block<'a> {
    let t = title.into();
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(if active { BORDER_ACTIVE } else { BORDER_DIM }))
        .title(Span::styled(
            format!(" {} ", t),
            Style::default()
                .fg(if active { TELETEXT_CYAN } else { FG_SECONDARY })
                .add_modifier(if active { Modifier::BOLD } else { Modifier::empty() }),
        ))
        .style(Style::default().bg(BG_PANEL).fg(FG_PRIMARY))
}

/// 0..=100 değeri için `██████░░░░` ilerleme çubuğu üretir.
#[allow(dead_code)]
pub fn progress_bar(value_0_100: u8, width: usize) -> String {
    let w = width.max(4);
    let filled = ((value_0_100 as usize * w) / 100).min(w);
    format!("{}{}", "█".repeat(filled), "░".repeat(w - filled))
}

/// Son N gecikme değerinden tek satırlık `▁▂▃▄▅▆▇█` sparkline üretir.
pub fn latency_sparkline(samples: &VecDeque<u64>, width: usize) -> String {
    if samples.is_empty() {
        return "─".repeat(width.min(10));
    }
    let max_v = samples.iter().copied().max().unwrap_or(1).max(1);
    let mut out = String::with_capacity(width);
    let take_n = samples.len().min(width);
    let skip_n = samples.len().saturating_sub(take_n);
    for &v in samples.iter().skip(skip_n) {
        let idx = (((v as f64) / (max_v as f64)) * 7.0).round() as usize;
        out.push(SPARK_CHARS[idx.min(7)]);
    }
    out
}

/// NATO Admiralty (A1–F6) kaynak güvenilirlik rozeti.
pub fn admiralty_badge(grade: AdmiraltyGrade) -> Span<'static> {
    let (fg, bg) = match grade.source {
        SourceReliability::A => (TELETEXT_BLACK, TELETEXT_GREEN),
        SourceReliability::B => (TELETEXT_BLACK, TELETEXT_CYAN),
        SourceReliability::C => (TELETEXT_BLACK, TELETEXT_YELLOW),
        SourceReliability::D | SourceReliability::E => (TELETEXT_WHITE, TELETEXT_RED),
        SourceReliability::F => (FG_PRIMARY, BG_HIGHLIGHT),
    };
    Span::styled(
        format!(" {} ", grade.code()),
        Style::default().fg(fg).bg(bg).add_modifier(Modifier::BOLD),
    )
}

pub fn admiralty_color(code: &str) -> Color {
    match code.chars().next() {
        Some('A') => TELETEXT_GREEN,
        Some('B') => TELETEXT_CYAN,
        Some('C') => TELETEXT_YELLOW,
        Some('D') | Some('E') => TELETEXT_RED,
        _ => FG_MUTED,
    }
}

pub fn pill<'a>(text: impl Into<String>, fg: Color, bg: Color) -> Span<'a> {
    Span::styled(
        text.into(),
        Style::default().fg(fg).bg(bg).add_modifier(Modifier::BOLD),
    )
}
