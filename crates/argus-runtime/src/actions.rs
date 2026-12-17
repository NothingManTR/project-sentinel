use crate::bootstrap::ArgusController;
use crate::audio::{AudioManager, SoundEffect};
use crate::palette::PaletteCommand;
use argus_core::state::AppState;
use argus_core::types::{
    ActiveView, AircraftMediaStatus, Domain, PendingNotification, TargetTrack, ThreatSeverity,
};
use chrono::Utc;
use parking_lot::RwLock;
use std::sync::Arc;

impl ArgusController {
    pub fn spawn_flight_schedule(
        state_arc: &Arc<RwLock<AppState>>,
        st: &mut AppState,
        track: &TargetTrack,
    ) {
        let cs = track.callsign.trim().to_uppercase();
        if cs.len() < 3 || cs == track.id.to_uppercase() {
            return;
        }
        if st.flight_schedule_cache.contains_key(&cs) || !st.inflight_schedule_keys.insert(cs.clone())
        {
            return;
        }
        let known_route = track.destination.clone();
        let fa_key = st.config.api_keys.flightaware_key.clone();
        let state_arc = Arc::clone(state_arc);
        tokio::spawn(async move {
            let res = argus_ingest::flight_schedule::fetch_flight_schedule(
                &cs,
                known_route.as_deref(),
                fa_key.as_deref(),
            )
            .await;
            let mut lock = state_arc.write();
            lock.inflight_schedule_keys.remove(&cs);
            if let Some(info) = res {
                if lock.flight_schedule_cache.len() >= 128 {
                    lock.flight_schedule_cache.clear();
                }
                lock.flight_schedule_cache.insert(cs, info);
                lock.total_events_received = lock.total_events_received.wrapping_add(1);
            }
        });
    }


    pub fn is_ai_dialog_title(title: &str) -> bool {
        title.contains("AI ANALIZ")
    }

    pub fn append_dialog_to_notepad(st: &mut AppState) {
        let stamp = Utc::now().format("%Y-%m-%d %H:%M:%S UTC").to_string();
        let exported = format!(
            "\n--- [{}] {} ---\n{}\n",
            stamp,
            st.dialog_title,
            st.dialog_content.join("\n")
        );
        let prev_active = st.notepad.active_file.clone();
        if prev_active == "notes.txt" {
            st.notepad.content.push_str(&exported);
            st.save_notepad();
        } else {
            let prev_content = st.notepad.content.clone();
            st.notepad.active_file = "notes.txt".to_string();
            let mut base = std::fs::read_to_string("notes.txt").unwrap_or_default();
            base.push_str(&exported);
            st.notepad.content = base;
            st.save_notepad();
            st.notepad.active_file = prev_active;
            st.notepad.content = prev_content;
        }
        st.dialog_content
            .push("[*] RAPOR notes.txt DOSYASINA AKTARILDI".to_string());
    }

    pub fn run_notepad_action(st: &mut AppState, act: usize) {
        let is_readonly_html = st.notepad.active_file.ends_with(".html");
        match act {
            0 => {
                if is_readonly_html {
                    st.notepad.status_message = "Salt okunur HTML dosyasi duzenlenemez".to_string();
                    return;
                }
                st.save_notepad();
            }
            1 => {
                if is_readonly_html {
                    st.notepad.status_message = "Salt okunur HTML dosyasi duzenlenemez".to_string();
                    return;
                }
                let stamp = format!("\n[{}] ", Utc::now().format("%H:%M %d/%m/%Y UTC"));
                st.notepad.content.push_str(&stamp);
            }
            2 => {
                if is_readonly_html {
                    st.notepad.status_message = "Salt okunur HTML dosyasi duzenlenemez".to_string();
                    return;
                }
                if let Some(t) = st.inspected_target() {
                    let line = format!(
                        "\n- [{}] {} ({}) @ {:.3}N, {:.3}E | Hiz:{:.0}kt | {}\n",
                        Utc::now().format("%H:%M UTC"),
                        t.callsign,
                        t.id,
                        t.geo.lat,
                        t.geo.lon,
                        t.speed_kts.unwrap_or(0.0),
                        t.info
                    );
                    st.notepad.content.push_str(&line);
                    st.notepad.status_message = format!("Hedef eklendi: {}", t.callsign);
                } else {
                    st.notepad.status_message = "Eklenecek secili hedef bulunmuyor".to_string();
                }
            }
            3 => {
                let _ = st.create_new_notepad_file();
            }
            4 => {
                let _ = st.export_html_briefing_deck();
            }
            5 => {
                let _ = st.delete_selected_notepad_file();
            }
            _ => {}
        }
    }

    pub fn spawn_ai_sitrep(state_arc: &Arc<RwLock<AppState>>, st: &mut AppState, force_refresh: bool) {
        if st.ai_analysis_running {
            return;
        }
        let key_opt = st
            .config
            .api_keys
            .gemini_key
            .clone()
            .filter(|k| !k.trim().is_empty());
        let ollama_opt = st
            .config
            .api_keys
            .ollama_url
            .clone()
            .filter(|u| !u.trim().is_empty());
        let ollama_model = st
            .config
            .api_keys
            .ollama_model
            .clone()
            .filter(|m| !m.trim().is_empty())
            .unwrap_or_else(|| "llama3.2".to_string());

        if key_opt.is_none() && ollama_opt.is_none() {
            st.open_dialog(
                "AI ANALIZ ARACI (GEMINI / YEREL OLLAMA KURULUM)",
                vec![
                    "=== GEMINI API VEYA YEREL OLLAMA GEREKLI ===".to_string(),
                    "1) Gemini Bulut icin config.toml [api_keys] altina:".to_string(),
                    "   gemini_key = \"AIza...\"".to_string(),
                    "2) Veya %100 cevrimdisi Yerel Ollama (W-6) icin:".to_string(),
                    "   ollama_url = \"http://127.0.0.1:11434\"".to_string(),
                    "   ollama_model = \"llama3.2\"".to_string(),
                    "   (veya export ARGUS_OLLAMA_URL=\"http://127.0.0.1:11434\")".to_string(),
                ],
            );
            return;
        }

        let backend_lbl = if key_opt.is_some() { "GEMINI AI" } else { "OLLAMA AI" };
        let speaker_lbl = if key_opt.is_some() { "GEMINI" } else { "OLLAMA" };

        if !force_refresh {
            if let Some((ts, rep)) = &st.ai_last_report {
                let mut lines: Vec<String> = rep.lines().map(|l| l.to_string()).collect();
                lines.push(format!(
                    "[*] Onbellek raporu ({} UTC) — Yenile:[R] │ Mod:[1-6] │ Takip Sorusu:[F]",
                    ts.format("%H:%M")
                ));
                st.open_dialog(
                    format!("{} ANALIZ RAPORU ({} UTC)", backend_lbl, ts.format("%H:%M")),
                    lines,
                );
                return;
            }
        }

        let model_opt = st.config.api_keys.gemini_model.clone();
        let prompt = argus_ingest::gemini_intel::build_mode_prompt(st, st.ai_mode, &st.ai_custom_prompt);
        let mode_label = match st.ai_mode {
            1 => "MOD 2: SECILI HEDEF",
            2 => "MOD 3: BOLGESEL KRIZ",
            3 => "MOD 4: OZEL SORU",
            4 => "MOD 5: KIRMIZI HUCRE",
            5 => "MOD 6: DELTA DEGISIM",
            _ => "MOD 1: FLASHPOINT",
        };
        st.ai_analysis_running = true;
        st.ai_followup_input_active = false;
        st.live_status = format!("{} ({}) OLUSTURULUYOR...", backend_lbl, mode_label);

        let state_arc = Arc::clone(state_arc);
        tokio::spawn(async move {
            let res = if let Some(api_key) = key_opt {
                argus_ingest::gemini_intel::generate_ai_sitrep(
                    &api_key,
                    model_opt.as_deref(),
                    &prompt,
                )
                .await
            } else if let Some(url) = ollama_opt {
                argus_ingest::gemini_intel::generate_ollama_sitrep(&url, &ollama_model, &prompt).await
            } else {
                Err(anyhow::anyhow!("AI backend tanimli degil"))
            };
            let mut lock = state_arc.write();
            lock.ai_analysis_running = false;
            match res {
                Ok(report) => {
                    let now = Utc::now();
                    let title = format!("{} ANALIZ RAPORU ({} UTC)", backend_lbl, now.format("%H:%M"));
                    let saved_path = lock.auto_save_ai_report_markdown(&title, &report);
                    lock.ai_last_report = Some((now, report.clone()));
                    lock.ai_conversation.clear();
                    lock.ai_conversation.push((speaker_lbl.to_string(), report.clone()));
                    lock.live_status = format!(
                        "{} SITREP HAZIR ([F] ile takip sorusu sorabilirsiniz)",
                        backend_lbl
                    );
                    let mut lines: Vec<String> = report.lines().map(|l| l.to_string()).collect();
                    if let Some(p) = saved_path {
                        lines.push(format!("[*] Otomatik arsivlendi: {}", p));
                    }
                    lock.open_dialog(title, lines);
                }
                Err(e) => {
                    lock.live_status = format!("{} HATA", backend_lbl);
                    lock.open_dialog(
                        format!("{} ANALIZ HATASI", backend_lbl),
                        vec![
                            "=== API ISTEGI BASARISIZ ===".to_string(),
                            format!("Detay: {:#}", e),
                        ],
                    );
                }
            }
            lock.total_events_received = lock.total_events_received.wrapping_add(1);
        });
    }

    pub fn spawn_ai_followup(
        state_arc: &Arc<RwLock<AppState>>,
        st: &mut AppState,
        question: String,
    ) {
        let q = question.trim().to_string();
        if q.is_empty() || st.ai_analysis_running {
            return;
        }
        let key_opt = st
            .config
            .api_keys
            .gemini_key
            .clone()
            .filter(|k| !k.trim().is_empty());
        let ollama_opt = st
            .config
            .api_keys
            .ollama_url
            .clone()
            .filter(|u| !u.trim().is_empty());
        let ollama_model = st
            .config
            .api_keys
            .ollama_model
            .clone()
            .filter(|m| !m.trim().is_empty())
            .unwrap_or_else(|| "llama3.2".to_string());
        if key_opt.is_none() && ollama_opt.is_none() {
            st.live_status = "GEMINI API ANAHTARI VEYA OLLAMA URL TANIMLI DEGIL".to_string();
            return;
        }
        let speaker_lbl = if key_opt.is_some() { "GEMINI" } else { "OLLAMA" };

        let model_opt = st.config.api_keys.gemini_model.clone();
        let prompt = argus_ingest::gemini_intel::build_followup_prompt(st, &st.ai_conversation, &q);
        st.ai_conversation.push(("ANALIST".to_string(), q.clone()));
        st.dialog_content.push(String::new());
        st.dialog_content.push(format!("=== ANALIST TAKIP SORUSU ({} UTC) ===", Utc::now().format("%H:%M")));
        st.dialog_content.push(format!("> {}", q));
        st.dialog_content.push("[*] AI yaniti hazirlaniyor...".to_string());
        st.dialog_scroll = st.dialog_content.len().saturating_sub(12).min(u16::MAX as usize) as u16;
        st.ai_analysis_running = true;
        st.live_status = "AI TAKIP SORUSU YANITLANIYOR...".to_string();

        let state_arc = Arc::clone(state_arc);
        tokio::spawn(async move {
            let res = if let Some(api_key) = key_opt {
                argus_ingest::gemini_intel::generate_ai_sitrep(
                    &api_key,
                    model_opt.as_deref(),
                    &prompt,
                )
                .await
            } else if let Some(url) = ollama_opt {
                argus_ingest::gemini_intel::generate_ollama_sitrep(&url, &ollama_model, &prompt)
                    .await
            } else {
                Err(anyhow::anyhow!("AI backend tanimli degil"))
            };
            let mut lock = state_arc.write();
            lock.ai_analysis_running = false;
            let ai_dialog_active =
                lock.is_dialog_open && Self::is_ai_dialog_title(&lock.dialog_title);
            if ai_dialog_active
                && lock
                    .dialog_content
                    .last()
                    .is_some_and(|l| l.contains("hazirlaniyor"))
            {
                lock.dialog_content.pop();
            }
            match res {
                Ok(ans) => {
                    lock.ai_conversation.push((speaker_lbl.to_string(), ans.clone()));
                    if ai_dialog_active {
                        lock.dialog_content
                            .push(format!("--- {} ANALIST YANITI ---", speaker_lbl));
                        for line in ans.lines() {
                            lock.dialog_content.push(line.to_string());
                        }
                    }
                    let mut combined = String::new();
                    for (who, text) in &lock.ai_conversation {
                        if !combined.is_empty() {
                            combined.push_str("\n\n");
                        }
                        if who == "ANALIST" {
                            combined.push_str("=== ANALIST TAKIP SORUSU ===\n> ");
                            combined.push_str(text);
                        } else {
                            combined.push_str(text);
                        }
                    }
                    lock.ai_last_report = Some((Utc::now(), combined));
                    lock.live_status = format!("{} TAKIP YANITI EKLENDI", speaker_lbl);
                }
                Err(e) => {
                    if ai_dialog_active {
                        lock.dialog_content
                            .push(format!("[!] TAKIP SORUSU HATASI: {:#}", e));
                    }
                    lock.live_status = format!("{} TAKIP HATA", speaker_lbl);
                }
            }
            lock.total_events_received = lock.total_events_received.wrapping_add(1);
        });
    }

