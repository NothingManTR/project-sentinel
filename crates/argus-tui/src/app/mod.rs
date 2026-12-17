mod keys;
mod mouse;

use crate::audio::SoundEffect;
use crate::photo_ui::PhotoRenderCtx;
use crate::ui::render_main_ui;
use argus_core::mouse::HitTarget;
use argus_core::types::{AircraftMediaStatus, Domain};
use argus_runtime::ArgusController;
use crossterm::event::{self, Event, KeyEventKind, MouseEventKind};
use ratatui::backend::Backend;
use ratatui::Terminal;
use ratatui_image::picker::Picker;
use std::ops::Deref;
use std::time::{Duration, Instant};

pub struct App {
    pub ctrl: ArgusController,
    pub photo_ctx: PhotoRenderCtx,
    pub should_quit: bool,
    last_click_time: Instant,
    last_click_target: Option<HitTarget>,
}

impl Deref for App {
    type Target = ArgusController;
    fn deref(&self) -> &Self::Target {
        &self.ctrl
    }
}

impl App {
    pub fn new(ctrl: ArgusController, picker: Picker) -> Self {
        Self {
            ctrl,
            photo_ctx: PhotoRenderCtx::new(picker),
            should_quit: false,
            last_click_time: Instant::now(),
            last_click_target: None,
        }
    }

    pub async fn run<B: Backend>(&mut self, terminal: &mut Terminal<B>) -> anyhow::Result<()> {
        let poll_wait = Duration::from_millis(80);
        let mut needs_redraw = true;
        let mut data_dirty = false;
        let mut last_redraw = Instant::now();
        let mut last_dvr_tick = Instant::now();
        let mut last_flap_tick = Instant::now();
        let mut last_vault_sync = Instant::now();
        let mut last_events_ver = u64::MAX;
        let mut last_sdr_status = String::new();
        let mut last_wf_len = usize::MAX;
        let mut last_sat_len = usize::MAX;
        let mut radio_active;
        let mut cockpit_active;

        loop {
            if self.should_quit {
                break;
            }

            let mut pending_notif_dispatch = None;
            {
                let mut st = self.ctrl.state.write();

                if st.dvr.is_playing && last_dvr_tick.elapsed() >= Duration::from_millis(700) {
                    if st.dvr.advance_playback() {
                        needs_redraw = true;
                    }
                    last_dvr_tick = Instant::now();
                }

                if !st.pending_notifications.is_empty() {
                    let desktop_on = st.config.notifications.desktop_enabled;
                    let webhook = st.config.notifications.webhook_url.clone();
                    let batch: Vec<_> = st.pending_notifications.drain(..).collect();
                    pending_notif_dispatch = Some((batch, desktop_on, webhook));
                }

                if st.hud_flap_frame > 0 && last_flap_tick.elapsed() >= Duration::from_millis(65) {
                    st.hud_flap_frame = st.hud_flap_frame.saturating_sub(1);
                    last_flap_tick = Instant::now();
                    needs_redraw = true;
                }

                radio_active = st.is_radio_playing || st.world_radio_playing;
                cockpit_active = st.active_view == argus_core::types::ActiveView::Cockpit;
                if st.total_events_received != last_events_ver
                    || st.waterfall_data.len() != last_wf_len
                    || st.satellites.len() != last_sat_len
                    || st.sdr_status != last_sdr_status
                {
                    last_events_ver = st.total_events_received;
                    last_wf_len = st.waterfall_data.len();
                    last_sat_len = st.satellites.len();
                    last_sdr_status.clone_from(&st.sdr_status);
                    if st.nearby_radius_km.is_some() {
                        ArgusController::refresh_nearby_contacts(&mut st);
                    }
                    data_dirty = true;
                }

                if last_vault_sync.elapsed() >= Duration::from_secs(15) {
                    last_vault_sync = Instant::now();
                    self.ctrl.sync_vault_snapshot(&mut st);
                }

                if let Some(d_icao) = st.dialog_aircraft_icao.clone() {
                    ArgusController::spawn_aircraft_photo(&self.ctrl.state, &mut st, &d_icao);
                    if let Some(t) = st
                        .inspected_target()
                        .filter(|t| t.id.eq_ignore_ascii_case(&d_icao))
                    {
                        ArgusController::spawn_flight_schedule(&self.ctrl.state, &mut st, &t);
                    }
                } else if !st.is_dialog_open
                    && !matches!(
                        st.selected_domain,
                        1 | 3 | 4 | 30 | 50 | 51 | 52 | 53 | 54 | 55 | 56
                    )
                {
                    if let Some(t) = st.inspected_target().filter(|t| t.domain == Domain::Air) {
                        let icao = t.id.to_lowercase();
                        if self.photo_ctx.last_inspector_icao.as_deref() != Some(&icao) {
                            self.photo_ctx.last_inspector_icao = Some(icao.clone());
                            self.photo_ctx.inspector_changed_at = Instant::now();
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
                                needs_redraw = true;
                            }
                        } else if self.photo_ctx.inspector_changed_at.elapsed()
                            >= Duration::from_millis(350)
                        {
                            if !st.aircraft_photo_cache.contains_key(&icao)
                                && !st.inflight_photo_icaos.contains(&icao)
                            {
                                ArgusController::spawn_aircraft_photo(&self.ctrl.state, &mut st, &icao);
                                needs_redraw = true;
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
            }
            if let Some((batch, desktop_on, webhook)) = pending_notif_dispatch {
                self.ctrl.audio.play(SoundEffect::Alert);
                ArgusController::dispatch_notifications(batch, desktop_on, webhook);
            }

            let since = last_redraw.elapsed();
            let should_draw = needs_redraw
                || (data_dirty
                    && since >= Duration::from_millis(if radio_active { 200 } else { 500 }))
                || (cockpit_active && since >= Duration::from_millis(250))
                || since >= Duration::from_millis(1000);

            if should_draw {
                let clear_before_draw = {
                    let mut st = self.ctrl.state.write();
                    std::mem::take(&mut st.force_terminal_clear)
                };
                if clear_before_draw {
                    terminal.clear()?;
                }
                terminal.draw(|frame| {
                    let mut lock = self.ctrl.state.write();
                    render_main_ui(frame, &mut lock, &mut self.photo_ctx);
                })?;
                needs_redraw = self.ctrl.state.read().force_terminal_clear;
                data_dirty = false;
                last_redraw = Instant::now();
            }

            let wait = if needs_redraw {
                Duration::from_millis(8)
            } else {
                poll_wait
            };
            if event::poll(wait)? {
                loop {
                    match event::read()? {
                        Event::Key(key) if key.kind == KeyEventKind::Press => {
                            self.handle_key(key.code, key.modifiers).await;
                            needs_redraw = true;
                        }
                        Event::Mouse(mouse) => {
                            if !matches!(mouse.kind, MouseEventKind::Moved) {
                                self.handle_mouse(mouse).await;
                                needs_redraw = true;
                            }
                        }
                        Event::Resize(_, _) => {
                            needs_redraw = true;
                        }
                        _ => {}
                    }
                    if self.should_quit || !event::poll(Duration::ZERO)? {
                        break;
                    }
                }
            }
        }

        Ok(())
    }
}
