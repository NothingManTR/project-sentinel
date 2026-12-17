use crate::map::tiles::BasemapStyle;
use crate::map::HybridMapWidget;
use crate::shell::{render_bottom_bar, render_nav_rail, render_top_hud};
use crate::theme::{apply_gui_theme, install_tactical_fonts};
use crate::widgets::inspector::render_inspector_panel;
use crate::widgets::modals::render_modals;
use crate::widgets::PhotoTextureCache;
use crate::workspace::{PaneKind, WorkspacePreset, WorkspaceState};
use argus_core::theme::SensorOptics;
use argus_core::tradecraft::{AchRating, AdmiraltyGrade, InfoCredibility, SourceReliability};
use argus_core::types::{ActiveView, AircraftMediaStatus, Domain};
use argus_runtime::{ArgusController, SoundEffect};
use eframe::egui;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

fn pick_qa_air_target(st: &argus_core::state::AppState) -> Option<argus_core::types::TargetTrack> {
    let is_photogenic = |t: &&argus_core::types::TargetTrack| {
        let cls = t
            .airframe_or_vessel_class
            .as_deref()
            .unwrap_or("")
            .to_ascii_uppercase();
        let info = t.info.to_ascii_uppercase();
        let has_heavy_type = [
            "B77", "B78", "B74", "A35", "A38", "A33", "B73", "A32", "A20N", "K35R", "KC135",
            "KC46", "C17", "C130", "A400", "P8", "E3", "RC135",
        ]
        .iter()
        .any(|k| cls.contains(k) || info.contains(k));
        has_heavy_type && !t.callsign.trim().is_empty()
    };

    st.air_targets
        .iter()
        .find(|t| t.is_military && is_photogenic(t))
        .or_else(|| st.air_targets.iter().find(is_photogenic))
        .or_else(|| {
            st.air_targets
                .iter()
                .find(|t| !t.callsign.trim().is_empty() && t.id.len() == 6)
        })
        .or_else(|| st.air_targets.iter().find(|t| t.is_military))
        .or_else(|| st.air_targets.iter().next())
        .cloned()
}

struct ScreenshotQaState {
    dir: PathBuf,
    started_at: Instant,
    step: usize,
    configured_step: Option<usize>,
    awaiting_shot: bool,
    last_step_at: Instant,
    air_selected_at: Option<Instant>,
    done_tx: Sender<usize>,
    done_rx: Receiver<usize>,
}

impl ScreenshotQaState {
    fn new(dir: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&dir);
        let (done_tx, done_rx) = mpsc::channel();
        Self {
            dir,
            started_at: Instant::now(),
            step: 0,
            configured_step: None,
            awaiting_shot: false,
            last_step_at: Instant::now(),
            air_selected_at: None,
            done_tx,
            done_rx,
        }
    }
}

pub struct ArgusGuiApp {
    pub ctrl: ArgusController,
    pub map: HybridMapWidget,
    pub photos: PhotoTextureCache,
    pub workspace: WorkspaceState,
    pub show_inspector: bool,
    last_dvr_tick: Instant,
    last_vault_sync: Instant,
    last_inspector_icao: Option<String>,
    prev_selected_target_id: Option<String>,
    inspector_changed_at: Instant,
    last_optics: Option<SensorOptics>,
    last_omarchy_refresh: Instant,
    /// GUI local UI states (table searches, sorting, tab inputs)
    pub ui_local: crate::views::GuiLocalState,
    screenshot_qa: Option<ScreenshotQaState>,
}

