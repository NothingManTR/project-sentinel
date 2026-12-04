use crate::photo_ui::PhotoRenderCtx;
use crate::views::{
    air_tracks::render_air_tracks_view, calculator::render_calculator_view,
    cockpit::render_cockpit_view, cyberint::render_cyberint_view, dashboard::render_dashboard_view,
    geoint::render_geoint_view, graph::render_graph_view, masint::render_masint_view,
    notepad::render_notepad_view, osint::render_osint_view, satint::render_satint_view,
    sea_tracks::render_sea_tracks_view, sigint::render_sigint_view,
    system_ops::render_system_ops_view, workbench::render_workbench_view,
};
use crate::widgets::{
    command_palette::render_command_palette,
    dialog::render_dialog,
    nav_rail::{render_nav_rail, resolved_rail_width},
};
use argus_core::mouse::HitTarget;
use argus_core::state::AppState;
use argus_core::theme::*;
use argus_core::types::ActiveView;
use chrono::Utc;
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph},
    Frame,
};

pub fn render_main_ui(frame: &mut Frame, state: &mut AppState, photo_ctx: &mut PhotoRenderCtx) {
    let screen = frame.area();
    state.hit_tester.clear();
    state.pending_photo_slot = None;

    let bg = Block::default().style(Style::default().bg(BG_PRIMARY));
    frame.render_widget(bg, screen);

    if screen.height < 8 || screen.width < 30 {
        return;
    }

    let layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2),
            Constraint::Min(6),
            Constraint::Length(1),
        ])
        .split(screen);

    render_header_deck(frame, layout[0], state);

    let rail_w = resolved_rail_width(screen.width, state.nav_rail_mode);
    let content_area = if rail_w > 0 {
        let body = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Length(rail_w), Constraint::Min(20)])
            .split(layout[1]);
        render_nav_rail(frame, body[0], state);
        body[1]
    } else {
        layout[1]
    };

    match state.active_view {
        ActiveView::Dashboard => render_dashboard_view(frame, content_area, state),
        ActiveView::Geoint => render_geoint_view(frame, content_area, state),
        ActiveView::AirTracks => render_air_tracks_view(frame, content_area, state),
        ActiveView::SeaTracks => render_sea_tracks_view(frame, content_area, state),
        ActiveView::Sigint => render_sigint_view(frame, content_area, state),
        ActiveView::Osint => render_osint_view(frame, content_area, state),
        ActiveView::Cyberint => render_cyberint_view(frame, content_area, state),
        ActiveView::Satint => render_satint_view(frame, content_area, state),
        ActiveView::Masint => render_masint_view(frame, content_area, state),
        ActiveView::Notepad => render_notepad_view(frame, content_area, state),
        ActiveView::Calculator => render_calculator_view(frame, content_area, state),
        ActiveView::Cockpit => render_cockpit_view(frame, content_area, state),
        ActiveView::Graph => render_graph_view(frame, content_area, state),
        ActiveView::Workbench => render_workbench_view(frame, content_area, state),
        ActiveView::SystemOps => render_system_ops_view(frame, content_area, state),
    }

    render_footer_strip(frame, layout[2], state);

    render_flash_toast(frame, screen, state);

    if state.is_dialog_open {
        render_dialog(frame, screen, state);
    }

    if state.command_palette.is_open {
        render_command_palette(frame, screen, state);
    }

    if state.analyst_bar_active {
        render_analyst_bar(frame, screen, state);
    }

    if state.vault_search_active {
        render_vault_search_modal(frame, screen, state);
    }

    // Faz 1: Tum TUI tamponuna aktif sensor optigini (NVG/FLIR/CRT/Noir/Omarchy) uygula (< 0.05 ms)
    argus_core::theme::apply_optics_to_buffer(frame.buffer_mut(), state.sensor_optics);

    photo_ctx.render_active_slot(frame, state);
}

fn format_compact_count(n: usize) -> String {
    if n >= 1000 {
        format!("{:.1}k", (n as f64) / 1000.0)
    } else {
        n.to_string()
    }
}

fn defcon_style(level_opt: Option<u8>) -> (String, Color) {
    match level_opt {
        Some(1) => (" DEFCON 1 ".to_string(), Color::Rgb(175, 42, 42)),
        Some(2) => (" DEFCON 2 ".to_string(), Color::Rgb(165, 72, 42)),
        Some(3) => (" DEFCON 3 ".to_string(), Color::Rgb(158, 122, 44)),
        Some(4) => (" DEFCON 4 ".to_string(), Color::Rgb(48, 86, 128)),
        Some(5) => (" DEFCON 5 ".to_string(), Color::Rgb(40, 92, 64)),
        _ => (" DEFCON:-- ".to_string(), BG_HIGHLIGHT),
    }
}

