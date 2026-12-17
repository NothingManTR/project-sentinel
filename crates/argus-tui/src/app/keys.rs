use argus_runtime::ArgusController;
use super::App;
use crate::audio::SoundEffect;
use crate::widgets::command_palette::build_palette_entries;
use argus_core::types::ActiveView;
use crossterm::event::{KeyCode, KeyModifiers};
use std::sync::Arc;

impl App {
    pub(super) async fn handle_key(&mut self, code: KeyCode, modifiers: KeyModifiers) {
        if modifiers.contains(KeyModifiers::CONTROL) && code == KeyCode::Char('c') {
            self.should_quit = true;
            return;
        }

        let mut st = self.ctrl.state.write();

        // 0. Komut Paleti (Ctrl+K) — herhangi bir ekrandan ac/kapa (U-1)
        if modifiers.contains(KeyModifiers::CONTROL) && matches!(code, KeyCode::Char('k') | KeyCode::Char('K')) {
            st.command_palette.is_open = !st.command_palette.is_open;
            st.command_palette.query.clear();
            st.command_palette.selected_idx = 0;
            self.ctrl.audio.play(SoundEffect::Click);
            return;
        }

        if st.command_palette.is_open {
            match code {
                KeyCode::Esc => {
                    st.command_palette.is_open = false;
                    st.command_palette.query.clear();
                    self.ctrl.audio.play(SoundEffect::Click);
                }
                KeyCode::Up => {
                    st.command_palette.selected_idx =
                        st.command_palette.selected_idx.saturating_sub(1);
                }
                KeyCode::Down => {
                    let max_i = build_palette_entries(&st).len().saturating_sub(1);
                    st.command_palette.selected_idx =
                        (st.command_palette.selected_idx + 1).min(max_i);
                }
                KeyCode::Backspace => {
                    st.command_palette.query.pop();
                    st.command_palette.selected_idx = 0;
                }
                KeyCode::Enter => {
                    let entries = build_palette_entries(&st);
                    let idx = st
                        .command_palette
                        .selected_idx
                        .min(entries.len().saturating_sub(1));
                    if let Some(entry) = entries.into_iter().nth(idx) {
                        self.execute_palette_command(&mut st, entry.command);
                        self.ctrl.audio.play(SoundEffect::Blip);
                    }
                }
                KeyCode::Char(c)
                    if !modifiers.contains(KeyModifiers::CONTROL)
                        && !modifiers.contains(KeyModifiers::ALT)
                        && st.command_palette.query.chars().count() < 48 =>
                {
                    st.command_palette.query.push(c);
                    st.command_palette.selected_idx = 0;
                }
                _ => {}
            }
            return;
        }

        // 0.5 Faz 1: Analist Sorgu Cubugu (`:`) — herhangi bir ekrandan sorgu & yer arama
        if st.analyst_bar_active {
            match code {
                KeyCode::Esc => {
                    st.analyst_bar_active = false;
                    self.ctrl.audio.play(SoundEffect::Click);
                }
                KeyCode::Enter => {
                    ArgusController::execute_analyst_query(&mut st);
                    self.ctrl.audio.play(SoundEffect::Blip);
                }
                KeyCode::Backspace => {
                    st.analyst_input.pop();
                }
                KeyCode::Char(c)
                    if !modifiers.contains(KeyModifiers::CONTROL)
                        && !modifiers.contains(KeyModifiers::ALT)
                        && st.analyst_input.chars().count() < 120 =>
                {
                    st.analyst_input.push(c);
                }
                _ => {}
            }
            return;
        }

        // 0.6 SENTINEL v2: SQLite Vault FTS5 Arama Modali
        if st.vault_search_active {
            match code {
                KeyCode::Esc => {
                    st.vault_search_active = false;
                    self.ctrl.audio.play(SoundEffect::Click);
                }
                KeyCode::Up => {
                    st.vault_search_selected = st.vault_search_selected.saturating_sub(1);
                }
                KeyCode::Down => {
                    let max_i = st.vault_search_results.len().saturating_sub(1);
                    st.vault_search_selected = (st.vault_search_selected + 1).min(max_i);
                }
                KeyCode::Enter => {
                    let idx = st.vault_search_selected;
                    ArgusController::select_vault_hit(&mut st, idx);
                    self.ctrl.audio.play(SoundEffect::Blip);
                }
                KeyCode::Backspace => {
                    st.vault_search_query.pop();
                    self.run_vault_fts_search(&mut st);
                }
                KeyCode::Char(c)
                    if !modifiers.contains(KeyModifiers::CONTROL)
                        && !modifiers.contains(KeyModifiers::ALT)
                        && st.vault_search_query.chars().count() < 80 =>
                {
                    st.vault_search_query.push(c);
                    self.run_vault_fts_search(&mut st);
                }
                _ => {}
            }
            return;
        }

        // 1. Eğer diyalog açıksa (AI soru + çok-turlu takip sorusu dahil) etkileşimleri yönet
        if st.is_dialog_open {
            let is_ai_dialog = ArgusController::is_ai_dialog_title(&st.dialog_title);
            if is_ai_dialog && st.ai_prompt_input_active {
                match code {
                    KeyCode::Esc => {
                        st.ai_prompt_input_active = false;
                        self.ctrl.audio.play(SoundEffect::Click);
                    }
                    KeyCode::Enter => {
                        st.ai_mode = 3;
                        st.ai_prompt_input_active = false;
                        ArgusController::spawn_ai_sitrep(&self.ctrl.state, &mut st, true);
                        self.ctrl.audio.play(SoundEffect::Blip);
                    }
                    KeyCode::Backspace => {
                        st.ai_custom_prompt.pop();
                    }
                    KeyCode::Char(c)
                        if !modifiers.contains(KeyModifiers::CONTROL)
                            && !modifiers.contains(KeyModifiers::ALT)
                            && st.ai_custom_prompt.chars().count() < 160 =>
                    {
                        st.ai_custom_prompt.push(c);
                    }
                    _ => {}
                }
                return;
            }

            if is_ai_dialog && st.ai_followup_input_active {
                match code {
                    KeyCode::Esc => {
                        st.ai_followup_input_active = false;
                        self.ctrl.audio.play(SoundEffect::Click);
                    }
                    KeyCode::Enter => {
                        let q = std::mem::take(&mut st.ai_followup_input);
                        st.ai_followup_input_active = false;
                        ArgusController::spawn_ai_followup(&self.ctrl.state, &mut st, q);
                        self.ctrl.audio.play(SoundEffect::Blip);
                    }
                    KeyCode::Backspace => {
                        st.ai_followup_input.pop();
                    }
                    KeyCode::Char(c)
                        if !modifiers.contains(KeyModifiers::CONTROL)
                            && !modifiers.contains(KeyModifiers::ALT)
                            && st.ai_followup_input.chars().count() < 180 =>
                    {
                        st.ai_followup_input.push(c);
                    }
                    _ => {}
                }
                return;
            }

            match code {
                KeyCode::Esc | KeyCode::Enter => {
                    st.ai_prompt_input_active = false;
                    st.ai_followup_input_active = false;
                    st.close_dialog();
                    self.ctrl.audio.play(SoundEffect::Click);
                }
                KeyCode::Char('s') if modifiers.contains(KeyModifiers::CONTROL) => {
                    if let Some(path) = st.save_dialog_to_markdown() {
                        st.dialog_content.push(format!("[*] DOSYAYA KAYDEDILDI: {}", path));
                    }
                    self.ctrl.audio.play(SoundEffect::Blip);
                }
                KeyCode::Char('k') | KeyCode::Char('K') => {
                    if let Some(path) = st.save_dialog_to_markdown() {
                        st.dialog_content.push(format!("[*] DOSYAYA KAYDEDILDI: {}", path));
                    }
                    self.ctrl.audio.play(SoundEffect::Blip);
                }
                KeyCode::Char('h') | KeyCode::Char('H') => {
                    if let Some(path) = st.export_html_briefing_deck() {
                        st.dialog_content.push(format!("[*] HTML BRIFING KAYDEDILDI: {}", path));
                    }
                    self.ctrl.audio.play(SoundEffect::Blip);
                }
                KeyCode::Char('e') | KeyCode::Char('E') => {
                    ArgusController::append_dialog_to_notepad(&mut st);
                    self.ctrl.audio.play(SoundEffect::Blip);
                }
                KeyCode::Char(c) if is_ai_dialog && (('1'..='3').contains(&c) || c == '5' || c == '6') => {
                    let m = match c {
                        '5' => 4,
                        '6' => 5,
                        _ => (c as usize) - ('1' as usize),
                    };
                    st.ai_mode = m;
                    ArgusController::spawn_ai_sitrep(&self.ctrl.state, &mut st, true);
                    self.ctrl.audio.play(SoundEffect::Blip);
                }
                KeyCode::Char('4') if is_ai_dialog => {
                    st.ai_mode = 3;
                    st.ai_followup_input_active = false;
                    st.ai_prompt_input_active = true;
                    self.ctrl.audio.play(SoundEffect::Click);
                }
                KeyCode::Char('f') | KeyCode::Char('F') if is_ai_dialog => {
                    st.ai_prompt_input_active = false;
                    st.ai_followup_input_active = true;
                    self.ctrl.audio.play(SoundEffect::Click);
                }
                KeyCode::Char('r') | KeyCode::Char('R') if is_ai_dialog => {
                    ArgusController::spawn_ai_sitrep(&self.ctrl.state, &mut st, true);
                    self.ctrl.audio.play(SoundEffect::Blip);
                }
                KeyCode::Up => st.dialog_scroll = st.dialog_scroll.saturating_sub(1),
                KeyCode::Down => st.dialog_scroll = st.dialog_scroll.saturating_add(1),
                KeyCode::PageUp => st.dialog_scroll = st.dialog_scroll.saturating_sub(6),
                KeyCode::PageDown => st.dialog_scroll = st.dialog_scroll.saturating_add(6),
                _ => {}
            }
            return;
        }

        // 2. GEOINT Koordinata Git (Go-To Lat,Lon) giris modu (U-2)
        if st.geoint_goto_active {
            match code {
                KeyCode::Esc => {
                    st.geoint_goto_active = false;
                    self.ctrl.audio.play(SoundEffect::Click);
                }
                KeyCode::Enter => {
                    if ArgusController::apply_geoint_goto(&mut st) {
                        self.ctrl.audio.play(SoundEffect::Blip);
                    } else {
                        self.ctrl.audio.play(SoundEffect::Click);
                    }
                }
                KeyCode::Backspace => {
                    st.geoint_goto_input.pop();
                }
                KeyCode::Char(c)
                    if !modifiers.contains(KeyModifiers::CONTROL)
                        && !modifiers.contains(KeyModifiers::ALT)
                        && (c.is_ascii_alphanumeric() || matches!(c, '.' | ',' | '-' | ' ' | ';' | '/' | ':'))
                        && st.geoint_goto_input.len() < 42 =>
                {
                    st.geoint_goto_input.push(c);
                }
                _ => {}
            }
            return;
        }

        // 2.5 Canlı Arama Çubuğu Modu (U-3)
        if st.is_search_active {
            match code {
                KeyCode::Esc => {
                    st.search_query.clear();
                    st.is_search_active = false;
                    ArgusController::sync_active_view_after_search(&mut st);
                    self.ctrl.audio.play(SoundEffect::Click);
                }
                KeyCode::Enter => {
                    st.is_search_active = false;
                    ArgusController::sync_active_view_after_search(&mut st);
                    self.ctrl.audio.play(SoundEffect::Blip);
                }
                KeyCode::Backspace => {
                    st.search_query.pop();
                }
                KeyCode::Char(c)
                    if !modifiers.contains(KeyModifiers::CONTROL)
                        && !modifiers.contains(KeyModifiers::ALT)
                        && st.search_query.chars().count() < 64 =>
                {
                    st.search_query.push(c);
                }
                _ => {}
            }
            return;
        }

        if (code == KeyCode::Char('/')
            && st.active_view != ActiveView::Calculator
            && (st.active_view != ActiveView::Notepad || st.notepad.focus_sidebar))
            || (modifiers.contains(KeyModifiers::CONTROL) && matches!(code, KeyCode::Char('f') | KeyCode::Char('F')))
        {
            st.is_search_active = true;
            self.ctrl.audio.play(SoundEffect::Click);
            return;
        }

        // 2.8 Faz 1 + Gotham UI: Alt+1..6 Sensor Optigi, Alt+L Komuta Masasi Duzeni, Ctrl+B Vakaya Ekle
        if modifiers.contains(KeyModifiers::ALT) {
            if let KeyCode::Char(c) = code {
                if ('1'..='6').contains(&c) {
                    if let Some(opt) = argus_core::theme::SensorOptics::from_digit((c as u8) - b'0') {
                        ArgusController::set_sensor_optics(&mut st, opt);
                        self.ctrl.audio.play(SoundEffect::Click);
                    }
                    return;
                }
                if matches!(c, 'l' | 'L') {
                    ArgusController::cycle_dashboard_layout(&mut st);
                    self.ctrl.audio.play(SoundEffect::Click);
                    return;
                }
                if matches!(c, 'g' | 'G') {
                    ArgusController::toggle_language(&mut st);
                    self.ctrl.audio.play(SoundEffect::Click);
                    return;
                }
            }
        }
        if modifiers.contains(KeyModifiers::CONTROL) {
            match code {
                KeyCode::Char('b') | KeyCode::Char('B') => {
                    self.add_selected_to_case(&mut st);
                    self.ctrl.audio.play(SoundEffect::Blip);
                    return;
                }
                KeyCode::Char('w') | KeyCode::Char('W') => {
                    st.set_view(ActiveView::Workbench);
                    self.ctrl.audio.play(SoundEffect::Click);
                    return;
                }
                KeyCode::Char('g') | KeyCode::Char('G') => {
                    self.open_vault_search(&mut st);
                    self.ctrl.audio.play(SoundEffect::Click);
                    return;
                }
                KeyCode::Char('n') | KeyCode::Char('N') if st.active_view != ActiveView::Notepad => {
                    ArgusController::toggle_nav_rail(&mut st);
                    self.ctrl.audio.play(SoundEffect::Click);
                    return;
                }
                _ => {}
            }
        }

        // 3. F-Tuşları ile Çalışma Alanı Değiştirme (Global Kısayollar)
        match code {
            KeyCode::F(1) => { st.set_view(ActiveView::Dashboard); self.ctrl.audio.play(SoundEffect::Click); return; }
            KeyCode::F(2) => { st.set_view(ActiveView::Geoint); self.ctrl.audio.play(SoundEffect::Click); return; }
            KeyCode::F(3) => {
                st.set_view(ActiveView::AirTracks);
                st.sync_air_selection();
                self.ctrl.audio.play(SoundEffect::Click);
                return;
            }
            KeyCode::F(4) => {
                st.set_view(ActiveView::SeaTracks);
                ArgusController::sync_sea_selection(&mut st);
                self.ctrl.audio.play(SoundEffect::Click);
                return;
            }
            KeyCode::F(5) => {
                if st.active_view == ActiveView::Notepad {
                    ArgusController::run_notepad_action(&mut st, 1);
                    self.ctrl.audio.play(SoundEffect::Click);
                    return;
                } else {
                    st.set_view(ActiveView::Sigint);
                    self.ctrl.audio.play(SoundEffect::Click);
                    return;
                }
            }
            KeyCode::F(6) => { st.set_view(ActiveView::Osint); self.ctrl.audio.play(SoundEffect::Click); return; }
            KeyCode::F(7) => { st.set_view(ActiveView::Cyberint); self.ctrl.audio.play(SoundEffect::Click); return; }
            KeyCode::F(8) => { st.set_view(ActiveView::Satint); self.ctrl.audio.play(SoundEffect::Click); return; }
            KeyCode::F(9) => { st.set_view(ActiveView::Masint); self.ctrl.audio.play(SoundEffect::Click); return; }
            KeyCode::F(10) => {
                st.set_view(ActiveView::Notepad);
                st.refresh_notepad_files();
                self.ctrl.audio.play(SoundEffect::Click);
                return;
            }
            KeyCode::F(11) => { st.set_view(ActiveView::Calculator); self.ctrl.audio.play(SoundEffect::Click); return; }
            KeyCode::F(12) => {
                st.set_view(ActiveView::SystemOps);
                self.ctrl.audio.play(SoundEffect::Click);
                return;
            }
            KeyCode::Char('?') if !(st.active_view == ActiveView::Notepad && !st.notepad.focus_sidebar) => {
                ArgusController::open_help_dialog(&mut st);
                self.ctrl.audio.play(SoundEffect::Blip);
                return;
            }
            _ => {}
        }

        // 4. Özel Çalışma Alanı Girişleri (Workbench, SystemOps, Graph, Cockpit, AirTracks, SeaTracks, Notepad, Calculator, Cyberint, Sigint)
        match st.active_view {
            ActiveView::Workbench => {
                match code {
                    KeyCode::Esc => {
                        st.set_view(ActiveView::Dashboard);
                        self.ctrl.audio.play(SoundEffect::Click);
                        return;
                    }
                    KeyCode::Up => {
                        st.ach_cursor_row = st.ach_cursor_row.saturating_sub(1);
                        return;
                    }
                    KeyCode::Down => {
                        let max_r = st
                            .ach_cases
                            .get(st.active_ach_case_idx)
                            .map(|c| c.evidence.len().saturating_sub(1))
                            .unwrap_or(0);
                        st.ach_cursor_row = (st.ach_cursor_row + 1).min(max_r);
                        return;
                    }
                    KeyCode::Left => {
                        st.ach_cursor_col = st.ach_cursor_col.saturating_sub(1);
                        return;
                    }
                    KeyCode::Right => {
                        let max_c = st
                            .ach_cases
                            .get(st.active_ach_case_idx)
                            .map(|c| c.hypotheses.len().saturating_sub(1))
                            .unwrap_or(0);
                        st.ach_cursor_col = (st.ach_cursor_col + 1).min(max_c);
                        return;
                    }
                    KeyCode::Char(' ') | KeyCode::Enter => {
                        let r = st.ach_cursor_row;
                        let c = st.ach_cursor_col;
                        self.workbench_toggle_ach_cell(&mut st, r, c);
                        self.ctrl.audio.play(SoundEffect::Click);
                        return;
                    }
                    KeyCode::Char('a') | KeyCode::Char('A') => {
                        self.workbench_cycle_admiralty(&mut st, true);
                        self.ctrl.audio.play(SoundEffect::Click);
                        return;
                    }
                    KeyCode::Char('1') => {
                        self.workbench_cycle_admiralty(&mut st, false);
                        self.ctrl.audio.play(SoundEffect::Click);
                        return;
                    }
                    KeyCode::Char('n') | KeyCode::Char('N') => {
                        self.workbench_new_case(&mut st);
                        self.ctrl.audio.play(SoundEffect::Blip);
                        return;
                    }
                    KeyCode::Char('e') | KeyCode::Char('E') => {
                        self.workbench_export_icd203(&mut st);
                        self.ctrl.audio.play(SoundEffect::Blip);
                        return;
                    }
                    KeyCode::Char('v') | KeyCode::Char('V') => {
                        ArgusController::run_claim_verification(&mut st);
                        self.ctrl.audio.play(SoundEffect::Blip);
                        return;
                    }
                    KeyCode::Char('o') | KeyCode::Char('O') => {
                        self.spawn_oi_forecast(&mut st);
                        self.ctrl.audio.play(SoundEffect::Blip);
                        return;
                    }
                    KeyCode::Char('[') => {
                        st.active_ach_case_idx = st.active_ach_case_idx.saturating_sub(1);
                        st.ach_cursor_row = 0;
                        st.ach_cursor_col = 0;
                        self.ctrl.audio.play(SoundEffect::Click);
                        return;
                    }
                    KeyCode::Char(']') => {
                        let max_c = st.ach_cases.len().saturating_sub(1);
                        st.active_ach_case_idx = (st.active_ach_case_idx + 1).min(max_c);
                        st.ach_cursor_row = 0;
                        st.ach_cursor_col = 0;
                        self.ctrl.audio.play(SoundEffect::Click);
                        return;
                    }
                    KeyCode::Char('q') | KeyCode::Char('Q') => {
                        self.should_quit = true;
                        return;
                    }
                    _ => return,
                }
            }
            ActiveView::SystemOps => {
                match code {
                    KeyCode::Esc => {
                        st.set_view(ActiveView::Dashboard);
                        self.ctrl.audio.play(SoundEffect::Click);
                        return;
                    }
                    KeyCode::Up => {
                        st.system_ops_scroll = st.system_ops_scroll.saturating_sub(1);
                        return;
                    }
                    KeyCode::Down => {
                        let max_i = st.feed_health.len().saturating_sub(1);
                        st.system_ops_scroll = (st.system_ops_scroll + 1).min(max_i);
                        return;
                    }
                    KeyCode::Char(' ') => {
                        ArgusController::system_ops_toggle_pause(&mut st);
                        self.ctrl.audio.play(SoundEffect::Click);
                        return;
                    }
                    KeyCode::Char('r') | KeyCode::Char('R') => {
                        ArgusController::system_ops_refresh_selected(&mut st);
                        self.ctrl.audio.play(SoundEffect::Blip);
                        return;
                    }
                    KeyCode::Char('a') | KeyCode::Char('A') => {
                        ArgusController::system_ops_refresh_all(&mut st);
                        self.ctrl.audio.play(SoundEffect::Blip);
                        return;
                    }
                    KeyCode::Char('q') | KeyCode::Char('Q') => {
                        self.should_quit = true;
                        return;
                    }
                    _ => return,
                }
            }
            ActiveView::Graph => {
                match code {
                    KeyCode::Esc | KeyCode::Char('l') | KeyCode::Char('L') => {
                        ArgusController::toggle_graph_view(&mut st);
                        self.ctrl.audio.play(SoundEffect::Click);
                        return;
                    }
                    KeyCode::Char('1') => {
                        st.graph_max_hops = 1;
                        self.ctrl.audio.play(SoundEffect::Click);
                        return;
                    }
                    KeyCode::Char('2') => {
                        st.graph_max_hops = 2;
                        self.ctrl.audio.play(SoundEffect::Click);
                        return;
                    }
                    KeyCode::Up => {
                        st.graph_selected_edge = st.graph_selected_edge.saturating_sub(1);
                        return;
                    }
                    KeyCode::Down => {
                        st.graph_selected_edge = st.graph_selected_edge.saturating_add(1);
                        return;
                    }
                    KeyCode::Enter => {
                        let idx = st.graph_selected_edge;
                        ArgusController::graph_pivot_edge(&mut st, idx);
                        self.ctrl.audio.play(SoundEffect::Blip);
                        return;
                    }
                    KeyCode::Char('s') | KeyCode::Char('S') => {
                        ArgusController::export_ontology_stix(&mut st);
                        self.ctrl.audio.play(SoundEffect::Blip);
                        return;
                    }
                    KeyCode::Char('t') | KeyCode::Char('T') => {
                        ArgusController::cycle_sensor_optics(&mut st);
                        self.ctrl.audio.play(SoundEffect::Click);
                        return;
                    }
                    KeyCode::Char('q') | KeyCode::Char('Q') => {
                        self.should_quit = true;
                        return;
                    }
                    _ => return,
                }
            }
            ActiveView::Cockpit => {
                match code {
                    KeyCode::Esc | KeyCode::Char('k') | KeyCode::Char('K') => {
                        ArgusController::toggle_cockpit(&mut st);
                        self.ctrl.audio.play(SoundEffect::Click);
                        return;
                    }
                    KeyCode::Tab | KeyCode::Right | KeyCode::Down => {
                        ArgusController::cycle_cockpit_target(&mut st);
                        self.ctrl.audio.play(SoundEffect::Click);
                        return;
                    }
                    KeyCode::Char('t') | KeyCode::Char('T') => {
                        ArgusController::cycle_sensor_optics(&mut st);
                        self.ctrl.audio.play(SoundEffect::Click);
                        return;
                    }
                    KeyCode::Char('y') | KeyCode::Char('Y') => {
                        ArgusController::cycle_nearby_radius(&mut st);
                        self.ctrl.audio.play(SoundEffect::Click);
                        return;
                    }
                    KeyCode::Char(':') => {
                        st.analyst_bar_active = true;
                        st.analyst_input.clear();
                        self.ctrl.audio.play(SoundEffect::Click);
                        return;
                    }
                    KeyCode::Char('q') | KeyCode::Char('Q') => {
                        self.should_quit = true;
                        return;
                    }
                    _ => return,
                }
            }
            ActiveView::AirTracks => {
                match code {
                    KeyCode::Esc => {
                        st.set_view(ActiveView::Dashboard);
                        self.ctrl.audio.play(SoundEffect::Click);
                        return;
                    }
                    KeyCode::Char(c) if ('1'..='6').contains(&c) => {
                        ArgusController::apply_air_filter(&mut st, (c as usize) - ('1' as usize));
                        st.sync_air_selection();
                        self.ctrl.audio.play(SoundEffect::Click);
                        return;
                    }
                    KeyCode::Up => {
                        let max_pos = ArgusController::visible_air_count(&mut st).saturating_sub(1);
                        st.air_scroll = st.air_scroll.min(max_pos).saturating_sub(1);
                        st.sync_air_selection();
                        return;
                    }
                    KeyCode::Down => {
                        let max_pos = ArgusController::visible_air_count(&mut st).saturating_sub(1);
                        st.air_scroll = st.air_scroll.saturating_add(1).min(max_pos);
                        st.sync_air_selection();
                        return;
                    }
                    KeyCode::PageUp => {
                        let max_pos = ArgusController::visible_air_count(&mut st).saturating_sub(1);
                        st.air_scroll = st.air_scroll.min(max_pos).saturating_sub(10);
                        st.sync_air_selection();
                        return;
                    }
                    KeyCode::PageDown => {
                        let max_pos = ArgusController::visible_air_count(&mut st).saturating_sub(1);
                        st.air_scroll = st.air_scroll.saturating_add(10).min(max_pos);
                        st.sync_air_selection();
                        return;
                    }
                    KeyCode::Enter => {
                        let idx = st.air_scroll;
                        if let Some(t) = st.aircraft_at_visible(idx).cloned() {
                            ArgusController::open_air_target_dossier(&mut st, &t);
                            self.ctrl.audio.play(SoundEffect::Blip);
                        }
                        return;
                    }
                    _ => {}
                }
            }
            ActiveView::SeaTracks => {
                match code {
                    KeyCode::Esc => {
                        st.set_view(ActiveView::Dashboard);
                        self.ctrl.audio.play(SoundEffect::Click);
                        return;
                    }
                    KeyCode::Char('1') => { st.sea_filter = 0; st.sea_scroll = 0; ArgusController::sync_sea_selection(&mut st); self.ctrl.audio.play(SoundEffect::Click); return; }
                    KeyCode::Char('2') => { st.sea_filter = 1; st.sea_scroll = 0; ArgusController::sync_sea_selection(&mut st); self.ctrl.audio.play(SoundEffect::Click); return; }
                    KeyCode::Char('3') => { st.sea_filter = 2; st.sea_scroll = 0; ArgusController::sync_sea_selection(&mut st); self.ctrl.audio.play(SoundEffect::Click); return; }
                    KeyCode::Char('4') => { st.sea_filter = 3; st.sea_scroll = 0; ArgusController::sync_sea_selection(&mut st); self.ctrl.audio.play(SoundEffect::Click); return; }
                    KeyCode::Up => {
                        let max_pos = ArgusController::visible_sea_indices(&mut st).len().saturating_sub(1);
                        st.sea_scroll = st.sea_scroll.min(max_pos).saturating_sub(1);
                        ArgusController::sync_sea_selection(&mut st);
                        return;
                    }
                    KeyCode::Down => {
                        let max_pos = ArgusController::visible_sea_indices(&mut st).len().saturating_sub(1);
                        st.sea_scroll = st.sea_scroll.saturating_add(1).min(max_pos);
                        ArgusController::sync_sea_selection(&mut st);
                        return;
                    }
                    KeyCode::PageUp => {
                        let max_pos = ArgusController::visible_sea_indices(&mut st).len().saturating_sub(1);
                        st.sea_scroll = st.sea_scroll.min(max_pos).saturating_sub(10);
                        ArgusController::sync_sea_selection(&mut st);
                        return;
                    }
                    KeyCode::PageDown => {
                        let max_pos = ArgusController::visible_sea_indices(&mut st).len().saturating_sub(1);
                        st.sea_scroll = st.sea_scroll.saturating_add(10).min(max_pos);
                        ArgusController::sync_sea_selection(&mut st);
                        return;
                    }
                    KeyCode::Enter => {
                        let idx = st.sea_scroll;
                        if let Some(t) = ArgusController::vessel_at_visible(&mut st, idx) {
                            ArgusController::open_sea_target_dossier(&mut st, &t);
                            self.ctrl.audio.play(SoundEffect::Blip);
                        }
                        return;
                    }
                    _ => {}
                }
            }
            ActiveView::Notepad => {
                if modifiers.contains(KeyModifiers::CONTROL) {
                    match code {
                        KeyCode::Char('s') | KeyCode::Char('S') => {
                            ArgusController::run_notepad_action(&mut st, 0);
                            self.ctrl.audio.play(SoundEffect::Blip);
                            return;
                        }
                        KeyCode::Char('t') | KeyCode::Char('T') => {
                            ArgusController::run_notepad_action(&mut st, 2);
                            self.ctrl.audio.play(SoundEffect::Blip);
                            return;
                        }
                        KeyCode::Char('n') | KeyCode::Char('N') => {
                            ArgusController::run_notepad_action(&mut st, 3);
                            self.ctrl.audio.play(SoundEffect::Blip);
                            return;
                        }
                        KeyCode::Char('h') | KeyCode::Char('H') => {
                            ArgusController::run_notepad_action(&mut st, 4);
                            self.ctrl.audio.play(SoundEffect::Blip);
                            return;
                        }
                        KeyCode::Char('d') | KeyCode::Char('D') => {
                            ArgusController::run_notepad_action(&mut st, 5);
                            self.ctrl.audio.play(SoundEffect::Blip);
                            return;
                        }
                        _ => {}
                    }
                }
                match code {
                    KeyCode::Esc => {
                        st.set_view(ActiveView::Dashboard);
                        self.ctrl.audio.play(SoundEffect::Click);
                        return;
                    }
                    KeyCode::Tab | KeyCode::BackTab => {
                        st.notepad.focus_sidebar = !st.notepad.focus_sidebar;
                        self.ctrl.audio.play(SoundEffect::Click);
                        return;
                    }
                    KeyCode::Char('A') if st.notepad.focus_sidebar => {
                        ArgusController::spawn_ai_sitrep(&self.ctrl.state, &mut st, false);
                        self.ctrl.audio.play(SoundEffect::Blip);
                        return;
                    }
                    KeyCode::Delete if st.notepad.focus_sidebar => {
                        ArgusController::run_notepad_action(&mut st, 5);
                        self.ctrl.audio.play(SoundEffect::Blip);
                        return;
                    }
                    KeyCode::Up | KeyCode::Down | KeyCode::PageUp | KeyCode::PageDown | KeyCode::Home | KeyCode::End => {
                        if st.notepad.focus_sidebar {
                            let matched = ArgusController::filtered_notepad_indices(&st);
                            if !matched.is_empty() {
                                let cur_pos = matched
                                    .iter()
                                    .position(|&fi| fi == st.notepad.selected_file_idx)
                                    .unwrap_or(0);
                                let max = matched.len().saturating_sub(1) as isize;
                                let delta: isize = match code {
                                    KeyCode::Up => -1,
                                    KeyCode::Down => 1,
                                    KeyCode::PageUp => -8,
                                    KeyCode::PageDown => 8,
                                    KeyCode::Home => isize::MIN / 2,
                                    _ => isize::MAX / 2,
                                };
                                let next_pos = (cur_pos as isize)
                                    .saturating_add(delta)
                                    .clamp(0, max) as usize;
                                if let Some(&file_idx) = matched.get(next_pos) {
                                    st.select_notepad_file(file_idx);
                                }
                            }
                        } else {
                            let step: u16 = match code {
                                KeyCode::Up | KeyCode::Down => 1,
                                _ => 10,
                            };
                            match code {
                                KeyCode::Up | KeyCode::PageUp => st.notepad.scroll = st.notepad.scroll.saturating_sub(step),
                                KeyCode::Home => st.notepad.scroll = 0,
                                KeyCode::End => st.notepad.scroll = st.notepad.content.lines().count().min(u16::MAX as usize) as u16,
                                _ => st.notepad.scroll = st.notepad.scroll.saturating_add(step),
                            }
                        }
                        return;
                    }
                    KeyCode::Enter if st.notepad.focus_sidebar => {
                        let idx = st.notepad.selected_file_idx;
                        st.select_notepad_file(idx);
                        st.notepad.focus_sidebar = false;
                        self.ctrl.audio.play(SoundEffect::Click);
                        return;
                    }
                    KeyCode::Char(c)
                        if !modifiers.contains(KeyModifiers::CONTROL)
                            && !modifiers.contains(KeyModifiers::ALT)
                            && !st.notepad.focus_sidebar
                            && !st.notepad.active_file.ends_with(".html") =>
                    {
                        st.notepad.content.push(c);
                        return;
                    }
                    KeyCode::Enter if !st.notepad.focus_sidebar && !st.notepad.active_file.ends_with(".html") => {
                        st.notepad.content.push('\n');
                        return;
                    }
                    KeyCode::Backspace if !st.notepad.focus_sidebar && !st.notepad.active_file.ends_with(".html") => {
                        st.notepad.content.pop();
                        return;
                    }
                    _ => {}
                }
            }
            ActiveView::Calculator => {
                if st.suncalc.tab_mode == 1 {
                    match code {
                        KeyCode::Esc => {
                            st.set_view(ActiveView::Dashboard);
                            self.ctrl.audio.play(SoundEffect::Click);
                            return;
                        }
                        KeyCode::Tab => {
                            st.suncalc.tab_mode = 0;
                            self.ctrl.audio.play(SoundEffect::Click);
                            return;
                        }
                        KeyCode::Char('+') | KeyCode::Char('=') => {
                            st.suncalc.object_height_m = (st.suncalc.object_height_m + 0.5).min(500.0);
                            return;
                        }
                        KeyCode::Char('-') => {
                            st.suncalc.object_height_m = (st.suncalc.object_height_m - 0.5).max(0.5);
                            return;
                        }
                        KeyCode::Char('*') | KeyCode::Char(']') => {
                            st.suncalc.shadow_length_m = (st.suncalc.shadow_length_m + 0.5).min(500.0);
                            return;
                        }
                        KeyCode::Char('/') | KeyCode::Char('[') => {
                            st.suncalc.shadow_length_m = (st.suncalc.shadow_length_m - 0.5).max(0.5);
                            return;
                        }
                        KeyCode::Char('q') | KeyCode::Char('Q') => {
                            self.should_quit = true;
                            return;
                        }
                        _ => return,
                    }
                }
                match code {
                    KeyCode::Esc => {
                        st.set_view(ActiveView::Dashboard);
                        self.ctrl.audio.play(SoundEffect::Click);
                        return;
                    }
                    KeyCode::Tab => {
                        st.calculator.conv_mode = (st.calculator.conv_mode + 1) % 4;
                        st.calc_convert();
                        self.ctrl.audio.play(SoundEffect::Click);
                        return;
                    }
                    KeyCode::Backspace => {
                        if st.calculator.clear_on_next || st.calculator.display.len() <= 1 {
                            st.calculator.display = "0".to_string();
                            st.calculator.clear_on_next = false;
                        } else {
                            st.calculator.display.pop();
                            if st.calculator.display == "-" || st.calculator.display.is_empty() {
                                st.calculator.display = "0".to_string();
                            }
                        }
                        st.calculator.conv_input = st.calculator.display.clone();
                        st.calc_convert();
                        self.ctrl.audio.play(SoundEffect::Click);
                        return;
                    }
                    KeyCode::Char(c)
                        if !modifiers.contains(KeyModifiers::CONTROL)
                            && !modifiers.contains(KeyModifiers::ALT)
                            && (c.is_ascii_digit()
                                || matches!(c, '.' | '+' | '-' | '*' | '/' | '=' | 'c' | 'C')) =>
                    {
                        st.calc_input_char(c);
                        self.ctrl.audio.play(if c == '=' {
                            SoundEffect::Blip
                        } else {
                            SoundEffect::Click
                        });
                        return;
                    }
                    KeyCode::Enter => {
                        st.calc_input_char('=');
                        self.ctrl.audio.play(SoundEffect::Blip);
                        return;
                    }
                    _ => {}
                }
            }
            ActiveView::Osint => {
                match code {
                    KeyCode::Esc => {
                        st.set_view(ActiveView::Dashboard);
                        self.ctrl.audio.play(SoundEffect::Click);
                        return;
                    }
                    KeyCode::Char(c) if ('0'..='5').contains(&c) => {
                        let cat = (c as usize) - ('0' as usize);
                        ArgusController::apply_osint_category(&mut st, cat);
                        self.ctrl.audio.play(SoundEffect::Click);
                        return;
                    }
                    KeyCode::Up | KeyCode::Down | KeyCode::PageUp | KeyCode::PageDown => {
                        let delta: isize = match code {
                            KeyCode::Up => -1,
                            KeyCode::Down => 1,
                            KeyCode::PageUp => -10,
                            _ => 10,
                        };
                        if st.news_filter == 5 {
                            let filtered = ArgusController::filtered_acled_indices(&st);
                            let max_pos = filtered.len().saturating_sub(1);
                            let next_pos = ArgusController::step_scroll(st.news_scroll, delta, max_pos);
                            let orig_idx = filtered.get(next_pos).copied().unwrap_or(0);
                            ArgusController::select_item_for_inspector(&mut st, 52, orig_idx);
                            st.news_scroll = next_pos;
                        } else {
                            let filtered = ArgusController::filtered_news_indices(&st);
                            let max_pos = filtered.len().saturating_sub(1);
                            let next_pos = ArgusController::step_scroll(st.news_scroll, delta, max_pos);
                            st.news_scroll = next_pos;
                            let orig_idx = filtered.get(next_pos).copied().unwrap_or(0);
                            ArgusController::select_item_for_inspector(&mut st, 1, orig_idx);
                        }
                        return;
                    }
                    KeyCode::Enter => {
                        if st.news_filter == 5 {
                            let filtered = ArgusController::filtered_acled_indices(&st);
                            if let Some(&idx) = filtered.get(st.news_scroll.min(filtered.len().saturating_sub(1))) {
                                if ArgusController::open_item_dossier(&mut st, 52, idx) {
                                    self.ctrl.audio.play(SoundEffect::Blip);
                                }
                            }
                        } else {
                            let filtered = ArgusController::filtered_news_indices(&st);
                            if let Some(&orig_idx) = filtered.get(st.news_scroll.min(filtered.len().saturating_sub(1))) {
                                if ArgusController::open_item_dossier(&mut st, 1, orig_idx) {
                                    self.ctrl.audio.play(SoundEffect::Blip);
                                }
                            }
                        }
                        return;
                    }
                    _ => {}
                }
            }
            ActiveView::Sigint => {
                if st.sigint_sub_tab == 1 {
                    match code {
                        KeyCode::Esc => {
                            st.set_view(ActiveView::Dashboard);
                            self.ctrl.audio.play(SoundEffect::Click);
                            return;
                        }
                        KeyCode::Char('1') | KeyCode::Char('w') | KeyCode::Char('W') => {
                            st.sigint_sub_tab = 0;
                            self.ctrl.audio.play(SoundEffect::Click);
                            return;
                        }
                        KeyCode::Left | KeyCode::Up => {
                            self.step_world_radio(&mut st, -1);
                            self.ctrl.audio.play(SoundEffect::Click);
                            return;
                        }
                        KeyCode::Right | KeyCode::Down => {
                            self.step_world_radio(&mut st, 1);
                            self.ctrl.audio.play(SoundEffect::Click);
                            return;
                        }
                        KeyCode::Char('s') | KeyCode::Char('S') | KeyCode::Enter => {
                            self.toggle_world_radio_audio(&mut st);
                            self.ctrl.audio.play(SoundEffect::Blip);
                            return;
                        }
                        _ => {}
                    }
                }
                if st.sdr_freq_input_active {
                    match code {
                        KeyCode::Esc => {
                            st.sdr_freq_input_active = false;
                            st.sdr_freq_input.clear();
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        KeyCode::Enter => {
                            if let Ok(freq) = st.sdr_freq_input.trim().parse::<f64>() {
                                if (100.0..=30000.0).contains(&freq) {
                                    st.current_frequency_khz = freq;
                                    st.live_status = format!("SDR FREKANS: {:.1} kHz {}", freq, st.sdr_mode);
                                    self.ctrl.audio.play(SoundEffect::Blip);
                                }
                            }
                            st.sdr_freq_input_active = false;
                            st.sdr_freq_input.clear();
                        }
                        KeyCode::Backspace => {
                            st.sdr_freq_input.pop();
                        }
                        KeyCode::Char(c)
                            if !modifiers.contains(KeyModifiers::CONTROL)
                                && !modifiers.contains(KeyModifiers::ALT)
                                && (c.is_ascii_digit() || c == '.')
                                && st.sdr_freq_input.len() < 8 =>
                        {
                            st.sdr_freq_input.push(c);
                        }
                        _ => {}
                    }
                    return;
                }
                match code {
                    KeyCode::Esc => {
                        st.set_view(ActiveView::Dashboard);
                        self.ctrl.audio.play(SoundEffect::Click);
                        return;
                    }
                    KeyCode::Char('w') | KeyCode::Char('W') => {
                        st.sigint_sub_tab = 1;
                        self.ctrl.audio.play(SoundEffect::Click);
                        return;
                    }
                    KeyCode::Char('f') | KeyCode::Char('F') => {
                        st.sdr_freq_input_active = true;
                        st.sdr_freq_input.clear();
                        self.ctrl.audio.play(SoundEffect::Click);
                        return;
                    }
                    KeyCode::Char('u') | KeyCode::Char('U') => {
                        st.sdr_mode = match st.sdr_mode.as_str() {
                            "USB" => "LSB",
                            "LSB" => "AM",
                            "AM" => "CW",
                            _ => "USB",
                        }
                        .to_string();
                        self.ctrl.audio.play(SoundEffect::Click);
                        return;
                    }
                    KeyCode::Char('v') | KeyCode::Char('V') => {
                        ArgusController::toggle_sdr_record(&mut st);
                        self.ctrl.audio.play(SoundEffect::Blip);
                        return;
                    }
                    KeyCode::Char('s') | KeyCode::Char('S') => {
                        st.is_radio_playing = !st.is_radio_playing;
                        ArgusController::sync_radio_state(&self.ctrl.audio, &st);
                        self.ctrl.audio.play(SoundEffect::Click);
                        return;
                    }
                    KeyCode::Char('l') | KeyCode::Char('L') => {
                        st.sdr_auto_failover = !st.sdr_auto_failover;
                        st.sdr_status = if st.sdr_auto_failover {
                            "OTO-GECIS ACIK: Yanit vermeyen alicidan siradakine gecilir".to_string()
                        } else {
                            "ALICI KILITLI: Secili alicida uzun sureli baglanti denenecek".to_string()
                        };
                        self.ctrl.audio.play(SoundEffect::Click);
                        return;
                    }
                    KeyCode::Char('t') | KeyCode::Char('T') => {
                        ArgusController::toggle_sdr_scanner(&mut st);
                        self.ctrl.audio.play(SoundEffect::Click);
                        return;
                    }
                    KeyCode::Char('x') | KeyCode::Char('X') => {
                        ArgusController::toggle_sdr_vox(&mut st);
                        self.ctrl.audio.play(SoundEffect::Click);
                        return;
                    }
                    KeyCode::Char('c') | KeyCode::Char('C') => {
                        ArgusController::toggle_sdr_cw(&mut st);
                        self.ctrl.audio.play(SoundEffect::Click);
                        return;
                    }
                    KeyCode::Char(d) if ('1'..='9').contains(&d) => {
                        let idx = (d as usize) - ('1' as usize);
                        if let Some((freq, mode)) = st.radio_presets.get(idx).map(|p| (p.frequency_khz, p.mode.clone())) {
                            st.current_frequency_khz = freq;
                            st.sdr_mode = mode;
                            ArgusController::sync_radio_state(&self.ctrl.audio, &st);
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        return;
                    }
                    KeyCode::Char('n') | KeyCode::Char('N') => {
                        let filtered = ArgusController::filtered_sdr_indices(&st);
                        if !filtered.is_empty() {
                            let next_pos = filtered
                                .iter()
                                .position(|&i| i == st.active_sdr_idx)
                                .map(|p| (p + 1) % filtered.len())
                                .unwrap_or(0);
                            st.active_sdr_idx = filtered[next_pos];
                            st.sdr_scroll = next_pos;
                            self.ctrl.audio.play(SoundEffect::Click);
                        }
                        return;
                    }
                    KeyCode::Tab | KeyCode::BackTab => {
                        st.sigint_focus = if st.sigint_focus == 0 { 1 } else { 0 };
                        self.ctrl.audio.play(SoundEffect::Click);
                        return;
                    }
                    KeyCode::Up | KeyCode::Down | KeyCode::PageUp | KeyCode::PageDown | KeyCode::Home | KeyCode::End => {
                        let step: isize = match code {
                            KeyCode::Up => -1,
                            KeyCode::Down => 1,
                            KeyCode::PageUp => -10,
                            KeyCode::PageDown => 10,
                            KeyCode::Home => isize::MIN / 2,
                            _ => isize::MAX / 2,
                        };
                        if st.sigint_focus == 0 {
                            let filtered_len = ArgusController::filtered_sdr_indices(&st).len();
                            let max = filtered_len.saturating_sub(1) as isize;
                            st.sdr_scroll = (st.sdr_scroll as isize).saturating_add(step).clamp(0, max) as usize;
                        } else {
                            let max = st.eam_messages.len().saturating_sub(1) as isize;
                            st.eam_scroll = (st.eam_scroll as isize).saturating_add(step).clamp(0, max) as usize;
                            st.selected_domain = 30;
                            st.selected_row = st.eam_scroll;
                        }
                        return;
                    }
                    KeyCode::Enter => {
                        if st.sigint_focus == 0 {
                            let filtered = ArgusController::filtered_sdr_indices(&st);
                            if let Some(&real_idx) = filtered.get(st.sdr_scroll) {
                                st.active_sdr_idx = real_idx;
                                if !st.is_radio_playing {
                                    st.is_radio_playing = true;
                                    ArgusController::sync_radio_state(&self.ctrl.audio, &st);
                                }
                                self.ctrl.audio.play(SoundEffect::Blip);
                            }
                        } else {
                            let idx = st.eam_scroll;
                            if ArgusController::open_item_dossier(&mut st, 30, idx) {
                                self.ctrl.audio.play(SoundEffect::Blip);
                            }
                        }
                        return;
                    }
                    _ => {}
                }
            }
            ActiveView::Masint => {
                match code {
                    KeyCode::Esc => {
                        st.set_view(ActiveView::Dashboard);
                        self.ctrl.audio.play(SoundEffect::Click);
                        return;
                    }
                    KeyCode::Char(c) if ('1'..='5').contains(&c) => {
                        let tab = (c as usize) - ('1' as usize);
                        ArgusController::apply_masint_tab(&mut st, tab);
                        self.ctrl.audio.play(SoundEffect::Click);
                        return;
                    }
                    KeyCode::Up | KeyCode::Down | KeyCode::PageUp | KeyCode::PageDown => {
                        let delta: isize = match code {
                            KeyCode::Up => -1,
                            KeyCode::Down => 1,
                            KeyCode::PageUp => -10,
                            _ => 10,
                        };
                        if st.masint_tab == 4 {
                            let (alerts_rev, fusions) = ArgusController::filtered_alerts_and_fusions(&st);
                            let a_len = alerts_rev.len();
                            let total = a_len + fusions.len();
                            let max_pos = total.saturating_sub(1);
                            st.alert_scroll = ArgusController::step_scroll(st.alert_scroll, delta, max_pos);
                            if let Some(&orig_idx) = alerts_rev.get(st.alert_scroll) {
                                let _ = ArgusController::handle_alert_click(&mut st, orig_idx, false);
                            } else if let Some(&fc_idx) = fusions.get(st.alert_scroll.saturating_sub(a_len)) {
                                let _ = ArgusController::focus_fusion_cluster(&mut st, fc_idx, false);
                            }
                            return;
                        }
                        let dom = match st.masint_tab {
                            1 => 51,
                            2 => 53,
                            3 => 54,
                            _ => 50,
                        };
                        let filtered = ArgusController::filtered_masint_tab_indices(&st, st.masint_tab);
                        let max_pos = filtered.len().saturating_sub(1);
                        let pos = if st.masint_tab == 2 {
                            st.radiation_scroll = ArgusController::step_scroll(st.radiation_scroll, delta, max_pos);
                            st.radiation_scroll
                        } else {
                            st.geo_scroll = ArgusController::step_scroll(st.geo_scroll, delta, max_pos);
                            st.geo_scroll
                        };
                        if let Some(&actual_idx) = filtered.get(pos) {
                            ArgusController::select_item_for_inspector(&mut st, dom, actual_idx);
                        }
                        return;
                    }
                    KeyCode::Enter => {
                        if st.masint_tab == 4 {
                            let (alerts_rev, fusions) = ArgusController::filtered_alerts_and_fusions(&st);
                            let a_len = alerts_rev.len();
                            let total = a_len + fusions.len();
                            if total > 0 {
                                let scroll = st.alert_scroll.min(total - 1);
                                if let Some(&orig_idx) = alerts_rev.get(scroll) {
                                    if let Some(sfx) = ArgusController::handle_alert_click(&mut st, orig_idx, true) {
                                        self.ctrl.audio.play(sfx);
                                    }
                                } else if let Some(&fc_idx) = fusions.get(scroll.saturating_sub(a_len)) {
                                    if ArgusController::focus_fusion_cluster(&mut st, fc_idx, true) {
                                        self.ctrl.audio.play(SoundEffect::Blip);
                                    }
                                }
                            }
                            return;
                        }
                        let (dom, scroll) = match st.masint_tab {
                            1 => (51, st.geo_scroll),
                            2 => (53, st.radiation_scroll),
                            3 => (54, st.geo_scroll),
                            _ => (50, st.geo_scroll),
                        };
                        let filtered = ArgusController::filtered_masint_tab_indices(&st, st.masint_tab);
                        if !filtered.is_empty() {
                            let pos = scroll.min(filtered.len() - 1);
                            if ArgusController::open_item_dossier(&mut st, dom, filtered[pos]) {
                                self.ctrl.audio.play(SoundEffect::Blip);
                            }
                        }
                        return;
                    }
                    _ => {}
                }
            }
            ActiveView::Satint => {
                match code {
                    KeyCode::Esc => {
                        st.set_view(ActiveView::Dashboard);
                        self.ctrl.audio.play(SoundEffect::Click);
                        return;
                    }
                    KeyCode::Up | KeyCode::Down | KeyCode::PageUp | KeyCode::PageDown => {
                        let delta: isize = match code {
                            KeyCode::Up => -1,
                            KeyCode::Down => 1,
                            KeyCode::PageUp => -10,
                            _ => 10,
                        };
                        let filtered = ArgusController::filtered_sat_indices(&st);
                        let max_pos = filtered.len().saturating_sub(1);
                        st.sat_scroll = ArgusController::step_scroll(st.sat_scroll, delta, max_pos);
                        if let Some(&actual_idx) = filtered.get(st.sat_scroll) {
                            st.selected_domain = 3;
                            st.selected_row = actual_idx;
                        }
                        return;
                    }
                    KeyCode::Enter => {
                        let filtered = ArgusController::filtered_sat_indices(&st);
                        if !filtered.is_empty() {
                            let pos = st.sat_scroll.min(filtered.len() - 1);
                            if ArgusController::open_item_dossier(&mut st, 3, filtered[pos]) {
                                self.ctrl.audio.play(SoundEffect::Blip);
                            }
                        }
                        return;
                    }
                    _ => {}
                }
            }
            ActiveView::Cyberint => {
                match code {
                    KeyCode::Esc => {
                        st.set_view(ActiveView::Dashboard);
                        self.ctrl.audio.play(SoundEffect::Click);
                        return;
                    }
                    KeyCode::Up | KeyCode::Down | KeyCode::PageUp | KeyCode::PageDown => {
                        let delta: isize = match code {
                            KeyCode::Up => -1,
                            KeyCode::Down => 1,
                            KeyCode::PageUp => -10,
                            _ => 10,
                        };
                        let filtered = ArgusController::filtered_cyber_indices(&st);
                        let max_pos = filtered.len().saturating_sub(1);
                        st.cyber_scroll = ArgusController::step_scroll(st.cyber_scroll, delta, max_pos);
                        if let Some(&actual_idx) = filtered.get(st.cyber_scroll) {
                            st.selected_domain = 4;
                            st.selected_row = actual_idx;
                        }
                        return;
                    }
                    KeyCode::Char('p') | KeyCode::Char('P') if modifiers.contains(KeyModifiers::CONTROL) => {
                        self.spawn_cyber_pivot(&mut st);
                        self.ctrl.audio.play(SoundEffect::Blip);
                        return;
                    }
                    KeyCode::Char('o') if modifiers.contains(KeyModifiers::CONTROL) => {
                        let filtered = ArgusController::filtered_cyber_indices(&st);
                        if !filtered.is_empty() {
                            let pos = st.cyber_scroll.min(filtered.len() - 1);
                            if ArgusController::open_item_dossier(&mut st, 4, filtered[pos]) {
                                self.ctrl.audio.play(SoundEffect::Blip);
                            }
                        }
                        return;
                    }
                    KeyCode::Enter => {
                        let target = st.shodan_input_ip.trim().to_string();
                        if !target.is_empty() {
                            // Sentinel v3 Akıllı RECON Yönlendirme:
                            // 1) BTC / ETH Cüzdan Adresi -> Blockstream / Blockscout + OFAC SDN
                            if argus_ingest::chain_intel::detect_wallet_chain(&target).is_some() {
                                st.crypto_wallet_running = true;
                                st.live_status = format!("KRIPTO + OFAC SDN TARANIYOR: {}...", target);
                                self.ctrl.audio.play(SoundEffect::Blip);
                                drop(st);
                                let state_clone = Arc::clone(&self.ctrl.state);
                                tokio::spawn(async move {
                                    let ofac = argus_ingest::chain_intel::fetch_or_load_ofac_crypto_set().await;
                                    let res = argus_ingest::chain_intel::trace_crypto_wallet(&target, &ofac).await;
                                    let mut lock = state_clone.write();
                                    lock.crypto_wallet_running = false;
                                    lock.ofac_crypto_count = ofac.len();
                                    match res {
                                        Ok(rep) => {
                                            argus_ingest::chain_intel::inject_wallet_into_ontology(&mut lock.ontology, &rep);
                                            let badge = if rep.ofac_sanctioned { "SANCTIONED — US OFAC SDN!" } else { "CLEAN (No OFAC Match)" };
                                            let lines = vec![
                                                "=== SENTINEL v3 // CRYPTO WALLET INTELLIGENCE ===".to_string(),
                                                format!("Chain / Address : {} / {}", rep.chain, rep.address),
                                                format!("OFAC SDN Status : {}", badge),
                                                format!("Balance         : {:.6} {}", rep.balance_native, rep.chain),
                                                format!("Total TX Count  : {}", rep.tx_count),
                                                format!("Recent TXs      : {}", if rep.recent_txs.is_empty() { "-".into() } else { rep.recent_txs.join(" | ") }),
                                            ];
                                            lock.crypto_wallet_report = Some(rep);
                                            lock.live_status = format!("WALLET RECON OK: {}", target);
                                            lock.open_dialog(format!("Crypto Wallet: {}", target), lines);
                                        }
                                        Err(e) => {
                                            lock.live_status = format!("Wallet ERR: {}", e);
                                        }
                                    }
                                });
                                return;
                            }
                            // 2) MAC OUI Adresi -> Üretici Çözümleme
                            if let Some(vendor) = argus_ingest::cyber_pivot::lookup_mac_oui(&target) {
                                st.live_status = format!("MAC OUI: {} -> {}", target, vendor);
                                st.open_dialog(
                                    format!("MAC OUI Lookup: {}", target),
                                    vec![
                                        format!("MAC Address : {}", target),
                                        format!("OUI Vendor  : {}", vendor),
                                    ],
                                );
                                self.ctrl.audio.play(SoundEffect::Blip);
                                return;
                            }
                            // 3) Standart IP / Domain -> Shodan + Hudson Rock Infostealer
                            st.crypto_wallet_report = None;
                            let api_key = st.config.api_keys.shodan_key.clone();
                            st.live_status = format!("HIBRIT KESIF TARANIYOR: {}...", target);
                            self.ctrl.audio.play(SoundEffect::Blip);
                            drop(st);
                            let state_clone = Arc::clone(&self.ctrl.state);
                            tokio::spawn(async move {
                                let client = argus_ingest::shodan::ShodanClient::new(api_key);
                                let (shodan_res, hr_res) = tokio::join!(
                                    client.lookup_host(&target),
                                    argus_ingest::cyber_pivot::fetch_hudson_rock_domain(&target),
                                );
                                if let Some(hr) = hr_res {
                                    state_clone.write().hudson_rock_summary = Some(hr);
                                }
                                match shodan_res {
                                    Ok(info) => {
                                        let mut lock = state_clone.write();
                                        let ports_str = if info.ports.is_empty() {
                                            "Acik port tespit edilmedi".to_string()
                                        } else {
                                            info.ports
                                                .iter()
                                                .map(|p| p.to_string())
                                                .collect::<Vec<_>>()
                                                .join(", ")
                                        };
                                        let hostnames_str = if info.hostnames.is_empty() {
                                            "-".to_string()
                                        } else {
                                            info.hostnames.join(", ")
                                        };
                                        let cpes_str = if info.cpes.is_empty() {
                                            "Tespit edilmedi".to_string()
                                        } else {
                                            info.cpes.join(", ")
                                        };
                                        let vulns_str = if info.vulns.is_empty() {
                                            "Bilinen kritik zafiyet (CVE) tespit edilmedi".to_string()
                                        } else {
                                            info.vulns.join(", ")
                                        };
                                        let tags_str = if info.tags.is_empty() {
                                            "-".to_string()
                                        } else {
                                            info.tags.join(", ")
                                        };
                                        let isp_str = info.isp.clone().unwrap_or_else(|| "Bilinmiyor".to_string());
                                        let loc_str = format!(
                                            "{}, {}",
                                            info.city.as_deref().unwrap_or("-"),
                                            info.country.as_deref().unwrap_or("-")
                                        );
                                        let resolved_ip = info.ip.clone();
                                        lock.shodan_recon_cache.insert(target.clone(), info.clone());
                                        lock.shodan_recon_cache.insert(resolved_ip.clone(), info);
                                        lock.live_status = format!("KESIF TAMAMLANDI: {}", resolved_ip);
                                        lock.open_dialog(
                                            format!("Hibrit Host Recon: {} ({})", target, resolved_ip),
                                            vec![
                                                format!("=== HIBRIT SIBER, RIPE BGP & CANLI PORT KESIF RAPORU: {} ===", target),
                                                format!("Cozumlenen Hedef IP  : {}", resolved_ip),
                                                format!("Host / Alan Adlari   : {}", hostnames_str),
                                                format!("ISP / Operator (ASN) : {}", isp_str),
                                                format!("Cografi Konum        : {}", loc_str),
                                                format!("Acik Portlar         : {}", ports_str),
                                                format!("BGP / Ag Etiketleri  : {}", tags_str),
                                                format!("Servis Banner / CPE  : {}", cpes_str),
                                                format!("Zafiyetler (CVE)     : {}", vulns_str),
                                            ],
                                        );
                                        lock.total_events_received = lock.total_events_received.wrapping_add(1);
                                    }
                                    Err(e) => {
                                        let mut lock = state_clone.write();
                                        lock.live_status = format!("KESIF HATA: {}", target);
                                        lock.open_dialog(
                                            format!("Host Sorgu Hatasi: {}", target),
                                            vec![
                                                format!("Hedef sorgulanamadi: {}", target),
                                                format!("Hata detayi: {}", e),
                                            ],
                                        );
                                        lock.total_events_received = lock.total_events_received.wrapping_add(1);
                                    }
                                }
                            });
                        }
                        return;
                    }
                    KeyCode::Backspace => {
                        st.shodan_input_ip.pop();
                        return;
                    }
                    KeyCode::Char(c)
                        if !modifiers.contains(KeyModifiers::CONTROL)
                            && !modifiers.contains(KeyModifiers::ALT)
                            && (c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':'))
                            && st.shodan_input_ip.len() < 128 =>
                    {
                        st.shodan_input_ip.push(c);
                        return;
                    }
                    _ => {}
                }
            }
            _ => {}
        }

        // 4.5 Faz 2: Taktik Cizim Tahtasi (Whiteboard) aktifken ozel kisayollar
        if st.whiteboard.active && matches!(st.active_view, ActiveView::Dashboard | ActiveView::Geoint) {
            match code {
                KeyCode::Esc | KeyCode::Char('x') | KeyCode::Char('X') => {
                    ArgusController::toggle_draw_mode(&mut st);
                    self.ctrl.audio.play(SoundEffect::Click);
                    return;
                }
                KeyCode::Tab => {
                    st.whiteboard.tool = st.whiteboard.tool.next();
                    st.whiteboard.draft_points.clear();
                    st.live_status = format!("CIZIM ARACI: {}", st.whiteboard.tool.label());
                    self.ctrl.audio.play(SoundEffect::Click);
                    return;
                }
                KeyCode::Enter => {
                    ArgusController::finish_whiteboard_draw(&mut st);
                    self.ctrl.audio.play(SoundEffect::Blip);
                    return;
                }
                KeyCode::Backspace => {
                    if st.whiteboard.clear_last() {
                        let _ = st.whiteboard.save_scene();
                        st.live_status = "CIZIM: SON NOKTA / SEKIL GERI ALINDI".to_string();
                        self.ctrl.audio.play(SoundEffect::Click);
                    }
                    return;
                }
                KeyCode::Char('g') | KeyCode::Char('G') => {
                    ArgusController::export_whiteboard_geojson(&mut st);
                    self.ctrl.audio.play(SoundEffect::Blip);
                    return;
                }
                _ => {}
            }
        }

        // 5. Genel Gezinme ve Kontroller
        match code {
            KeyCode::Char(':')
                if !(st.active_view == ActiveView::Notepad && !st.notepad.focus_sidebar)
                    && st.active_view != ActiveView::Calculator
                    && st.active_view != ActiveView::Cyberint =>
            {
                st.analyst_bar_active = true;
                st.analyst_input.clear();
                self.ctrl.audio.play(SoundEffect::Click);
            }
            KeyCode::Char('t') | KeyCode::Char('T')
                if !(st.active_view == ActiveView::Notepad && !st.notepad.focus_sidebar)
                    && st.active_view != ActiveView::Calculator
                    && st.active_view != ActiveView::Cyberint =>
            {
                ArgusController::cycle_sensor_optics(&mut st);
                self.ctrl.audio.play(SoundEffect::Click);
            }
            KeyCode::Char('y') | KeyCode::Char('Y')
                if !(st.active_view == ActiveView::Notepad && !st.notepad.focus_sidebar)
                    && st.active_view != ActiveView::Calculator
                    && st.active_view != ActiveView::Cyberint =>
            {
                ArgusController::cycle_nearby_radius(&mut st);
                self.ctrl.audio.play(SoundEffect::Click);
            }
            KeyCode::Char('k') | KeyCode::Char('K')
                if !(st.active_view == ActiveView::Notepad && !st.notepad.focus_sidebar)
                    && st.active_view != ActiveView::Calculator
                    && st.active_view != ActiveView::Cyberint =>
            {
                ArgusController::toggle_cockpit(&mut st);
                self.ctrl.audio.play(SoundEffect::Blip);
            }
            KeyCode::Char('l') | KeyCode::Char('L')
                if !(st.active_view == ActiveView::Notepad && !st.notepad.focus_sidebar)
                    && st.active_view != ActiveView::Calculator
                    && st.active_view != ActiveView::Cyberint
                    && st.active_view != ActiveView::Sigint =>
            {
                ArgusController::toggle_graph_view(&mut st);
                self.ctrl.audio.play(SoundEffect::Blip);
            }
            KeyCode::Char('x') | KeyCode::Char('X')
                if matches!(st.active_view, ActiveView::Dashboard | ActiveView::Geoint) =>
            {
                ArgusController::toggle_draw_mode(&mut st);
                self.ctrl.audio.play(SoundEffect::Click);
            }
            KeyCode::Esc if st.active_view == ActiveView::Dashboard && st.zoomed_tile.is_some() => {
                st.zoomed_tile = None;
                self.ctrl.audio.play(SoundEffect::Click);
            }
            KeyCode::Char('q') | KeyCode::Char('Q') => self.should_quit = true,
            KeyCode::Char('f') | KeyCode::Char('F')
                if matches!(
                    st.active_view,
                    ActiveView::AirTracks | ActiveView::SeaTracks | ActiveView::Dashboard | ActiveView::Geoint
                ) =>
            {
                let air_pos = st.air_scroll;
                let sea_pos = st.sea_scroll;
                let target = match st.active_view {
                    ActiveView::AirTracks => st.aircraft_at_visible(air_pos).cloned(),
                    ActiveView::SeaTracks => ArgusController::vessel_at_visible(&mut st, sea_pos),
                    _ => st.inspected_target().or_else(|| {
                        let prox = ArgusController::filtered_prox_indices(&mut st);
                        prox.get(st.target_scroll)
                            .or_else(|| prox.first())
                            .and_then(|&bi| st.targets.get(bi).cloned())
                    }),
                };
                if let Some(t) = target {
                    if st.follow_target_id.as_deref() == Some(t.id.as_str()) {
                        st.follow_target_id = None;
                        st.live_status = "TAKIP KILIDI ACILDI".to_string();
                    } else {
                        st.follow_target_id = Some(t.id.clone());
                        st.selected_target_id = Some(t.id.clone());
                        st.map_center_lat = t.geo.lat;
                        st.map_center_lon = t.geo.lon;
                        st.live_status = format!("TAKIP EDILIYOR: {} ({})", t.callsign, t.id);
                    }
                } else if st.follow_target_id.is_some() {
                    st.follow_target_id = None;
                    st.live_status = "TAKIP KILIDI ACILDI".to_string();
                }
                self.ctrl.audio.play(SoundEffect::Blip);
            }
            KeyCode::Char('p') | KeyCode::Char('P') => {
                ArgusController::toggle_map_aircraft_shapes(&mut st);
                self.ctrl.audio.play(SoundEffect::Click);
            }
            KeyCode::Char('h') | KeyCode::Char('H') => {
                st.set_view(ActiveView::AirTracks);
                st.sync_air_selection();
                self.ctrl.audio.play(SoundEffect::Click);
            }
            KeyCode::Char('D') => {
                st.set_view(ActiveView::SeaTracks);
                ArgusController::sync_sea_selection(&mut st);
                self.ctrl.audio.play(SoundEffect::Click);
            }
            KeyCode::Char('d') if !matches!(st.active_view, ActiveView::Dashboard | ActiveView::Geoint) => {
                st.set_view(ActiveView::SeaTracks);
                ArgusController::sync_sea_selection(&mut st);
                self.ctrl.audio.play(SoundEffect::Click);
            }
            KeyCode::Tab => {
                st.active_tile = (st.active_tile + 1) % 7;
                if st.zoomed_tile.is_some() {
                    st.zoomed_tile = Some(st.active_tile);
                }
                self.ctrl.audio.play(SoundEffect::Click);
            }
            KeyCode::BackTab => {
                st.active_tile = if st.active_tile == 0 { 6 } else { st.active_tile - 1 };
                if st.zoomed_tile.is_some() {
                    st.zoomed_tile = Some(st.active_tile);
                }
                self.ctrl.audio.play(SoundEffect::Click);
            }
            KeyCode::Char('1') => { st.active_tile = 0; if st.zoomed_tile.is_some() { st.zoomed_tile = Some(0); } self.ctrl.audio.play(SoundEffect::Click); }
            KeyCode::Char('2') => { st.active_tile = 1; if st.zoomed_tile.is_some() { st.zoomed_tile = Some(1); } self.ctrl.audio.play(SoundEffect::Click); }
            KeyCode::Char('3') => { st.active_tile = 2; if st.zoomed_tile.is_some() { st.zoomed_tile = Some(2); } self.ctrl.audio.play(SoundEffect::Click); }
            KeyCode::Char('4') => { st.active_tile = 3; if st.zoomed_tile.is_some() { st.zoomed_tile = Some(3); } self.ctrl.audio.play(SoundEffect::Click); }
            KeyCode::Char('5') => { st.active_tile = 4; if st.zoomed_tile.is_some() { st.zoomed_tile = Some(4); } self.ctrl.audio.play(SoundEffect::Click); }
            KeyCode::Char('6') => { st.active_tile = 5; if st.zoomed_tile.is_some() { st.zoomed_tile = Some(5); } self.ctrl.audio.play(SoundEffect::Click); }
            KeyCode::Char('7') => { st.active_tile = 6; if st.zoomed_tile.is_some() { st.zoomed_tile = Some(6); } self.ctrl.audio.play(SoundEffect::Click); }
            KeyCode::Char('z') | KeyCode::Char('Z') | KeyCode::Char(' ') => {
                let active = st.active_tile;
                st.toggle_zoom(active);
                self.ctrl.audio.play(SoundEffect::Click);
            }
            KeyCode::Char('m') | KeyCode::Char('M') => {
                st.audio_muted = !st.audio_muted;
                self.ctrl.audio.set_muted(st.audio_muted);
                self.ctrl.audio.play(SoundEffect::Click);
            }
            KeyCode::Char('r') | KeyCode::Char('R') => {
                st.is_radio_playing = !st.is_radio_playing;
                ArgusController::sync_radio_state(&self.ctrl.audio, &st);
                self.ctrl.audio.play(SoundEffect::Click);
            }
            KeyCode::Char('c') | KeyCode::Char('C') => {
                st.map_high_contrast = !st.map_high_contrast;
                self.ctrl.audio.play(SoundEffect::Click);
            }
            KeyCode::Char('v') | KeyCode::Char('V') => {
                st.map_style = st.map_style.next();
                st.force_terminal_clear = true;
                st.live_status = format!("HARITA MODU: {}", st.map_style.label());
                let _ = st.save_session();
                self.ctrl.audio.play(SoundEffect::Click);
            }
            KeyCode::Char('n') | KeyCode::Char('N')
                if matches!(st.active_view, ActiveView::Dashboard | ActiveView::Geoint) =>
            {
                st.geoint_layers ^= 1 << 12;
                let on = (st.geoint_layers & (1 << 12)) != 0;
                st.live_status = format!(
                    "GUNES GECE/GUNDUZ TERMINATORU: {}",
                    if on { "ACIK" } else { "KAPALI" }
                );
                let _ = st.save_session();
                self.ctrl.audio.play(SoundEffect::Click);
            }
            KeyCode::Char('i') | KeyCode::Char('I') => {
                st.show_inspector = !st.show_inspector;
                self.ctrl.audio.play(SoundEffect::Click);
            }
            KeyCode::Char('b') | KeyCode::Char('B') => {
                ArgusController::toggle_selected_watchlist(&mut st);
                self.ctrl.audio.play(SoundEffect::Blip);
            }
            KeyCode::Char('g') | KeyCode::Char('G') => {
                if st.active_view == ActiveView::Geoint {
                    st.geoint_goto_active = true;
                    st.geoint_goto_input.clear();
                    self.ctrl.audio.play(SoundEffect::Click);
                } else {
                    ArgusController::focus_selected_on_map(&mut st);
                    self.ctrl.audio.play(SoundEffect::Blip);
                }
            }
            KeyCode::Char('W') => {
                ArgusController::launch_web_map(&mut st);
                self.ctrl.audio.play(SoundEffect::Blip);
            }
            KeyCode::Char('e') | KeyCode::Char('E') if modifiers.contains(KeyModifiers::CONTROL) => {
                let _ = st.export_intelligence_report();
                self.ctrl.audio.play(SoundEffect::Blip);
            }
            KeyCode::Char('A') => {
                ArgusController::spawn_ai_sitrep(&self.ctrl.state, &mut st, false);
                self.ctrl.audio.play(SoundEffect::Blip);
            }
            KeyCode::Char('a') if modifiers.contains(KeyModifiers::CONTROL) => {
                ArgusController::spawn_ai_sitrep(&self.ctrl.state, &mut st, false);
                self.ctrl.audio.play(SoundEffect::Blip);
            }
            KeyCode::Char('+') | KeyCode::Char('=')
                if matches!(st.active_view, ActiveView::Dashboard | ActiveView::Geoint) =>
            {
                st.map_zoom = (st.map_zoom * 1.25).min(50.0);
            }
            KeyCode::Char('-') | KeyCode::Char('_')
                if matches!(st.active_view, ActiveView::Dashboard | ActiveView::Geoint) =>
            {
                st.map_zoom = (st.map_zoom / 1.25).max(0.25);
            }
            KeyCode::Left | KeyCode::Char('a')
                if matches!(st.active_view, ActiveView::Dashboard | ActiveView::Geoint) =>
            {
                st.follow_target_id = None;
                let zoom = st.map_zoom.max(0.1);
                st.map_center_lon = (st.map_center_lon - 5.0 / zoom).clamp(-180.0, 180.0);
            }
            KeyCode::Right | KeyCode::Char('d')
                if matches!(st.active_view, ActiveView::Dashboard | ActiveView::Geoint) =>
            {
                st.follow_target_id = None;
                let zoom = st.map_zoom.max(0.1);
                st.map_center_lon = (st.map_center_lon + 5.0 / zoom).clamp(-180.0, 180.0);
            }
            KeyCode::Up | KeyCode::Down | KeyCode::PageUp | KeyCode::PageDown
                if st.active_view == ActiveView::Dashboard && st.active_tile == 2 =>
            {
                let delta: isize = match code {
                    KeyCode::Up => -1,
                    KeyCode::Down => 1,
                    KeyCode::PageUp => -8,
                    _ => 8,
                };
                let prox = ArgusController::filtered_prox_indices(&mut st);
                let max_pos = prox.len().saturating_sub(1);
                st.target_scroll = ArgusController::step_scroll(st.target_scroll, delta, max_pos);
                if let Some(&buf_idx) = prox.get(st.target_scroll) {
                    ArgusController::select_item_for_inspector(&mut st, 2, buf_idx);
                }
            }
            KeyCode::Up | KeyCode::Down | KeyCode::PageUp | KeyCode::PageDown
                if st.active_view == ActiveView::Dashboard && st.active_tile == 6 =>
            {
                let delta: isize = match code {
                    KeyCode::Up => -1,
                    KeyCode::Down => 1,
                    KeyCode::PageUp => -8,
                    _ => 8,
                };
                let (alerts_rev, fusions) = ArgusController::filtered_alerts_and_fusions(&st);
                let a_len = alerts_rev.len();
                let max_pos = (a_len + fusions.len()).saturating_sub(1);
                st.alert_scroll = ArgusController::step_scroll(st.alert_scroll, delta, max_pos);
                if let Some(&orig_idx) = alerts_rev.get(st.alert_scroll) {
                    let _ = ArgusController::handle_alert_click(&mut st, orig_idx, false);
                } else if let Some(&fc_idx) = fusions.get(st.alert_scroll.saturating_sub(a_len)) {
                    let _ = ArgusController::focus_fusion_cluster(&mut st, fc_idx, false);
                }
            }
            KeyCode::Up | KeyCode::Char('w')
                if matches!(st.active_view, ActiveView::Dashboard | ActiveView::Geoint) =>
            {
                st.follow_target_id = None;
                let zoom = st.map_zoom.max(0.1);
                st.map_center_lat = (st.map_center_lat + 2.5 / zoom).clamp(-85.0, 85.0);
            }
            KeyCode::Down | KeyCode::Char('s')
                if matches!(st.active_view, ActiveView::Dashboard | ActiveView::Geoint) =>
            {
                st.follow_target_id = None;
                let zoom = st.map_zoom.max(0.1);
                st.map_center_lat = (st.map_center_lat - 2.5 / zoom).clamp(-85.0, 85.0);
            }
            KeyCode::Char('o') | KeyCode::Char('O') => {
                if ArgusController::open_inspected_dossier(&mut st) {
                    self.ctrl.audio.play(SoundEffect::Blip);
                }
            }
            KeyCode::Enter => {
                if st.active_view == ActiveView::Geoint {
                    if ArgusController::open_inspected_dossier(&mut st) {
                        self.ctrl.audio.play(SoundEffect::Blip);
                    }
                    return;
                }
                let active = st.active_tile;
                if active == 6 {
                    let (alerts_rev, fusions) = ArgusController::filtered_alerts_and_fusions(&st);
                    let a_len = alerts_rev.len();
                    let total = a_len + fusions.len();
                    if total > 0 {
                        let scroll = st.alert_scroll.min(total - 1);
                        if let Some(&orig_idx) = alerts_rev.get(scroll) {
                            if let Some(sfx) = ArgusController::handle_alert_click(&mut st, orig_idx, true) {
                                self.ctrl.audio.play(sfx);
                            }
                        } else if let Some(&fc_idx) = fusions.get(scroll.saturating_sub(a_len)) {
                            if ArgusController::focus_fusion_cluster(&mut st, fc_idx, true) {
                                self.ctrl.audio.play(SoundEffect::Blip);
                            }
                        }
                    }
                } else if active == 0 || active == 5 {
                    if ArgusController::open_inspected_dossier(&mut st) {
                        self.ctrl.audio.play(SoundEffect::Blip);
                    }
                } else if active == 2 {
                    let prox = ArgusController::filtered_prox_indices(&mut st);
                    if let Some(&buf_idx) = prox
                        .get(st.target_scroll)
                        .or_else(|| prox.first())
                    {
                        if ArgusController::open_item_dossier(&mut st, 2, buf_idx) {
                            self.ctrl.audio.play(SoundEffect::Blip);
                        }
                    }
                } else {
                    let opened = match active {
                        1 => ArgusController::filtered_news_indices(&st)
                            .get(st.news_scroll)
                            .copied()
                            .is_some_and(|i| ArgusController::open_item_dossier(&mut st, 1, i)),
                        3 => ArgusController::filtered_sat_indices(&st)
                            .get(st.sat_scroll)
                            .copied()
                            .is_some_and(|i| ArgusController::open_item_dossier(&mut st, 3, i)),
                        4 => {
                            let eam_idx = st.eam_scroll;
                            ArgusController::open_item_dossier(&mut st, 30, eam_idx)
                        }
                        _ => false,
                    };
                    if opened {
                        self.ctrl.audio.play(SoundEffect::Blip);
                    }
                }
            }
            _ => {}
        }
    }

}
