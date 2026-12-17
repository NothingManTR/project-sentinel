//! SENTINEL v2: Canlı Sensör Yönetim Merkezi & Otonom Karar Motoru (`ActiveView::SystemOps` — `F12`)
//! Tüm 35+ veri kaynağının canlı durumunu, Braille/blok gecikme sparkline'ını, devre kesici (Circuit Breaker)
//! durumunu, SQLite Vault istatistiklerini ve aktif AIP Playbook/PoL kurallarını yönetir.

use crate::design::{card_block, latency_sparkline, pill};
use argus_core::mouse::HitTarget;
use argus_core::state::AppState;
use argus_core::theme::*;
use argus_core::types::FeedStatus;
use chrono::Utc;
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Cell, Clear, Paragraph, Row, Table},
    Frame,
};

pub fn render_system_ops_view(frame: &mut Frame, area: Rect, state: &mut AppState) {
    if area.width < 28 || area.height < 10 {
        return;
    }
    frame.render_widget(Clear, area);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // Üst kontrol çubuğu + Vault özeti
            Constraint::Min(10),   // Canlı Sensör & Supervisor Tablosu
            Constraint::Length(8), // Alt: Aktif Playbooks + Pattern-of-Life (PoL) Özeti
        ])
        .split(area);

    // 1. Üst Kontrol & Vault Özeti
    let (ok_f, tot_f) = state.feed_health_counts();
    let paused_cnt = state.paused_feeds.len();
    let open_cb = state
        .feed_health
        .values()
        .filter(|f| f.circuit_open_until.is_some_and(|u| u > Utc::now()))
        .count();

    use argus_core::i18n::t;
    let pause_lbl = t(" [Space: Duraklat/Baslat] ", " [Space: Pause/Resume] ");
    let ref_lbl = t(" [R: Seciliyi Yenile] ", " [R: Refresh Selected] ");
    let all_lbl = t(" [A: Tumunu Yenile] ", " [A: Refresh All] ");
    let mut bx = chunks[0].x + 1;
    let by = chunks[0].y + 1;
    let right = chunks[0].x + chunks[0].width.saturating_sub(1);
    for (lbl, tgt) in [
        (pause_lbl, HitTarget::SystemOpsTogglePause),
        (ref_lbl, HitTarget::SystemOpsRefreshFeed),
        (all_lbl, HitTarget::SystemOpsRefreshAll),
    ] {
        let w = lbl.chars().count() as u16;
        if bx < right {
            state.hit_tester.register(
                Rect { x: bx, y: by, width: w.min(right - bx), height: 1 },
                tgt,
            );
        }
        bx = bx.saturating_add(w + 1);
    }

    let hdr = Paragraph::new(Line::from(vec![
        pill(pause_lbl, TELETEXT_BLACK, TELETEXT_CYAN),
        Span::raw(" "),
        pill(ref_lbl, TELETEXT_BLACK, TELETEXT_GREEN),
        Span::raw(" "),
        pill(all_lbl, TELETEXT_BLACK, TELETEXT_YELLOW),
        Span::styled(
            format!(
                "  {}:{}/{} │ {}:{} │ {}:{} │ VAULT: {}",
                t("AKTIF", "ACTIVE"),
                ok_f,
                tot_f,
                t("DURAK", "PAUSED"),
                paused_cnt,
                t("DEVRE-ACIK", "CB-OPEN"),
                open_cb,
                state.vault_stats_summary
            ),
            Style::default().fg(FG_PRIMARY),
        ),
    ]))
    .block(card_block(
        t(
            "◆ SENSOR SUPERVISOR & SQLITE VAULT KONTROL MERKEZI",
            "◆ SENSOR SUPERVISOR & SQLITE VAULT OPS CENTER",
        ),
        true,
    ));
    frame.render_widget(hdr, chunks[0]);

    // 2. Canlı Sensör Tablosu (Gecikme Sparkline + Devre Kesici + Hata Detayı)
    let feeds: Vec<_> = state.feed_health.values().cloned().collect();
    let total = feeds.len();
    if total > 0 && state.system_ops_scroll >= total {
        state.system_ops_scroll = total - 1;
    }
    let vis_rows = (chunks[1].height.saturating_sub(3) as usize).max(1);
    let offset = if state.system_ops_scroll >= vis_rows {
        state.system_ops_scroll + 1 - vis_rows
    } else {
        0
    };

    let header = Row::new(
        [
            t("KAYNAK ADI", "FEED SOURCE"),
            t("DURUM", "STATUS"),
            t("GECIKME TRENDI", "LATENCY TREND"),
            "MS",
            t("KAYIT", "RECORDS"),
            t("HATA", "ERR"),
            t("SON MESAJ / DEVRE KESICI", "LAST STATUS / CIRCUIT BREAKER"),
        ]
        .into_iter()
        .map(|h| Cell::from(h).style(Style::default().fg(TELETEXT_YELLOW).add_modifier(Modifier::BOLD))),
    )
    .style(Style::default().bg(BG_SURFACE));

    let now = Utc::now();
    let mut rows = Vec::new();
    let mut hits: Vec<(u16, usize)> = Vec::new();
    for (vis_i, (orig_i, fh)) in feeds.iter().enumerate().skip(offset).take(vis_rows).enumerate() {
        let is_sel = orig_i == state.system_ops_scroll;
        let is_paused = state.paused_feeds.contains(&fh.name);
        let cb_rem = fh
            .circuit_open_until
            .and_then(|u| (u > now).then(|| (u - now).num_seconds()));

        let (st_txt, st_col) = if is_paused {
            (t("DURAKLAT", "PAUSED").to_string(), TELETEXT_YELLOW)
        } else if let Some(secs) = cb_rem {
            (format!("{} {}s", t("DEVRE", "OPEN"), secs), TELETEXT_RED)
        } else {
            match fh.status {
                FeedStatus::Ok => (t("AKTIF", "ACTIVE").to_string(), TELETEXT_GREEN),
                FeedStatus::Degraded => (t("YAVAS", "SLOW").to_string(), TELETEXT_YELLOW),
                FeedStatus::Error => (t("HATA", "ERROR").to_string(), TELETEXT_RED),
                FeedStatus::NoKey => (t("ANAHTAR-YOK", "NO-KEY").to_string(), FG_MUTED),
            }
        };

        let spark = latency_sparkline(&fh.latency_history, 12);
        let msg = fh
            .last_error
            .clone()
            .unwrap_or_else(|| {
                fh.last_ok
                    .map(|ts| format!("{} {} UTC", t("Son OK:", "Last OK:"), ts.format("%H:%M:%S")))
                    .unwrap_or_else(|| t("Bekleniyor", "Pending").to_string())
            });
        let bg = if is_sel { BG_HIGHLIGHT } else { BG_PANEL };
        let marker = if is_sel { "▸ " } else { "  " };

        rows.push(
            Row::new(vec![
                Cell::from(format!("{}{}", marker, fh.name)).style(
                    Style::default()
                        .fg(if is_sel { TELETEXT_YELLOW } else { FG_PRIMARY })
                        .add_modifier(if is_sel { Modifier::BOLD } else { Modifier::empty() }),
                ),
                Cell::from(st_txt).style(Style::default().fg(st_col).add_modifier(Modifier::BOLD)),
                Cell::from(spark).style(Style::default().fg(TELETEXT_CYAN)),
                Cell::from(format!("{:>5}", fh.latency_ms)).style(Style::default().fg(FG_SECONDARY)),
                Cell::from(format!("{:>6}", fh.record_count)).style(Style::default().fg(TELETEXT_GREEN)),
                Cell::from(format!("{:>2}", fh.fail_streak))
                    .style(Style::default().fg(if fh.fail_streak > 0 { TELETEXT_RED } else { FG_MUTED })),
                Cell::from(msg.chars().take(48).collect::<String>()).style(Style::default().fg(FG_SECONDARY)),
            ])
            .style(Style::default().bg(bg)),
        );
        hits.push((chunks[1].y + 2 + vis_i as u16, orig_i));
    }
    for (ry, orig_i) in hits {
        state.hit_tester.register(
            Rect { x: chunks[1].x + 1, y: ry, width: chunks[1].width.saturating_sub(2), height: 1 },
            HitTarget::SystemOpsFeedRow(orig_i),
        );
    }

    let widths = [
        Constraint::Length(22),
        Constraint::Length(12),
        Constraint::Length(14),
        Constraint::Length(6),
        Constraint::Length(7),
        Constraint::Length(5),
        Constraint::Min(18),
    ];
    let table = Table::new(rows, widths).header(header).block(card_block(
        format!(
            "{} ({}) │ {}",
            t("CANLI VERI AKISLARI", "LIVE DATA FEEDS"),
            total,
            t("Oklar: Sec │ Space: Duraklat │ R: Yenile", "Arrows: Select │ Space: Pause │ R: Refresh")
        ),
        true,
    ));
    frame.render_widget(table, chunks[1]);

    // 3. Alt Split: Sol = Aktif AIP Playbook Kuralları, Sağ = Pattern-of-Life (PoL)
    let bot = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(chunks[2]);

    let pb_lines: Vec<Line> = if state.playbooks.is_empty() {
        vec![Line::from(Span::styled(
            t(
                "Tanimli Playbook kurali yok (~/.config/argus-osint/playbooks.toml)",
                "No Playbook rules defined (~/.config/argus-osint/playbooks.toml)",
            ),
            Style::default().fg(FG_MUTED),
        ))]
    } else {
        state
            .playbooks
            .iter()
            .take(5)
            .map(|r| {
                Line::from(vec![
                    Span::styled(
                        if r.enabled { "[ON] " } else { "[OFF]" },
                        Style::default()
                            .fg(if r.enabled { TELETEXT_GREEN } else { FG_MUTED })
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(r.name.clone(), Style::default().fg(FG_PRIMARY)),
                    Span::styled(
                        format!(" ({} -> {})", r.domain, r.actions.join("+")),
                        Style::default().fg(TELETEXT_CYAN),
                    ),
                ])
            })
            .collect()
    };
    frame.render_widget(
        Paragraph::new(pb_lines).block(card_block(
            format!(
                "{} ({})",
                t("AIP OTONOM PLAYBOOK KURALLARI", "AIP AUTONOMOUS PLAYBOOK RULES"),
                state.playbooks.len()
            ),
            false,
        )),
        bot[0],
    );

    let mut pol_lines = Vec::new();
    pol_lines.push(Line::from(Span::styled(
        format!(
            "BOT: {} │ CONV: {} │ THM-CLUSTERS: {} │ OFAC-CRYPTO: {}",
            state.ops_bot_status,
            state.convergence_cards.len(),
            state.thermal_clusters.len(),
            state.ofac_crypto_count
        ),
        Style::default().fg(TELETEXT_CYAN).add_modifier(Modifier::BOLD),
    )));
    for ta in state.pol_state.active_temporal_anomalies.iter().take(2) {
        pol_lines.push(Line::from(Span::styled(
            format!("▲ [{}] {}", ta.severity.as_str(), ta.message),
            Style::default().fg(TELETEXT_RED).add_modifier(Modifier::BOLD),
        )));
    }
    for (code, name, cnt, mean, z) in state.pol_state.active_surges.iter().take(2) {
        pol_lines.push(Line::from(Span::styled(
            format!(
                "▲ SURGE [{}] {}: {} {} (norm {:.1}, Z={:.1})",
                code,
                name,
                cnt,
                t("ucak", "aircraft"),
                mean,
                z
            ),
            Style::default().fg(TELETEXT_RED).add_modifier(Modifier::BOLD),
        )));
    }
    for cp in state.pol_state.active_cotravelers.iter().take(2) {
        pol_lines.push(Line::from(Span::styled(
            format!(
                "▸ {}: {} <-> {} ({:.1}km | {}x)",
                t("KONVOY", "CONVOY"),
                cp.callsign_a,
                cp.callsign_b,
                cp.dist_km,
                cp.streak
            ),
            Style::default().fg(TELETEXT_YELLOW),
        )));
    }
    if pol_lines.len() == 1 {
        pol_lines.push(Line::from(Span::styled(
            format!(
                "{}: {} │ {}: {}",
                t("Saatlik us profili", "Hourly base baselines"),
                state.pol_state.base_hourly.len(),
                t("6-Akis profili", "6-Stream baselines"),
                state.pol_state.stream_baselines.len()
            ),
            Style::default().fg(FG_MUTED),
        )));
    }
    frame.render_widget(
        Paragraph::new(pol_lines).block(card_block(
            "SENTINEL v3 // PoL, 6-STREAM Z-SCORE & OPS BRIDGE",
            false,
        )),
        bot[1],
    );
}
