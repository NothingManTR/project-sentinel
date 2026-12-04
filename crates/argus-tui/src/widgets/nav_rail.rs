//! SENTINEL v2 Sol Daraltılabilir Navigasyon Rayı (`Palantir Gotham + btop++` stili)
//! - Geniş ekranlar (>=110 kol, mod 0): 17 kolonlu gruplanmış ikon + etiket + canlı sayaç rayı
//! - Orta ekranlar (85..109 kol veya mod 1): 5 kolonlu kompakt ikon rayı
//! - Dar ekranlar (<85 kol veya mod 2 / `Ctrl+N`): 0 kolon (gizli)

use argus_core::mouse::HitTarget;
use argus_core::state::AppState;
use argus_core::theme::*;
use argus_core::types::ActiveView;
use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
    Frame,
};

pub fn resolved_rail_width(screen_w: u16, mode: u8) -> u16 {
    match mode {
        2 => 0,
        1 => if screen_w >= 64 { 5 } else { 0 },
        _ => {
            if screen_w >= 112 {
                17
            } else if screen_w >= 82 {
                5
            } else {
                0
            }
        }
    }
}

fn compact_num(n: usize) -> String {
    if n >= 1000 {
        format!("{:.0}k", (n as f64) / 1000.0)
    } else {
        n.to_string()
    }
}