    pub fn spawn_aircraft_photo(state_arc: &Arc<RwLock<AppState>>, st: &mut AppState, icao: &str) {
        let key = icao.trim().to_lowercase();
        if key.len() < 4 {
            return;
        }
        let already_active = match &st.aircraft_media_status {
            AircraftMediaStatus::Ready(e) => e.icao.eq_ignore_ascii_case(&key),
            AircraftMediaStatus::NotFound { icao: n, .. } => n.eq_ignore_ascii_case(&key),
            _ => false,
        };
        if already_active && st.aircraft_photo_cache.contains_key(&key) {
            return;
        }
        if let Some(cached) = st.aircraft_photo_cache.get(&key).cloned() {
            if cached.image_bytes.is_some() {
                st.aircraft_media_status = AircraftMediaStatus::Ready(cached);
            } else {
                st.aircraft_media_status = AircraftMediaStatus::NotFound {
                    icao: key,
                    registration: cached.registration,
                    reason: cached.note,
                };
            }
            return;
        }
        if !st.inflight_photo_icaos.insert(key.clone()) {
            return;
        }
        st.aircraft_media_status = AircraftMediaStatus::Loading { icao: key.clone() };
        let state_arc = Arc::clone(state_arc);
        tokio::spawn(async move {
            let entry = argus_ingest::aircraft_photo::fetch_aircraft_photo(&key).await;
            let mut lock = state_arc.write();
            lock.inflight_photo_icaos.remove(&key);
            let has_img = entry.image_bytes.is_some();
            lock.store_aircraft_photo(entry.clone());
            if has_img {
                lock.aircraft_media_status = AircraftMediaStatus::Ready(entry);
            } else {
                lock.aircraft_media_status = AircraftMediaStatus::NotFound {
                    icao: key,
                    registration: entry.registration,
                    reason: entry.note,
                };
            }
            lock.total_events_received = lock.total_events_received.wrapping_add(1);
        });
    }


    pub fn toggle_map_aircraft_shapes(st: &mut AppState) {
        let next = st.map_icon_pack.next();
        st.map_icon_pack = next;
        st.map_aircraft_shapes = next != argus_core::types::MapIconPack::Classic;
        st.live_status = match next {
            argus_core::types::MapIconPack::Classic => {
                format!("SIMGE PAKETI: {}", next.label())
            }
            argus_core::types::MapIconPack::NerdFont => {
                format!(
                    "SIMGE PAKETI: {} | {}",
                    next.label(),
                    crate::icon_pack::bottom_legend(next, false)
                )
            }
            argus_core::types::MapIconPack::ArgusTactical => {
                if crate::icon_pack::tactical_font_installed() {
                    format!(
                        "SIMGE PAKETI: {} | {}",
                        next.label(),
                        crate::icon_pack::bottom_legend(next, false)
                    )
                } else {
                    "SIMGE PAKETI: ARGUS TAKTIK (Uyari: ArgusTactical.ttf ~/.local/share/fonts icinde bulunamadi)"
                        .to_string()
                }
            }
            argus_core::types::MapIconPack::Custom => {
                let (path, created) =
                    crate::icon_pack::ensure_and_reload_custom_icons();
                if created {
                    format!("SIMGE PAKETI: OZEL (Sablon olusturuldu: {})", path.display())
                } else {
                    format!("SIMGE PAKETI: OZEL (Yenilendi: {})", path.display())
                }
            }
        };
        let _ = st.save_session();
    }

    pub fn toggle_sdr_scanner(st: &mut AppState) {
        st.sdr_scanner_enabled = !st.sdr_scanner_enabled;
        if !st.sdr_scanner_enabled {
            st.sdr_scan_locked = false;
        }
        st.live_status = if st.sdr_scanner_enabled {
            "OTONOM HF BANT TARAYICI ACIK (Esik: >=11dB SNR)".to_string()
        } else {
            "OTONOM HF BANT TARAYICI KAPALI".to_string()
        };
    }

    pub fn toggle_sdr_vox(st: &mut AppState) {
        st.sdr_vox_enabled = !st.sdr_vox_enabled;
        st.live_status = if st.sdr_vox_enabled {
            "AKILLI VOX OTO-KAYIT ACIK (recordings/vox_*.wav)".to_string()
        } else {
            "AKILLI VOX OTO-KAYIT KAPALI".to_string()
        };
    }

    pub fn toggle_sdr_cw(st: &mut AppState) {
        st.sdr_cw_enabled = !st.sdr_cw_enabled;
        if !st.sdr_cw_enabled {
            st.sdr_cw_text.clear();
            st.sdr_cw_wpm = 0;
        }
        st.live_status = if st.sdr_cw_enabled {
            "CW MORZE COZUCU ACIK (600Hz Goertzel 5-40 WPM)".to_string()
        } else {
            "CW MORZE COZUCU KAPALI".to_string()
        };
    }

    pub fn toggle_sdr_record(st: &mut AppState) {
        st.sdr_recording = !st.sdr_recording;
        if !st.sdr_recording && !st.is_radio_playing {
            st.sdr_rec_path.clear();
        }
        st.live_status = if st.sdr_recording {
            "SDR WAV KAYDI ACIK (recordings/)".to_string()
        } else {
            "SDR WAV KAYDI KAPALI".to_string()
        };
    }

    pub fn sync_radio_state(audio: &AudioManager, st: &AppState) {
        audio.set_radio_playing(st.is_radio_playing);
    }

    /// Hava filtresi uygular; CENTCOM filtrelerinde mini-haritayi CENTCOM harekat alanina,
    /// Kuresel filtrelerde dunya geneline, TR/EUCOM filtresinde Turkiye/Avrupa'ya odaklar
    pub fn apply_air_filter(st: &mut AppState, idx: usize) {
        st.air_filter = idx.min(5);
        st.air_scroll = 0;
        st.follow_target_id = None;
        match st.air_filter {
            1 | 2 => {
                st.map_center_lat = 26.0;
                st.map_center_lon = 46.0;
                st.map_zoom = 2.0;
                st.live_status = "HAVA: CENTCOM HAREKAT ALANI (Levant / Irak / Korfez / Kizildeniz / Iran)".to_string();
            }
            0 | 3 => {
                st.map_center_lat = 15.0;
                st.map_center_lon = 10.0;
                st.map_zoom = 0.35;
                st.live_status = "HAVA: KURESEL GORUNUM (TUM DUNYA)".to_string();
            }
            4 => {
                st.map_center_lat = 44.0;
                st.map_center_lon = 22.0;
                st.map_zoom = 1.6;
                st.live_status = "HAVA: TURKIYE / EUCOM".to_string();
            }
            _ => {}
        }
    }

    pub fn step_scroll(cur: usize, delta: isize, max_pos: usize) -> usize {
        if delta < 0 {
            cur.min(max_pos).saturating_sub(delta.unsigned_abs())
        } else {
            cur.saturating_add(delta.unsigned_abs()).min(max_pos)
        }
    }

    pub fn visible_air_count(st: &mut AppState) -> usize {
        let q = st.search_query.to_lowercase();
        st.ensure_air_indices();
        if q.is_empty() {
            return st.cached_air_indices.len();
        }
        st.cached_air_indices
            .iter()
            .filter(|&&buf_idx| {
                st.air_targets.get(buf_idx).is_some_and(|t| {
                    t.callsign.to_lowercase().contains(&q)
                        || t.id.to_lowercase().contains(&q)
                        || t.operator_country.as_deref().unwrap_or("").to_lowercase().contains(&q)
                        || t.operator_branch.as_deref().unwrap_or("").to_lowercase().contains(&q)
                        || t.info.to_lowercase().contains(&q)
                })
            })
            .count()
    }

    pub fn visible_sea_indices(st: &mut AppState) -> Vec<(usize, usize)> {
        let q = st.search_query.to_lowercase();
        st.ensure_sea_indices();
        if q.is_empty() {
            return st
                .cached_sea_indices
                .iter()
                .enumerate()
                .map(|(orig_idx, &buf_idx)| (orig_idx, buf_idx))
                .collect();
        }
        st.cached_sea_indices
            .iter()
            .enumerate()
            .filter_map(|(orig_idx, &buf_idx)| {
                let t = st.sea_targets.get(buf_idx)?;
                if t.callsign.to_lowercase().contains(&q)
                    || t.id.to_lowercase().contains(&q)
                    || t.operator_country.as_deref().unwrap_or("").to_lowercase().contains(&q)
                    || t.operator_branch.as_deref().unwrap_or("").to_lowercase().contains(&q)
                    || t.info.to_lowercase().contains(&q)
                {
                    Some((orig_idx, buf_idx))
                } else {
                    None
                }
            })
            .collect()
    }

    pub fn vessel_at_visible(st: &mut AppState, pos: usize) -> Option<TargetTrack> {
        let visible = Self::visible_sea_indices(st);
        let &(_, buf_idx) = visible.get(pos)?;
        st.sea_targets.get(buf_idx).cloned()
    }

    pub fn sync_sea_selection(st: &mut AppState) {
        let visible = Self::visible_sea_indices(st);
        let max_pos = visible.len().saturating_sub(1);
        st.sea_scroll = st.sea_scroll.min(max_pos);
        st.selected_domain = 21;
        if let Some(&(orig_idx, buf_idx)) = visible.get(st.sea_scroll) {
            st.selected_row = orig_idx;
            st.selected_target_id = st.sea_targets.get(buf_idx).map(|t| t.id.clone());
        } else {
            st.selected_row = 0;
            st.selected_target_id = None;
        }
    }

    pub fn filtered_prox_indices(st: &mut AppState) -> Vec<usize> {
        let q = st.search_query.to_lowercase();
        st.ensure_proximity_indices();
        if q.is_empty() {
            return st.cached_prox_indices.clone();
        }
        st.cached_prox_indices
            .iter()
            .copied()
            .filter(|&buf_idx| {
                st.targets.get(buf_idx).is_some_and(|t| {
                    t.callsign.to_lowercase().contains(&q)
                        || t.id.to_lowercase().contains(&q)
                        || t.info.to_lowercase().contains(&q)
                })
            })
            .collect()
    }

    pub fn filtered_sat_indices(st: &AppState) -> Vec<usize> {
        let q = st.search_query.trim().to_lowercase();
        st.satellites
            .iter()
            .enumerate()
            .filter(|(_, sat)| {
                q.is_empty()
                    || sat.name.to_lowercase().contains(&q)
                    || sat.norad_id.to_string().contains(&q)
            })
            .map(|(i, _)| i)
            .collect()
    }

    pub fn filtered_cyber_indices(st: &AppState) -> Vec<usize> {
        let q = st.search_query.trim().to_lowercase();
        st.cyber_incidents
            .iter()
            .enumerate()
            .filter(|(_, inc)| {
                q.is_empty()
                    || inc.event_type.to_lowercase().contains(&q)
                    || inc.title.to_lowercase().contains(&q)
                    || inc.target.to_lowercase().contains(&q)
                    || inc.cve.as_deref().unwrap_or("").to_lowercase().contains(&q)
                    || inc.asn.as_deref().unwrap_or("").to_lowercase().contains(&q)
            })
            .map(|(i, _)| i)
            .collect()
    }

