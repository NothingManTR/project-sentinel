use argus_runtime::ArgusController;
use super::App;
use crate::audio::SoundEffect;
use crate::widgets::command_palette::build_palette_entries;
use argus_core::mouse::HitTarget;
use argus_core::types::{ActiveView, TacticalRuler};
use chrono::Utc;
use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use std::time::{Duration, Instant};

impl App {
    pub(super) async fn handle_mouse(&mut self, mouse: MouseEvent) {
        let col = mouse.column;
        let row = mouse.row;

        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                let mut st = self.ctrl.state.write();
                let target = st.hit_tester.hit_test(col, row);

                if let Some(t) = target {
                    let now = Instant::now();
                    let is_double_click = if let Some(last_t) = &self.last_click_target {
                        *last_t == t && now.duration_since(self.last_click_time) < Duration::from_millis(500)
                    } else {
                        false
                    };

                    self.last_click_time = now;
                    self.last_click_target = Some(t);

                    match t {
                        HitTarget::TaskbarViewTab(view) => {
                            st.set_view(view);
                            if view == ActiveView::AirTracks {
                                st.sync_air_selection();
                            } else if view == ActiveView::SeaTracks {
                                ArgusController::sync_sea_selection(&mut st);
                            } else if view == ActiveView::Notepad {
                                st.refresh_notepad_files();
                            }
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::TrayAudio => {
                            st.audio_muted = !st.audio_muted;
                            self.ctrl.audio.set_muted(st.audio_muted);
                        }
                        HitTarget::TrayClock => {
                            let now_str = Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
                            let lat = st.station_lat;
                            let lon = st.station_lon;
                            let station_name = st.config.station.name.clone();
                            let station_cs = st.config.station.callsign.clone();
                            let active_title = st.active_view.title();
                            st.open_dialog("Zaman ve Konum Bilgisi", vec![
                                format!("ZULU (UTC)       : {}", now_str),
                                format!("Yerel Istasyon   : {} ({})", station_name, station_cs),
                                format!("Koordinatlar     : {:.4}° N, {:.4}° E", lat, lon),
                                format!("Aktif Calisma    : {}", active_title),
                            ]);
                            self.ctrl.audio.play(SoundEffect::Blip);
                        }
                        HitTarget::DialogClose => {
                            st.ai_prompt_input_active = false;
                            st.ai_followup_input_active = false;
                            st.close_dialog();
                        }
                        HitTarget::DialogSaveFile => {
                            if let Some(path) = st.save_dialog_to_markdown() {
                                st.dialog_content.push(format!("[*] DOSYAYA KAYDEDILDI: {}", path));
                            }
                            self.ctrl.audio.play(SoundEffect::Blip);
                        }
                        HitTarget::DialogExportHtml => {
                            if let Some(path) = st.export_html_briefing_deck() {
                                st.dialog_content.push(format!("[*] HTML BRIFING KAYDEDILDI: {}", path));
                            }
                            self.ctrl.audio.play(SoundEffect::Blip);
                        }
                        HitTarget::DialogExportNote => {
                            ArgusController::append_dialog_to_notepad(&mut st);
                            self.ctrl.audio.play(SoundEffect::Blip);
                        }
                        HitTarget::AiMode(mid) => {
                            if mid == 3 {
                                st.ai_mode = 3;
                                st.ai_followup_input_active = false;
                                st.ai_prompt_input_active = true;
                                self.ctrl.audio.play(SoundEffect::Click);
                            } else {
                                st.ai_mode = mid;
                                st.ai_prompt_input_active = false;
                                st.ai_followup_input_active = false;
                                ArgusController::spawn_ai_sitrep(&self.ctrl.state, &mut st, true);
                                self.ctrl.audio.play(SoundEffect::Blip);
                            }
                        }
                        HitTarget::AiRefresh => {
                            ArgusController::spawn_ai_sitrep(&self.ctrl.state, &mut st, true);
                            self.ctrl.audio.play(SoundEffect::Blip);
                        }
                        HitTarget::AiFollowUpToggle => {
                            st.ai_prompt_input_active = false;
                            st.ai_followup_input_active = !st.ai_followup_input_active;
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::NotepadFile(idx) => {
                            st.select_notepad_file(idx);
                            st.notepad.focus_sidebar = true;
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::NotepadAction(act) => {
                            ArgusController::run_notepad_action(&mut st, act);
                            self.ctrl.audio.play(SoundEffect::Blip);
                        }
                        HitTarget::AirFilter(idx) => {
                            ArgusController::apply_air_filter(&mut st, idx);
                            st.sync_air_selection();
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::SeaFilter(idx) => {
                            st.sea_filter = idx.min(3);
                            st.sea_scroll = 0;
                            ArgusController::sync_sea_selection(&mut st);
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::OsintCategory(cat) => {
                            ArgusController::apply_osint_category(&mut st, cat);
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::OsintEviCountry(evi_idx) => {
                            if let Some(m) = st.escalation_metrics.get(evi_idx).cloned() {
                                st.search_query = m.country_name.clone();
                                ArgusController::apply_osint_category(&mut st, 5);
                                st.live_status = format!(
                                    "EVI FILTRE: {} (Skor:{} │ {:+}% │ {} olay)",
                                    m.country_name, m.evi_score, m.delta_pct, m.event_count
                                );
                                self.ctrl.audio.play(SoundEffect::Blip);
                            }
                        }
                        HitTarget::CalcKey(ch) => {
                            if ch == '\t' {
                                st.calculator.conv_mode = (st.calculator.conv_mode + 1) % 4;
                                st.calc_convert();
                            } else if ch == '!' {
                                st.calculator.conv_mode = 0;
                                st.calc_convert();
                            } else if ch == '@' {
                                st.calculator.conv_mode = 1;
                                st.calc_convert();
                            } else if ch == '#' {
                                st.calculator.conv_mode = 2;
                                st.calc_convert();
                            } else if ch == '$' {
                                st.calculator.conv_mode = 3;
                                st.calc_convert();
                            } else {
                                st.calc_input_char(ch);
                            }
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::GeointLayer(idx) => {
                            if idx < 21 {
                                st.geoint_layers ^= 1u32 << idx;
                                let _ = st.save_session();
                            }
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::SigintPreset(idx) => {
                            if let Some((freq, mode)) = st.radio_presets.get(idx).map(|p| (p.frequency_khz, p.mode.clone())) {
                                st.current_frequency_khz = freq;
                                st.sdr_mode = mode;
                                ArgusController::sync_radio_state(&self.ctrl.audio, &st);
                                self.ctrl.audio.play(SoundEffect::Click);
                            }
                        }
                        HitTarget::ToggleSdrFreqInput => {
                            st.sdr_freq_input_active = !st.sdr_freq_input_active;
                            st.sdr_freq_input.clear();
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::CycleSdrMode => {
                            st.sdr_mode = match st.sdr_mode.as_str() {
                                "USB" => "LSB",
                                "LSB" => "AM",
                                "AM" => "CW",
                                _ => "USB",
                            }
                            .to_string();
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::ToggleSdrRecord => {
                            ArgusController::toggle_sdr_record(&mut st);
                            self.ctrl.audio.play(SoundEffect::Blip);
                        }
                        HitTarget::ToggleSdrScanner => {
                            ArgusController::toggle_sdr_scanner(&mut st);
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::ToggleSdrVox => {
                            ArgusController::toggle_sdr_vox(&mut st);
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::ToggleSdrCw => {
                            ArgusController::toggle_sdr_cw(&mut st);
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::MapSdrNode(idx) => {
                            if let Some(node) = st.sdr_nodes.get(idx).cloned() {
                                st.active_sdr_idx = idx;
                                if let Some(pos) = ArgusController::filtered_sdr_indices(&st)
                                    .iter()
                                    .position(|&i| i == idx)
                                {
                                    st.sdr_scroll = pos;
                                }
                                st.is_radio_playing = true;
                                ArgusController::sync_radio_state(&self.ctrl.audio, &st);
                                st.live_status = format!(
                                    "HARITA SDR SECILDI: {} ({} | SNR {}dB)",
                                    node.host_port, node.location, node.snr
                                );
                                self.ctrl.audio.play(SoundEffect::Blip);
                            }
                        }
                        HitTarget::MasintTab(tid) => {
                            ArgusController::apply_masint_tab(&mut st, tid);
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::ShodanPreset(idx) => {
                            st.shodan_input_ip = match idx {
                                0 => "1.1.1.1",
                                1 => "8.8.8.8",
                                _ => "9.9.9.9",
                            }
                            .to_string();
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::ToggleRadioAudio => {
                            if st.active_view == ActiveView::Sigint && st.sigint_sub_tab == 1 {
                                self.toggle_world_radio_audio(&mut st);
                            } else {
                                if !st.is_radio_playing && st.world_radio_playing {
                                    st.world_radio_playing = false;
                                    self.ctrl.audio.play_world_radio(None);
                                }
                                st.is_radio_playing = !st.is_radio_playing;
                                ArgusController::sync_radio_state(&self.ctrl.audio, &st);
                            }
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::MapStyleToggle => {
                            st.map_style = st.map_style.next();
                            st.force_terminal_clear = true;
                            st.live_status = format!("HARITA MODU: {}", st.map_style.label());
                            let _ = st.save_session();
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::ToggleMapAircraftShapes => {
                            ArgusController::toggle_map_aircraft_shapes(&mut st);
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::DefconBadge => {
                            ArgusController::open_defcon_dialog(&mut st);
                            self.ctrl.audio.play(SoundEffect::Blip);
                        }
                        HitTarget::TriggerAiAnalysis => {
                            ArgusController::spawn_ai_sitrep(&self.ctrl.state, &mut st, false);
                            self.ctrl.audio.play(SoundEffect::Blip);
                        }
                        HitTarget::MapTarget(tile_idx, row_idx) => {
                            st.hit_tester.on_drag_start(col, row);
                            if st.active_view == ActiveView::Dashboard {
                                st.active_tile = 0;
                            }
                            ArgusController::select_item_for_inspector(&mut st, tile_idx, row_idx);
                            if is_double_click && ArgusController::open_item_dossier(&mut st, tile_idx, row_idx) {
                                self.ctrl.audio.play(SoundEffect::Blip);
                            } else {
                                self.ctrl.audio.play(SoundEffect::Click);
                            }
                        }
                        HitTarget::MapCanvas => {
                            if st.whiteboard.active {
                                let (mx, my, mw, mh) = st.map_last_rect;
                                let map_rect = ratatui::layout::Rect::new(mx, my, mw, mh);
                                if let Some((lon, lat)) =
                                    crate::widgets::p100_map::screen_to_lon_lat(map_rect, &st, col, row)
                                {
                                    if let Some(pin) = st.whiteboard.add_draft_point(lon, lat) {
                                        let _ = st.whiteboard.save_scene();
                                        st.live_status = format!(
                                            "IGNE EKLENDI: {} ({:.3}N, {:.3}E)",
                                            pin.name, lat, lon
                                        );
                                    } else {
                                        st.live_status = format!(
                                            "NOKTA #{}: {:.3}N, {:.3}E (Enter: Bitir | Bksp: Geri Al)",
                                            st.whiteboard.draft_points.len(),
                                            lat,
                                            lon
                                        );
                                    }
                                    self.ctrl.audio.play(SoundEffect::Blip);
                                }
                            } else {
                                st.hit_tester.on_drag_start(col, row);
                                if st.active_view == ActiveView::Dashboard {
                                    st.active_tile = 0;
                                }
                            }
                        }
                        HitTarget::SelectSdrNode(idx) => {
                            if idx < st.sdr_nodes.len() {
                                st.sigint_focus = 0;
                                if let Some(pos) = ArgusController::filtered_sdr_indices(&st)
                                    .iter()
                                    .position(|&i| i == idx)
                                {
                                    st.sdr_scroll = pos;
                                }
                                st.active_sdr_idx = idx;
                                if is_double_click && !st.is_radio_playing {
                                    st.is_radio_playing = true;
                                    ArgusController::sync_radio_state(&self.ctrl.audio, &st);
                                }
                                self.ctrl.audio.play(SoundEffect::Click);
                            }
                        }
                        HitTarget::SdrNodeList => {
                            st.sigint_focus = 0;
                        }
                        HitTarget::ToggleSdrAutoFailover => {
                            st.sdr_auto_failover = !st.sdr_auto_failover;
                            st.sdr_status = if st.sdr_auto_failover {
                                "OTO-GECIS ACIK: Yanit vermeyen alicidan siradakine gecilir".to_string()
                            } else {
                                "ALICI KILITLI: Secili alicida uzun sureli baglanti denenecek".to_string()
                            };
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::InspectorAction(act_id) => {
                            match act_id {
                                0 => ArgusController::focus_selected_on_map(&mut st),
                                1 => ArgusController::toggle_selected_follow(&mut st),
                                2 => ArgusController::toggle_selected_watchlist(&mut st),
                                3 => {
                                    let _ = st.export_intelligence_report();
                                }
                                _ => {}
                            }
                            self.ctrl.audio.play(SoundEffect::Blip);
                        }
                        HitTarget::RegionPreset(p_idx) => {
                            ArgusController::apply_region_preset(&mut st, p_idx);
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::OpenWebMap => {
                            ArgusController::launch_web_map(&mut st);
                            self.ctrl.audio.play(SoundEffect::Blip);
                        }
                        HitTarget::ExportReport => {
                            let _ = st.export_intelligence_report();
                            self.ctrl.audio.play(SoundEffect::Blip);
                        }
                        HitTarget::SortColumn(tile_idx, col) => {
                            if tile_idx == 20 {
                                if st.air_sort_col == col {
                                    st.air_sort_asc = !st.air_sort_asc;
                                } else {
                                    st.air_sort_col = col;
                                    st.air_sort_asc = false;
                                }
                                st.air_scroll = 0;
                                st.sync_air_selection();
                            } else if tile_idx == 21 {
                                if st.sea_sort_col == col {
                                    st.sea_sort_asc = !st.sea_sort_asc;
                                } else {
                                    st.sea_sort_col = col;
                                    st.sea_sort_asc = false;
                                }
                                st.sea_scroll = 0;
                                ArgusController::sync_sea_selection(&mut st);
                            }
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::SearchToggle => {
                            st.is_search_active = !st.is_search_active;
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::SearchClear => {
                            st.search_query.clear();
                            st.is_search_active = false;
                            ArgusController::sync_active_view_after_search(&mut st);
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::HelpButton => {
                            ArgusController::open_help_dialog(&mut st);
                            self.ctrl.audio.play(SoundEffect::Blip);
                        }
                        HitTarget::FeedHealthModal => {
                            ArgusController::open_feed_health_dialog(&mut st);
                            self.ctrl.audio.play(SoundEffect::Blip);
                        }
                        HitTarget::CommandPaletteOpen => {
                            st.command_palette.is_open = !st.command_palette.is_open;
                            st.command_palette.query.clear();
                            st.command_palette.selected_idx = 0;
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::CommandPaletteItem(idx) => {
                            let entries = build_palette_entries(&st);
                            if let Some(entry) = entries.into_iter().nth(idx) {
                                self.execute_palette_command(&mut st, entry.command);
                                self.ctrl.audio.play(SoundEffect::Blip);
                            }
                        }
                        HitTarget::GeoGoToInput => {
                            st.geoint_goto_active = true;
                            st.geoint_goto_input.clear();
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::TableRow(tile_idx, row_idx) => {
                            if st.active_view == ActiveView::Dashboard {
                                st.active_tile = match tile_idx {
                                    1 | 4 | 52 => 1,
                                    2 => 2,
                                    3 | 50 | 54 => 3,
                                    30 => 4,
                                    _ => st.active_tile,
                                };
                            }
                            ArgusController::select_item_for_inspector(&mut st, tile_idx, row_idx);
                            if is_double_click && ArgusController::open_item_dossier(&mut st, tile_idx, row_idx) {
                                self.ctrl.audio.play(SoundEffect::Blip);
                            } else {
                                self.ctrl.audio.play(SoundEffect::Click);
                            }
                        }
                        HitTarget::AlertItem(alert_idx) => {
                            if st.active_view == ActiveView::Dashboard {
                                st.active_tile = 6;
                            }
                            let (alerts_rev, _) = ArgusController::filtered_alerts_and_fusions(&st);
                            if let Some(pos) = alerts_rev.iter().position(|&i| i == alert_idx) {
                                st.alert_scroll = pos;
                            }
                            if let Some(sfx) = ArgusController::handle_alert_click(&mut st, alert_idx, is_double_click) {
                                self.ctrl.audio.play(sfx);
                            }
                        }
                        HitTarget::FusionAlert(fc_idx) => {
                            if st.active_view == ActiveView::Dashboard {
                                st.active_tile = 6;
                            }
                            let (alerts_rev, fusions) = ArgusController::filtered_alerts_and_fusions(&st);
                            if let Some(fpos) = fusions.iter().position(|&i| i == fc_idx) {
                                st.alert_scroll = alerts_rev.len().saturating_add(fpos);
                            }
                            if ArgusController::focus_fusion_cluster(&mut st, fc_idx, is_double_click) {
                                self.ctrl.audio.play(SoundEffect::Blip);
                            } else {
                                self.ctrl.audio.play(SoundEffect::Click);
                            }
                        }
                        HitTarget::StraitGate(idx) => {
                            if let Some(g) = st.strait_gates.get(idx).cloned() {
                                st.follow_target_id = None;
                                st.map_center_lat = g.center_lat;
                                st.map_center_lon = g.center_lon;
                                st.map_zoom = 5.5;
                                st.live_status = format!(
                                    "BOGAZ ODAK: {} ({}:{} {}:{})",
                                    g.name, g.fwd_label, g.fwd_count, g.rev_label, g.rev_count
                                );
                                self.ctrl.audio.play(SoundEffect::Click);
                            }
                        }
                        HitTarget::FlashAlertFocus => {
                            if let Some(f) = st.active_flash_alert.clone() {
                                if let Some(cur) = &mut st.active_flash_alert {
                                    cur.acked = true;
                                }
                                st.follow_target_id = None;
                                st.map_center_lat = f.lat;
                                st.map_center_lon = f.lon;
                                st.map_zoom = st.map_zoom.max(4.5);
                                if let Some(tid) = f.target_id.as_deref() {
                                    let cleaned = if let Some(rest) = tid.strip_prefix("AAR:") {
                                        Some(rest.split(':').next().unwrap_or(rest))
                                    } else if let Some(rest) = tid.strip_prefix("STS:") {
                                        Some(rest.split(':').next().unwrap_or(rest))
                                    } else if let Some(rest) = tid.strip_prefix("BASE:") {
                                        Some(rest.rsplit(':').next().unwrap_or(rest))
                                    } else if let Some(rest) = tid.strip_prefix("ANOM:") {
                                        Some(rest)
                                    } else if tid.starts_with("MASINT:")
                                        || tid.starts_with("ACLED:")
                                        || tid.starts_with("FUZ:")
                                        || tid.starts_with("SYS:")
                                        || tid.starts_with("BGP:")
                                    {
                                        None
                                    } else {
                                        Some(tid)
                                    };
                                    if let Some(raw_id) = cleaned.filter(|s| !s.is_empty()) {
                                        st.selected_target_id = Some(raw_id.to_string());
                                    }
                                }
                                st.set_view(ActiveView::Dashboard);
                                self.ctrl.audio.play(SoundEffect::Blip);
                            }
                        }
                        HitTarget::FlashAlertAck => {
                            if let Some(f) = &mut st.active_flash_alert {
                                f.acked = true;
                            }
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::DvrStep(step) => {
                            st.dvr.step_offset(step);
                            st.live_status = if st.dvr.replay_offset_mins == 0 && st.dvr.active_archive.is_none() {
                                "DVR: CANLI AKIS".to_string()
                            } else {
                                format!("DVR REPLAY: -{} dakika", st.dvr.replay_offset_mins)
                            };
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::DvrPlayToggle => {
                            st.dvr.toggle_play();
                            st.live_status = if st.dvr.is_playing {
                                format!("DVR OYNATILIYOR ({}x │ -{}dk)", st.dvr.play_speed, st.dvr.replay_offset_mins)
                            } else {
                                "DVR DURAKLATILDI".to_string()
                            };
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::DvrSpeedCycle => {
                            st.dvr.cycle_speed();
                            st.live_status = format!("DVR OYNATMA HIZI: {}x", st.dvr.play_speed);
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::DvrCycleArchive => {
                            if let Some(arch) = st.dvr.cycle_archive_in(std::path::Path::new("recordings")) {
                                st.live_status = format!("DVR ARSIV: {} ({} kare)", arch, st.dvr.snapshots.len());
                            } else {
                                st.live_status = "DVR: CANLI AKIS MODUNA DONULDU".to_string();
                            }
                            self.ctrl.audio.play(SoundEffect::Blip);
                        }
                        HitTarget::DvrTrackHistoryToggle => {
                            st.dvr.show_track_history = !st.dvr.show_track_history;
                            st.live_status = if st.dvr.show_track_history {
                                "DVR GUNLUK HEDEF ROTA IZI ACIK".to_string()
                            } else {
                                "DVR GUNLUK HEDEF ROTA IZI KAPALI".to_string()
                            };
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::RulerSetPinA => {
                            let pin_a = ArgusController::resolve_ruler_pin(&mut st);
                            let lbl_a = pin_a.2.clone();
                            if let Some(ruler) = &mut st.tactical_ruler {
                                ruler.pin_a = pin_a;
                            } else {
                                st.tactical_ruler = Some(TacticalRuler {
                                    pin_a,
                                    pin_b: None,
                                    threat_ring_km: None,
                                });
                            }
                            st.live_status = format!("CETVEL PIN-A: {}", lbl_a);
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::RulerSetPinB => {
                            let pin_b = ArgusController::resolve_ruler_pin(&mut st);
                            let lbl_b = pin_b.2.clone();
                            let st_lat = st.station_lat;
                            let st_lon = st.station_lon;
                            if let Some(ruler) = &mut st.tactical_ruler {
                                ruler.pin_b = Some(pin_b);
                            } else {
                                st.tactical_ruler = Some(TacticalRuler {
                                    pin_a: (st_lat, st_lon, "ISTASYON".to_string()),
                                    pin_b: Some(pin_b),
                                    threat_ring_km: None,
                                });
                            }
                            st.live_status = format!("CETVEL PIN-B: {}", lbl_b);
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::RulerCycleRing => {
                            let st_lat = st.station_lat;
                            let st_lon = st.station_lon;
                            let (next_ring, pin_lbl) = {
                                let ruler = st.tactical_ruler.get_or_insert_with(|| TacticalRuler {
                                    pin_a: (st_lat, st_lon, "ISTASYON".to_string()),
                                    pin_b: None,
                                    threat_ring_km: None,
                                });
                                ruler.threat_ring_km = match ruler.threat_ring_km {
                                    None => Some(45.0),
                                    Some(r) if r < 100.0 => Some(160.0),
                                    Some(r) if r < 300.0 => Some(380.0),
                                    _ => None,
                                };
                                (ruler.threat_ring_km, ruler.pin_a.2.clone())
                            };
                            st.live_status = match next_ring {
                                Some(r) => format!("TEHDIT HALKASI: {:.0} km ({})", r, pin_lbl),
                                None => "TEHDIT HALKASI KAPALI".to_string(),
                            };
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::RulerClear => {
                            st.tactical_ruler = None;
                            st.live_status = "TAKTIK CETVEL TEMIZLENDI".to_string();
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::CycleSensorOptics => {
                            ArgusController::cycle_sensor_optics(&mut st);
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::CycleNearbyRadius => {
                            ArgusController::cycle_nearby_radius(&mut st);
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::SelectNearbyContact(idx) => {
                            ArgusController::select_nearby_contact(&mut st, idx);
                            self.ctrl.audio.play(SoundEffect::Blip);
                        }
                        HitTarget::ToggleCockpit => {
                            ArgusController::toggle_cockpit(&mut st);
                            self.ctrl.audio.play(SoundEffect::Blip);
                        }
                        HitTarget::ToggleDrawMode => {
                            ArgusController::toggle_draw_mode(&mut st);
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::SelectDrawTool(tool_id) => {
                            st.whiteboard.tool = match tool_id {
                                0 => argus_core::whiteboard::DrawTool::Pin,
                                1 => argus_core::whiteboard::DrawTool::Route,
                                _ => argus_core::whiteboard::DrawTool::Geofence,
                            };
                            st.whiteboard.draft_points.clear();
                            st.live_status = format!("CIZIM ARACI: {}", st.whiteboard.tool.label());
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::FinishDraw => {
                            ArgusController::finish_whiteboard_draw(&mut st);
                            self.ctrl.audio.play(SoundEffect::Blip);
                        }
                        HitTarget::ExportGeoJson => {
                            ArgusController::export_whiteboard_geojson(&mut st);
                            self.ctrl.audio.play(SoundEffect::Blip);
                        }
                        HitTarget::AnalystBarOpen => {
                            st.analyst_bar_active = !st.analyst_bar_active;
                            if st.analyst_bar_active {
                                st.analyst_input.clear();
                            }
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::SigintSubTab(tab) => {
                            st.sigint_sub_tab = tab.min(2);
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::SelectWorldRadio(idx) => {
                            let autoplay = is_double_click || st.world_radio_playing || st.active_view != ActiveView::Sigint;
                            self.select_world_radio(&mut st, idx, autoplay);
                            self.ctrl.audio.play(if autoplay { SoundEffect::Blip } else { SoundEffect::Click });
                        }
                        HitTarget::WorldRadioStep(delta) => {
                            self.step_world_radio(&mut st, delta);
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::CycleDashboardLayout => {
                            ArgusController::cycle_dashboard_layout(&mut st);
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::DashboardDockTab(tab) => {
                            st.dashboard_dock_tab = tab.min(4);
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::ToggleGraphView => {
                            ArgusController::toggle_graph_view(&mut st);
                            self.ctrl.audio.play(SoundEffect::Blip);
                        }
                        HitTarget::GraphEdgeRow(idx) => {
                            st.graph_selected_edge = idx;
                            ArgusController::graph_pivot_edge(&mut st, idx);
                            self.ctrl.audio.play(SoundEffect::Blip);
                        }
                        HitTarget::GraphHopToggle => {
                            st.graph_max_hops = if st.graph_max_hops == 1 { 2 } else { 1 };
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::GraphExportStix => {
                            ArgusController::export_ontology_stix(&mut st);
                            self.ctrl.audio.play(SoundEffect::Blip);
                        }
                        HitTarget::OsintCiiCountry(idx) => {
                            ArgusController::focus_cii_country(&mut st, idx);
                            self.ctrl.audio.play(SoundEffect::Blip);
                        }
                        HitTarget::CyberPivotTrigger => {
                            self.spawn_cyber_pivot(&mut st);
                            self.ctrl.audio.play(SoundEffect::Blip);
                        }
                        HitTarget::CaseAddSelected => {
                            self.add_selected_to_case(&mut st);
                            self.ctrl.audio.play(SoundEffect::Blip);
                        }
                        HitTarget::CaseExport => {
                            ArgusController::export_case_bundle(&mut st);
                            self.ctrl.audio.play(SoundEffect::Blip);
                        }
                        HitTarget::ToggleNavRail => {
                            ArgusController::toggle_nav_rail(&mut st);
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::VaultSearchOpen => {
                            self.open_vault_search(&mut st);
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::VaultHitRow(idx) => {
                            st.vault_search_selected = idx;
                            ArgusController::select_vault_hit(&mut st, idx);
                            self.ctrl.audio.play(SoundEffect::Blip);
                        }
                        HitTarget::WorkbenchCaseRow(idx) => {
                            if idx < st.ach_cases.len() {
                                st.active_ach_case_idx = idx;
                                st.ach_cursor_row = 0;
                                st.ach_cursor_col = 0;
                                self.ctrl.audio.play(SoundEffect::Click);
                            }
                        }
                        HitTarget::WorkbenchAchCell(r, c) => {
                            self.workbench_toggle_ach_cell(&mut st, r, c);
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::WorkbenchNewCase => {
                            self.workbench_new_case(&mut st);
                            self.ctrl.audio.play(SoundEffect::Blip);
                        }
                        HitTarget::WorkbenchExportIcd203 => {
                            self.workbench_export_icd203(&mut st);
                            self.ctrl.audio.play(SoundEffect::Blip);
                        }
                        HitTarget::WorkbenchCycleAdmiraltySource => {
                            self.workbench_cycle_admiralty(&mut st, true);
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::WorkbenchCycleAdmiraltyInfo => {
                            self.workbench_cycle_admiralty(&mut st, false);
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::SystemOpsFeedRow(idx) => {
                            st.system_ops_scroll = idx;
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::SystemOpsTogglePause => {
                            ArgusController::system_ops_toggle_pause(&mut st);
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::SystemOpsRefreshFeed => {
                            ArgusController::system_ops_refresh_selected(&mut st);
                            self.ctrl.audio.play(SoundEffect::Blip);
                        }
                        HitTarget::SystemOpsRefreshAll => {
                            ArgusController::system_ops_refresh_all(&mut st);
                            self.ctrl.audio.play(SoundEffect::Blip);
                        }
                        HitTarget::OverpassScanTrigger => {
                            self.spawn_overpass_scan(&mut st);
                            self.ctrl.audio.play(SoundEffect::Blip);
                        }
                        HitTarget::GleifLookupTrigger => {
                            self.spawn_gleif_lookup(&mut st);
                            self.ctrl.audio.play(SoundEffect::Blip);
                        }
                        HitTarget::KiwiDfScanTrigger => {
                            self.spawn_kiwi_df_scan(&mut st);
                            self.ctrl.audio.play(SoundEffect::Blip);
                        }
                        HitTarget::CalcSubTab(tab) => {
                            st.suncalc.tab_mode = tab.min(1);
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        HitTarget::ToggleLanguage => {
                            ArgusController::toggle_language(&mut st);
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                    }
                }
            }
            MouseEventKind::Drag(MouseButton::Left) => {
                let mut st = self.ctrl.state.write();
                let (dx, dy) = st.hit_tester.on_drag_update(col, row);
                // Haritada fareyle sürükleyince (Pan)
                if (dx != 0 || dy != 0)
                    && !st.is_dialog_open
                    && !st.command_palette.is_open
                    && !st.analyst_bar_active
                    && !st.whiteboard.active
                    && (st.active_view == ActiveView::Geoint
                        || (st.active_view == ActiveView::Dashboard
                            && (st.active_tile == 0 || st.zoomed_tile == Some(0))))
                {
                    st.follow_target_id = None;
                    let zoom = st.map_zoom.max(0.1);
                    st.map_center_lon = (st.map_center_lon - (dx as f64) * 0.45 / zoom).clamp(-180.0, 180.0);
                    st.map_center_lat = (st.map_center_lat + (dy as f64) * 0.25 / zoom).clamp(-85.0, 85.0);
                }
            }
            MouseEventKind::Up(MouseButton::Left) => {
                let mut st = self.ctrl.state.write();
                st.hit_tester.on_drag_end();
            }
            MouseEventKind::ScrollUp => {
                let mut st = self.ctrl.state.write();
                if st.is_dialog_open {
                    st.dialog_scroll = st.dialog_scroll.saturating_sub(2);
                } else if st.active_view == ActiveView::AirTracks {
                    st.air_scroll = st.air_scroll.saturating_sub(2);
                } else if st.active_view == ActiveView::SeaTracks {
                    st.sea_scroll = st.sea_scroll.saturating_sub(2);
                } else if st.active_view == ActiveView::Masint {
                    if st.masint_tab == 4 {
                        st.alert_scroll = st.alert_scroll.saturating_sub(2);
                    } else {
                        st.radiation_scroll = st.radiation_scroll.saturating_sub(2);
                        st.geo_scroll = st.geo_scroll.saturating_sub(2);
                    }
                } else if st.active_view == ActiveView::Sigint {
                    if matches!(st.hit_tester.hit_test(col, row), Some(HitTarget::SdrNodeList) | Some(HitTarget::SelectSdrNode(_))) {
                        st.sdr_scroll = st.sdr_scroll.saturating_sub(2);
                    } else {
                        st.eam_scroll = st.eam_scroll.saturating_sub(2);
                    }
                } else if st.active_view == ActiveView::Osint {
                    st.news_scroll = st.news_scroll.saturating_sub(2);
                } else if st.active_view == ActiveView::Satint {
                    st.sat_scroll = st.sat_scroll.saturating_sub(2);
                } else if st.active_view == ActiveView::Cyberint {
                    st.cyber_scroll = st.cyber_scroll.saturating_sub(2);
                } else if st.active_view == ActiveView::Notepad {
                    st.notepad.scroll = st.notepad.scroll.saturating_sub(2);
                } else if st.active_view == ActiveView::SystemOps {
                    st.system_ops_scroll = st.system_ops_scroll.saturating_sub(2);
                } else if st.active_view == ActiveView::Workbench {
                    st.ach_cursor_row = st.ach_cursor_row.saturating_sub(1);
                } else if st.active_view == ActiveView::Geoint
                    || (st.active_view == ActiveView::Dashboard
                        && (st.active_tile == 0 || st.zoomed_tile == Some(0)))
                {
                    st.map_zoom = (st.map_zoom * 1.25).min(50.0);
                } else if st.active_view == ActiveView::Dashboard {
                    match st.active_tile {
                        1 => st.news_scroll = st.news_scroll.saturating_sub(2),
                        2 => st.target_scroll = st.target_scroll.saturating_sub(2),
                        3 => st.sat_scroll = st.sat_scroll.saturating_sub(2),
                        4 => st.eam_scroll = st.eam_scroll.saturating_sub(2),
                        6 => st.alert_scroll = st.alert_scroll.saturating_sub(2),
                        _ => {}
                    }
                }
            }
            MouseEventKind::ScrollDown => {
                let mut st = self.ctrl.state.write();
                if st.is_dialog_open {
                    let max = st.dialog_content.len().saturating_sub(1).min(u16::MAX as usize) as u16;
                    st.dialog_scroll = st.dialog_scroll.saturating_add(2).min(max);
                } else if st.active_view == ActiveView::AirTracks {
                    let max = ArgusController::visible_air_count(&mut st).saturating_sub(1);
                    st.air_scroll = st.air_scroll.saturating_add(2).min(max);
                } else if st.active_view == ActiveView::SeaTracks {
                    let max = ArgusController::visible_sea_indices(&mut st).len().saturating_sub(1);
                    st.sea_scroll = st.sea_scroll.saturating_add(2).min(max);
                } else if st.active_view == ActiveView::Masint {
                    if st.masint_tab == 4 {
                        let (alerts_rev, fusions) = ArgusController::filtered_alerts_and_fusions(&st);
                        let max = (alerts_rev.len() + fusions.len()).saturating_sub(1);
                        st.alert_scroll = st.alert_scroll.saturating_add(2).min(max);
                    } else if st.masint_tab == 2 {
                        let max = ArgusController::filtered_masint_tab_indices(&st, 2).len().saturating_sub(1);
                        st.radiation_scroll = st.radiation_scroll.saturating_add(2).min(max);
                    } else {
                        let max = ArgusController::filtered_masint_tab_indices(&st, st.masint_tab)
                            .len()
                            .saturating_sub(1);
                        st.geo_scroll = st.geo_scroll.saturating_add(2).min(max);
                    }
                } else if st.active_view == ActiveView::Sigint {
                    if matches!(st.hit_tester.hit_test(col, row), Some(HitTarget::SdrNodeList) | Some(HitTarget::SelectSdrNode(_))) {
                        let max = ArgusController::filtered_sdr_indices(&st).len().saturating_sub(1);
                        st.sdr_scroll = st.sdr_scroll.saturating_add(2).min(max);
                    } else {
                        let max = st.eam_messages.len().saturating_sub(1);
                        st.eam_scroll = st.eam_scroll.saturating_add(2).min(max);
                    }
                } else if st.active_view == ActiveView::Osint {
                    let max = if st.news_filter == 5 {
                        ArgusController::filtered_acled_indices(&st).len()
                    } else {
                        ArgusController::filtered_news_indices(&st).len()
                    }
                    .saturating_sub(1);
                    st.news_scroll = st.news_scroll.saturating_add(2).min(max);
                } else if st.active_view == ActiveView::Satint {
                    let max = ArgusController::filtered_sat_indices(&st).len().saturating_sub(1);
                    st.sat_scroll = st.sat_scroll.saturating_add(2).min(max);
                } else if st.active_view == ActiveView::Cyberint {
                    let max = ArgusController::filtered_cyber_indices(&st).len().saturating_sub(1);
                    st.cyber_scroll = st.cyber_scroll.saturating_add(2).min(max);
                } else if st.active_view == ActiveView::Notepad {
                    let max = st.notepad.content.lines().count().saturating_sub(1).min(u16::MAX as usize) as u16;
                    st.notepad.scroll = st.notepad.scroll.saturating_add(2).min(max);
                } else if st.active_view == ActiveView::SystemOps {
                    let max = st.feed_health.len().saturating_sub(1);
                    st.system_ops_scroll = st.system_ops_scroll.saturating_add(2).min(max);
                } else if st.active_view == ActiveView::Workbench {
                    let max = st
                        .ach_cases
                        .get(st.active_ach_case_idx)
                        .map(|c| c.evidence.len().saturating_sub(1))
                        .unwrap_or(0);
                    st.ach_cursor_row = st.ach_cursor_row.saturating_add(1).min(max);
                } else if st.active_view == ActiveView::Geoint
                    || (st.active_view == ActiveView::Dashboard
                        && (st.active_tile == 0 || st.zoomed_tile == Some(0)))
                {
                    st.map_zoom = (st.map_zoom / 1.25).max(0.25);
                } else if st.active_view == ActiveView::Dashboard {
                    match st.active_tile {
                        1 => {
                            let max = ArgusController::filtered_news_indices(&st).len().saturating_sub(1);
                            st.news_scroll = st.news_scroll.saturating_add(2).min(max);
                        }
                        2 => {
                            let max = ArgusController::filtered_prox_indices(&mut st).len().saturating_sub(1);
                            st.target_scroll = st.target_scroll.saturating_add(2).min(max);
                        }
                        3 => {
                            let max = ArgusController::filtered_sat_indices(&st).len().saturating_sub(1);
                            st.sat_scroll = st.sat_scroll.saturating_add(2).min(max);
                        }
                        4 => {
                            let max = st.eam_messages.len().saturating_sub(1);
                            st.eam_scroll = st.eam_scroll.saturating_add(2).min(max);
                        }
                        6 => {
                            let (alerts_rev, fusions) = ArgusController::filtered_alerts_and_fusions(&st);
                            let max = (alerts_rev.len() + fusions.len()).saturating_sub(1);
                            st.alert_scroll = st.alert_scroll.saturating_add(2).min(max);
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }

}