pub fn render_nav_rail(frame: &mut Frame, area: Rect, state: &mut AppState) {
    if area.width < 4 || area.height < 6 {
        return;
    }
    let compact = area.width < 12;

    let (ok_f, tot_f) = state.feed_health_counts();
    let err_f = tot_f.saturating_sub(ok_f);
    let active_ev_cnt = state
        .ach_cases
        .get(state.active_ach_case_idx)
        .map(|c| c.evidence.len())
        .unwrap_or(0);

    enum RailRow {
        Group(&'static str),
        Item {
            view: ActiveView,
            icon: &'static str,
            label: &'static str,
            badge: String,
            badge_col: Color,
        },
    }

    use argus_core::i18n::t;
    let rows: Vec<RailRow> = vec![
        RailRow::Group(t("OPERASYON", "OPERATIONS")),
        RailRow::Item {
            view: ActiveView::Dashboard,
            icon: "◆",
            label: t("KOMUTA", "COMMAND"),
            badge: "F1".into(),
            badge_col: FG_MUTED,
        },
        RailRow::Item {
            view: ActiveView::Geoint,
            icon: "◎",
            label: t("HARITA", "MAP"),
            badge: "F2".into(),
            badge_col: FG_MUTED,
        },
        RailRow::Group(t("IZLEME", "TRACKING")),
        RailRow::Item {
            view: ActiveView::AirTracks,
            icon: "▲",
            label: t("HAVA", "AIR"),
            badge: compact_num(state.air_targets.len()),
            badge_col: TELETEXT_CYAN,
        },
        RailRow::Item {
            view: ActiveView::SeaTracks,
            icon: "≈",
            label: t("DENIZ", "SEA"),
            badge: compact_num(state.sea_targets.len()),
            badge_col: TELETEXT_GREEN,
        },
        RailRow::Item {
            view: ActiveView::Satint,
            icon: "✦",
            label: t("UYDU", "SPACE"),
            badge: state.satellites.len().to_string(),
            badge_col: TELETEXT_MAGENTA,
        },
        RailRow::Group(t("ISTIHBARAT", "INTEL")),
        RailRow::Item {
            view: ActiveView::Sigint,
            icon: "~",
            label: "SIGINT",
            badge: state.sdr_nodes.len().to_string(),
            badge_col: TELETEXT_GREEN,
        },
        RailRow::Item {
            view: ActiveView::Osint,
            icon: "≡",
            label: "OSINT",
            badge: state.news.len().to_string(),
            badge_col: TELETEXT_YELLOW,
        },
        RailRow::Item {
            view: ActiveView::Cyberint,
            icon: "⌘",
            label: t("SIBER", "CYBER"),
            badge: state.cyber_incidents.len().to_string(),
            badge_col: TELETEXT_MAGENTA,
        },
        RailRow::Item {
            view: ActiveView::Masint,
            icon: "◈",
            label: "MASINT",
            badge: state.earthquakes.len().to_string(),
            badge_col: TELETEXT_RED,
        },
        RailRow::Group(t("ANALIZ", "ANALYSIS")),
        RailRow::Item {
            view: ActiveView::Graph,
            icon: "❖",
            label: t("GRAF", "GRAPH"),
            badge: state.ontology.nodes.len().to_string(),
            badge_col: TELETEXT_CYAN,
        },
        RailRow::Item {
            view: ActiveView::Workbench,
            icon: "▤",
            label: t("VAKA/ACH", "CASE/ACH"),
            badge: active_ev_cnt.to_string(),
            badge_col: TELETEXT_YELLOW,
        },
        RailRow::Item {
            view: ActiveView::Cockpit,
            icon: "⊕",
            label: t("KOKPIT", "COCKPIT"),
            badge: "K".into(),
            badge_col: FG_MUTED,
        },
        RailRow::Group(t("SISTEM", "SYSTEM")),
        RailRow::Item {
            view: ActiveView::SystemOps,
            icon: "⚙",
            label: t("SENSOR", "SENSORS"),
            badge: if err_f > 0 { format!("!{}", err_f) } else { format!("{}/{}", ok_f, tot_f) },
            badge_col: if err_f > 0 { TELETEXT_RED } else { TELETEXT_GREEN },
        },
        RailRow::Item {
            view: ActiveView::Notepad,
            icon: "✎",
            label: t("NOTLAR", "NOTES"),
            badge: "F10".into(),
            badge_col: FG_MUTED,
        },
        RailRow::Item {
            view: ActiveView::Calculator,
            icon: "☀",
            label: t("ARAC/SUN", "TOOLS/SUN"),
            badge: "F11".into(),
            badge_col: TELETEXT_YELLOW,
        },
    ];

    let inner_w = area.width.saturating_sub(1); // sağ dikey ayırıcı
    let mut lines: Vec<Line> = Vec::new();
    let mut row_y = area.y;
    let max_y = area.y + area.height;

    for row in rows {
        if row_y >= max_y {
            break;
        }
        match row {
            RailRow::Group(name) => {
                if compact {
                    lines.push(Line::from(Span::styled(
                        "────",
                        Style::default().fg(BORDER_DIM),
                    )));
                } else {
                    lines.push(Line::from(Span::styled(
                        format!(" ─ {} ", name),
                        Style::default().fg(FG_MUTED).add_modifier(Modifier::BOLD),
                    )));
                }
                row_y += 1;
            }
            RailRow::Item {
                view,
                icon,
                label,
                badge,
                badge_col,
            } => {
                let is_active = state.active_view == view;
                let (fg, bg) = if is_active {
                    (TELETEXT_BLACK, TELETEXT_CYAN)
                } else {
                    (FG_PRIMARY, BG_PANEL)
                };
                if compact {
                    lines.push(Line::from(Span::styled(
                        format!(" {}  ", icon),
                        Style::default()
                            .fg(if is_active { TELETEXT_BLACK } else { badge_col })
                            .bg(bg)
                            .add_modifier(Modifier::BOLD),
                    )));
                } else {
                    let prefix = if is_active { "▸" } else { " " };
                    let b_str = badge.chars().take(4).collect::<String>();
                    let b_len = b_str.chars().count();
                    let left_str = format!("{}{} {}", prefix, icon, label);
                    let left_len = left_str.chars().count();
                    let pad = (inner_w as usize).saturating_sub(left_len + b_len + 1);
                    lines.push(Line::from(vec![
                        Span::styled(
                            left_str,
                            Style::default()
                                .fg(fg)
                                .bg(bg)
                                .add_modifier(if is_active { Modifier::BOLD } else { Modifier::empty() }),
                        ),
                        Span::styled(" ".repeat(pad), Style::default().bg(bg)),
                        Span::styled(
                            format!("{} ", b_str),
                            Style::default()
                                .fg(if is_active { TELETEXT_BLACK } else { badge_col })
                                .bg(bg)
                                .add_modifier(Modifier::BOLD),
                        ),
                    ]));
                }
                state.hit_tester.register(
                    Rect {
                        x: area.x,
                        y: row_y,
                        width: inner_w,
                        height: 1,
                    },
                    HitTarget::TaskbarViewTab(view),
                );
                row_y += 1;
            }
        }
    }

    let rail = Paragraph::new(lines).block(
        Block::default()
            .borders(Borders::RIGHT)
            .border_style(Style::default().fg(BORDER_DIM))
            .style(Style::default().bg(BG_PANEL)),
    );
    frame.render_widget(rail, area);
}