    pub fn filtered_sdr_indices(st: &AppState) -> Vec<usize> {
        let q = st.search_query.to_lowercase();
        st.sdr_nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| {
                q.is_empty()
                    || n.host_port.to_lowercase().contains(&q)
                    || n.location.to_lowercase().contains(&q)
                    || n.name.to_lowercase().contains(&q)
            })
            .map(|(i, _)| i)
            .collect()
    }

    pub fn filtered_masint_tab_indices(st: &AppState, tab: usize) -> Vec<usize> {
        let q = st.search_query.trim().to_lowercase();
        match tab {
            1 => st
                .firms_fires
                .iter()
                .enumerate()
                .filter(|(_, f)| {
                    q.is_empty()
                        || f.satellite.to_lowercase().contains(&q)
                        || f.acq_date.to_lowercase().contains(&q)
                        || format!("{:.2},{:.2}", f.lat, f.lon).contains(&q)
                })
                .map(|(i, _)| i)
                .collect(),
            2 => st
                .radiation_measurements
                .iter()
                .enumerate()
                .filter(|(_, rad)| {
                    q.is_empty()
                        || rad.id.to_string().contains(&q)
                        || rad.location_name.as_deref().unwrap_or("").to_lowercase().contains(&q)
                        || rad.unit.to_lowercase().contains(&q)
                })
                .map(|(i, _)| i)
                .collect(),
            3 => st
                .airspace_warnings
                .iter()
                .enumerate()
                .filter(|(_, aw)| {
                    q.is_empty()
                        || aw.kind.to_lowercase().contains(&q)
                        || aw.fir_or_zone.to_lowercase().contains(&q)
                        || aw.hazard.to_lowercase().contains(&q)
                        || aw.summary.to_lowercase().contains(&q)
                })
                .map(|(i, _)| i)
                .collect(),
            _ => st
                .earthquakes
                .iter()
                .enumerate()
                .filter(|(_, eq)| {
                    q.is_empty()
                        || eq.place.to_lowercase().contains(&q)
                        || eq.id.to_lowercase().contains(&q)
                })
                .map(|(i, _)| i)
                .collect(),
        }
    }

    pub fn filtered_alerts_and_fusions(st: &AppState) -> (Vec<usize>, Vec<usize>) {
        let q = st.search_query.trim().to_lowercase();
        let alerts_rev: Vec<usize> = st
            .alerts
            .iter()
            .enumerate()
            .filter(|(_, a)| {
                q.is_empty()
                    || a.domain.to_lowercase().contains(&q)
                    || a.message.to_lowercase().contains(&q)
                    || a.target_id.as_deref().unwrap_or("").to_lowercase().contains(&q)
            })
            .map(|(i, _)| i)
            .rev()
            .collect();
        let fusions: Vec<usize> = st
            .fusion_clusters
            .iter()
            .enumerate()
            .filter(|(_, fc)| {
                q.is_empty()
                    || fc.summary.to_lowercase().contains(&q)
                    || fc.domains.iter().any(|d| d.to_lowercase().contains(&q))
            })
            .map(|(i, _)| i)
            .collect();
        (alerts_rev, fusions)
    }

    pub fn filtered_notepad_indices(st: &AppState) -> Vec<usize> {
        let q = st.search_query.trim().to_lowercase();
        st.notepad
            .files
            .iter()
            .enumerate()
            .filter(|(_, f)| q.is_empty() || f.to_lowercase().contains(&q))
            .map(|(i, _)| i)
            .collect()
    }

    pub fn sync_active_view_after_search(st: &mut AppState) {
        match st.active_view {
            ActiveView::AirTracks => {
                st.air_scroll = 0;
                st.sync_air_selection();
            }
            ActiveView::SeaTracks => {
                st.sea_scroll = 0;
                Self::sync_sea_selection(st);
            }
            ActiveView::Osint => {
                let cat = st.news_filter;
                Self::apply_osint_category(st, cat);
            }
            ActiveView::Satint => {
                st.sat_scroll = 0;
                if let Some(&idx) = Self::filtered_sat_indices(st).first() {
                    st.selected_domain = 3;
                    st.selected_row = idx;
                }
            }
            ActiveView::Cyberint => {
                st.cyber_scroll = 0;
                if let Some(&idx) = Self::filtered_cyber_indices(st).first() {
                    st.selected_domain = 4;
                    st.selected_row = idx;
                }
            }
            ActiveView::Masint => {
                let tab = st.masint_tab;
                Self::apply_masint_tab(st, tab);
            }
            ActiveView::Sigint => {
                st.sdr_scroll = 0;
            }
            ActiveView::Dashboard => {
                st.target_scroll = 0;
            }
            ActiveView::Notepad => {
                if let Some(&idx) = Self::filtered_notepad_indices(st).first() {
                    st.select_notepad_file(idx);
                }
            }
            _ => {}
        }
    }

    pub fn open_inspected_dossier(st: &mut AppState) -> bool {
        let dom = st.selected_domain;
        let row = st.selected_row;
        if matches!(dom, 1 | 3 | 4 | 30 | 50 | 51 | 52 | 53 | 54 | 55 | 56) {
            return Self::open_item_dossier(st, dom, row);
        }
        if let Some(t) = st.inspected_target() {
            if t.domain == Domain::Air {
                Self::open_air_target_dossier(st, &t);
                return true;
            }
            if t.domain == Domain::Sea {
                Self::open_sea_target_dossier(st, &t);
                return true;
            }
            let pos_opt = st.targets.iter().position(|x| x.id == t.id);
            if let Some(pos) = pos_opt {
                return Self::open_item_dossier(st, 2, pos);
            }
        }
        false
    }

    pub fn filtered_news_indices(st: &AppState) -> Vec<usize> {
        let q_lower = st.search_query.to_lowercase();
        st.news
            .iter()
            .enumerate()
            .filter(|(_, item)| {
                let cat_ok = match st.news_filter {
                    1 => item.category.starts_with("P201"),
                    2 => item.category.starts_with("P202"),
                    3 => item.category.starts_with("P203"),
                    4 => item.category.starts_with("P204"),
                    _ => true,
                };
                let search_ok = q_lower.is_empty()
                    || item.title.to_lowercase().contains(&q_lower)
                    || item.source.to_lowercase().contains(&q_lower);
                cat_ok && search_ok
            })
            .map(|(idx, _)| idx)
            .collect()
    }

    pub fn filtered_acled_indices(st: &AppState) -> Vec<usize> {
        let q_lower = st.search_query.to_lowercase();
        st.acled_events
            .iter()
            .enumerate()
            .filter(|(_, ev)| {
                q_lower.is_empty()
                    || ev.country.to_lowercase().contains(&q_lower)
                    || ev.location.to_lowercase().contains(&q_lower)
                    || ev.event_type.to_lowercase().contains(&q_lower)
                    || ev.actor1.to_lowercase().contains(&q_lower)
                    || ev.notes.to_lowercase().contains(&q_lower)
            })
            .map(|(idx, _)| idx)
            .collect()
    }

    pub fn apply_osint_category(st: &mut AppState, cat: usize) {
        let cat = cat.min(5);
        st.news_filter = cat;
        st.news_scroll = 0;
        if cat == 5 {
            let first_idx = Self::filtered_acled_indices(st).first().copied().unwrap_or(0);
            Self::select_item_for_inspector(st, 52, first_idx);
            st.news_scroll = 0;
        } else {
            let first_idx = Self::filtered_news_indices(st).first().copied().unwrap_or(0);
            st.selected_domain = 1;
            st.selected_row = first_idx;
        }
    }

    pub fn apply_masint_tab(st: &mut AppState, tid: usize) {
        st.masint_tab = tid.min(4);
        st.geo_scroll = 0;
        st.radiation_scroll = 0;
        st.alert_scroll = 0;
        if st.masint_tab == 4 {
            let (alerts_rev, fusions) = Self::filtered_alerts_and_fusions(st);
            if let Some(&orig_idx) = alerts_rev.first() {
                let _ = Self::handle_alert_click(st, orig_idx, false);
            } else if let Some(&fc_idx) = fusions.first() {
                let _ = Self::focus_fusion_cluster(st, fc_idx, false);
            } else {
                st.selected_domain = 56;
                st.selected_row = 0;
            }
            return;
        }
        let dom = match st.masint_tab {
            1 => 51,
            2 => 53,
            3 => 54,
            _ => 50,
        };
        let first_idx = Self::filtered_masint_tab_indices(st, st.masint_tab)
            .first()
            .copied()
            .unwrap_or(0);
        Self::select_item_for_inspector(st, dom, first_idx);
    }

    pub fn focus_fusion_cluster(st: &mut AppState, fc_idx: usize, is_double_click: bool) -> bool {
        if fc_idx >= st.fusion_clusters.len() {
            return false;
        }
        st.follow_target_id = None;
        Self::select_item_for_inspector(st, 55, fc_idx);
        st.map_zoom = st.map_zoom.max(3.5);
        if let Some(fc) = st.fusion_clusters.get(fc_idx) {
            st.live_status = format!(
                "K-4 FUZYON KUMESI [Skor {}]: {:.2}N, {:.2}E ({})",
                fc.score,
                fc.lat,
                fc.lon,
                fc.domains.join("+")
            );
        }
        is_double_click && Self::open_item_dossier(st, 55, fc_idx)
    }

    pub fn handle_alert_click(
        st: &mut AppState,
        alert_idx: usize,
        is_double_click: bool,
    ) -> Option<SoundEffect> {
        let alert = st.alerts.get(alert_idx).cloned()?;
        let Some(tid) = alert.target_id.as_deref() else {
            st.selected_domain = 56;
            st.selected_row = alert_idx;
            st.live_status = format!("ALARM: {}", alert.message);
            if is_double_click && Self::open_item_dossier(st, 56, alert_idx) {
                return Some(SoundEffect::Blip);
            }
            return Some(SoundEffect::Click);
        };

        if tid == "SYS:DEFCON" {
            st.selected_domain = 56;
            st.selected_row = alert_idx;
            if is_double_click {
                Self::open_defcon_dialog(st);
            }
            return Some(SoundEffect::Blip);
        }

        if let Some(eq_id) = tid.strip_prefix("MASINT:") {
            let pos_opt = st.earthquakes.iter().position(|q| q.id == eq_id);
            if let Some(pos) = pos_opt {
                st.follow_target_id = None;
                Self::select_item_for_inspector(st, 50, pos);
                st.map_zoom = st.map_zoom.max(4.0);
                if let Some(q) = st.earthquakes.get(pos) {
                    st.live_status = format!(
                        "MASINT PATLAMA ALARMI: M{:.1} (d={:.1}km) {} ({:.2}N, {:.2}E)",
                        q.mag, q.depth_km, q.place, q.lat, q.lon
                    );
                }
                return Some(if is_double_click && Self::open_item_dossier(st, 50, pos) {
                    SoundEffect::Blip
                } else {
                    SoundEffect::Click
                });
            }
        }

        let extracted_id = if let Some(rest) = tid.strip_prefix("AAR:") {
            rest.split(':').next().unwrap_or(rest)
        } else if let Some(rest) = tid.strip_prefix("STS:") {
            rest.split(':').next().unwrap_or(rest)
        } else if let Some(rest) = tid.strip_prefix("BASE:") {
            rest.rsplit(':').next().unwrap_or(rest)
        } else {
            tid.strip_prefix("ANOM:").unwrap_or(tid)
        };

        if let Some(ev_id) = tid.strip_prefix("ACLED:") {
            let pos_opt = st.acled_events.iter().position(|e| e.event_id == ev_id);
            if let Some(pos) = pos_opt {
                st.follow_target_id = None;
                Self::select_item_for_inspector(st, 52, pos);
                st.map_zoom = st.map_zoom.max(4.0);
                if let Some(ev) = st.acled_events.get(pos) {
                    st.live_status = format!(
                        "ALARM CATISMA: {}, {} ({}) ({:.2}N, {:.2}E)",
                        ev.location, ev.country, ev.event_type, ev.lat, ev.lon
                    );
                }
                return Some(if is_double_click && Self::open_item_dossier(st, 52, pos) {
                    SoundEffect::Blip
                } else {
                    SoundEffect::Click
                });
            }
            st.selected_domain = 56;
            st.selected_row = alert_idx;
            st.live_status = format!("ALARM: {}", alert.message);
            if is_double_click && Self::open_item_dossier(st, 56, alert_idx) {
                return Some(SoundEffect::Blip);
            }
            return Some(SoundEffect::Click);
        }

        if tid.starts_with("FUZ:") {
            if let Some(pos) = st
                .fusion_clusters
                .iter()
                .position(|fc| format!("FUZ:{:.1}:{:.1}", fc.lat, fc.lon) == tid)
            {
                return Some(if Self::focus_fusion_cluster(st, pos, is_double_click) {
                    SoundEffect::Blip
                } else {
                    SoundEffect::Click
                });
            }
            st.selected_domain = 56;
            st.selected_row = alert_idx;
            st.live_status = format!("ALARM: {}", alert.message);
            if is_double_click && Self::open_item_dossier(st, 56, alert_idx) {
                return Some(SoundEffect::Blip);
            }
            return Some(SoundEffect::Click);
        }

        let raw_id = extracted_id.to_string();
        if st.follow_target_id.as_deref() != Some(raw_id.as_str()) {
            st.follow_target_id = None;
        }
        st.selected_target_id = Some(raw_id.clone());

        let found = st
            .air_targets
            .iter()
            .find(|t| t.id == raw_id)
            .or_else(|| st.sea_targets.iter().find(|t| t.id == raw_id))
            .or_else(|| st.targets.iter().find(|t| t.id == raw_id))
            .cloned();

        let Some(t) = found else {
            if let Some(dark) = st.dark_ships.iter().find(|d| d.id == raw_id).cloned() {
                st.map_center_lat = dark.dr_lat;
                st.map_center_lon = dark.dr_lon;
                st.map_zoom = st.map_zoom.max(4.5);
                st.selected_domain = 56;
                st.selected_row = alert_idx;
                st.live_status = format!(
                    "DARK-SHIP DR KONUMU: {} ({}) -> {:.2}N, {:.2}E ({}dk sessiz)",
                    dark.callsign, dark.id, dark.dr_lat, dark.dr_lon, dark.silent_mins
                );
                if is_double_click && Self::open_item_dossier(st, 56, alert_idx) {
                    return Some(SoundEffect::Blip);
                }
                return Some(SoundEffect::Click);
            }
            st.selected_domain = 56;
            st.selected_row = alert_idx;
            st.live_status = format!("ALARM KAYDI: {}", alert.message);
            if is_double_click && Self::open_item_dossier(st, 56, alert_idx) {
                return Some(SoundEffect::Blip);
            }
            return Some(SoundEffect::Click);
        };

        st.map_center_lat = t.geo.lat;
        st.map_center_lon = t.geo.lon;
        st.map_zoom = st.map_zoom.max(4.5);

        if t.domain == Domain::Air {
            st.selected_domain = 20;
            st.ensure_air_indices();
            if let Some(pos) = st
                .cached_air_indices
                .iter()
                .position(|&bi| st.air_targets.get(bi).is_some_and(|x| x.id == raw_id))
            {
                st.air_scroll = pos;
                st.selected_row = pos;
            }
        } else if t.domain == Domain::Sea {
            st.selected_domain = 21;
            st.ensure_sea_indices();
            if let Some(pos) = st
                .cached_sea_indices
                .iter()
                .position(|&bi| st.sea_targets.get(bi).is_some_and(|x| x.id == raw_id))
            {
                st.sea_scroll = pos;
                st.selected_row = pos;
            }
        } else {
            st.selected_domain = 2;
        }

        st.ensure_proximity_indices();
        if let Some(ppos) = st
            .cached_prox_indices
            .iter()
            .position(|&bi| st.targets.get(bi).is_some_and(|x| x.id == raw_id))
        {
            st.target_scroll = ppos;
            if t.domain != Domain::Air && t.domain != Domain::Sea {
                st.selected_row = ppos;
            }
        }

        st.live_status = format!(
            "ALARM HEDEFI SECILDI: {} [{}] ({:.2}N, {:.2}E)",
            t.callsign, t.id, t.geo.lat, t.geo.lon
        );

        if is_double_click {
            if t.domain == Domain::Air {
                Self::open_air_target_dossier(st, &t);
                return Some(SoundEffect::Blip);
            }
            if t.domain == Domain::Sea {
                Self::open_sea_target_dossier(st, &t);
                return Some(SoundEffect::Blip);
            }
            let pos_opt = st.targets.iter().position(|x| x.id == raw_id);
            if let Some(pos) = pos_opt {
                if Self::open_item_dossier(st, 2, pos) {
                    return Some(SoundEffect::Blip);
                }
            }
        }

        Some(SoundEffect::Click)
    }

    pub fn select_item_for_inspector(st: &mut AppState, tile_idx: usize, row_idx: usize) {
        st.selected_domain = tile_idx;
        st.selected_row = row_idx;
        match tile_idx {
            20 => {
                if let Some(t) = st.aircraft_at_sorted(row_idx) {
                    st.selected_target_id = Some(t.id.clone());
                }
                if st.follow_target_id.as_deref() != st.selected_target_id.as_deref() {
                    st.follow_target_id = None;
                }
            }
            21 => {
                if let Some(t) = st.vessel_at_sorted(row_idx) {
                    st.selected_target_id = Some(t.id.clone());
                }
                if st.follow_target_id.as_deref() != st.selected_target_id.as_deref() {
                    st.follow_target_id = None;
                }
            }
            2 => {
                if let Some(t) = st.targets.get(row_idx) {
                    st.selected_target_id = Some(t.id.clone());
                }
                if st.follow_target_id.as_deref() != st.selected_target_id.as_deref() {
                    st.follow_target_id = None;
                }
            }
            1 => {
                // news_scroll filtreli liste konumu olarak korunur
            }
            3 => {
                if let Some(pos) = Self::filtered_sat_indices(st)
                    .iter()
                    .position(|&i| i == row_idx)
                {
                    st.sat_scroll = pos;
                }
                if let Some(s) = st.satellites.get(row_idx) {
                    st.follow_target_id = None;
                    st.map_center_lat = s.lat;
                    st.map_center_lon = s.lon;
                }
            }
            4 => {
                if let Some(pos) = Self::filtered_cyber_indices(st)
                    .iter()
                    .position(|&i| i == row_idx)
                {
                    st.cyber_scroll = pos;
                }
            }
            30 => {
                st.sigint_focus = 1;
                st.eam_scroll = row_idx;
            }
            50 => {
                if let Some(pos) = Self::filtered_masint_tab_indices(st, 0)
                    .iter()
                    .position(|&i| i == row_idx)
                {
                    st.geo_scroll = pos;
                }
                if let Some(q) = st.earthquakes.get(row_idx) {
                    st.follow_target_id = None;
                    st.map_center_lat = q.lat;
                    st.map_center_lon = q.lon;
                }
            }
            51 => {
                if let Some(pos) = Self::filtered_masint_tab_indices(st, 1)
                    .iter()
                    .position(|&i| i == row_idx)
                {
                    st.geo_scroll = pos;
                }
                if let Some(f) = st.firms_fires.get(row_idx) {
                    st.follow_target_id = None;
                    st.map_center_lat = f.lat;
                    st.map_center_lon = f.lon;
                }
            }
            52 => {
                if st.active_view == ActiveView::Osint && st.news_filter == 5 {
                    if let Some(fpos) = Self::filtered_acled_indices(st)
                        .iter()
                        .position(|&i| i == row_idx)
                    {
                        st.news_scroll = fpos;
                    }
                } else {
                    st.geo_scroll = row_idx;
                }
                if let Some(ev) = st.acled_events.get(row_idx) {
                    st.follow_target_id = None;
                    st.map_center_lat = ev.lat;
                    st.map_center_lon = ev.lon;
                    st.geoint_layers |= 8 | 16;
                }
            }
            53 => {
                if let Some(pos) = Self::filtered_masint_tab_indices(st, 2)
                    .iter()
                    .position(|&i| i == row_idx)
                {
                    st.radiation_scroll = pos;
                }
                if let Some(r) = st.radiation_measurements.get(row_idx) {
                    st.follow_target_id = None;
                    st.map_center_lat = r.lat;
                    st.map_center_lon = r.lon;
                }
            }
            54 => {
                if let Some(pos) = Self::filtered_masint_tab_indices(st, 3)
                    .iter()
                    .position(|&i| i == row_idx)
                {
                    st.geo_scroll = pos;
                }
                if let Some(aw) = st.airspace_warnings.get(row_idx) {
                    st.follow_target_id = None;
                    st.map_center_lat = aw.center_lat;
                    st.map_center_lon = aw.center_lon;
                    st.geoint_layers |= 1 << 11;
                }
            }
            55 => {
                if let Some(fc) = st.fusion_clusters.get(row_idx) {
                    st.follow_target_id = None;
                    st.map_center_lat = fc.lat;
                    st.map_center_lon = fc.lon;
                    st.geoint_layers |= 1024;
                }
            }
            _ => {}
        }
    }

    pub fn resolve_ruler_pin(st: &mut AppState) -> (f64, f64, String) {
        if let Some(t) = st.inspected_target() {
            let lbl = if t.callsign.trim().is_empty() {
                t.id
            } else {
                t.callsign
            };
            (t.geo.lat, t.geo.lon, lbl)
        } else {
            (st.map_center_lat, st.map_center_lon, "HARITA MRK".to_string())
        }
    }

    pub fn focus_selected_on_map(st: &mut AppState) {
        let non_track_coord: Option<(f64, f64, String)> = match st.selected_domain {
            3 => st
                .satellites
                .get(st.selected_row)
                .map(|s| (s.lat, s.lon, format!("UYDU {} (#{})", s.name, s.norad_id))),
            50 => st
                .earthquakes
                .get(st.selected_row)
                .map(|q| (q.lat, q.lon, format!("M{:.1} {}", q.mag, q.place))),
            51 => st
                .firms_fires
                .get(st.selected_row)
                .map(|f| (f.lat, f.lon, format!("TERMAL {:.0}K", f.brightness))),
            52 => st
                .acled_events
                .get(st.selected_row)
                .map(|e| (e.lat, e.lon, format!("{} ({})", e.location, e.country))),
            53 => st
                .radiation_measurements
                .get(st.selected_row)
                .map(|r| (r.lat, r.lon, format!("SAFECAST #{}", r.id))),
            54 => st
                .airspace_warnings
                .get(st.selected_row)
                .map(|aw| (aw.center_lat, aw.center_lon, format!("{} {}", aw.kind, aw.fir_or_zone))),
            55 => st
                .fusion_clusters
                .get(st.selected_row)
                .map(|fc| (fc.lat, fc.lon, format!("FUZYON SKOR {}", fc.score))),
            _ => None,
        };
        if let Some((lat, lon, label)) = non_track_coord {
            st.follow_target_id = None;
            st.map_center_lat = lat;
            st.map_center_lon = lon;
            st.map_zoom = st.map_zoom.max(3.5);
            st.live_status = format!("HARITA ODAKLANDI: {}", label);
            return;
        }

        if let Some(id) = st.selected_target_id.clone() {
            if let Some(t) = st
                .air_targets
                .iter()
                .find(|t| t.id == id)
                .or_else(|| st.sea_targets.iter().find(|t| t.id == id))
                .or_else(|| st.targets.iter().find(|t| t.id == id))
            {
                st.map_center_lat = t.geo.lat;
                st.map_center_lon = t.geo.lon;
                if st.map_zoom < 3.0 {
                    st.map_zoom = 3.5;
                }
                st.live_status = format!("HARITA ODAKLANDI: {} ({})", t.callsign, t.id);
            } else if let Some(ds) = st.dark_ships.iter().find(|d| d.id == id) {
                st.map_center_lat = ds.dr_lat;
                st.map_center_lon = ds.dr_lon;
                if st.map_zoom < 3.0 {
                    st.map_zoom = 3.5;
                }
                st.live_status = format!("HARITA ODAKLANDI: {} ({})", ds.callsign, ds.id);
            }
        }
    }

    pub fn toggle_selected_follow(st: &mut AppState) {
        if let Some(id) = st.selected_target_id.clone() {
            if st.follow_target_id.as_deref() == Some(id.as_str()) {
                st.follow_target_id = None;
                st.live_status = "TAKIP KILIDI ACILDI".to_string();
            } else {
                st.follow_target_id = Some(id.clone());
                Self::focus_selected_on_map(st);
                st.live_status = format!("OTOMATIK TAKIP KILIDI: {}", id);
            }
        }
    }

    pub fn toggle_selected_watchlist(st: &mut AppState) {
        if let Some(id) = st.selected_target_id.clone() {
            if st.watchlist.contains(&id) {
                st.watchlist.remove(&id);
                st.live_status = format!("IZLEME LISTESINDEN CIKARILDI: {}", id);
            } else {
                st.watchlist.insert(id.clone());
                st.live_status = format!("IZLEME LISTESINE EKLENDI: {}", id);
            }
            let _ = st.save_session();
        }
    }

    pub fn launch_web_map(st: &mut AppState) {
        let Some(url) = crate::web_map::active_url() else {
            st.live_status = "WEB HARITA SUNUCUSU BASLATILAMADI".to_string();
            return;
        };
        let url_clone = url.clone();
        tokio::spawn(async move {
            let _ = tokio::process::Command::new("xdg-open")
                .arg(&url_clone)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .await;
        });
        st.live_status = format!("CANLI WEB HARITA ACILDI: {}", url);
    }

    /// Y-1: Kritik alarmlari Linux masaustu (`notify-send`) ve opsiyonel Webhook uzerinden iletir.
    pub fn dispatch_notifications(
        batch: Vec<PendingNotification>,
        desktop_enabled: bool,
        webhook_url: Option<String>,
    ) {
        for n in batch {
            if desktop_enabled {
                let urgency = match n.severity {
                    ThreatSeverity::Emergency | ThreatSeverity::Critical => "critical",
                    _ => "normal",
                };
                let title = n.title.clone();
                let body = n.body.clone();
                tokio::spawn(async move {
                    let _ = tokio::process::Command::new("notify-send")
                        .arg("-u")
                        .arg(urgency)
                        .arg("-a")
                        .arg("Project Sentinel")
                        .arg("-t")
                        .arg("5000")
                        .arg(&title)
                        .arg(&body)
                        .stdout(std::process::Stdio::null())
                        .stderr(std::process::Stdio::null())
                        .status()
                        .await;
                });
            }
            if let Some(url) = webhook_url.clone().filter(|u| !u.trim().is_empty()) {
                let title = n.title.clone();
                let body = n.body.clone();
                tokio::spawn(async move {
                    argus_ingest::dispatch_webhook_notification(&url, &title, &body).await;
                });
            }
        }
    }

    /// U-2: `39.92, 32.85` veya `39.92 32.85` bicimindeki koordinat girdisini cozumler.
    pub fn parse_lat_lon(raw: &str) -> Option<(f64, f64)> {
        let cleaned = raw.replace([';', '/'], ",");
        let parts: Vec<&str> = if cleaned.contains(',') {
            cleaned.split(',').map(str::trim).filter(|s| !s.is_empty()).collect()
        } else {
            cleaned.split_whitespace().collect()
        };
        if parts.len() != 2 {
            return None;
        }
        let lat: f64 = parts[0].parse().ok()?;
        let lon: f64 = parts[1].parse().ok()?;
        if (-85.0..=85.0).contains(&lat) && (-180.0..=180.0).contains(&lon) {
            Some((lat, lon))
        } else {
            None
        }
    }

    pub fn apply_geoint_goto(st: &mut AppState) -> bool {
        if let Some((lat, lon)) = Self::parse_lat_lon(&st.geoint_goto_input) {
            st.follow_target_id = None;
            st.map_center_lat = lat;
            st.map_center_lon = lon;
            st.map_zoom = st.map_zoom.max(4.0);
            st.geoint_goto_active = false;
            st.hud_flap_frame = 4;
            st.live_status = format!("KOORDINATA GIDILDI: {:.4}N, {:.4}E", lat, lon);
            if st.nearby_radius_km.is_some() {
                Self::refresh_nearby_contacts(st);
            }
            true
        } else if let Some((lat, lon, z, label)) =
            argus_core::analyst::resolve_keyless_place(st, &st.geoint_goto_input)
        {
            st.follow_target_id = None;
            st.map_center_lat = lat;
            st.map_center_lon = lon;
            st.map_zoom = z;
            st.geoint_goto_active = false;
            st.hud_flap_frame = 4;
            st.live_status = format!("KONUMA GIDILDI: {} ({:.3}N, {:.3}E)", label, lat, lon);
            if st.nearby_radius_km.is_some() {
                Self::refresh_nearby_contacts(st);
            }
            true
        } else {
            st.live_status = "GECERSIZ KOORDINAT/YER (Ornek: 39.92, 32.85 veya Incirlik)".to_string();
            false
        }
    }

    pub fn apply_region_preset(st: &mut AppState, p_idx: usize) {
        st.follow_target_id = None;
        st.hud_flap_frame = 4;
        match p_idx {
            0 => {
                st.map_center_lat = 39.0;
                st.map_center_lon = 35.0;
                st.map_zoom = 2.2;
            }
            1 => {
                st.map_center_lat = 41.02;
                st.map_center_lon = 29.00;
                st.map_zoom = 8.5;
            }
            2 => {
                st.map_center_lat = 35.5;
                st.map_center_lon = 33.0;
                st.map_zoom = 2.5;
            }
            3 => {
                st.map_center_lat = 43.5;
                st.map_center_lon = 34.0;
                st.map_zoom = 2.2;
            }
            5 => {
                st.map_center_lat = 26.0;
                st.map_center_lon = 46.0;
                st.map_zoom = 2.0;
            }
            _ => {
                st.map_center_lat = 15.0;
                st.map_center_lon = 10.0;
                st.map_zoom = 0.35;
            }
        }
    }

    /// U-1: Komut Paleti (`Ctrl+K`) uzerinden secilen komutu calistirir.
    pub fn execute_palette_command(&self, st: &mut AppState, cmd: PaletteCommand) {
        st.command_palette.is_open = false;
        st.command_palette.query.clear();
        st.command_palette.selected_idx = 0;

        match cmd {
            PaletteCommand::SwitchView(v) => {
                st.set_view(v);
                if v == ActiveView::AirTracks {
                    st.sync_air_selection();
                } else if v == ActiveView::SeaTracks {
                    Self::sync_sea_selection(st);
                } else if v == ActiveView::Notepad {
                    st.refresh_notepad_files();
                }
            }
            PaletteCommand::RegionPreset(p_idx) => {
                Self::apply_region_preset(st, p_idx);
            }
            PaletteCommand::ToggleLayer(bit) => {
                if bit < 21 {
                    st.geoint_layers ^= 1u32 << bit;
                    let _ = st.save_session();
                }
            }
            PaletteCommand::TriggerAi(mode) => {
                st.ai_mode = mode;
                Self::spawn_ai_sitrep(&self.state, st, true);
            }
            PaletteCommand::OpenFeedHealth => {
                Self::open_feed_health_dialog(st);
            }
            PaletteCommand::OpenWebMap => {
                Self::launch_web_map(st);
            }
            PaletteCommand::ExportMarkdown => {
                let _ = st.export_intelligence_report();
            }
            PaletteCommand::ExportHtml => {
                let _ = st.export_html_briefing_deck();
            }
            PaletteCommand::ToggleShapes => {
                Self::toggle_map_aircraft_shapes(st);
            }
            PaletteCommand::CycleMapStyle => {
                st.map_style = st.map_style.next();
                st.force_terminal_clear = true;
                st.live_status = format!("HARITA MODU: {}", st.map_style.label());
                let _ = st.save_session();
            }
            PaletteCommand::ToggleDvrPlay => {
                st.dvr.toggle_play();
                st.live_status = if st.dvr.is_playing {
                    format!("DVR OYNATILIYOR ({}x | -{}dk)", st.dvr.play_speed, st.dvr.replay_offset_mins)
                } else {
                    "DVR DURAKLATILDI".to_string()
                };
            }
            PaletteCommand::CycleDvrArchive => {
                if let Some(arch) = st.dvr.cycle_archive_in(std::path::Path::new("recordings")) {
                    st.live_status = format!("DVR ARSIV YUKLENDI: {} ({} kare)", arch, st.dvr.snapshots.len());
                } else {
                    st.live_status = "DVR: CANLI AKIS MODU".to_string();
                }
            }
            PaletteCommand::ToggleTrackHistory => {
                st.dvr.show_track_history = !st.dvr.show_track_history;
                st.live_status = if st.dvr.show_track_history {
                    "DVR GUNLUK ROTA IZI ACIK".to_string()
                } else {
                    "DVR GUNLUK ROTA IZI KAPALI".to_string()
                };
            }
            PaletteCommand::OpenGeoGoTo => {
                st.set_view(ActiveView::Geoint);
                st.geoint_goto_active = true;
                st.geoint_goto_input.clear();
            }
            PaletteCommand::ToggleAudio => {
                st.audio_muted = !st.audio_muted;
                self.audio.set_muted(st.audio_muted);
            }
            PaletteCommand::ToggleSdr => {
                st.is_radio_playing = !st.is_radio_playing;
                Self::sync_radio_state(&self.audio, st);
            }
            PaletteCommand::FocusTarget(tid) => {
                st.selected_target_id = Some(tid.clone());
                Self::focus_selected_on_map(st);
            }
            PaletteCommand::CycleSensorOptics => {
                Self::cycle_sensor_optics(st);
            }
            PaletteCommand::OpenAnalystBar => {
                st.analyst_bar_active = true;
                st.analyst_input.clear();
            }
            PaletteCommand::CycleNearbyRadius => {
                Self::cycle_nearby_radius(st);
            }
            PaletteCommand::ToggleCockpit => {
                Self::toggle_cockpit(st);
            }
            PaletteCommand::ToggleDrawMode => {
                Self::toggle_draw_mode(st);
            }
            PaletteCommand::ExportWhiteboardGeoJson => {
                Self::export_whiteboard_geojson(st);
            }
            PaletteCommand::OpenWorldRadio => {
                st.set_view(ActiveView::Sigint);
                st.sigint_sub_tab = 1;
            }
            PaletteCommand::OpenGraphView => {
                Self::toggle_graph_view(st);
            }
            PaletteCommand::CycleDashboardLayout => {
                Self::cycle_dashboard_layout(st);
            }
            PaletteCommand::AddSelectedToCase => {
                self.add_selected_to_case(st);
            }
            PaletteCommand::ExportCaseBundle => {
                Self::export_case_bundle(st);
            }
            PaletteCommand::ExportOntologyStix => {
                Self::export_ontology_stix(st);
            }
            PaletteCommand::OpenWorkbench => {
                st.set_view(ActiveView::Workbench);
                st.live_status = "VAKA & ACH ANALIZ TEZGAHI ACIK (Oklar:Hucre | Bosluk:+/- | A/1:NATO | E:ICD 203)".into();
            }
            PaletteCommand::OpenSystemOps => {
                st.set_view(ActiveView::SystemOps);
                st.live_status = "CANLI SENSOR KONTROL MERKEZI ACIK (Bosluk:Duraklat | R:Yenile | A:Tumu)".into();
            }
            PaletteCommand::OpenVaultSearch => {
                self.open_vault_search(st);
            }
            PaletteCommand::ToggleNavRail => {
                Self::toggle_nav_rail(st);
            }
            PaletteCommand::OverpassScanPoi => {
                self.spawn_overpass_scan(st);
            }
            PaletteCommand::GleifLookup => {
                self.spawn_gleif_lookup(st);
            }
            PaletteCommand::OpenSunCalc => {
                st.set_view(ActiveView::Calculator);
                st.suncalc.tab_mode = 1;
            }
            PaletteCommand::ToggleLanguage => {
                Self::toggle_language(st);
            }
            PaletteCommand::ExportAoiGeoJson => {
                Self::export_aoi_geojson(st);
            }
            PaletteCommand::ToggleCctvLayer => {
                st.show_cctv_layer = !st.show_cctv_layer;
                st.live_status = format!(
                    "CCTV: {} ({} cam)",
                    if st.show_cctv_layer { "ON" } else { "OFF" },
                    st.cctv_cameras.len()
                );
            }
            PaletteCommand::VerifyActiveClaim => {
                Self::run_claim_verification(st);
            }
            PaletteCommand::RunOiForecast => {
                self.spawn_oi_forecast(st);
            }
        }
    }

    pub fn export_aoi_geojson(st: &mut AppState) {
        let dir = std::path::PathBuf::from("reports");
        match argus_core::whiteboard::export_aoi_geojson_with_targets(st, &dir) {
            Ok((path, count)) => {
                let pstr = path.display().to_string();
                st.last_aoi_export_path = Some(pstr.clone());
                st.live_status = format!("AOI GeoJSON OK ({} targets) -> {}", count, pstr);
            }
            Err(e) => {
                st.live_status = format!("AOI Export ERR: {}", e);
            }
        }
    }

    pub fn run_claim_verification(st: &mut AppState) {
        let (claim, loc_hint) = if let Some(case) = st.ach_cases.get(st.active_ach_case_idx) {
            if let Some(ev) = case.evidence.get(st.ach_cursor_row) {
                (ev.summary.clone(), Some(case.title.clone()))
            } else {
                (case.title.clone(), None)
            }
        } else if let Some(tg) = st.telegram_posts.iter().next_back() {
            (tg.headline.clone(), tg.location_name.clone())
        } else {
            (
                "Active military & thermal activity near monitored sector".to_string(),
                None,
            )
        };
        let rep = argus_core::tradecraft::verify_claim(
            st,
            &claim,
            loc_hint.as_deref(),
            Some((st.map_center_lat, st.map_center_lon)),
        );
        let mut lines = vec![
            format!("CLAIM: {}", rep.claim),
            format!("VERDICT: {} | NATO ADMIRALTY: [{}]", rep.verdict, rep.suggested_admiralty),
            String::new(),
            "--- SUPPORTING TELEMETRY ---".to_string(),
        ];
        if rep.supporting_evidence.is_empty() {
            lines.push("  (None)".to_string());
        } else {
            for s in &rep.supporting_evidence {
                lines.push(format!("  + {}", s));
            }
        }
        if !rep.conflicting_evidence.is_empty() {
            lines.push(String::new());
            lines.push("--- CONFLICTING / MISSING TELEMETRY ---".to_string());
            for c in &rep.conflicting_evidence {
                lines.push(format!("  - {}", c));
            }
        }
        st.last_claim_verification = Some(rep);
        st.open_dialog("SENTINEL v3 // CLAIM VERIFICATION".to_string(), lines);
    }

    pub fn spawn_oi_forecast(&self, st: &mut AppState) {
        if st.ai_analysis_running {
            st.live_status = "AI / OI Forecast already running...".to_string();
            return;
        }
        let question = st
            .ach_cases
            .get(st.active_ach_case_idx)
            .map(|c| c.title.clone())
            .filter(|t| !t.trim().is_empty())
            .unwrap_or_else(|| "72-hour geopolitical escalation risk across active theaters".to_string());
        let prompt = argus_ingest::gemini_intel::build_oi_forecast_prompt(st, &question);
        let cfg = st.config.clone();
        st.ai_analysis_running = true;
        st.live_status = format!("OI FORECAST RUNNING: {}...", question);
        let state_clone = Arc::clone(&self.state);
        tokio::spawn(async move {
            let sys = "You are ORACLE, a calibrated geopolitical forecasting analyst following ICD 203 and Pythia/MiroFish multi-actor simulation methodology.";
            let res = argus_ingest::llm_router::generate_routed_completion(&cfg, sys, &prompt).await;
            let mut lock = state_clone.write();
            lock.ai_analysis_running = false;
            match res {
                Ok(text) => {
                    let lines: Vec<String> = text.lines().map(String::from).collect();
                    lock.ai_last_report = Some((chrono::Utc::now(), text));
                    lock.live_status = "OI FORECAST COMPLETE".to_string();
                    lock.open_dialog("SENTINEL v3 // OI MULTI-ACTOR FORECAST".to_string(), lines);
                }
                Err(e) => {
                    lock.live_status = format!("OI Forecast ERR: {}", e);
                }
            }
        });
    }

    // =========================================================================
    // FAZ 1–3: OPTIK, NEARBY, ANALIST SORGU, KOKPIT, WHITEBOARD, DUNYA RADYOSU
    // =========================================================================

    pub fn cycle_sensor_optics(st: &mut AppState) {
        let next = st.sensor_optics.next();
        Self::set_sensor_optics(st, next);
    }

    pub fn set_sensor_optics(st: &mut AppState, optics: argus_core::theme::SensorOptics) {
        st.sensor_optics = optics;
        st.force_terminal_clear = true;
        st.live_status = format!("SENSOR OPTIGI: {}", optics.label());
        let _ = st.save_session();
    }

    pub fn refresh_nearby_contacts(st: &mut AppState) {
        let Some(r_km) = st.nearby_radius_km else {
            st.nearby_contacts_cache.clear();
            return;
        };
        let (c_lat, c_lon) = st
            .inspected_target()
            .map(|t| (t.geo.lat, t.geo.lon))
            .unwrap_or((st.map_center_lat, st.map_center_lon));
        st.nearby_contacts_cache =
            argus_core::analyst::find_nearby_contacts(st, c_lat, c_lon, r_km, 24);
    }

    pub fn cycle_nearby_radius(st: &mut AppState) {
        st.nearby_radius_km = match st.nearby_radius_km {
            None => Some(25.0),
            Some(r) if r < 50.0 => Some(100.0),
            Some(r) if r < 180.0 => Some(250.0),
            Some(r) if r < 400.0 => Some(500.0),
            Some(r) if r < 800.0 => Some(1000.0),
            _ => None,
        };
        Self::refresh_nearby_contacts(st);
        st.live_status = match st.nearby_radius_km {
            Some(r) => format!(
                "YAKIN TEMAS RADARI: {:.0} km ({} temas bulundu)",
                r,
                st.nearby_contacts_cache.len()
            ),
            None => "YAKIN TEMAS RADARI KAPALI".to_string(),
        };
    }

    pub fn select_nearby_contact(st: &mut AppState, idx: usize) {
        let Some(c) = st.nearby_contacts_cache.get(idx).cloned() else {
            return;
        };
        st.follow_target_id = None;
        st.map_center_lat = c.lat;
        st.map_center_lon = c.lon;
        st.map_zoom = st.map_zoom.max(4.5);
        st.hud_flap_frame = 4;
        if let Some(tid) = c.target_id.clone() {
            st.selected_target_id = Some(tid);
        }
        if matches!(c.domain_code, 20 | 21 | 3 | 50 | 51 | 52) {
            Self::select_item_for_inspector(st, c.domain_code, c.item_idx);
        }
        st.live_status = format!(
            "YAKIN TEMAS ODAK: [{}] {} ({:.1} km)",
            c.kind_tag, c.label, c.dist_km
        );
    }

    pub fn toggle_cockpit(st: &mut AppState) {
        if st.active_view == ActiveView::Cockpit {
            st.set_view(ActiveView::Dashboard);
            st.live_status = "KOKPIT GORUNUMUNDEN CIKILDI".to_string();
            return;
        }
        // Bir hava hedefi secili degilse ilk askeri veya en yakin hava hedefini otomatik kilitle
        let has_air = st
            .selected_target_id
            .as_deref()
            .is_some_and(|id| st.air_targets.iter().any(|t| t.id == id));
        if !has_air {
            st.ensure_air_indices();
            let auto_id = st
                .cached_air_indices
                .iter()
                .filter_map(|&bi| st.air_targets.get(bi))
                .find(|t| t.is_military)
                .or_else(|| {
                    st.cached_air_indices
                        .first()
                        .and_then(|&bi| st.air_targets.get(bi))
                })
                .map(|t| t.id.clone());
            if let Some(id) = auto_id {
                st.selected_target_id = Some(id);
                st.selected_domain = 20;
            }
        }
        st.set_view(ActiveView::Cockpit);
        st.live_status = "TERMINAL KOKPIT & 50 NM TCAS MODU AKTIF (K/Esc: Cik | Tab: Sonraki Hedef)"
            .to_string();
    }

    pub fn cycle_cockpit_target(st: &mut AppState) {
        st.ensure_air_indices();
        if st.cached_air_indices.is_empty() {
            return;
        }
        let cur_pos = st
            .selected_target_id
            .as_deref()
            .and_then(|id| {
                st.cached_air_indices.iter().position(|&bi| {
                    st.air_targets.get(bi).is_some_and(|t| t.id == id)
                })
            })
            .unwrap_or(usize::MAX);
        let next_pos = if cur_pos == usize::MAX {
            0
        } else {
            (cur_pos + 1) % st.cached_air_indices.len()
        };
        if let Some(t) = st
            .cached_air_indices
            .get(next_pos)
            .and_then(|&bi| st.air_targets.get(bi))
            .cloned()
        {
            st.selected_target_id = Some(t.id.clone());
            st.selected_domain = 20;
            st.selected_row = next_pos;
            st.live_status = format!("KOKPIT KILIDI: {} ({})", t.callsign, t.id);
        }
    }

    pub fn toggle_draw_mode(st: &mut AppState) {
        st.whiteboard.active = !st.whiteboard.active;
        if st.whiteboard.active {
            st.geoint_layers |= 1u32 << 19;
            if !matches!(st.active_view, ActiveView::Dashboard | ActiveView::Geoint) {
                st.set_view(ActiveView::Geoint);
            }
            st.live_status = format!(
                "CIZIM MODU ACIK [{}] — Haritaya tikla | Tab:Arac | Enter:Bitir | Bksp:Geri Al | G:GeoJSON",
                st.whiteboard.tool.label()
            );
        } else {
            st.whiteboard.draft_points.clear();
            let _ = st.whiteboard.save_scene();
            st.live_status = "CIZIM MODU KAPATILDI (Sahne kaydedildi)".to_string();
        }
    }

    pub fn finish_whiteboard_draw(st: &mut AppState) {
        if let Some(ann) = st.whiteboard.finish_draft(None) {
            let _ = st.whiteboard.save_scene();
            st.live_status = format!(
                "CIZIM KAYDEDILDI: {} ({} nokta{})",
                ann.name,
                ann.points.len(),
                if ann.geofence_alert { " | GEOFENCE ALARM AKTIF" } else { "" }
            );
        } else {
            st.live_status = format!(
                "Yetersiz nokta ({}) — Rota>=2, Geofence>=3 nokta gerekli",
                st.whiteboard.draft_points.len()
            );
        }
    }

    pub fn export_whiteboard_geojson(st: &mut AppState) {
        match st
            .whiteboard
            .export_geojson_and_kml(std::path::Path::new("reports"))
        {
            Ok((gj, kml)) => {
                st.live_status = format!(
                    "SAHNE DISA AKTARILDI: {} & {}",
                    gj.display(),
                    kml.display()
                );
            }
            Err(e) => {
                st.live_status = format!("GEOJSON/KML DISA AKTARIM HATASI: {}", e);
            }
        }
    }

    pub fn execute_analyst_query(st: &mut AppState) {
        let q = st.analyst_input.trim().to_string();
        if q.is_empty() {
            st.analyst_bar_active = false;
            return;
        }
        let ans = argus_core::analyst::run_analyst_query(st, &q);
        if let Some((lat, lon, zoom, ref lbl)) = ans.fly_to {
            st.follow_target_id = None;
            st.map_center_lat = lat;
            st.map_center_lon = lon;
            st.map_zoom = zoom;
            st.hud_flap_frame = 4;
            if st.nearby_radius_km.is_some() {
                Self::refresh_nearby_contacts(st);
            }
            st.live_status = format!("ANALIST: {} -> {}", ans.headline, lbl);
        } else {
            st.live_status = format!("ANALIST: {}", ans.headline);
        }
        if let Some(ref tid) = ans.matched_target_id {
            st.selected_target_id = Some(tid.clone());
        }
        st.analyst_last_answer = Some(ans);
    }

    pub fn toggle_world_radio_audio(&self, st: &mut AppState) {
        if st.world_radio_playing {
            st.world_radio_playing = false;
            st.world_radio_status = "Durduruldu".to_string();
            self.audio.play_world_radio(None);
            return;
        }
        let Some(stn) = st.world_radios.get(st.active_world_radio_idx).cloned() else {
            st.world_radio_status = "Secili istasyon yok".to_string();
            return;
        };
        if st.is_radio_playing {
            st.is_radio_playing = false;
            Self::sync_radio_state(&self.audio, st);
        }
        st.world_radio_playing = true;
        st.world_radio_status = format!("Caliniyor: {} [{}]", stn.name, stn.country_code);
        st.live_status = format!("DUNYA RADYOSU: {} ({})", stn.name, stn.country_code);
        self.audio.play_world_radio(Some(stn.stream_url));
    }

    pub fn step_world_radio(&self, st: &mut AppState, delta: i32) {
        let len = st.world_radios.len();
        if len == 0 {
            return;
        }
        let next = if delta < 0 {
            if st.active_world_radio_idx == 0 {
                len - 1
            } else {
                st.active_world_radio_idx - 1
            }
        } else {
            (st.active_world_radio_idx + 1) % len
        };
        self.select_world_radio(st, next, st.world_radio_playing);
    }

    pub fn select_world_radio(&self, st: &mut AppState, idx: usize, autoplay: bool) {
        let Some(stn) = st.world_radios.get(idx).cloned() else {
            return;
        };
        st.active_world_radio_idx = idx;
        st.world_radio_status = format!("Secili: {} [{}]", stn.name, stn.country_code);
        if autoplay {
            if st.is_radio_playing {
                st.is_radio_playing = false;
                Self::sync_radio_state(&self.audio, st);
            }
            st.world_radio_playing = true;
            st.world_radio_status = format!("Caliniyor: {} [{}]", stn.name, stn.country_code);
            self.audio.play_world_radio(Some(stn.stream_url));
        }
    }

    // =========================================================================
    // GOTHAM TERMINAL: KOMUTA YERLESIMI, LINK ANALIZI, VAKA, CII & SIBER PIVOT
    // =========================================================================

    pub fn cycle_dashboard_layout(st: &mut AppState) {
        st.dashboard_layout = st.dashboard_layout.next();
        st.live_status = format!("KOMUTA MASASI DUZENI: {}", st.dashboard_layout.label());
    }

    pub fn toggle_graph_view(st: &mut AppState) {
        if st.active_view == ActiveView::Graph {
            st.set_view(ActiveView::Dashboard);
            st.live_status = "LINK ANALIZI GRAFIGINDEN CIKILDI".to_string();
            return;
        }
        // Seçili hedef ontolojide varsa doğrudan onunla aç
        if let Some(t) = st.inspected_target() {
            let oid = if t.domain == Domain::Air {
                format!("air:{}", t.id)
            } else {
                format!("sea:{}", t.id)
            };
            if st.ontology.nodes.contains_key(&oid) {
                st.graph_center_id = Some(oid);
            }
        }
        if st.graph_center_id.is_none() {
            st.graph_center_id = st.ontology.top_connected_node_id();
        }
        st.graph_selected_edge = 0;
        st.set_view(ActiveView::Graph);
        st.live_status = "GOTHAM LINK ANALIZI GRAFIGI ACIK (Oklar: Kenar | Enter: Pivot | S: STIX 2.1)".to_string();
    }

    pub fn graph_pivot_edge(st: &mut AppState, edge_idx: usize) {
        let Some(cid) = st.graph_center_id.clone() else {
            return;
        };
        let ego = st.ontology.ego_graph(&cid, st.graph_max_hops);
        if let Some(link) = ego.links.get(edge_idx) {
            let next_id = if link.from_id == cid {
                link.to_id.clone()
            } else {
                link.from_id.clone()
            };
            if let Some(node) = st.ontology.nodes.get(&next_id).cloned() {
                st.graph_center_id = Some(next_id);
                st.graph_selected_edge = 0;
                if let (Some(lat), Some(lon)) = (node.lat, node.lon) {
                    st.map_center_lat = lat;
                    st.map_center_lon = lon;
                }
                st.live_status = format!("GRAF PIVOT: [{}] {}", node.kind.short_tag(), node.label);
            }
        }
    }

    pub fn export_ontology_stix(st: &mut AppState) {
        let center = st.graph_center_id.as_deref();
        match st
            .ontology
            .export_stix_and_graphml(std::path::Path::new("reports"), center)
        {
            Ok((stix, gml)) => {
                st.live_status = format!(
                    "ONTOLOJI DISA AKTARILDI: {} & {}",
                    stix.display(),
                    gml.display()
                );
            }
            Err(e) => {
                st.live_status = format!("STIX/GRAPHML DISA AKTARIM HATASI: {}", e);
            }
        }
    }

    pub fn add_selected_to_case(&self, st: &mut AppState) {
        if let Some(t) = st.inspected_target() {
            let summary = format!(
                "{} ({}) @ {:.3}N,{:.3}E | {} | {}",
                t.callsign,
                t.id,
                t.geo.lat,
                t.geo.lon,
                t.airframe_or_vessel_class.as_deref().unwrap_or("-"),
                t.operator_country.as_deref().unwrap_or("-")
            );
            st.active_case
                .add_evidence("TARGET", Some(t.id.clone()), summary.clone());
            let src_tag = if t.domain == Domain::Air { "ADS-B" } else { "AIS" };
            let grade = argus_core::tradecraft::AdmiraltyGrade::for_source_tag(src_tag);
            if let Some(ach) = st.ach_cases.get_mut(st.active_ach_case_idx) {
                ach.add_evidence(src_tag, grade, Some(t.id.clone()), summary.clone());
            }
            self.persist_active_ach_case(st);
            st.live_status = format!(
                "VAKAYA & ACH MATRISINE EKLENDI ({}): {} [{}] ({} kanit)",
                st.active_case.id,
                t.callsign,
                grade.code(),
                st.active_case.items.len()
            );
        } else if let Some(cid) = st.graph_center_id.clone() {
            if let Some(node) = st.ontology.nodes.get(&cid).cloned() {
                let summary = format!("[{}] {} — {}", node.kind.short_tag(), node.label, node.subtitle);
                st.active_case
                    .add_evidence("ONTOLOGY", Some(node.id.clone()), summary.clone());
                let grade = argus_core::tradecraft::AdmiraltyGrade::for_source_tag("ONTOLOGY");
                if let Some(ach) = st.ach_cases.get_mut(st.active_ach_case_idx) {
                    ach.add_evidence("ONTOLOGY", grade, Some(node.id.clone()), summary);
                }
                self.persist_active_ach_case(st);
                st.live_status = format!(
                    "VAKAYA & ACH MATRISINE EKLENDI ({}): {} ({} kanit)",
                    st.active_case.id,
                    node.label,
                    st.active_case.items.len()
                );
            }
        } else {
            st.live_status = "Vakaya eklenecek secili hedef veya varlik yok".to_string();
        }
    }

    pub fn export_case_bundle(st: &mut AppState) {
        match st
            .active_case
            .export_case_bundle(&st.ontology, std::path::Path::new("reports"))
        {
            Ok((md, stix)) => {
                st.live_status = format!(
                    "VAKA PAKETI DISA AKTARILDI: {} & {}",
                    md.display(),
                    stix.display()
                );
            }
            Err(e) => {
                st.live_status = format!("VAKA DISA AKTARIM HATASI: {}", e);
            }
        }
    }

    pub fn focus_cii_country(st: &mut AppState, idx: usize) {
        if let Some(c) = st.cii_rankings.get(idx).cloned() {
            st.follow_target_id = None;
            st.map_center_lat = c.lat;
            st.map_center_lon = c.lon;
            st.map_zoom = 3.2;
            st.hud_flap_frame = 4;
            st.live_status = format!(
                "CII ODAK: {} ({}) | Skor: {}/100 [{}] | {}",
                c.name, c.iso2, c.score, c.band.label(), c.driver_summary
            );
        }
    }

    pub fn spawn_cyber_pivot(&self, st: &mut AppState) {
        let ind = st.shodan_input_ip.trim().to_string();
        if ind.is_empty() || st.cyber_pivot_running {
            return;
        }
        st.cyber_pivot_running = true;
        st.live_status = format!("SIBER PIVOT (RDAP+DNS+BGP+URLhaus): {}...", ind);
        let state_arc = Arc::clone(&self.state);
        tokio::spawn(async move {
            let mut tmp = argus_core::ontology::TacticalOntology::default();
            let res = argus_ingest::cyber_pivot::run_cyber_pivot(&ind, &mut tmp).await;
            let mut lock = state_arc.write();
            lock.cyber_pivot_running = false;
            match res {
                Ok(pivot) => {
                    for n in tmp.nodes.values() {
                        lock.ontology.upsert_node(
                            &n.id,
                            n.kind,
                            &n.label,
                            &n.subtitle,
                            n.lat.zip(n.lon),
                            n.priority,
                            "CyberPivot",
                            n.provenance.confidence,
                        );
                    }
                    for l in &tmp.links {
                        lock.ontology.upsert_link(
                            &l.from_id,
                            &l.to_id,
                            l.kind,
                            &l.note,
                            "CyberPivot",
                            l.provenance.confidence,
                        );
                    }
                    let cid = format!("cyber:{}", pivot.indicator);
                    lock.graph_center_id = Some(cid);
                    lock.graph_selected_edge = 0;
                    lock.live_status = format!(
                        "SIBER PIVOT TAMAM: {} (+{} dugum, +{} bag) -> [L] Graf acildi",
                        pivot.indicator, pivot.nodes_added, pivot.links_added
                    );
                    lock.last_cyber_pivot = Some(pivot);
                    lock.set_view(ActiveView::Graph);
                }
                Err(e) => {
                    lock.live_status = format!("SIBER PIVOT HATA: {}", e);
                }
            }
            lock.total_events_received = lock.total_events_received.wrapping_add(1);
        });
    }

    // =========================================================================
    // SENTINEL v2: NAV RAIL, SQLite VAULT FTS5, WORKBENCH ACH & SYSTEM OPS
    // =========================================================================

    pub fn toggle_language(st: &mut AppState) {
        let next = st.ui_lang.toggle();
        st.set_ui_lang(next);
        let _ = st.save_session();
        st.live_status = argus_core::t(
            "ARAYUZ DILI: Turkce (TR) — Alt+G ile degistir",
            "INTERFACE LANGUAGE: English (EN) — press Alt+G to switch",
        )
        .to_string();
    }

    pub fn toggle_nav_rail(st: &mut AppState) {
        st.nav_rail_mode = (st.nav_rail_mode + 1) % 3;
        let lbl = match st.nav_rail_mode {
            0 => "Genis (Otomatik)",
            1 => "Kompakt Ikon",
            _ => "Gizli",
        };
        st.live_status = format!("SOL NAVIGASYON RAYI: {}", lbl);
    }

    pub fn open_vault_search(&self, st: &mut AppState) {
        st.vault_search_active = !st.vault_search_active;
        if st.vault_search_active {
            st.vault_search_selected = 0;
            self.run_vault_fts_search(st);
        }
    }

    pub fn run_vault_fts_search(&self, st: &mut AppState) {
        st.vault_search_results.clear();
        let Some(ref vault) = self.vault else {
            return;
        };
        if let Ok(hits) = vault.search_fts(&st.vault_search_query, 30) {
            for h in hits {
                st.vault_search_results.push(argus_core::types::VaultHitView {
                    ts_utc: h.ts_utc,
                    kind: h.kind,
                    source: h.source,
                    admiralty: h.admiralty,
                    entity_id: h.entity_id,
                    title: h.title,
                    snippet: h.snippet,
                    lat: h.lat,
                    lon: h.lon,
                });
            }
        }
        st.vault_search_selected = 0;
    }

    pub fn select_vault_hit(st: &mut AppState, idx: usize) {
        let Some(hit) = st.vault_search_results.get(idx).cloned() else {
            return;
        };
        st.vault_search_active = false;
        if let (Some(lat), Some(lon)) = (hit.lat, hit.lon) {
            st.follow_target_id = None;
            st.map_center_lat = lat;
            st.map_center_lon = lon;
            st.map_zoom = st.map_zoom.max(4.5);
        }
        if let Some(eid) = hit.entity_id.clone() {
            st.selected_target_id = Some(eid);
        }
        let ts_label = chrono::DateTime::from_timestamp(hit.ts_utc, 0)
            .map(|dt| dt.format("%Y-%m-%d %H:%M:%S UTC").to_string())
            .unwrap_or_else(|| "-".into());
        st.open_dialog(
            format!("VAULT KAYDI [{}] [{}]", hit.admiralty, hit.kind),
            vec![
                format!("Zaman     : {}", ts_label),
                format!("Kaynak    : {}", hit.source),
                format!("NATO Kodu : {}", hit.admiralty),
                format!(
                    "Varlik ID : {}",
                    hit.entity_id.as_deref().unwrap_or("-")
                ),
                format!("Baslik    : {}", hit.title),
                String::new(),
                hit.snippet,
            ],
        );
    }

    pub fn persist_active_ach_case(&self, st: &AppState) {
        if let (Some(ref vault), Some(case)) = (&self.vault, st.ach_cases.get(st.active_ach_case_idx)) {
            if let Ok(js) = serde_json::to_string(case) {
                vault.save_case_json(case.id.clone(), case.title.clone(), js);
            }
        }
    }

    pub fn workbench_new_case(&self, st: &mut AppState) {
        let next_num = st.ach_cases.len() + 1;
        let id = format!("CASE-{:03}", next_num);
        let title = format!(
            "Operasyon #{} ({:.2}N,{:.2}E)",
            next_num, st.map_center_lat, st.map_center_lon
        );
        let c = argus_core::tradecraft::AchCase {
            id: id.clone(),
            title: title.clone(),
            ..Default::default()
        };
        st.ach_cases.push(c);
        st.active_ach_case_idx = st.ach_cases.len() - 1;
        st.ach_cursor_row = 0;
        st.ach_cursor_col = 0;
        self.persist_active_ach_case(st);
        st.live_status = format!("YENI VAKA OLUSTURULDU: {} — {}", id, title);
    }

    pub fn workbench_toggle_ach_cell(&self, st: &mut AppState, row: usize, col: usize) {
        if let Some(case) = st.ach_cases.get_mut(st.active_ach_case_idx) {
            if row < case.evidence.len() && col < case.hypotheses.len() {
                st.ach_cursor_row = row;
                st.ach_cursor_col = col;
                case.cycle_rating(row, col);
                let code = case.rating_at(row, col).symbol().trim();
                let ev_id = case.evidence[row].id.clone();
                let hyp_id = case.hypotheses[col].short_code.clone();
                self.persist_active_ach_case(st);
                st.live_status = format!("ACH HUCRE GUNCELLENDI: {} x {} = [{}]", ev_id, hyp_id, code);
            }
        }
    }

    pub fn workbench_cycle_admiralty(&self, st: &mut AppState, is_source: bool) {
        let row = st.ach_cursor_row;
        if let Some(case) = st.ach_cases.get_mut(st.active_ach_case_idx) {
            if let Some(ev) = case.evidence.get_mut(row) {
                if is_source {
                    ev.grade = ev.grade.cycle_source();
                } else {
                    ev.grade = ev.grade.cycle_info();
                }
                let code = ev.grade.code();
                let ev_id = ev.id.clone();
                self.persist_active_ach_case(st);
                st.live_status = format!("NATO ADMIRALTY GUNCELLENDI: {} -> [{}]", ev_id, code);
            }
        }
    }

    pub fn workbench_export_icd203(&self, st: &mut AppState) {
        self.persist_active_ach_case(st);
        if let Some(case) = st.ach_cases.get(st.active_ach_case_idx) {
            match case.export_icd203_to_dir(std::path::Path::new("reports")) {
                Ok(path) => {
                    st.live_status = format!("ICD 203 RAPORU DISA AKTARILDI: {}", path.display());
                }
                Err(e) => {
                    st.live_status = format!("ICD 203 DISA AKTARIM HATASI: {}", e);
                }
            }
        }
    }

    pub fn system_ops_selected_feed_name(st: &AppState) -> Option<String> {
        let mut names: Vec<String> = st.feed_health.keys().cloned().collect();
        names.sort();
        let idx = st.system_ops_scroll.min(names.len().saturating_sub(1));
        names.get(idx).cloned()
    }

    pub fn system_ops_toggle_pause(st: &mut AppState) {
        let Some(name) = Self::system_ops_selected_feed_name(st) else {
            return;
        };
        if st.paused_feeds.contains(&name) {
            st.paused_feeds.remove(&name);
            if let Some(fh) = st.feed_health.get_mut(&name) {
                fh.paused = false;
                fh.circuit_open_until = None;
            }
            st.live_status = format!("SENSOR DEVAM ETTIRILDI: {}", name);
        } else {
            st.paused_feeds.insert(name.clone());
            if let Some(fh) = st.feed_health.get_mut(&name) {
                fh.paused = true;
            }
            st.live_status = format!("SENSOR DURAKLATILDI: {}", name);
        }
    }

    pub fn system_ops_refresh_selected(st: &mut AppState) {
        let Some(name) = Self::system_ops_selected_feed_name(st) else {
            return;
        };
        st.paused_feeds.remove(&name);
        if let Some(fh) = st.feed_health.get_mut(&name) {
            fh.paused = false;
            fh.circuit_open_until = None;
            fh.fail_streak = 0;
        }
        st.refresh_requested_feeds.insert(name.clone());
        st.live_status = format!("SENSOR ANLIK YENILEME KUYRUKLANDI: {}", name);
    }

    pub fn system_ops_refresh_all(st: &mut AppState) {
        let names: Vec<String> = st.feed_health.keys().cloned().collect();
        st.paused_feeds.clear();
        for name in &names {
            if let Some(fh) = st.feed_health.get_mut(name) {
                fh.paused = false;
                fh.circuit_open_until = None;
                fh.fail_streak = 0;
            }
            st.refresh_requested_feeds.insert(name.clone());
        }
        st.live_status = format!("TUM SENSORLER ({}) SIFIRLANDI VE YENILEME KUYRUKLANDI", names.len());
    }

    pub fn spawn_overpass_scan(&self, st: &mut AppState) {
        if st.overpass_running {
            return;
        }
        let lat = st.map_center_lat;
        let lon = st.map_center_lon;
        let linked_id = st.inspected_target().map(|t| {
            if t.domain == Domain::Air {
                format!("air:{}", t.id)
            } else {
                format!("sea:{}", t.id)
            }
        });
        st.overpass_running = true;
        st.live_status = format!("OSM OVERPASS POI TARANIYOR ({:.2}N,{:.2}E, 25km)...", lat, lon);
        let state_arc = Arc::clone(&self.state);
        tokio::spawn(async move {
            let t0 = std::time::Instant::now();
            let res = argus_ingest::overpass_poi::scan_tactical_pois(lat, lon, 25_000).await;
            let mut lock = state_arc.write();
            lock.overpass_running = false;
            match res {
                Ok(pois) => {
                    let cnt = pois.len();
                    argus_ingest::overpass_poi::inject_pois_into_ontology(
                        &pois,
                        &mut lock.ontology,
                        linked_id.as_deref(),
                    );
                    lock.tactical_pois = pois;
                    lock.record_feed_ok("OSM-Overpass", t0.elapsed().as_millis() as u64, cnt);
                    lock.live_status = format!(
                        "OSM OVERPASS TAMAM: {} taktik tesis bulundu ({:.2}N,{:.2}E)",
                        cnt, lat, lon
                    );
                }
                Err(e) => {
                    lock.record_feed_err(
                        "OSM-Overpass",
                        e.to_string(),
                        t0.elapsed().as_millis() as u64,
                    );
                    lock.live_status = format!("OSM OVERPASS HATA: {}", e);
                }
            }
            lock.total_events_received = lock.total_events_received.wrapping_add(1);
        });
    }

    pub fn spawn_gleif_lookup(&self, st: &mut AppState) {
        if st.gleif_running {
            return;
        }
        let query = if !st.shodan_input_ip.trim().is_empty()
            && st.shodan_input_ip.chars().any(|c| c.is_ascii_alphabetic())
        {
            st.shodan_input_ip.trim().to_string()
        } else if let Some(t) = st.inspected_target() {
            t.operator_branch
                .clone()
                .or_else(|| t.operator_country.clone())
                .unwrap_or_else(|| t.callsign.clone())
        } else {
            "SOVCOMFLOT".to_string()
        };
        let linked_id = st.inspected_target().map(|t| {
            if t.domain == Domain::Air {
                format!("air:{}", t.id)
            } else {
                format!("sea:{}", t.id)
            }
        });
        st.gleif_running = true;
        st.live_status = format!("GLEIF LEI KURUMSAL SAHIPLIK SORGULANIYOR: '{}'...", query);
        let state_arc = Arc::clone(&self.state);
        tokio::spawn(async move {
            let t0 = std::time::Instant::now();
            let res = argus_ingest::gleif_corp::lookup_gleif_entities(&query).await;
            let mut lock = state_arc.write();
            lock.gleif_running = false;
            match res {
                Ok(ents) => {
                    let cnt = ents.len();
                    argus_ingest::gleif_corp::inject_gleif_into_ontology(
                        &ents,
                        linked_id.as_deref(),
                        &mut lock.ontology,
                    );
                    lock.gleif_results = ents;
                    lock.record_feed_ok("GLEIF-LEI", t0.elapsed().as_millis() as u64, cnt);
                    lock.live_status = format!(
                        "GLEIF LEI TAMAM ('{}'): {} kurulus bulundu -> Ontolojiye baglandi",
                        query, cnt
                    );
                }
                Err(e) => {
                    lock.record_feed_err(
                        "GLEIF-LEI",
                        e.to_string(),
                        t0.elapsed().as_millis() as u64,
                    );
                    lock.live_status = format!("GLEIF LEI HATA: {}", e);
                }
            }
            lock.total_events_received = lock.total_events_received.wrapping_add(1);
        });
    }

    pub fn spawn_kiwi_df_scan(&self, st: &mut AppState) {
        if st.df_scan_running {
            return;
        }
        let freq_khz = st.current_frequency_khz;
        let mode = st.sdr_mode.clone();
        let nodes = st.sdr_nodes.clone();
        if nodes.is_empty() {
            st.live_status = "KIWISDR DF HATA: Aktif KiwiSDR dugumu yok".into();
            return;
        }
        st.df_scan_running = true;
        st.live_status = format!(
            "KIWISDR COKLU-ALICI DF TARAMASI ({:.1} kHz {})...",
            freq_khz, mode
        );
        let state_arc = Arc::clone(&self.state);
        tokio::spawn(async move {
            let t0 = std::time::Instant::now();
            let res = argus_ingest::kiwisdr_df::run_multi_kiwi_df(freq_khz, &mode, &nodes).await;
            let mut lock = state_arc.write();
            lock.df_scan_running = false;
            match res {
                Ok(fix) => {
                    let msg = format!(
                        "DF-FIX {:.1}kHz {}: {:.2}N,{:.2}E (±{:.0}km, {} alici)",
                        fix.frequency_khz,
                        fix.mode,
                        fix.est_lat,
                        fix.est_lon,
                        fix.radius_km,
                        fix.receivers.len()
                    );
                    lock.df_fixes.insert(0, fix);
                    lock.df_fixes.truncate(12);
                    lock.record_feed_ok("KiwiSDR-DF", t0.elapsed().as_millis() as u64, 1);
                    lock.live_status = msg;
                }
                Err(e) => {
                    lock.record_feed_err(
                        "KiwiSDR-DF",
                        e.to_string(),
                        t0.elapsed().as_millis() as u64,
                    );
                    lock.live_status = format!("KIWISDR DF HATA: {}", e);
                }
            }
            lock.total_events_received = lock.total_events_received.wrapping_add(1);
        });
    }

    // =========================================================================
    // SENTINEL v5: STAC EO AOI SCAN, WEBHOOK TEST, ATAK CoT / GEOJSON EXPORT
    // =========================================================================

    pub fn spawn_stac_eo_scan(&self, st: &mut AppState, lat: f64, lon: f64) {
        if !lat.is_finite() || !lon.is_finite() {
            return;
        }
        st.live_status = format!("STAC EO (Sentinel-2 L2A) taraniyor: {:.3}, {:.3}...", lat, lon);
        let state_arc = Arc::clone(&self.state);
        tokio::spawn(async move {
            let t0 = std::time::Instant::now();
            let client = reqwest::Client::builder()
                .user_agent("ArgusOSINT/1.0")
                .timeout(std::time::Duration::from_secs(15))
                .build()
                .unwrap_or_default();
            let res = argus_ingest::stac_eo::fetch_stac_scene_items(
                &client, lat, lon, 0.75, 45.0, 6,
            )
            .await;
            let mut lock = state_arc.write();
            match res {
                Ok(scenes) => {
                    let count = scenes.len();
                    lock.stac_scenes = scenes;
                    lock.record_feed_ok("STAC-EO", t0.elapsed().as_millis() as u64, count);
                    lock.live_status = format!(
                        "STAC EO TAMAM: {:.2}N,{:.2}E icin {} Sentinel-2 sahnesi",
                        lat, lon, count
                    );
                }
                Err(e) => {
                    lock.record_feed_err("STAC-EO", e.to_string(), t0.elapsed().as_millis() as u64);
                    lock.live_status = format!("STAC EO HATA: {}", e);
                }
            }
            lock.total_events_received = lock.total_events_received.wrapping_add(1);
        });
    }

    pub fn spawn_test_webhook(&self, st: &mut AppState, url_override: Option<String>) {
        let target_url = url_override
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .or_else(|| {
                st.config
                    .notifications
                    .webhook_url
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
            })
            .or_else(|| {
                st.config
                    .notifications
                    .discord_webhook_url
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
            });

        let Some(url) = target_url else {
            st.live_status = argus_core::t(
                "Webhook test hatasi: URL tanimli degil",
                "Webhook test failed: no URL configured",
            )
            .to_string();
            return;
        };

        st.live_status = argus_core::t(
            "Test webhook bildirimi gonderiliyor...",
            "Sending test webhook notification...",
        )
        .to_string();
        let state_arc = Arc::clone(&self.state);
        tokio::spawn(async move {
            argus_ingest::dispatch_webhook_notification(
                &url,
                "ARGUS Sentinel v5 Webhook Test",
                "Operational webhook connectivity check from Sentinel Ops Center.",
            )
            .await;
            let mut lock = state_arc.write();
            lock.live_status = argus_core::t(
                "Test webhook bildirimi gonderildi",
                "Test webhook notification dispatched",
            )
            .to_string();
        });
    }

    pub fn export_target_cot_xml(
        st: &mut AppState,
        target_id: Option<&str>,
    ) -> Option<std::path::PathBuf> {
        let track = target_id
            .and_then(|id| st.targets.iter().find(|t| t.id == id).cloned())
            .or_else(|| st.inspected_target())?;
        let xml = argus_core::tak_cot::target_to_cot_xml(&track, 15);
        let dir = std::path::Path::new("reports");
        if std::fs::create_dir_all(dir).is_err() {
            return None;
        }
        let stamp = chrono::Utc::now().format("%Y%m%d_%H%M%S");
        let slug: String = track
            .id
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .take(24)
            .collect();
        let path = dir.join(format!("cot_{}_{}.cot", slug, stamp));
        match std::fs::write(&path, xml) {
            Ok(()) => {
                st.live_status = format!("ATAK CoT XML DISA AKTARILDI: {}", path.display());
                Some(path)
            }
            Err(e) => {
                st.live_status = format!("CoT XML HATA: {}", e);
                None
            }
        }
    }

    pub fn export_targets_geojson_file(st: &mut AppState) -> Option<std::path::PathBuf> {
        let tracks: Vec<TargetTrack> = st.targets.iter().take(2000).cloned().collect();
        let gj = argus_core::tak_cot::targets_to_geojson(&tracks);
        let dir = std::path::Path::new("reports");
        if std::fs::create_dir_all(dir).is_err() {
            return None;
        }
        let stamp = chrono::Utc::now().format("%Y%m%d_%H%M%S");
        let path = dir.join(format!("targets_{}.geojson", stamp));
        match std::fs::write(&path, gj) {
            Ok(()) => {
                st.live_status = format!(
                    "TARGETS GEOJSON ({} hedef): {}",
                    tracks.len(),
                    path.display()
                );
                Some(path)
            }
            Err(e) => {
                st.live_status = format!("GEOJSON HATA: {}", e);
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::palette::build_palette_entries;
    use argus_core::config::AppConfig;

    #[test]
    fn test_parse_lat_lon_formats() {
        assert_eq!(ArgusController::parse_lat_lon("39.92, 32.85"), Some((39.92, 32.85)));
        assert_eq!(ArgusController::parse_lat_lon("41.0082 28.9784"), Some((41.0082, 28.9784)));
        assert_eq!(ArgusController::parse_lat_lon("-33.86; 151.20"), Some((-33.86, 151.20)));
        assert_eq!(ArgusController::parse_lat_lon("95.0, 20.0"), None);
        assert_eq!(ArgusController::parse_lat_lon("invalid"), None);
    }

    #[test]
    fn test_command_palette_filters_commands_and_targets() {
        let mut st = AppState::new(AppConfig::default());
        st.upsert_target(TargetTrack {
            id: "ae0411".to_string(),
            callsign: "FORTE11".to_string(),
            domain: Domain::Air,
            geo: argus_core::types::GeoPoint::new(43.1, 32.5, Some(16000.0)),
            alt_geom: None,
            speed_kts: Some(320.0),
            heading_deg: Some(90.0),
            vertical_rate_fpm: None,
            squawk: None,
            is_military: true,
            operator_country: None,
            operator_branch: None,
            airframe_or_vessel_class: None,
            origin: None,
            destination: None,
            vessel_type: None,
            info: String::new(),
            last_seen: Utc::now(),
        });

        st.command_palette.query = "delta".to_string();
        let entries = build_palette_entries(&st);
        assert!(entries.iter().any(|e| e.label.contains("Delta")));

        st.command_palette.query = "forte11".to_string();
        let target_entries = build_palette_entries(&st);
        assert!(target_entries.iter().any(|e| e.category == "HEDEF" && e.label.contains("FORTE11")));
    }

    #[test]
    fn test_alert_click_base_prefix_and_non_track_focus() {
        let mut st = AppState::new(AppConfig::default());
        st.upsert_target(TargetTrack {
            id: "ae0411".to_string(),
            callsign: "FORTE11".to_string(),
            domain: Domain::Air,
            geo: argus_core::types::GeoPoint::new(37.0, 35.4, Some(15000.0)),
            alt_geom: None,
            speed_kts: Some(320.0),
            heading_deg: Some(90.0),
            vertical_rate_fpm: None,
            squawk: None,
            is_military: true,
            operator_country: None,
            operator_branch: None,
            airframe_or_vessel_class: None,
            origin: None,
            destination: None,
            vessel_type: None,
            info: String::new(),
            last_seen: Utc::now(),
        });
        st.alerts.push(argus_core::types::AlertItem {
            timestamp: Utc::now(),
            domain: "HAVA".to_string(),
            severity: ThreatSeverity::Warning,
            message: "INCIRLIK sortie".to_string(),
            target_id: Some("BASE:INC:ae0411".to_string()),
        });

        let sfx = ArgusController::handle_alert_click(&mut st, 0, false);
        assert!(sfx.is_some());
        assert_eq!(st.selected_target_id.as_deref(), Some("ae0411"));
        assert!((st.map_center_lat - 37.0).abs() < 1e-6);

        st.earthquakes.push(argus_core::types::Earthquake {
            id: "EQ1".to_string(),
            mag: 5.4,
            place: "Aegean Sea".to_string(),
            depth_km: 12.0,
            lat: 38.5,
            lon: 26.2,
            time: Utc::now(),
            url: String::new(),
        });
        st.selected_domain = 50;
        st.selected_row = 0;
        ArgusController::focus_selected_on_map(&mut st);
        assert!((st.map_center_lat - 38.5).abs() < 1e-6);
        assert!((st.map_center_lon - 26.2).abs() < 1e-6);
    }

    #[test]
    fn test_visible_sea_filter_and_ai_dialog_title() {
        assert!(ArgusController::is_ai_dialog_title("GEMINI AI ANALIZ RAPORU (12:00 UTC)"));
        assert!(ArgusController::is_ai_dialog_title("OLLAMA AI ANALIZ RAPORU (12:00 UTC)"));
        assert!(!ArgusController::is_ai_dialog_title("T-DOSSIER: THY1 [4ba123]"));

        let mut st = AppState::new(AppConfig::default());
        for (id, cs) in [("2710001", "TCG ANADOLU"), ("2710002", "MV ISTANBUL")] {
            st.upsert_target(TargetTrack {
                id: id.to_string(),
                callsign: cs.to_string(),
                domain: Domain::Sea,
                geo: argus_core::types::GeoPoint::new(41.0, 29.0, None),
                alt_geom: None,
                speed_kts: Some(12.0),
                heading_deg: Some(180.0),
                vertical_rate_fpm: None,
                squawk: None,
                is_military: cs.starts_with("TCG"),
                operator_country: Some("Turkey".to_string()),
                operator_branch: None,
                airframe_or_vessel_class: None,
                origin: None,
                destination: None,
                vessel_type: None,
                info: String::new(),
                last_seen: Utc::now(),
            });
        }
        st.search_query = "istanbul".to_string();
        st.sea_scroll = 0;
        ArgusController::sync_sea_selection(&mut st);
        assert_eq!(st.selected_target_id.as_deref(), Some("2710002"));
        let vis = ArgusController::vessel_at_visible(&mut st, 0).expect("filtered vessel");
        assert_eq!(vis.id, "2710002");
    }
}