fn render_header_deck(frame: &mut Frame, area: Rect, state: &mut AppState) {
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Length(1)])
        .split(area);

    // =========================================================================
    // SATIR 0: [≡] + ◆ SENTINEL v2 + DEFCON + Canli Split-Flap HUD + CII#1 + API + Saat
    // =========================================================================
    let nav_lbl = " [≡] ";
    let brand_lbl = " ◆ SENTINEL v2 ";
    let (defcon_lbl, defcon_bg) = defcon_style(state.defcon_status.as_ref().map(|d| d.overall_level));
    let nav_w = nav_lbl.chars().count() as u16;
    let brand_w = brand_lbl.chars().count() as u16;
    let defcon_w = defcon_lbl.chars().count() as u16;

    let mut r0 = vec![
        Span::styled(
            nav_lbl,
            Style::default()
                .fg(TELETEXT_CYAN)
                .bg(BG_HIGHLIGHT)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            brand_lbl,
            Style::default()
                .fg(TELETEXT_BLACK)
                .bg(TELETEXT_CYAN)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            defcon_lbl,
            Style::default()
                .fg(FG_PRIMARY)
                .bg(defcon_bg)
                .add_modifier(Modifier::BOLD),
        ),
    ];

    state.hit_tester.register(
        Rect { x: rows[0].x, y: rows[0].y, width: nav_w, height: 1 },
        HitTarget::ToggleNavRail,
    );
    state.hit_tester.register(
        Rect { x: rows[0].x + nav_w + brand_w, y: rows[0].y, width: defcon_w, height: 1 },
        HitTarget::DefconBadge,
    );

    let (ok_feeds, tot_feeds) = state.feed_health_counts();
    let api_lbl = format!(" ● API:{}/{} ", ok_feeds, tot_feeds);
    let api_col = if tot_feeds == 0 {
        FG_MUTED
    } else if ok_feeds == tot_feeds {
        TELETEXT_GREEN
    } else if ok_feeds * 2 >= tot_feeds {
        TELETEXT_YELLOW
    } else {
        TELETEXT_RED
    };

    let cii_lbl = state
        .cii_rankings
        .first()
        .map(|c| format!(" CII#1:{}:{} ", c.iso2, c.score))
        .unwrap_or_default();
    let sdr_lbl = if state.is_radio_playing {
        format!(" [SDR:{:.0}k {:.0}dB] ", state.current_frequency_khz, state.sdr_rssi_dbm)
    } else {
        String::new()
    };
    let lang_lbl = format!(" [{}] ", state.ui_lang.code());
    let clk_lbl = format!(" {}Z ", Utc::now().format("%H:%M:%S"));

    let right_len = (cii_lbl.chars().count()
        + sdr_lbl.chars().count()
        + api_lbl.chars().count()
        + lang_lbl.chars().count()
        + clk_lbl.chars().count()) as u16;

    // Canli Split-Flap HUD veya Kompakt Telemetri
    let (region, hud_raw) = argus_core::analyst::build_view_hud_summary(state);
    if region != state.hud_last_region {
        state.hud_last_region = region;
        state.hud_flap_frame = 6;
    }
    let hud_txt = argus_core::analyst::split_flap_text(&hud_raw, state.hud_flap_frame);
    let mil_air = state.air_targets.iter().filter(|t| t.is_military).count();
    let mil_sea = state.sea_targets.iter().filter(|t| t.is_military).count();
    let mid_str = format!(
        " {} │ AIR:{}({}M) SEA:{}({}W) SAT:{} ALR:{} ",
        hud_txt,
        format_compact_count(state.air_targets.len()),
        mil_air,
        state.sea_targets.len(),
        mil_sea,
        state.satellites.len(),
        state.alerts.len(),
    );

    let left_base = nav_w + brand_w + defcon_w;
    let max_mid = area.width.saturating_sub(left_base + right_len + 1) as usize;
    let clipped_mid: String = mid_str.chars().take(max_mid).collect();
    r0.push(Span::styled(clipped_mid.clone(), Style::default().fg(FG_PRIMARY)));

    let left_used = left_base + clipped_mid.chars().count() as u16;
    let pad = area.width.saturating_sub(left_used + right_len) as usize;
    r0.push(Span::raw(" ".repeat(pad)));

    let row0_right = area.x.saturating_add(area.width);
    let mut rx = area.x.saturating_add(left_used).saturating_add(pad as u16);

    if !cii_lbl.is_empty() {
        let cw = cii_lbl.chars().count() as u16;
        r0.push(Span::styled(
            cii_lbl,
            Style::default().fg(TELETEXT_YELLOW).bg(BG_PANEL).add_modifier(Modifier::BOLD),
        ));
        if rx < row0_right {
            state.hit_tester.register(
                Rect { x: rx, y: rows[0].y, width: cw.min(row0_right - rx), height: 1 },
                HitTarget::OsintCiiCountry(0),
            );
        }
        rx = rx.saturating_add(cw);
    }

    if !sdr_lbl.is_empty() {
        let sw = sdr_lbl.chars().count() as u16;
        r0.push(Span::styled(
            sdr_lbl,
            Style::default()
                .fg(TELETEXT_BLACK)
                .bg(TELETEXT_GREEN)
                .add_modifier(Modifier::BOLD),
        ));
        if rx < row0_right {
            state.hit_tester.register(
                Rect { x: rx, y: rows[0].y, width: sw.min(row0_right - rx), height: 1 },
                HitTarget::ToggleRadioAudio,
            );
        }
        rx = rx.saturating_add(sw);
    }

    let api_w = api_lbl.chars().count() as u16;
    r0.push(Span::styled(
        api_lbl,
        Style::default().fg(api_col).bg(BG_PRIMARY).add_modifier(Modifier::BOLD),
    ));
    if rx < row0_right {
        state.hit_tester.register(
            Rect { x: rx, y: rows[0].y, width: api_w.min(row0_right - rx), height: 1 },
            HitTarget::TaskbarViewTab(ActiveView::SystemOps),
        );
    }
    rx = rx.saturating_add(api_w);

    let lang_w = lang_lbl.chars().count() as u16;
    r0.push(Span::styled(
        lang_lbl,
        Style::default()
            .fg(TELETEXT_CYAN)
            .bg(BG_HIGHLIGHT)
            .add_modifier(Modifier::BOLD),
    ));
    if rx < row0_right {
        state.hit_tester.register(
            Rect { x: rx, y: rows[0].y, width: lang_w.min(row0_right - rx), height: 1 },
            HitTarget::ToggleLanguage,
        );
    }
    rx = rx.saturating_add(lang_w);

    let clk_w = clk_lbl.chars().count() as u16;
    r0.push(Span::styled(
        clk_lbl,
        Style::default().fg(TELETEXT_YELLOW).bg(BG_SURFACE).add_modifier(Modifier::BOLD),
    ));
    if rx < row0_right {
        state.hit_tester.register(
            Rect { x: rx, y: rows[0].y, width: clk_w.min(row0_right - rx), height: 1 },
            HitTarget::TrayClock,
        );
    }

    frame.render_widget(
        Paragraph::new(Line::from(r0)).style(Style::default().bg(BG_SURFACE)),
        rows[0],
    );

    // =========================================================================
    // SATIR 1: Baglamsal Komut & Arac Cubugu + Sagda [Vault] & [/ Filtre]
    // =========================================================================
    use argus_core::i18n::t;
    let has_query = !state.search_query.is_empty();
    let search_str = if state.is_search_active {
        format!(" [/ {}: {}_ ] ", t("ARA", "FIND"), state.search_query)
    } else if has_query {
        format!(" [{}: {}] ", t("FILTRE", "FILTER"), state.search_query)
    } else {
        t(" [/ Filtre] ", " [/ Filter] ").to_string()
    };
    let clear_lbl = "[x]";
    let clear_w: u16 = if has_query { clear_lbl.chars().count() as u16 } else { 0 };
    let sw = search_str.chars().count().min(u16::MAX as usize) as u16;

    let vault_lbl = " [Vault FTS5] ";
    let vw = vault_lbl.chars().count() as u16;
    let total_right_w = vw.saturating_add(1).saturating_add(sw).saturating_add(clear_w);
    let row1_right = rows[1].x.saturating_add(rows[1].width);
    let ctx_budget = row1_right.saturating_sub(total_right_w.saturating_add(1));

    let mut r1 = vec![Span::raw(" ")];
    let mut cx = rows[1].x + 1;

    let push_btn = |r1: &mut Vec<Span>,
                    cx: &mut u16,
                    state: &mut AppState,
                    lbl: String,
                    fg: Color,
                    bg: Color,
                    tgt: HitTarget| {
        let lw = lbl.chars().count() as u16;
        if cx.saturating_add(lw) <= ctx_budget {
            r1.push(Span::styled(
                lbl,
                Style::default().fg(fg).bg(bg).add_modifier(Modifier::BOLD),
            ));
            r1.push(Span::raw(" "));
            state.hit_tester.register(
                Rect { x: *cx, y: rows[1].y, width: lw, height: 1 },
                tgt,
            );
            *cx = cx.saturating_add(lw + 1);
        }
    };

    match state.active_view {
        ActiveView::Dashboard | ActiveView::Geoint => {
            push_btn(
                &mut r1,
                &mut cx,
                state,
                format!("[{}]", state.dashboard_layout.label()),
                TELETEXT_CYAN,
                BG_HIGHLIGHT,
                HitTarget::CycleDashboardLayout,
            );
            push_btn(
                &mut r1,
                &mut cx,
                state,
                format!("[T:{}]", state.sensor_optics.short_tag()),
                if state.sensor_optics != argus_core::theme::SensorOptics::Graphite {
                    TELETEXT_YELLOW
                } else {
                    FG_SECONDARY
                },
                BG_SURFACE,
                HitTarget::CycleSensorOptics,
            );
            let nb_lbl = match state.nearby_radius_km {
                Some(r) => format!("[Y:{:.0}km]", r),
                None => t("[Y:Yakin]", "[Y:Near]").into(),
            };
            push_btn(
                &mut r1,
                &mut cx,
                state,
                nb_lbl,
                if state.nearby_radius_km.is_some() { TELETEXT_GREEN } else { FG_MUTED },
                BG_SURFACE,
                HitTarget::CycleNearbyRadius,
            );
            push_btn(
                &mut r1,
                &mut cx,
                state,
                if state.whiteboard.active {
                    t("[X:CIZIM]", "[X:DRAW]").into()
                } else {
                    t("[X:Ciz]", "[X:Draw]").into()
                },
                if state.whiteboard.active { TELETEXT_RED } else { FG_MUTED },
                BG_SURFACE,
                HitTarget::ToggleDrawMode,
            );
            push_btn(
                &mut r1,
                &mut cx,
                state,
                t("[:Sorgu]", "[:Query]").into(),
                TELETEXT_YELLOW,
                BG_SURFACE,
                HitTarget::AnalystBarOpen,
            );
            let ev_cnt = state
                .ach_cases
                .get(state.active_ach_case_idx)
                .map(|c| c.evidence.len())
                .unwrap_or(0);
            push_btn(
                &mut r1,
                &mut cx,
                state,
                format!("[{}({})]", t("Vaka", "Case"), ev_cnt),
                TELETEXT_GREEN,
                BG_SURFACE,
                HitTarget::TaskbarViewTab(ActiveView::Workbench),
            );
            push_btn(
                &mut r1,
                &mut cx,
                state,
                if state.ai_analysis_running { "[AI:..]".into() } else { "[AI]".into() },
                TELETEXT_BLACK,
                if state.ai_analysis_running { TELETEXT_RED } else { TELETEXT_YELLOW },
                HitTarget::TriggerAiAnalysis,
            );
            push_btn(
                &mut r1,
                &mut cx,
                state,
                "[Web]".into(),
                TELETEXT_CYAN,
                BG_SURFACE,
                HitTarget::OpenWebMap,
            );
            push_btn(
                &mut r1,
                &mut cx,
                state,
                if state.audio_muted {
                    t("[Sus]", "[Mute]").into()
                } else {
                    t("[Ses]", "[Snd]").into()
                },
                if state.audio_muted { TELETEXT_RED } else { TELETEXT_GREEN },
                BG_SURFACE,
                HitTarget::TrayAudio,
            );
            let regions = [
                ("[TR]", 0),
                ("[IST]", 1),
                (t("[D.Akd]", "[E.Med]"), 2),
                ("[CENT]", 5),
                (t("[Dunya]", "[World]"), 4),
            ];
            for (lbl, idx) in regions {
                push_btn(
                    &mut r1,
                    &mut cx,
                    state,
                    lbl.into(),
                    TELETEXT_CYAN,
                    BG_PANEL,
                    HitTarget::RegionPreset(idx),
                );
            }
            push_btn(
                &mut r1,
                &mut cx,
                state,
                format!("[P:{}]", state.map_icon_pack.short_tag()),
                FG_SECONDARY,
                BG_PANEL,
                HitTarget::ToggleMapAircraftShapes,
            );
            push_btn(
                &mut r1,
                &mut cx,
                state,
                t("[V:Stil]", "[V:Style]").into(),
                TELETEXT_CYAN,
                BG_PANEL,
                HitTarget::MapStyleToggle,
            );
            let dvr_mins = state.dvr.replay_offset_mins;
            push_btn(
                &mut r1,
                &mut cx,
                state,
                if dvr_mins > 0 { format!("[DVR:-{}m]", dvr_mins) } else { "[DVR]".into() },
                if dvr_mins > 0 { TELETEXT_BLACK } else { TELETEXT_CYAN },
                if dvr_mins > 0 { TELETEXT_YELLOW } else { BG_PANEL },
                if dvr_mins > 0 { HitTarget::DvrStep(0) } else { HitTarget::DvrStep(-5) },
            );
        }
        ActiveView::AirTracks => {
            let filters = [
                (t("[1:Kuresel]", "[1:Global]"), 0),
                ("[2:CENTCOM]", 1),
                ("[3:CENT-Mil]", 2),
                (t("[4:Krs-Mil]", "[4:Glb-Mil]"), 3),
                ("[5:TR/EU]", 4),
                (t("[6:Acil 7x00]", "[6:Emerg 7x00]"), 5),
            ];
            for (lbl, fid) in filters {
                let active = state.air_filter == fid;
                push_btn(
                    &mut r1,
                    &mut cx,
                    state,
                    lbl.into(),
                    if active { TELETEXT_BLACK } else { FG_PRIMARY },
                    if active { TELETEXT_YELLOW } else { BG_SURFACE },
                    HitTarget::AirFilter(fid),
                );
            }
        }
        ActiveView::SeaTracks => {
            let filters = [
                (t("[1:Tum Filo]", "[1:All Fleet]"), 0),
                (t("[2:Harp]", "[2:Naval]"), 1),
                (t("[3:SahilGuv]", "[3:CoastGrd]"), 2),
                (t("[4:Ticari]", "[4:Merchant]"), 3),
            ];
            for (lbl, fid) in filters {
                let active = state.sea_filter == fid;
                push_btn(
                    &mut r1,
                    &mut cx,
                    state,
                    lbl.into(),
                    if active { TELETEXT_BLACK } else { FG_PRIMARY },
                    if active { TELETEXT_GREEN } else { BG_SURFACE },
                    HitTarget::SeaFilter(fid),
                );
            }
        }
        _ => {
            let summary = format!(
                "{} │ {}:{:.2}N,{:.2}E │ {}:{} │ {}",
                state.active_view.title(),
                t("IST", "STN"),
                state.station_lat,
                state.station_lon,
                t("KASA", "VAULT"),
                state.vault_stats_summary,
                state.live_status,
            );
            let avail = ctx_budget.saturating_sub(cx) as usize;
            let clipped: String = summary.chars().take(avail).collect();
            let cw = clipped.chars().count() as u16;
            r1.push(Span::styled(clipped, Style::default().fg(FG_SECONDARY)));
            cx = cx.saturating_add(cw);
        }
    }

    if row1_right >= cx.saturating_add(total_right_w) {
        let fill = row1_right.saturating_sub(cx).saturating_sub(total_right_w) as usize;
        if fill > 0 {
            r1.push(Span::raw(" ".repeat(fill)));
        }
        let vx = cx.saturating_add(fill as u16);
        r1.push(Span::styled(
            vault_lbl,
            Style::default()
                .fg(TELETEXT_BLACK)
                .bg(TELETEXT_GREEN)
                .add_modifier(Modifier::BOLD),
        ));
        state.hit_tester.register(
            Rect { x: vx, y: rows[1].y, width: vw, height: 1 },
            HitTarget::VaultSearchOpen,
        );
        r1.push(Span::raw(" "));
        let sx = vx.saturating_add(vw + 1);
        r1.push(Span::styled(
            search_str,
            Style::default()
                .fg(if state.is_search_active || has_query {
                    TELETEXT_YELLOW
                } else {
                    TELETEXT_CYAN
                })
                .bg(BG_HIGHLIGHT)
                .add_modifier(Modifier::BOLD),
        ));
        state.hit_tester.register(
            Rect { x: sx, y: rows[1].y, width: sw, height: 1 },
            HitTarget::SearchToggle,
        );
        if has_query {
            r1.push(Span::styled(
                clear_lbl,
                Style::default()
                    .fg(TELETEXT_RED)
                    .bg(BG_SURFACE)
                    .add_modifier(Modifier::BOLD),
            ));
            state.hit_tester.register(
                Rect { x: sx.saturating_add(sw), y: rows[1].y, width: clear_w, height: 1 },
                HitTarget::SearchClear,
            );
        }
    }

    frame.render_widget(
        Paragraph::new(Line::from(r1)).style(Style::default().bg(BG_PANEL)),
        rows[1],
    );
}