impl ArgusGuiApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        ctrl: ArgusController,
        screenshot_qa: Option<PathBuf>,
    ) -> Self {
        install_tactical_fonts(&cc.egui_ctx);
        let initial_optics = {
            let mut st = ctrl.state.write();
            // Hidden clean edge by default; Ctrl+N or top-left menu toggles it
            st.nav_rail_mode = 2;
            st.sensor_optics
        };
        apply_gui_theme(&cc.egui_ctx, initial_optics);

        Self {
            ctrl,
            map: HybridMapWidget::new(),
            photos: PhotoTextureCache::default(),
            workspace: WorkspaceState::new(),
            show_inspector: false,
            last_dvr_tick: Instant::now(),
            last_vault_sync: Instant::now(),
            last_inspector_icao: None,
            prev_selected_target_id: None,
            inspector_changed_at: Instant::now(),
            last_optics: Some(initial_optics),
            last_omarchy_refresh: Instant::now(),
            ui_local: crate::views::GuiLocalState::default(),
            screenshot_qa: screenshot_qa.map(ScreenshotQaState::new),
        }
    }

    fn handle_global_shortcuts(&mut self, ctx: &egui::Context) {
        let wants_kb = ctx.egui_wants_keyboard_input();

        let mut open_pane: Option<PaneKind> = None;
        let mut toggle_pip = false;
        let mut cycle_preset = false;

        ctx.input(|i| {
            let mut st = self.ctrl.state.write();

            // Function keys and Ctrl/Alt shortcuts always work
            let view_keys = [
                (egui::Key::F1, ActiveView::Dashboard, PaneKind::SpatialMap),
                (egui::Key::F2, ActiveView::Geoint, PaneKind::SpatialMap),
                (egui::Key::F3, ActiveView::AirTracks, PaneKind::AirRadar),
                (egui::Key::F4, ActiveView::SeaTracks, PaneKind::MaritimeFleet),
                (egui::Key::F5, ActiveView::Sigint, PaneKind::SigintSpectrum),
                (egui::Key::F6, ActiveView::Osint, PaneKind::OsintIntel),
                (egui::Key::F7, ActiveView::Cyberint, PaneKind::CyberRecon),
                (egui::Key::F8, ActiveView::Satint, PaneKind::SatPolar),
                (egui::Key::F9, ActiveView::Masint, PaneKind::MasintSensors),
                (egui::Key::F10, ActiveView::Notepad, PaneKind::TacticalNotepad),
                (egui::Key::F11, ActiveView::Calculator, PaneKind::ToolsSunCalc),
                (egui::Key::F12, ActiveView::SystemOps, PaneKind::SensorOps),
            ];
            for (k, av, pk) in view_keys {
                if i.key_pressed(k) {
                    st.active_view = av;
                    open_pane = Some(pk);
                }
            }

            if i.modifiers.ctrl && i.key_pressed(egui::Key::K) {
                st.command_palette.is_open = !st.command_palette.is_open;
                return;
            }
            if i.modifiers.ctrl && i.key_pressed(egui::Key::G) {
                self.ctrl.open_vault_search(&mut st);
                return;
            }
            if i.modifiers.ctrl && i.key_pressed(egui::Key::N) {
                st.nav_rail_mode = (st.nav_rail_mode + 1) % 3;
                return;
            }
            if i.modifiers.ctrl && i.key_pressed(egui::Key::W) {
                st.active_view = ActiveView::Workbench;
                open_pane = Some(PaneKind::AchWorkbench);
                return;
            }
            if i.modifiers.ctrl && i.key_pressed(egui::Key::B) {
                self.ctrl.add_selected_to_case(&mut st);
                return;
            }
            if i.modifiers.ctrl && i.key_pressed(egui::Key::I) {
                self.show_inspector = !self.show_inspector;
                return;
            }
            if i.modifiers.alt && i.key_pressed(egui::Key::G) {
                ArgusController::toggle_language(&mut st);
                return;
            }
            if i.modifiers.alt && i.key_pressed(egui::Key::L) {
                cycle_preset = true;
                return;
            }
            if i.modifiers.alt {
                for (key, d) in [
                    (egui::Key::Num1, 1),
                    (egui::Key::Num2, 2),
                    (egui::Key::Num3, 3),
                    (egui::Key::Num4, 4),
                    (egui::Key::Num5, 5),
                    (egui::Key::Num6, 6),
                ] {
                    if i.key_pressed(key) {
                        if let Some(opt) = SensorOptics::from_digit(d) {
                            ArgusController::set_sensor_optics(&mut st, opt);
                        }
                    }
                }
            }

            if wants_kb || st.command_palette.is_open || st.analyst_bar_active || st.vault_search_active {
                return;
            }

            if i.modifiers.shift && i.key_pressed(egui::Key::A) {
                ArgusController::spawn_ai_sitrep(&self.ctrl.state, &mut st, false);
            } else if i.key_pressed(egui::Key::T) && !i.modifiers.ctrl && !i.modifiers.alt {
                ArgusController::cycle_sensor_optics(&mut st);
            } else if i.key_pressed(egui::Key::K) && !i.modifiers.ctrl && !i.modifiers.alt {
                toggle_pip = true;
                ArgusController::toggle_cockpit(&mut st);
            } else if i.key_pressed(egui::Key::L) && !i.modifiers.ctrl && !i.modifiers.alt {
                st.active_view = ActiveView::Graph;
                open_pane = Some(PaneKind::OntologyGraph);
            } else if i.key_pressed(egui::Key::M) && !i.modifiers.ctrl && !i.modifiers.alt {
                st.audio_muted = !st.audio_muted;
                self.ctrl.audio.set_muted(st.audio_muted);
            } else if i.key_pressed(egui::Key::Y) && !i.modifiers.ctrl && !i.modifiers.alt {
                ArgusController::cycle_nearby_radius(&mut st);
            } else if i.key_pressed(egui::Key::Colon) {
                st.analyst_bar_active = true;
            }
        });

        if let Some(pk) = open_pane {
            self.workspace.focus_or_open_pane(pk);
        }
        if toggle_pip {
            self.workspace.show_cockpit_pip = !self.workspace.show_cockpit_pip;
        }
        if cycle_preset {
            let next = self.workspace.preset.next();
            self.workspace.apply_preset(next, &mut self.map);
            let has_sel = self.ctrl.state.read().selected_target_id.is_some();
            self.show_inspector = match next {
                WorkspacePreset::GothamCommand => has_sel,
                _ => false,
            };
        }
    }

    fn background_housekeeping(&mut self) {
        let mut pending_notif = None;
        {
            let mut st = self.ctrl.state.write();

            if st.dvr.is_playing && self.last_dvr_tick.elapsed() >= Duration::from_millis(700) {
                let _ = st.dvr.advance_playback();
                self.last_dvr_tick = Instant::now();
            }

            if !st.pending_notifications.is_empty() {
                let desktop_on = st.config.notifications.desktop_enabled;
                let webhook = st.config.notifications.webhook_url.clone();
                let batch: Vec<_> = st.pending_notifications.drain(..).collect();
                pending_notif = Some((batch, desktop_on, webhook));
            }

            if self.last_vault_sync.elapsed() >= Duration::from_secs(15) {
                self.last_vault_sync = Instant::now();
                self.ctrl.sync_vault_snapshot(&mut st);
            }

            // Debounced aircraft photo & schedule fetch
            if let Some(d_icao) = st.dialog_aircraft_icao.clone() {
                ArgusController::spawn_aircraft_photo(&self.ctrl.state, &mut st, &d_icao);
                if let Some(t) = st
                    .inspected_target()
                    .filter(|t| t.id.eq_ignore_ascii_case(&d_icao))
                {
                    ArgusController::spawn_flight_schedule(&self.ctrl.state, &mut st, &t);
                }
            } else if let Some(t) = st.inspected_target().filter(|t| t.domain == Domain::Air) {
                let icao = t.id.to_lowercase();
                if self.last_inspector_icao.as_deref() != Some(&icao) {
                    self.last_inspector_icao = Some(icao.clone());
                    self.inspector_changed_at = Instant::now();
                    if let Some(cached) = st.aircraft_photo_cache.get(&icao).cloned() {
                        if cached.image_bytes.is_some() {
                            st.aircraft_media_status = AircraftMediaStatus::Ready(cached);
                        } else {
                            st.aircraft_media_status = AircraftMediaStatus::NotFound {
                                icao,
                                registration: cached.registration,
                                reason: cached.note,
                            };
                        }
                    }
                } else if self.inspector_changed_at.elapsed() >= Duration::from_millis(300) {
                    if !st.aircraft_photo_cache.contains_key(&icao)
                        && !st.inflight_photo_icaos.contains(&icao)
                    {
                        ArgusController::spawn_aircraft_photo(&self.ctrl.state, &mut st, &icao);
                    }
                    let cs_key = t.callsign.trim().to_uppercase();
                    if !st.flight_schedule_cache.contains_key(&cs_key)
                        && !st.inflight_schedule_keys.contains(&cs_key)
                    {
                        ArgusController::spawn_flight_schedule(&self.ctrl.state, &mut st, &t);
                    }
                }
            }
        }

        if let Some((batch, desktop_on, webhook)) = pending_notif {
            self.ctrl.audio.play(SoundEffect::Alert);
            ArgusController::dispatch_notifications(batch, desktop_on, webhook);
        }
    }

    fn tick_screenshot_qa(&mut self, ctx: &egui::Context) {
        let Some(ref mut qa) = self.screenshot_qa else {
            return;
        };

        // 45s safety timeout
        if qa.started_at.elapsed() >= Duration::from_secs(45) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        // Ensure a live air target is selected as soon as ADS-B targets arrive
        let has_air = {
            let mut st = self.ctrl.state.write();
            if !st.air_targets.is_empty() {
                if st.selected_target_id.is_none() {
                    if let Some(chosen) = pick_qa_air_target(&st) {
                        st.selected_target_id = Some(chosen.id.clone());
                        st.selected_domain = 0;
                        ArgusController::spawn_aircraft_photo(&self.ctrl.state, &mut st, &chosen.id);
                        ArgusController::spawn_flight_schedule(&self.ctrl.state, &mut st, &chosen);
                    }
                }
                if qa.air_selected_at.is_none() && st.selected_target_id.is_some() {
                    qa.air_selected_at = Some(Instant::now());
                }
            }
            !st.air_targets.is_empty()
        };

        // Check if previous screenshot callback completed
        while let Ok(done_step) = qa.done_rx.try_recv() {
            if done_step == qa.step {
                qa.awaiting_shot = false;
                qa.step += 1;
                qa.last_step_at = Instant::now();
            }
        }

        if qa.step >= 5 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        // Configure scene ahead of capture so tiles, 3D globe, or graph physics settle
        if qa.configured_step != Some(qa.step) {
            qa.configured_step = Some(qa.step);
            let mut st = self.ctrl.state.write();
            match qa.step {
                0 => {
                    self.workspace.apply_preset(WorkspacePreset::GothamCommand, &mut self.map);
                    self.map.mode_3d = false;
                    self.map.basemap = BasemapStyle::EsriDarkHybrid;
                    self.map.layer_popover_open = true;
                    self.map.filters = Default::default();
                    self.workspace.harita_drawer_open = false;
                    st.nav_rail_mode = 2;
                    st.map_center_lat = 41.02;
                    st.map_center_lon = 29.00;
                    st.map_zoom = 3.8;
                    st.geoint_layers |= (1 << 0) | (1 << 1) | (1 << 2) | (1 << 11);
                    self.workspace.show_cockpit_pip = false;
                    self.workspace.show_cctv_pip = false;
                    self.show_inspector = true;
                    if !st.air_targets.is_empty() {
                        if st.selected_target_id.is_none() {
                            if let Some(chosen) = pick_qa_air_target(&st) {
                                st.selected_target_id = Some(chosen.id.clone());
                                ArgusController::spawn_aircraft_photo(
                                    &self.ctrl.state,
                                    &mut st,
                                    &chosen.id,
                                );
                                ArgusController::spawn_flight_schedule(
                                    &self.ctrl.state,
                                    &mut st,
                                    &chosen,
                                );
                            }
                        } else if let Some(sel_id) = st.selected_target_id.clone() {
                            ArgusController::spawn_aircraft_photo(
                                &self.ctrl.state,
                                &mut st,
                                &sel_id,
                            );
                        }
                        st.selected_domain = 0;
                        if qa.air_selected_at.is_none() && st.selected_target_id.is_some() {
                            qa.air_selected_at = Some(Instant::now());
                        }
                    }
                }
                1 => {
                    self.workspace.apply_preset(WorkspacePreset::GothamCommand, &mut self.map);
                    self.map.mode_3d = true;
                    self.map.layer_popover_open = false;
                    self.map.filters = Default::default();
                    self.workspace.harita_drawer_open = false;
                    st.map_center_lat = 41.5;
                    st.map_center_lon = 22.0;
                    self.map.globe.center_on(41.5, 22.0, Some(4.6));
                    st.geoint_layers |= (1 << 0) | (1 << 1) | (1 << 2);
                    self.workspace.show_cockpit_pip = false;
                    self.workspace.show_cctv_pip = false;
                    self.show_inspector = false;
                }
                2 => {
                    self.workspace.apply_preset(WorkspacePreset::JointAirSea, &mut self.map);
                    self.map.mode_3d = false;
                    self.map.basemap = BasemapStyle::OsmTacticalDark;
                    self.map.layer_popover_open = false;
                    self.map.filters.military_only = true;
                    ArgusController::apply_air_filter(&mut st, 3);
                    st.map_center_lat = 41.02;
                    st.map_center_lon = 29.00;
                    st.map_zoom = 3.4;
                    self.workspace.show_cockpit_pip = true;
                    self.workspace.show_cctv_pip = false;
                    self.show_inspector = false;
                    let fallback_id = st
                        .air_targets
                        .iter()
                        .find(|t| t.is_military)
                        .or_else(|| st.air_targets.iter().next())
                        .map(|t| t.id.clone());
                    if fallback_id.is_some() {
                        st.selected_target_id = fallback_id;
                        st.selected_domain = 0;
                    }
                }
                3 => {
                    self.workspace.apply_preset(WorkspacePreset::TheatreFullMap, &mut self.map);
                    self.workspace.focus_or_open_pane(PaneKind::CctvWall);
                    self.map.filters.military_only = false;
                    ArgusController::apply_air_filter(&mut st, 0);
                    self.workspace.show_cockpit_pip = false;
                    self.workspace.show_cctv_pip = false;
                    self.show_inspector = false;
                }
                4 => {
                    self.workspace.apply_preset(WorkspacePreset::AnalystDesk, &mut self.map);
                    self.workspace.show_cockpit_pip = false;
                    self.workspace.show_cctv_pip = false;
                    self.show_inspector = false;

                    let active_idx = st.active_ach_case_idx;
                    if st
                        .ach_cases
                        .get(active_idx)
                        .is_some_and(|c| c.evidence.is_empty())
                    {
                        let mut items: Vec<(String, AdmiraltyGrade, Option<String>, String)> =
                            Vec::new();
                        if let Some(t) = st
                            .air_targets
                            .iter()
                            .find(|t| t.is_military)
                            .or_else(|| st.air_targets.iter().next())
                        {
                            let fl = (t.geo.alt_m.unwrap_or(0.0) * 3.28084 / 100.0).round();
                            items.push((
                                "ADS-B".to_string(),
                                AdmiraltyGrade::new(SourceReliability::A, InfoCredibility::N1),
                                Some(t.id.clone()),
                                format!(
                                    "{} ({}) FL{:03.0} @ {:.2}°, {:.2}°",
                                    t.callsign.trim(),
                                    t.id,
                                    fl,
                                    t.geo.lat,
                                    t.geo.lon
                                ),
                            ));
                        }
                        if let Some(c) = st.cii_rankings.first() {
                            items.push((
                                "CII-32".to_string(),
                                AdmiraltyGrade::new(SourceReliability::B, InfoCredibility::N2),
                                Some(c.iso2.clone()),
                                format!("{} ({}) CII-32 Index: {}/100", c.name, c.iso2, c.score),
                            ));
                        }
                        if let Some(a) = st.alerts.iter().next_back() {
                            items.push((
                                a.domain.clone(),
                                AdmiraltyGrade::new(SourceReliability::B, InfoCredibility::N1),
                                a.target_id.clone(),
                                a.message.chars().take(68).collect(),
                            ));
                        }
                        if let Some(s) = st.satellites.first() {
                            items.push((
                                "SGP4".to_string(),
                                AdmiraltyGrade::new(SourceReliability::A, InfoCredibility::N2),
                                Some(format!("NORAD:{}", s.norad_id)),
                                format!(
                                    "{} ({}) Alt {:.0}km El {:.1}°",
                                    s.name, s.norad_id, s.alt_km, s.el_deg
                                ),
                            ));
                        }
                        if let Some(c2) =
                            st.cii_rankings.get(1).filter(|_| items.len() < 4)
                        {
                            items.push((
                                "CII-32".to_string(),
                                AdmiraltyGrade::new(SourceReliability::C, InfoCredibility::N2),
                                Some(c2.iso2.clone()),
                                format!(
                                    "{} ({}) CII-32 Index: {}/100",
                                    c2.name, c2.iso2, c2.score
                                ),
                            ));
                        }
                        if let Some(t2) =
                            st.air_targets.iter().nth(1).filter(|_| items.len() < 4)
                        {
                            let fl = (t2.geo.alt_m.unwrap_or(0.0) * 3.28084 / 100.0).round();
                            items.push((
                                "ADS-B".to_string(),
                                AdmiraltyGrade::new(SourceReliability::A, InfoCredibility::N2),
                                Some(t2.id.clone()),
                                format!(
                                    "{} ({}) FL{:03.0} @ {:.2}°, {:.2}°",
                                    t2.callsign.trim(),
                                    t2.id,
                                    fl,
                                    t2.geo.lat,
                                    t2.geo.lon
                                ),
                            ));
                        }

                        if let Some(case) = st.ach_cases.get_mut(active_idx) {
                            let matrix = [
                                [
                                    AchRating::StrongSupport,
                                    AchRating::Support,
                                    AchRating::StrongRefute,
                                ],
                                [
                                    AchRating::Inconsistent,
                                    AchRating::StrongSupport,
                                    AchRating::Support,
                                ],
                                [
                                    AchRating::Neutral,
                                    AchRating::Support,
                                    AchRating::Inconsistent,
                                ],
                                [
                                    AchRating::Support,
                                    AchRating::StrongRefute,
                                    AchRating::StrongSupport,
                                ],
                            ];
                            for (e_idx, (src, grade, eid, sum)) in
                                items.into_iter().take(4).enumerate()
                            {
                                case.add_evidence(src, grade, eid, sum);
                                let hyp_len = case.hypotheses.len();
                                for h_idx in 0..hyp_len {
                                    let r = matrix[e_idx % matrix.len()][h_idx % 3];
                                    case.scores.insert((e_idx, h_idx), r);
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }

        // Pre-warm Page 1 multi-continent CCTV thumbnails ahead of step 3
        let cctv_ready = {
            let st = self.ctrl.state.read();
            if qa.step <= 3 && !st.cctv_cameras.is_empty() {
                crate::views::cctv_wall::prewarm_cctv_page(ctx, &st)
            } else {
                0
            }
        };

        // If QA's first selected aircraft has no Planespotters photo, try one commercial airliner fallback
        let photo_ready = {
            let mut st = self.ctrl.state.write();
            if qa.step == 0
                && matches!(st.aircraft_media_status, AircraftMediaStatus::NotFound { .. })
            {
                let alt_opt = {
                    let cur_id = st.selected_target_id.as_deref();
                    st.air_targets
                        .iter()
                        .find(|t| {
                            cur_id != Some(t.id.as_str())
                                && !t.callsign.trim().is_empty()
                                && t.id.len() == 6
                                && !st.aircraft_photo_cache.contains_key(&t.id.to_lowercase())
                        })
                        .cloned()
                };
                if let Some(alt) = alt_opt {
                    st.selected_target_id = Some(alt.id.clone());
                    st.selected_domain = 0;
                    ArgusController::spawn_aircraft_photo(&self.ctrl.state, &mut st, &alt.id);
                    ArgusController::spawn_flight_schedule(&self.ctrl.state, &mut st, &alt);
                }
            }
            matches!(st.aircraft_media_status, AircraftMediaStatus::Ready(_))
        };

        // Warmup for tiles & live feeds before capturing each preset
        let ready = if qa.step == 0 {
            let elapsed = qa.started_at.elapsed();
            let air_settled = has_air
                && qa.air_selected_at.is_some_and(|t| {
                    t.elapsed() >= Duration::from_secs_f32(0.75)
                        && (photo_ready || t.elapsed() >= Duration::from_secs_f32(4.5))
                });
            elapsed >= Duration::from_secs_f32(3.5)
                && (air_settled || elapsed >= Duration::from_secs(14))
        } else if qa.step == 3 {
            let step_elapsed = qa.last_step_at.elapsed();
            step_elapsed >= Duration::from_secs_f32(1.8)
                && (cctv_ready >= 4 || step_elapsed >= Duration::from_secs_f32(5.5))
        } else {
            qa.last_step_at.elapsed() >= Duration::from_secs_f32(1.5)
        };

        if ready && !qa.awaiting_shot {
            qa.awaiting_shot = true;
            let filename = match qa.step {
                0 => "01_v4_fullbleed_map_filters.png",
                1 => "02_v4_3d_globe_closeup_icons.png",
                2 => "03_v4_mil_only_radar_pip.png",
                3 => "04_v4_global_cctv_telegram.png",
                _ => "05_v4_analyst_graph_ach.png",
            };
            let out_path = qa.dir.join(filename);
            let step_id = qa.step;
            let tx = qa.done_tx.clone();
            let ctx_cb = ctx.clone();

            ctx.request_screenshot(move |image| {
                let w = image.width() as u32;
                let h = image.height() as u32;
                let mut rgba = Vec::with_capacity((w as usize) * (h as usize) * 4);
                for c in image.pixels() {
                    rgba.extend_from_slice(&c.to_array());
                }
                if let Some(buf) = image::RgbaImage::from_raw(w, h, rgba) {
                    let _ = buf.save(&out_path);
                }
                let _ = tx.send(step_id);
                ctx_cb.request_repaint();
            });
        }
    }
}

impl eframe::App for ArgusGuiApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.background_housekeeping();
        self.handle_global_shortcuts(&ctx);
        self.tick_screenshot_qa(&ctx);

        // Update Visuals when SensorOptics changes or Omarchy live theme refreshes
        let (optics, radio_active, cockpit_active, prev_view) = {
            let st = self.ctrl.state.read();
            (
                st.sensor_optics,
                st.is_radio_playing || st.world_radio_playing,
                st.active_view == ActiveView::Cockpit || self.workspace.show_cockpit_pip,
                st.active_view,
            )
        };
        let omarchy_due =
            optics == SensorOptics::OmarchyLive && self.last_omarchy_refresh.elapsed().as_secs() >= 2;
        let palette = if self.last_optics != Some(optics) || omarchy_due {
            self.last_optics = Some(optics);
            if omarchy_due {
                self.last_omarchy_refresh = Instant::now();
            }
            apply_gui_theme(&ctx, optics)
        } else {
            crate::theme::GuiPalette::for_optics(optics)
        };

        let mut st = self.ctrl.state.write();

        // Auto-open floating Right Inspector when user selects a new target in Harita mode
        if self.screenshot_qa.is_none()
            && st.selected_target_id != self.prev_selected_target_id
        {
            if st.selected_target_id.is_some()
                && self.workspace.preset == WorkspacePreset::GothamCommand
            {
                self.show_inspector = true;
            }
            self.prev_selected_target_id = st.selected_target_id.clone();
        }

        // 1. Top Command Deck HUD (40px non-wrapping bar)
        render_top_hud(
            ui,
            &self.ctrl,
            &mut st,
            &mut self.workspace,
            &mut self.map,
            &mut self.show_inspector,
            &palette,
        );

        // 2. Bottom Status & DVR Bar
        render_bottom_bar(ui, &self.ctrl, &mut st, &self.workspace, &palette);

        // 3. Optional Compact Left Navigation Rail (hidden when nav_rail_mode == 2)
        render_nav_rail(ui, &mut st, &mut self.workspace, &palette);

        let is_harita = self.workspace.preset == WorkspacePreset::GothamCommand;

        // 4. Docked Right Inspector in non-Harita modes (when user explicitly opens it)
        if self.show_inspector && !is_harita {
            let (insp_bg, insp_hairline) = if optics == SensorOptics::Graphite {
                (
                    egui::Color32::from_rgb(0x0d, 0x11, 0x18),
                    egui::Color32::from_rgb(0x1c, 0x25, 0x33),
                )
            } else {
                (palette.bg_panel, palette.border_dim)
            };
            let right_frame = egui::Frame::new()
                .fill(insp_bg)
                .stroke(egui::Stroke::NONE)
                .inner_margin(egui::Margin::symmetric(12, 10));
            let mut insp_close = false;
            let insp_resp = egui::Panel::right("sentinel_inspector")
                .resizable(true)
                .default_size(280.0)
                .size_range(240.0..=340.0)
                .frame(right_frame)
                .show(ui, |ui| {
                    insp_close = render_inspector_panel(
                        ui,
                        &ctx,
                        &self.ctrl,
                        &mut st,
                        &mut self.photos,
                        &mut self.map,
                        &mut self.workspace,
                        &palette,
                    );
                });
            if insp_close {
                self.show_inspector = false;
            }
            let r = insp_resp.response.rect;
            ui.painter().line_segment(
                [egui::Pos2::new(r.left(), r.top()), egui::Pos2::new(r.left(), r.bottom())],
                egui::Stroke::new(1.0, insp_hairline),
            );
        }

        // 5. Central Multi-Pane Docking Workspace (egui_tiles)
        let central_frame = egui::Frame::new()
            .fill(palette.bg_primary)
            .inner_margin(egui::Margin::ZERO);
        egui::CentralPanel::default()
            .frame(central_frame)
            .show(ui, |ui| {
                self.workspace.render(
                    ui,
                    &ctx,
                    &self.ctrl,
                    &mut st,
                    &mut self.map,
                    &mut self.photos,
                    &mut self.ui_local,
                    &palette,
                );
            });

        // 6. Harita Mode Floating Glass Overlays (Bottom-center SIGINT/Akis pill + 304px Floating Right Inspector)
        if is_harita {
            self.workspace
                .render_harita_drawer(&ctx, &self.ctrl, &mut st, &mut self.ui_local, &palette);

            if self.show_inspector {
                let ws_rect = self
                    .workspace
                    .workspace_rect()
                    .unwrap_or_else(|| ctx.content_rect());
                let insp_w = 304.0_f32;
                let margin = 12.0_f32;
                let max_h = (ws_rect.height() - 96.0).max(240.0);
                let insp_pos = egui::Pos2::new(
                    (ws_rect.right() - insp_w - margin).max(ws_rect.left() + 12.0),
                    ws_rect.top() + 50.0,
                );
                let (glass_bg, hairline_col) = if optics == SensorOptics::Graphite {
                    (
                        egui::Color32::from_rgba_unmultiplied(0x0d, 0x11, 0x18, 236),
                        egui::Color32::from_rgb(0x1c, 0x25, 0x33),
                    )
                } else {
                    (palette.glass_fill(236), palette.border_dim)
                };
                let mut insp_close = false;
                egui::Area::new(egui::Id::unique("harita_floating_inspector_v4"))
                    .order(egui::Order::Middle)
                    .fixed_pos(insp_pos)
                    .show(&ctx, |ui| {
                        let frame = egui::Frame::new()
                            .fill(glass_bg)
                            .stroke(egui::Stroke::new(1.0, hairline_col))
                            .corner_radius(egui::CornerRadius::same(10))
                            .inner_margin(egui::Margin::symmetric(12, 10));
                        frame.show(ui, |ui| {
                            ui.set_min_width(insp_w - 24.0);
                            ui.set_max_width(insp_w - 24.0);
                            ui.set_max_height(max_h);
                            insp_close = render_inspector_panel(
                                ui,
                                &ctx,
                                &self.ctrl,
                                &mut st,
                                &mut self.photos,
                                &mut self.map,
                                &mut self.workspace,
                                &palette,
                            );
                        });
                    });
                if insp_close {
                    self.show_inspector = false;
                }
            }
        }

        // 7. Floating Translucent Glass PiP Windows (PFD Cockpit & Live CCTV)
        self.workspace.render_floating_pips(&ctx, &mut st, &palette);

        // 8. Global Modals (Command Palette, Analyst Bar, Vault FTS5, Structured AI/Dossier Dialog)
        render_modals(&ctx, &self.ctrl, &mut st, &mut self.photos, &palette);

        // If 1-click "Center on Map" was triggered from Istihbarat/CCTV, switch to Harita cleanly
        if self.ui_local.request_harita_jump
            || (st.active_view != prev_view
                && st.active_view == ActiveView::Geoint
                && self.workspace.preset == WorkspacePreset::TheatreFullMap)
        {
            self.ui_local.request_harita_jump = false;
            self.workspace
                .apply_preset(WorkspacePreset::GothamCommand, &mut self.map);
            self.show_inspector = st.selected_target_id.is_some();
        } else if st.active_view != prev_view {
            let pk = PaneKind::from_active_view(st.active_view);
            self.workspace.focus_or_open_pane(pk);
        }

        drop(st);

        // Adaptive repaint cadence
        let repaint_ms = if self.screenshot_qa.is_some() {
            50
        } else if radio_active || cockpit_active {
            66
        } else if matches!(
            prev_view,
            ActiveView::Geoint | ActiveView::Dashboard | ActiveView::Satint | ActiveView::Graph
        ) {
            180
        } else {
            400
        };
        ctx.request_repaint_after(Duration::from_millis(repaint_ms));
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.ctrl.save_and_shutdown();
    }
}