fn render_footer_strip(frame: &mut Frame, area: Rect, state: &mut AppState) {
    use argus_core::i18n::t;
    let ctx_hints = match state.active_view {
        ActiveView::Dashboard => t(
            " [Alt+L] Duzen │ [Alt+G] EN/TR │ [L] Graf │ [T] Optik │ [:] Sorgu │ [Ctrl+W] Vaka │ [Ctrl+G] Vault │ [Ctrl+N] Ray ",
            " [Alt+L] Layout │ [Alt+G] EN/TR │ [L] Graph │ [T] Optics │ [:] Query │ [Ctrl+W] Case │ [Ctrl+G] Vault │ [Ctrl+N] Rail ",
        ),
        ActiveView::Geoint => t(
            " [WASD/Ok] Gez │ [L] Graf │ [T] Optik │ [:] Sorgu │ [Y] Nearby │ [K] Kokpit │ [X] Ciz │ [P] Simge ",
            " [WASD/Arrows] Pan │ [L] Graph │ [T] Optics │ [:] Query │ [Y] Nearby │ [K] Cockpit │ [X] Draw │ [P] Icons ",
        ),
        ActiveView::AirTracks => t(
            " [1-6] AOR Filtre │ [Ok/PgUpDn] Sec │ [Enter/O] Foto & Rota Dosya │ [F] Takip │ [B] Izle │ [/] Ara ",
            " [1-6] AOR Filter │ [Up/Dn] Select │ [Enter/O] Photo & Route Dossier │ [F] Follow │ [B] Watch │ [/] Filter ",
        ),
        ActiveView::SeaTracks => t(
            " [1-4] Gemi Filtre │ [Ok/PgUpDn] Sec │ [Enter] Gemi Dosyasi │ [F] Takip │ [B] Izle │ [/] Ara ",
            " [1-4] Fleet Filter │ [Up/Dn] Select │ [Enter] Vessel Dossier │ [F] Follow │ [B] Watch │ [/] Filter ",
        ),
        ActiveView::Sigint => t(
            " [S] Ses │ [F] Frekans │ [U] Mod │ [L] Kilit │ [V] WAV │ [T] Tarama │ [X] VOX │ [C] CW │ [N] Sonraki ",
            " [S] Audio │ [F] Freq │ [U] Mode │ [L] Lock │ [V] WAV │ [T] Scan │ [X] VOX │ [C] CW │ [N] Next RX ",
        ),
        ActiveView::Osint => t(
            " [0-4] Haber Filtre │ [5] GDELT Catisma │ [EVI Bar Tikla] Ulke Filtre │ [/] Ara │ [Enter] Dosya ",
            " [0-4] News Filter │ [5] GDELT Conflict │ [Click EVI/CII] Country Filter │ [/] Search │ [Enter] Dossier ",
        ),
        ActiveView::Satint => t(
            " [Ok/PgUpDn] Uydu Sec │ [Enter] SGP4 Dosyasi │ [/] Uydu Ara │ [F2] Yer Izi Haritada ",
            " [Up/Dn] Select Sat │ [Enter] SGP4 Dossier │ [/] Search Sat │ [F2] Ground Track on Map ",
        ),
        ActiveView::Masint => t(
            " [1] Deprem [2] Termal [3] CBRN [4] NOTAM [5] Alarmlar │ [/] Ara │ [Ok/Enter/Tikla] Odak & Dosya ",
            " [1] Seismic [2] Thermal [3] CBRN [4] NOTAM [5] Alerts │ [/] Filter │ [Enter/Click] Focus & Dossier ",
        ),
        ActiveView::Cyberint => t(
            " [IP Yaz+Enter] Hibrit BGP/Port Tara │ [Ctrl+P] Graph Pivot │ [GLEIF LEI] Sahiplik │ [/] CVE/ASN ",
            " [Type IP+Enter] Shodan+BGP Scan │ [Ctrl+P] Graph Pivot │ [GLEIF LEI] Ownership │ [/] CVE/ASN ",
        ),
        ActiveView::Notepad => t(
            " [Tab] Arsiv/Editor │ [Ctrl+S] Kaydet │ [Ctrl+N] Yeni │ [Ctrl+H] HTML │ [/] Ara │ [F5] Zaman ",
            " [Tab] Archive/Editor │ [Ctrl+S] Save │ [Ctrl+N] New │ [Ctrl+H] HTML │ [/] Search │ [F5] Timestamp ",
        ),
        ActiveView::Calculator => t(
            " [0-9 +-*/] Hesapla │ [Enter/=] Sonuc │ [Tab] Cevirici / SunCalc │ [+/- * /] SunCalc Golge │ [Esc] Komuta ",
            " [0-9 +-*/] Calc │ [Enter/=] Eval │ [Tab] Converter / SunCalc │ [+/- * /] Shadow Params │ [Esc] Command ",
        ),
        ActiveView::Cockpit => t(
            " [K/Esc] Kokpitten Cik │ [Tab] Sonraki TCAS/Hava Hedefi │ [T] Optik (NVG/FLIR/CRT) │ [Y] Nearby ",
            " [K/Esc] Exit Cockpit │ [Tab] Next TCAS Air Target │ [T] Optics (NVG/FLIR/CRT) │ [Y] Nearby ",
        ),
        ActiveView::Graph => t(
            " [L/Esc] Graftan Cik │ [Oklar] Kenar Sec │ [Enter] Komsuya Pivot │ [1/2] Hop │ [S] STIX/GraphML │ [Ctrl+B] Vaka ",
            " [L/Esc] Exit Graph │ [Arrows] Select Edge │ [Enter] Pivot │ [1/2] Hops │ [S] STIX/GraphML │ [Ctrl+B] Case ",
        ),
        ActiveView::Workbench => t(
            " [Oklar] ACH Hucre │ [Bosluk/Enter] Derece (+/-) │ [A/1] NATO A1-F6 │ [N] Yeni Vaka │ [E] ICD 203 │ [Esc] Komuta ",
            " [Arrows] ACH Cell │ [Space/Enter] Rate (+/-) │ [A/1] NATO A1-F6 │ [N] New Case │ [E] ICD 203 │ [Esc] Command ",
        ),
        ActiveView::SystemOps => t(
            " [Oklar] Sensor Sec │ [Bosluk] Duraklat/Devam │ [R] Simdi Yenile │ [A] Tumunu Yenile │ [Ctrl+N] Ray │ [Esc] Komuta ",
            " [Arrows] Select Feed │ [Space] Pause/Resume │ [R] Refresh Now │ [A] Refresh All │ [Ctrl+N] Rail │ [Esc] Command ",
        ),
    };

    let cmd_lbl = t(" [Ctrl+K:Komut] ", " [Ctrl+K:Cmds] ");
    let cw = cmd_lbl.chars().count() as u16;
    let help_lbl = t(" [?:Yardim] ", " [?:Help] ");
    let hw = help_lbl.chars().count() as u16;
    let badge_lbl = t(" KISAYOL ", " KEYS ");
    let bw = badge_lbl.chars().count() as u16;
    let right_w = cw + hw;
    let max_hint = area.width.saturating_sub(bw + right_w) as usize;
    let clipped_hint: String = ctx_hints.chars().take(max_hint).collect();
    let used = bw + clipped_hint.chars().count() as u16;

    let mut spans = vec![
        Span::styled(
            badge_lbl,
            Style::default()
                .fg(TELETEXT_BLACK)
                .bg(TELETEXT_YELLOW)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(clipped_hint, Style::default().fg(FG_PRIMARY).bg(BG_SURFACE)),
    ];

    if area.width >= bw + right_w {
        let pad = area.width.saturating_sub(used + right_w) as usize;
        if pad > 0 {
            spans.push(Span::styled(" ".repeat(pad), Style::default().bg(BG_SURFACE)));
        }
        let cx = area.x + area.width - right_w;
        spans.push(Span::styled(
            cmd_lbl,
            Style::default()
                .fg(TELETEXT_YELLOW)
                .bg(BG_PANEL)
                .add_modifier(Modifier::BOLD),
        ));
        state.hit_tester.register(
            Rect { x: cx, y: area.y, width: cw, height: 1 },
            HitTarget::CommandPaletteOpen,
        );

        let hx = area.x + area.width - hw;
        spans.push(Span::styled(
            help_lbl,
            Style::default()
                .fg(TELETEXT_BLACK)
                .bg(TELETEXT_CYAN)
                .add_modifier(Modifier::BOLD),
        ));
        state.hit_tester.register(
            Rect { x: hx, y: area.y, width: hw, height: 1 },
            HitTarget::HelpButton,
        );
    }

    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn render_flash_toast(frame: &mut Frame, screen: Rect, state: &mut AppState) {
    let Some((flash, rem_secs)) = state.active_flash_banner() else {
        return;
    };
    if screen.width < 36 || screen.height < 8 {
        return;
    }

    let toast_w = screen.width.saturating_sub(4).clamp(34, 66);
    let toast_h = 3u16;
    let tx = screen.x + screen.width.saturating_sub(toast_w + 2);
    let ty = screen.y + screen.height.saturating_sub(toast_h + 2);
    let toast_rect = Rect {
        x: tx,
        y: ty,
        width: toast_w,
        height: toast_h,
    };

    use argus_core::i18n::t;
    let focus_lbl = t("[ODAKLA]", "[FOCUS]");
    let ack_lbl = format!("[{}s│X]", rem_secs);
    let focus_w = focus_lbl.chars().count() as u16;
    let ack_w = ack_lbl.chars().count() as u16;
    let inner_w = toast_w.saturating_sub(2);
    let msg_budget = inner_w.saturating_sub(focus_w + ack_w + 3) as usize;
    let msg_str: String = if flash.message.chars().count() > msg_budget && msg_budget >= 3 {
        let mut s: String = flash.message.chars().take(msg_budget - 2).collect();
        s.push_str("..");
        s
    } else {
        flash.message.chars().take(msg_budget).collect()
    };
    let msg_w = msg_str.chars().count() as u16;
    let pad_w = inner_w.saturating_sub(1 + msg_w + 1 + focus_w + 1 + ack_w) as usize;

    let toast_bg = Color::Rgb(42, 12, 16);
    let block = Block::default()
        .title(Span::styled(
            format!(" [! {} - {}s] ", t("ACIL DURUM IKAZI", "EMERGENCY FLASH ALERT"), rem_secs),
            Style::default()
                .fg(TELETEXT_WHITE)
                .bg(TELETEXT_RED)
                .add_modifier(Modifier::BOLD),
        ))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(
            Style::default()
                .fg(TELETEXT_RED)
                .bg(toast_bg)
                .add_modifier(Modifier::BOLD),
        )
        .style(Style::default().bg(toast_bg));

    let inner = block.inner(toast_rect);
    frame.render_widget(Clear, toast_rect);
    frame.render_widget(block, toast_rect);

    let line = Line::from(vec![
        Span::styled(" ", Style::default().bg(toast_bg)),
        Span::styled(
            msg_str,
            Style::default()
                .fg(TELETEXT_WHITE)
                .bg(toast_bg)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" ".repeat(pad_w + 1), Style::default().bg(toast_bg)),
        Span::styled(
            focus_lbl,
            Style::default()
                .fg(TELETEXT_BLACK)
                .bg(TELETEXT_YELLOW)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" ", Style::default().bg(toast_bg)),
        Span::styled(
            ack_lbl,
            Style::default()
                .fg(TELETEXT_WHITE)
                .bg(TELETEXT_RED)
                .add_modifier(Modifier::BOLD),
        ),
    ]);
    frame.render_widget(Paragraph::new(line), inner);

    let ack_x = inner.x + inner.width.saturating_sub(ack_w);
    state.hit_tester.register(
        Rect {
            x: toast_rect.x,
            y: toast_rect.y,
            width: toast_rect.width.saturating_sub(ack_w + 1),
            height: toast_rect.height,
        },
        HitTarget::FlashAlertFocus,
    );
    state.hit_tester.register(
        Rect {
            x: ack_x,
            y: toast_rect.y,
            width: ack_w + 1,
            height: toast_rect.height,
        },
        HitTarget::FlashAlertAck,
    );
}

/// Faz 1: `:` Analist Sorgu Çubuğu + Sonuç Kartı (0 ms canlı sorgu + tazelik raporu)
fn render_analyst_bar(frame: &mut Frame, screen: Rect, state: &AppState) {
    if screen.width < 36 || screen.height < 10 {
        return;
    }
    let w = screen.width.min(92).saturating_sub(4);
    let extra_h = state
        .analyst_last_answer
        .as_ref()
        .map(|a| (a.lines.len() as u16).min(12) + 4)
        .unwrap_or(5);
    let h = (extra_h + 3).min(screen.height.saturating_sub(4));
    let x = screen.x + screen.width.saturating_sub(w) / 2;
    let y = screen.y + 4;
    let rect = Rect { x, y, width: w, height: h };

    frame.render_widget(Clear, rect);
    let blk = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(TELETEXT_YELLOW))
        .title(argus_core::i18n::t(
            " [ ANALIST SORGU MOTORU (Enter:Calistir │ Esc:Kapat) ] ",
            " [ ANALYST QUERY ENGINE (Enter:Run │ Esc:Close) ] ",
        ))
        .style(Style::default().bg(BG_PANEL));
    let inner = blk.inner(rect);
    frame.render_widget(blk, rect);

    let mut lines = vec![Line::from(vec![
        Span::styled(
            " : ",
            Style::default()
                .fg(TELETEXT_BLACK)
                .bg(TELETEXT_YELLOW)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!(" {}_", state.analyst_input),
            Style::default()
                .fg(TELETEXT_WHITE)
                .bg(BG_SURFACE)
                .add_modifier(Modifier::BOLD),
        ),
    ])];

    if let Some(ans) = &state.analyst_last_answer {
        lines.push(Line::from(Span::styled(
            format!(" >> {}", ans.headline),
            Style::default()
                .fg(TELETEXT_CYAN)
                .add_modifier(Modifier::BOLD),
        )));
        let max_rows = inner.height.saturating_sub(4) as usize;
        for l in ans.lines.iter().take(max_rows) {
            lines.push(Line::from(Span::styled(
                format!(" {}", l),
                Style::default().fg(FG_PRIMARY),
            )));
        }
        lines.push(Line::from(Span::styled(
            format!(" [{}] {}", argus_core::i18n::t("TAZELIK", "FRESHNESS"), ans.freshness),
            Style::default().fg(FG_MUTED),
        )));
    } else {
        lines.push(Line::from(Span::styled(
            argus_core::i18n::t(
                " Ornek: alt>40000 mil | near:Incirlik 300km | sat:ISS pass | class:tanker | count:flights | geo:41.0,28.9",
                " Examples: alt>40000 mil | near:Incirlik 300km | sat:ISS pass | class:tanker | count:flights | geo:41.0,28.9",
            ),
            Style::default().fg(FG_SECONDARY),
        )));
    }

    frame.render_widget(Paragraph::new(lines), inner);
}

/// SENTINEL v2: SQLite FTS5 İstihbarat Kasası Arama Modalı
fn render_vault_search_modal(frame: &mut Frame, screen: Rect, state: &mut AppState) {
    if screen.width < 44 || screen.height < 12 {
        return;
    }
    let w = screen.width.saturating_sub(6).clamp(44, 96);
    let h = screen.height.saturating_sub(6).clamp(12, 22);
    let area = Rect {
        x: screen.x + screen.width.saturating_sub(w) / 2,
        y: screen.y + screen.height.saturating_sub(h) / 3,
        width: w,
        height: h,
    };

    frame.render_widget(Clear, area);
    let blk = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(TELETEXT_GREEN).add_modifier(Modifier::BOLD))
        .title(format!(
            " [ SENTINEL SQLite VAULT FTS5 ({}) │ {} ] ",
            state.vault_stats_summary,
            argus_core::i18n::t("Enter:Ac │ Esc:Kapat", "Enter:Open │ Esc:Close")
        ))
        .style(Style::default().bg(BG_PANEL));
    let inner = blk.inner(area);
    frame.render_widget(blk, area);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(3)])
        .split(inner);

    let input = Line::from(vec![
        Span::styled(
            " FTS5 > ",
            Style::default()
                .fg(TELETEXT_BLACK)
                .bg(TELETEXT_GREEN)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!(" {}_", state.vault_search_query),
            Style::default()
                .fg(TELETEXT_YELLOW)
                .bg(BG_SURFACE)
                .add_modifier(Modifier::BOLD),
        ),
    ]);
    frame.render_widget(Paragraph::new(input).style(Style::default().bg(BG_SURFACE)), chunks[0]);

    let list_h = chunks[1].height as usize;
    let total = state.vault_search_results.len();
    if total > 0 && state.vault_search_selected >= total {
        state.vault_search_selected = total - 1;
    }
    let sel = state.vault_search_selected;
    let start = if list_h > 0 && sel >= list_h { sel + 1 - list_h } else { 0 };

    let mut lines = Vec::new();
    for (vis_i, (idx, hit)) in state
        .vault_search_results
        .iter()
        .enumerate()
        .skip(start)
        .take(list_h)
        .enumerate()
    {
        let is_sel = idx == sel;
        let bg = if is_sel { BG_HIGHLIGHT } else { BG_PANEL };
        let col = crate::design::admiralty_color(&hit.admiralty);
        let prefix = if is_sel { "▸ " } else { "  " };
        let ts_label = chrono::DateTime::from_timestamp(hit.ts_utc, 0)
            .map(|dt| dt.format("%m-%d %H:%M").to_string())
            .unwrap_or_else(|| "-".into());
        let meta = format!("[{}] {} [{}] ", hit.admiralty, ts_label, hit.kind);
        let avail = (chunks[1].width as usize).saturating_sub(prefix.chars().count() + meta.chars().count() + 1);
        let title: String = hit.title.chars().take(avail).collect();
        lines.push(Line::from(vec![
            Span::styled(prefix, Style::default().fg(TELETEXT_YELLOW).bg(bg).add_modifier(Modifier::BOLD)),
            Span::styled(format!("[{}] ", hit.admiralty), Style::default().fg(col).bg(bg).add_modifier(Modifier::BOLD)),
            Span::styled(format!("{} [{}] ", ts_label, hit.kind), Style::default().fg(FG_MUTED).bg(bg)),
            Span::styled(
                title,
                Style::default()
                    .fg(if is_sel { TELETEXT_YELLOW } else { FG_PRIMARY })
                    .bg(bg)
                    .add_modifier(if is_sel { Modifier::BOLD } else { Modifier::empty() }),
            ),
        ]));
        state.hit_tester.register(
            Rect {
                x: chunks[1].x,
                y: chunks[1].y + vis_i as u16,
                width: chunks[1].width,
                height: 1,
            },
            HitTarget::VaultHitRow(idx),
        );
    }

    if lines.is_empty() {
        lines.push(Line::from(Span::styled(
            argus_core::i18n::t(
                "  Arama sonucu yok — anahtar kelime yazin (ornek: FORTE, EAM, CISA, tanker, Iran).",
                "  No Vault matches — type keywords (e.g. FORTE, EAM, CISA, tanker, Iran).",
            ),
            Style::default().fg(FG_MUTED),
        )));
    }
    frame.render_widget(Paragraph::new(lines), chunks[1]);
}
