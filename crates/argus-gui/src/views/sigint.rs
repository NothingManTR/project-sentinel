use crate::icons::{icon_button, Icon};
use crate::theme::GuiPalette;
use crate::views::GuiLocalState;
use crate::widgets::{card_frame, inline_stat, pane_toolbar, pill};
use argus_core::i18n::t;
use argus_core::state::AppState;
use argus_runtime::ArgusController;
use eframe::egui::{
    self, Align2, Color32, ColorImage, CornerRadius, FontId, Mesh, Pos2, Rect, RichText,
    ScrollArea, Shape, Stroke, TextEdit, TextureHandle, TextureOptions, Vec2,
};
use egui_extras::{Column, TableBuilder};
use parking_lot::Mutex;
use std::sync::OnceLock;

const ANALYZER_SPAN_KHZ: f64 = 24.0;
const HALF_SPAN_KHZ: f64 = 12.0;

struct SigintTelemetryState {
    peak_hold: Vec<f32>,
    last_freq_khz: f64,
    audio_scope: Vec<f32>,
    s_meter_smoothed: f32,
}

impl Default for SigintTelemetryState {
    fn default() -> Self {
        Self {
            peak_hold: Vec::new(),
            last_freq_khz: 0.0,
            audio_scope: vec![0.0; 96],
            s_meter_smoothed: 0.0,
        }
    }
}

static TELEMETRY_STATE: OnceLock<Mutex<SigintTelemetryState>> = OnceLock::new();

fn telemetry() -> &'static Mutex<SigintTelemetryState> {
    TELEMETRY_STATE.get_or_init(|| Mutex::new(SigintTelemetryState::default()))
}

pub fn render_sigint_view(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    ctrl: &ArgusController,
    st: &mut AppState,
    local: &mut GuiLocalState,
    p: &GuiPalette,
) {
    let drawer_id = egui::Id::unique("sigint_station_drawer_open");
    let mut drawer_open = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(drawer_id))
        .unwrap_or(false);

    // Single 28px Micro-Toolbar
    pane_toolbar(ui, p, |ui| {
        let avail_w = ui.available_width();

        if st.sigint_sub_tab == 0 {
            let play_lbl = if avail_w >= 640.0 {
                if st.is_radio_playing {
                    t("Dur", "Stop")
                } else {
                    t("Dinle", "Play")
                }
            } else {
                ""
            };
            if icon_button(
                ui,
                if st.is_radio_playing {
                    Icon::Stop
                } else {
                    Icon::Play
                },
                play_lbl,
                if st.is_radio_playing { p.red } else { p.green },
                st.is_radio_playing,
            )
            .clicked()
            {
                st.is_radio_playing = !st.is_radio_playing;
                ArgusController::sync_radio_state(&ctrl.audio, st);
            }

            if avail_w >= 740.0 && ui.small_button("-10").clicked() {
                st.current_frequency_khz = (st.current_frequency_khz - 10.0).max(10.0);
            }
            if avail_w >= 520.0 && ui.small_button("-1").clicked() {
                st.current_frequency_khz = (st.current_frequency_khz - 1.0).max(10.0);
            }
            ui.label(
                RichText::new(format!("{:.1} kHz", st.current_frequency_khz))
                    .monospace()
                    .strong()
                    .size(if avail_w >= 520.0 { 13.0 } else { 12.0 })
                    .color(p.yellow),
            );
            if avail_w >= 520.0 && ui.small_button("+1").clicked() {
                st.current_frequency_khz = (st.current_frequency_khz + 1.0).min(30_000.0);
            }
            if avail_w >= 740.0 && ui.small_button("+10").clicked() {
                st.current_frequency_khz = (st.current_frequency_khz + 10.0).min(30_000.0);
            }

            egui::ComboBox::from_id_salt("sigint_mode_combo")
                .selected_text(st.sdr_mode.to_uppercase())
                .width(if avail_w >= 520.0 { 56.0 } else { 48.0 })
                .show_ui(ui, |ui| {
                    for mode in ["am", "usb", "lsb", "cw", "nfm"] {
                        let sel = st.sdr_mode.eq_ignore_ascii_case(mode);
                        if ui.selectable_label(sel, mode.to_uppercase()).clicked() {
                            st.sdr_mode = mode.to_string();
                        }
                    }
                });

            let presets: Vec<(String, f64, String)> = st
                .radio_presets
                .iter()
                .take(14)
                .map(|pr| (pr.name.clone(), pr.frequency_khz, pr.mode.clone()))
                .collect();
            let active_preset = presets
                .iter()
                .find(|(_, f, _)| (st.current_frequency_khz - *f).abs() < 0.25)
                .map(|(n, _, _)| n.clone())
                .unwrap_or_else(|| t("Kanallar", "Presets").to_string());
            egui::ComboBox::from_id_salt("sigint_presets_combo")
                .selected_text(active_preset)
                .width(if avail_w >= 700.0 { 100.0 } else { 78.0 })
                .show_ui(ui, |ui| {
                    for (name, freq, mode) in presets {
                        let sel = (st.current_frequency_khz - freq).abs() < 0.25;
                        if ui
                            .selectable_label(sel, format!("{} ({:.0})", name, freq))
                            .clicked()
                        {
                            st.current_frequency_khz = freq;
                            st.sdr_mode = mode;
                        }
                    }
                });

            let rx_lbl = if avail_w >= 700.0 {
                format!("RX({})", st.sdr_nodes.len())
            } else {
                "RX".to_string()
            };
            if icon_button(ui, Icon::Radar, &rx_lbl, p.cyan, drawer_open).clicked() {
                drawer_open = !drawer_open;
                ui.ctx().data_mut(|d| d.insert_temp(drawer_id, drawer_open));
            }

            if avail_w >= 720.0
                && icon_button(
                    ui,
                    Icon::Compass,
                    t("Oto", "Auto"),
                    p.green,
                    st.sdr_auto_failover,
                )
                .clicked()
            {
                st.sdr_auto_failover = !st.sdr_auto_failover;
            }

            if avail_w >= 820.0
                && icon_button(
                    ui,
                    Icon::Spectrum,
                    t("Tara", "Scan"),
                    p.yellow,
                    st.sdr_scanner_enabled,
                )
                .clicked()
            {
                ArgusController::toggle_sdr_scanner(st);
            }

            if avail_w >= 900.0 {
                ui.menu_button("DSP", |ui| {
                    if ui
                        .selectable_label(st.sdr_auto_failover, t("Otomatik Takip", "Auto-Track"))
                        .clicked()
                    {
                        st.sdr_auto_failover = !st.sdr_auto_failover;
                    }
                    if ui
                        .selectable_label(st.sdr_scanner_enabled, t("Bant Tara", "Scanner"))
                        .clicked()
                    {
                        ArgusController::toggle_sdr_scanner(st);
                    }
                    if ui.selectable_label(st.sdr_vox_enabled, "VOX").clicked() {
                        ArgusController::toggle_sdr_vox(st);
                    }
                    if ui.selectable_label(st.sdr_cw_enabled, "CW Decoder").clicked() {
                        ArgusController::toggle_sdr_cw(st);
                    }
                    if ui.selectable_label(st.sdr_recording, "WAV Record").clicked() {
                        ArgusController::toggle_sdr_record(st);
                    }
                });
            }
        } else if st.sigint_sub_tab == 1 {
            if icon_button(
                ui,
                if st.world_radio_playing {
                    Icon::Stop
                } else {
                    Icon::Play
                },
                if st.world_radio_playing {
                    t("Dur", "Stop")
                } else {
                    t("Çal", "Play")
                },
                if st.world_radio_playing { p.red } else { p.green },
                st.world_radio_playing,
            )
            .clicked()
            {
                ctrl.toggle_world_radio_audio(st);
            }
            if ui.small_button("<").clicked() {
                ctrl.step_world_radio(st, -1);
            }
            if ui.small_button(">").clicked() {
                ctrl.step_world_radio(st, 1);
            }
            ui.allocate_ui_with_layout(
                Vec2::new((avail_w - 220.0).max(60.0), 20.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(&st.world_radio_status)
                                .size(11.5)
                                .color(p.cyan),
                        )
                        .truncate(),
                    );
                },
            );
        } else {
            if icon_button(
                ui,
                if st.df_scan_running {
                    Icon::Refresh
                } else {
                    Icon::Radar
                },
                if st.df_scan_running {
                    t("DF Sürüyor...", "DF Running...")
                } else {
                    t("DF/RSSI Tara", "Run DF Scan")
                },
                p.cyan,
                st.df_scan_running,
            )
            .clicked()
                && !st.df_scan_running
            {
                ctrl.spawn_kiwi_df_scan(st);
            }
            inline_stat(ui, "DF", &st.df_fixes.len().to_string(), p.yellow, p);
            inline_stat(ui, "EAM", &st.eam_messages.len().to_string(), p.red, p);
        }

        if ui.available_width() >= 92.0 {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let sub_lbl = match st.sigint_sub_tab {
                    0 => "HF SDR",
                    1 => t("Radyo", "Radio"),
                    _ => "DF / EAM",
                };
                egui::ComboBox::from_id_salt("sigint_subview_combo")
                    .selected_text(sub_lbl)
                    .width(86.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut st.sigint_sub_tab, 0, "HF SDR");
                        ui.selectable_value(
                            &mut st.sigint_sub_tab,
                            1,
                            t("Dünya Radyo", "World Radio"),
                        );
                        ui.selectable_value(&mut st.sigint_sub_tab, 2, "DF / EAM");
                    });
            });
        }
    });

    match st.sigint_sub_tab {
        0 => render_kiwisdr_observatory(ui, ctx, ctrl, st, local, drawer_open, p),
        1 => render_world_radio_tab(ui, ctrl, st, p),
        _ => render_df_eam_tab(ui, st, p),
    }
}

fn render_kiwisdr_observatory(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    ctrl: &ArgusController,
    st: &mut AppState,
    local: &mut GuiLocalState,
    drawer_open: bool,
    p: &GuiPalette,
) {
    // Collapsible Station Selector Drawer (hidden by default so >=85% goes to spectrum+waterfall)
    if drawer_open {
        render_station_drawer(ui, ctrl, st, local, p);
    }

    if st.sdr_cw_enabled && !st.sdr_cw_text.is_empty() {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("CW ({} WPM): {}", st.sdr_cw_wpm, st.sdr_cw_text))
                    .monospace()
                    .size(11.0)
                    .color(p.yellow),
            );
        });
    }

    let avail_w = ui.available_width().max(260.0);
    let avail_h = ui.available_height().max(150.0);
    let scale_h = 18.0_f32;
    let meter_h = 24.0_f32;
    let obs_h = (avail_h - scale_h - meter_h - 4.0).max(100.0);
    let spec_h = (obs_h * 0.48).max(48.0);
    let wf_h = (obs_h - spec_h).max(48.0);

    draw_sdrpp_spectrum_and_waterfall(
        ui,
        ctx,
        st,
        &mut local.waterfall_tex,
        avail_w,
        spec_h,
        scale_h,
        wf_h,
        p,
    );

    draw_bottom_meter_strip(ui, st, avail_w, meter_h, p);
}

fn render_station_drawer(
    ui: &mut egui::Ui,
    ctrl: &ArgusController,
    st: &mut AppState,
    local: &mut GuiLocalState,
    p: &GuiPalette,
) {
    egui::Frame::new()
        .fill(p.bg_surface)
        .stroke(Stroke::new(1.0, p.border_dim))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(egui::Margin::symmetric(8, 5))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add(
                    TextEdit::singleline(&mut local.sdr_search)
                        .hint_text(t("Alıcı / konum ara...", "Search receiver / location..."))
                        .desired_width(140.0),
                );
                inline_stat(ui, "RX", &st.sdr_nodes.len().to_string(), p.cyan, p);
                if !st.sdr_connected_host.is_empty() {
                    ui.label(
                        RichText::new(&st.sdr_connected_host)
                            .monospace()
                            .size(10.5)
                            .color(p.green),
                    );
                }
            });
            ui.add_space(3.0);

            let q = local.sdr_search.trim().to_lowercase();
            let nodes: Vec<(usize, String, String, u32, u32, i32)> = st
                .sdr_nodes
                .iter()
                .enumerate()
                .filter(|(_, n)| {
                    q.is_empty()
                        || n.name.to_lowercase().contains(&q)
                        || n.location.to_lowercase().contains(&q)
                        || n.host_port.to_lowercase().contains(&q)
                })
                .map(|(i, n)| (i, n.name.clone(), n.location.clone(), n.users, n.users_max, n.snr))
                .collect();

            let mut picked_sdr: Option<usize> = None;
            ui.push_id("sigint_station_drawer_table", |ui| {
                ui.set_max_height(112.0);
                TableBuilder::new(ui)
                    .striped(true)
                    .resizable(true)
                    .column(Column::initial(180.0).at_least(110.0))
                    .column(Column::initial(150.0).at_least(90.0))
                    .column(Column::initial(52.0))
                    .column(Column::initial(50.0))
                    .column(Column::remainder())
                    .header(20.0, |mut h| {
                        h.col(|ui| {
                            ui.label(RichText::new(t("Alıcı", "Receiver")).size(11.0).color(p.fg_muted));
                        });
                        h.col(|ui| {
                            ui.label(RichText::new(t("Konum", "Location")).size(11.0).color(p.fg_muted));
                        });
                        h.col(|ui| {
                            ui.label(RichText::new("Users").size(11.0).color(p.fg_muted));
                        });
                        h.col(|ui| {
                            ui.label(RichText::new("SNR").size(11.0).color(p.fg_muted));
                        });
                        h.col(|ui| {
                            ui.label(RichText::new(t("Bağlan", "Tune")).size(11.0).color(p.fg_muted));
                        });
                    })
                    .body(|body| {
                        body.rows(20.0, nodes.len(), |mut row| {
                            let (orig_idx, ref name, ref loc, u, umax, snr) = nodes[row.index()];
                            let active = st.active_sdr_idx == orig_idx;
                            row.set_selected(active);
                            row.col(|ui| {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(name)
                                            .size(11.5)
                                            .color(if active { p.yellow } else { p.fg_primary }),
                                    )
                                    .truncate(),
                                );
                            });
                            row.col(|ui| {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(loc).size(11.0).color(p.fg_secondary),
                                    )
                                    .truncate(),
                                );
                            });
                            row.col(|ui| {
                                ui.label(
                                    RichText::new(format!("{}/{}", u, umax))
                                        .monospace()
                                        .size(10.5)
                                        .color(p.cyan),
                                );
                            });
                            row.col(|ui| {
                                ui.label(
                                    RichText::new(format!("{}dB", snr))
                                        .monospace()
                                        .size(10.5)
                                        .color(p.green),
                                );
                            });
                            row.col(|ui| {
                                let on = active && st.is_radio_playing;
                                if icon_button(
                                    ui,
                                    if on { Icon::VolumeOn } else { Icon::Play },
                                    if on { "ON" } else { t("Dinle", "Tune") },
                                    if on { p.green } else { p.cyan },
                                    on,
                                )
                                .clicked()
                                {
                                    picked_sdr = Some(orig_idx);
                                }
                            });
                        });
                    });
            });

            if let Some(idx) = picked_sdr {
                st.active_sdr_idx = idx;
                st.is_radio_playing = true;
                ArgusController::sync_radio_state(&ctrl.audio, st);
            }
        });
    ui.add_space(2.0);
}

fn sample_interpolated(bins: &[f32], t: f32) -> f32 {
    if bins.is_empty() {
        return 0.0;
    }
    if bins.len() == 1 {
        return bins[0];
    }
    let scaled = t.clamp(0.0, 1.0) * ((bins.len() - 1) as f32);
    let i0 = (scaled.floor() as usize).min(bins.len() - 1);
    let i1 = (i0 + 1).min(bins.len() - 1);
    let frac = scaled - (i0 as f32);
    let mu = (1.0 - (frac * std::f32::consts::PI).cos()) * 0.5;
    bins[i0] * (1.0 - mu) + bins[i1] * mu
}

fn passband_offsets_khz(mode: &str) -> (f64, f64, &'static str) {
    match mode.to_ascii_lowercase().as_str() {
        "usb" => (0.0, 3.0, "USB 3.0k"),
        "lsb" => (-3.0, 0.0, "LSB 3.0k"),
        "am" => (-4.5, 4.5, "AM 9.0k"),
        "cw" => (-0.4, 0.4, "CW 0.8k"),
        "nfm" => (-6.0, 6.0, "NFM 12k"),
        _ => (-1.5, 1.5, "BW 3.0k"),
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_sdrpp_spectrum_and_waterfall(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    st: &mut AppState,
    tex_slot: &mut Option<TextureHandle>,
    avail_w: f32,
    spec_h: f32,
    scale_h: f32,
    wf_h: f32,
    p: &GuiPalette,
) {
    ui.spacing_mut().item_spacing.y = 0.0;

    // 1. UPPER SPECTRUM: Calibrated -110..-20 dBm graticule, gradient fill, yellow peak-hold, red carrier
    let (spec_rect, spec_resp) =
        ui.allocate_exact_size(Vec2::new(avail_w, spec_h), egui::Sense::click());
    let sp = ui.painter_at(spec_rect);
    sp.rect_filled(spec_rect, CornerRadius::ZERO, p.bg_primary);

    let plot_top = spec_rect.top() + 8.0;
    let plot_bottom = spec_rect.bottom() - 3.0;
    let plot_h = (plot_bottom - plot_top).max(10.0);

    // Calibrated dBm graticule lines (-110..-20 dBm)
    let db_to_y = |db: f32| -> f32 {
        let norm = ((db + 115.0) / 100.0).clamp(0.0, 1.0);
        plot_bottom - norm * plot_h
    };

    for db in [-20, -40, -60, -80, -100, -110] {
        let y = db_to_y(db as f32);
        sp.line_segment(
            [Pos2::new(spec_rect.left(), y), Pos2::new(spec_rect.right(), y)],
            Stroke::new(
                0.6,
                Color32::from_rgba_unmultiplied(
                    p.border_dim.r(),
                    p.border_dim.g(),
                    p.border_dim.b(),
                    135,
                ),
            ),
        );
        sp.text(
            Pos2::new(spec_rect.left() + 4.0, y - 1.0),
            Align2::LEFT_BOTTOM,
            format!("{} dBm", db),
            FontId::monospace(8.5),
            p.fg_muted,
        );
    }

    // Vertical frequency grid lines (-10, -5, 0, +5, +10 kHz)
    for off in [-10.0, -5.0, 0.0, 5.0, 10.0] {
        let frac = ((off + HALF_SPAN_KHZ) / ANALYZER_SPAN_KHZ) as f32;
        let x = spec_rect.left() + frac * spec_rect.width();
        sp.line_segment(
            [Pos2::new(x, spec_rect.top()), Pos2::new(x, spec_rect.bottom())],
            Stroke::new(
                0.6,
                Color32::from_rgba_unmultiplied(
                    p.border_dim.r(),
                    p.border_dim.g(),
                    p.border_dim.b(),
                    105,
                ),
            ),
        );
    }

    // Shaded IF passband filter box
    let (pb_lo_khz, pb_hi_khz, pb_label) = passband_offsets_khz(&st.sdr_mode);
    let pb_x0 = spec_rect.left()
        + (((pb_lo_khz + HALF_SPAN_KHZ) / ANALYZER_SPAN_KHZ) as f32) * spec_rect.width();
    let pb_x1 = spec_rect.left()
        + (((pb_hi_khz + HALF_SPAN_KHZ) / ANALYZER_SPAN_KHZ) as f32) * spec_rect.width();
    let pb_rect = Rect::from_min_max(
        Pos2::new(pb_x0.min(pb_x1), spec_rect.top() + 1.0),
        Pos2::new(pb_x0.max(pb_x1), spec_rect.bottom()),
    );
    sp.rect_filled(
        pb_rect,
        0.0,
        Color32::from_rgba_unmultiplied(p.cyan.r(), p.cyan.g(), p.cyan.b(), 24),
    );
    sp.line_segment(
        [
            Pos2::new(pb_rect.left(), pb_rect.top()),
            Pos2::new(pb_rect.left(), pb_rect.bottom()),
        ],
        Stroke::new(
            0.9,
            Color32::from_rgba_unmultiplied(p.cyan.r(), p.cyan.g(), p.cyan.b(), 120),
        ),
    );
    sp.line_segment(
        [
            Pos2::new(pb_rect.right(), pb_rect.top()),
            Pos2::new(pb_rect.right(), pb_rect.bottom()),
        ],
        Stroke::new(
            0.9,
            Color32::from_rgba_unmultiplied(p.cyan.r(), p.cyan.g(), p.cyan.b(), 120),
        ),
    );
    sp.text(
        Pos2::new(pb_rect.center().x, spec_rect.top() + 3.0),
        Align2::CENTER_TOP,
        pb_label,
        FontId::monospace(9.0),
        p.cyan,
    );

    // Subtle squelch threshold indicator line
    let sql_y = db_to_y(-96.0);
    sp.line_segment(
        [
            Pos2::new(spec_rect.left(), sql_y),
            Pos2::new(spec_rect.right(), sql_y),
        ],
        Stroke::new(
            0.8,
            Color32::from_rgba_unmultiplied(p.yellow.r(), p.yellow.g(), p.yellow.b(), 85),
        ),
    );
    sp.text(
        Pos2::new(spec_rect.right() - 4.0, sql_y - 1.0),
        Align2::RIGHT_BOTTOM,
        "SQL",
        FontId::monospace(8.5),
        Color32::from_rgba_unmultiplied(p.yellow.r(), p.yellow.g(), p.yellow.b(), 145),
    );

    // Live FFT trace + yellow peak-hold (NO synthetic/mock signal peaks)
    if let Some(last_row) = st.waterfall_data.last().filter(|r| !r.is_empty()) {
        let raw_bins: Vec<f32> = last_row.iter().map(|&v| (v as f32) / 255.0).collect();
        let sample_count = (avail_w as usize / 3).clamp(80, 240);
        let mut interp_bins = Vec::with_capacity(sample_count);
        for i in 0..sample_count {
            let t = (i as f32) / ((sample_count - 1).max(1) as f32);
            interp_bins.push(sample_interpolated(&raw_bins, t));
        }

        let peak_bins: Vec<f32> = {
            let mut tel = telemetry().lock();
            if tel.peak_hold.len() != sample_count
                || (tel.last_freq_khz - st.current_frequency_khz).abs() > 0.5
            {
                tel.peak_hold = interp_bins.clone();
                tel.last_freq_khz = st.current_frequency_khz;
            } else {
                for (pk, &cur) in tel.peak_hold.iter_mut().zip(interp_bins.iter()) {
                    let decayed = (*pk - 0.004).max(0.0);
                    *pk = decayed.max(cur);
                }
            }
            tel.peak_hold.clone()
        };

        let curve_pts: Vec<Pos2> = interp_bins
            .iter()
            .enumerate()
            .map(|(i, &val)| {
                let x = spec_rect.left()
                    + ((i as f32) / ((sample_count - 1).max(1) as f32)) * spec_rect.width();
                let y = plot_bottom - val.clamp(0.0, 1.0) * plot_h;
                Pos2::new(x, y)
            })
            .collect();

        let peak_pts: Vec<Pos2> = peak_bins
            .iter()
            .enumerate()
            .map(|(i, &val)| {
                let x = spec_rect.left()
                    + ((i as f32) / ((sample_count - 1).max(1) as f32)) * spec_rect.width();
                let y = plot_bottom - val.clamp(0.0, 1.0) * plot_h;
                Pos2::new(x, y)
            })
            .collect();

        if curve_pts.len() >= 2 {
            let mut mesh = Mesh::default();
            let top_col = Color32::from_rgba_unmultiplied(p.cyan.r(), p.cyan.g(), p.cyan.b(), 95);
            let bot_col = Color32::from_rgba_unmultiplied(p.cyan.r(), p.cyan.g(), p.cyan.b(), 6);
            for pt in &curve_pts {
                mesh.colored_vertex(*pt, top_col);
                mesh.colored_vertex(Pos2::new(pt.x, plot_bottom), bot_col);
            }
            for i in 0..(curve_pts.len() - 1) {
                let base = (i * 2) as u32;
                mesh.add_triangle(base, base + 1, base + 2);
                mesh.add_triangle(base + 1, base + 3, base + 2);
            }
            sp.add(Shape::mesh(mesh));
        }

        if peak_pts.len() >= 2 {
            sp.add(Shape::line(
                peak_pts,
                Stroke::new(
                    1.0,
                    Color32::from_rgba_unmultiplied(p.yellow.r(), p.yellow.g(), p.yellow.b(), 205),
                ),
            ));
        }
        if curve_pts.len() >= 2 {
            sp.add(Shape::line(curve_pts, Stroke::new(1.5, p.cyan)));
        }
    } else {
        let base_y = db_to_y(-110.0);
        sp.line_segment(
            [
                Pos2::new(spec_rect.left(), base_y),
                Pos2::new(spec_rect.right(), base_y),
            ],
            Stroke::new(
                1.0,
                Color32::from_rgba_unmultiplied(p.cyan.r(), p.cyan.g(), p.cyan.b(), 90),
            ),
        );
        sp.text(
            spec_rect.center(),
            Align2::CENTER_CENTER,
            if st.is_radio_playing {
                t("KIWISDR FFT AKIŞI BEKLENİYOR...", "AWAITING KIWISDR FFT STREAM...")
            } else {
                t("BOŞTA — DİNLEMEK İÇİN OYNAT VEYA RX SEÇ", "IDLE — PRESS PLAY OR SELECT RX")
            },
            FontId::monospace(10.0),
            p.fg_muted,
        );
    }

    // Crisp red carrier/tuning marker
    sp.line_segment(
        [
            Pos2::new(spec_rect.center().x, spec_rect.top()),
            Pos2::new(spec_rect.center().x, spec_rect.bottom()),
        ],
        Stroke::new(1.3, p.red),
    );
    sp.rect_stroke(
        spec_rect,
        0.0,
        Stroke::new(1.0, p.border_dim),
        egui::StrokeKind::Inside,
    );

    // 2. INTERACTIVE FREQUENCY SCALE STRIP (18px)
    let (scale_rect, scale_resp) =
        ui.allocate_exact_size(Vec2::new(avail_w, scale_h), egui::Sense::click());
    let scp = ui.painter_at(scale_rect);
    scp.rect_filled(scale_rect, 0.0, p.bg_panel);
    for off in [-12_i32, -10, -8, -6, -4, -2, 0, 2, 4, 6, 8, 10, 12] {
        let frac = (((off as f64) + HALF_SPAN_KHZ) / ANALYZER_SPAN_KHZ) as f32;
        let x = scale_rect.left() + frac * scale_rect.width();
        let major = off % 4 == 0;
        scp.line_segment(
            [
                Pos2::new(x, scale_rect.top()),
                Pos2::new(x, scale_rect.top() + if major { 5.0 } else { 3.0 }),
            ],
            Stroke::new(1.0, if off == 0 { p.red } else { p.fg_muted }),
        );
        if major && off.abs() < 12 {
            let khz = st.current_frequency_khz + (off as f64);
            scp.text(
                Pos2::new(x, scale_rect.bottom() - 1.5),
                Align2::CENTER_BOTTOM,
                format!("{:.1}", khz),
                FontId::monospace(9.0),
                if off == 0 { p.red } else { p.fg_secondary },
            );
        }
    }
    scp.line_segment(
        [
            Pos2::new(scale_rect.left(), scale_rect.bottom()),
            Pos2::new(scale_rect.right(), scale_rect.bottom()),
        ],
        Stroke::new(1.0, p.border_dim),
    );

    // 3. LOWER WATERFALL: Smooth TextureHandle spectrograph with active SensorOptics colormap
    let w_bins = st.waterfall_data.first().map(|r| r.len()).unwrap_or(64).max(1);
    let h_rows = st.waterfall_data.len().clamp(1, 96);

    let mut pixels = vec![p.bg_primary; w_bins * h_rows];
    if !st.waterfall_data.is_empty() {
        let start = st.waterfall_data.len().saturating_sub(h_rows);
        for (y, row) in st.waterfall_data[start..].iter().rev().enumerate() {
            if y >= h_rows {
                break;
            }
            for (x, &v) in row.iter().take(w_bins).enumerate() {
                pixels[y * w_bins + x] = p.heatmap_color((v as f32) / 255.0, st.sensor_optics);
            }
        }
    }

    let img = ColorImage::new([w_bins, h_rows], pixels);
    let handle = tex_slot.get_or_insert_with(|| {
        ctx.load_texture("sigint_dft_waterfall", img.clone(), TextureOptions::LINEAR)
    });
    handle.set(img, TextureOptions::LINEAR);

    let (wf_rect, wf_resp) =
        ui.allocate_exact_size(Vec2::new(avail_w, wf_h), egui::Sense::click());
    let wp = ui.painter_at(wf_rect);
    wp.image(
        handle.id(),
        wf_rect,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        Color32::WHITE,
    );
    wp.line_segment(
        [
            Pos2::new(wf_rect.center().x, wf_rect.top()),
            Pos2::new(wf_rect.center().x, wf_rect.bottom()),
        ],
        Stroke::new(
            1.1,
            Color32::from_rgba_unmultiplied(p.red.r(), p.red.g(), p.red.b(), 190),
        ),
    );
    wp.rect_stroke(
        wf_rect,
        0.0,
        Stroke::new(1.0, p.border_dim),
        egui::StrokeKind::Inside,
    );

    // Hover crosshair & click-to-tune
    let hover_pos = spec_resp
        .hover_pos()
        .or_else(|| scale_resp.hover_pos())
        .or_else(|| wf_resp.hover_pos());
    if let Some(pos) = hover_pos {
        let frac = ((pos.x - spec_rect.left()) / spec_rect.width().max(1.0)).clamp(0.0, 1.0);
        let hover_khz =
            (st.current_frequency_khz - HALF_SPAN_KHZ + (frac as f64) * ANALYZER_SPAN_KHZ)
                .clamp(10.0, 30_000.0);
        sp.line_segment(
            [
                Pos2::new(pos.x, spec_rect.top()),
                Pos2::new(pos.x, spec_rect.bottom()),
            ],
            Stroke::new(
                0.8,
                Color32::from_rgba_unmultiplied(
                    p.fg_primary.r(),
                    p.fg_primary.g(),
                    p.fg_primary.b(),
                    120,
                ),
            ),
        );
        sp.text(
            Pos2::new(
                (pos.x + 6.0).min(spec_rect.right() - 72.0),
                spec_rect.top() + 14.0,
            ),
            Align2::LEFT_TOP,
            format!("{:.2} kHz", hover_khz),
            FontId::monospace(9.5),
            p.fg_primary,
        );
    }

    let clicked_pos = if spec_resp.clicked() {
        spec_resp.interact_pointer_pos()
    } else if scale_resp.clicked() {
        scale_resp.interact_pointer_pos()
    } else if wf_resp.clicked() {
        wf_resp.interact_pointer_pos()
    } else {
        None
    };
    if let Some(pos) = clicked_pos {
        let frac = ((pos.x - spec_rect.left()) / spec_rect.width().max(1.0)).clamp(0.0, 1.0);
        let new_khz =
            (st.current_frequency_khz - HALF_SPAN_KHZ + (frac as f64) * ANALYZER_SPAN_KHZ)
                .clamp(10.0, 30_000.0);
        st.current_frequency_khz = (new_khz * 10.0).round() / 10.0;
    }
}

fn draw_bottom_meter_strip(
    ui: &mut egui::Ui,
    st: &AppState,
    avail_w: f32,
    meter_h: f32,
    p: &GuiPalette,
) {
    let (strip_rect, _) =
        ui.allocate_exact_size(Vec2::new(avail_w, meter_h), egui::Sense::hover());
    let painter = ui.painter_at(strip_rect);
    painter.rect_filled(strip_rect, 0.0, p.bg_panel);
    painter.line_segment(
        [
            Pos2::new(strip_rect.left(), strip_rect.top()),
            Pos2::new(strip_rect.right(), strip_rect.top()),
        ],
        Stroke::new(1.0, p.border_dim),
    );

    // S-Meter bar (S1..S9+40)
    let target_norm = ((st.sdr_rssi_dbm + 127.0) / 94.0).clamp(0.0, 1.0);
    let smoothed_norm = {
        let mut tel = telemetry().lock();
        tel.s_meter_smoothed += (target_norm - tel.s_meter_smoothed) * 0.30;
        tel.s_meter_smoothed
    };

    let s_text = if st.sdr_rssi_dbm >= -73.0 {
        let over = (st.sdr_rssi_dbm + 73.0).round().max(0.0) as i32;
        format!("S9+{:02}", over)
    } else {
        let s_val = ((st.sdr_rssi_dbm + 127.0) / 6.0).round().clamp(1.0, 9.0) as i32;
        format!("S{}", s_val)
    };

    let bar_w = (avail_w * 0.24).clamp(72.0, 140.0);
    let bar_rect = Rect::from_min_size(
        Pos2::new(strip_rect.left() + 8.0, strip_rect.center().y - 4.0),
        Vec2::new(bar_w, 8.0),
    );
    painter.rect_filled(bar_rect, CornerRadius::same(2), p.bg_primary);
    let segs = 16usize;
    let lit_segs = (smoothed_norm * segs as f32).round() as usize;
    let seg_gap = 1.5_f32;
    let seg_w = (bar_w - seg_gap * (segs as f32 - 1.0)) / segs as f32;
    for i in 0..segs {
        let sx = bar_rect.left() + i as f32 * (seg_w + seg_gap);
        let sr = Rect::from_min_size(Pos2::new(sx, bar_rect.top() + 1.0), Vec2::new(seg_w, 6.0));
        let col = if i < lit_segs {
            if i >= 13 {
                p.red
            } else if i >= 10 {
                p.yellow
            } else {
                p.green
            }
        } else {
            p.bg_highlight
        };
        painter.rect_filled(sr, CornerRadius::same(1), col);
    }
    painter.rect_stroke(
        bar_rect,
        CornerRadius::same(2),
        Stroke::new(0.8, p.border_dim),
        egui::StrokeKind::Inside,
    );

    let (_, _, pb_label) = passband_offsets_khz(&st.sdr_mode);
    let host_str = if st.sdr_connected_host.is_empty() {
        "IDLE"
    } else {
        st.sdr_connected_host.as_str()
    };

    let scope_w = if avail_w >= 460.0 { 96.0 } else { 0.0 };
    let tel_x = bar_rect.right() + 8.0;
    let tel_str = if avail_w >= 540.0 {
        format!(
            "{}  {:.0}dBm  |  {}  |  SNR {:.1}dB  |  {}",
            s_text, st.sdr_rssi_dbm, pb_label, st.sdr_snr_db, host_str
        )
    } else {
        format!("{} {:.0}dBm | SNR {:.0}dB", s_text, st.sdr_rssi_dbm, st.sdr_snr_db)
    };
    painter.text(
        Pos2::new(tel_x, strip_rect.center().y),
        Align2::LEFT_CENTER,
        tel_str,
        FontId::monospace(10.0),
        p.fg_secondary,
    );

    if scope_w > 0.0 {
        let scope_rect = Rect::from_min_size(
            Pos2::new(strip_rect.right() - scope_w - 8.0, strip_rect.top() + 4.0),
            Vec2::new(scope_w, meter_h - 8.0),
        );
        painter.rect_filled(scope_rect, CornerRadius::same(2), p.bg_primary);
        painter.line_segment(
            [
                Pos2::new(scope_rect.left(), scope_rect.center().y),
                Pos2::new(scope_rect.right(), scope_rect.center().y),
            ],
            Stroke::new(0.6, p.border_dim),
        );

        let samples: Vec<f32> = {
            let mut tel = telemetry().lock();
            if st.is_radio_playing {
                if let Some(q) = st.sdr_audio_queue.try_lock() {
                    if let Some((_sr, chunk)) = q.back() {
                        if !chunk.is_empty() {
                            let step = (chunk.len() / 96).max(1);
                            let mut captured: Vec<f32> =
                                chunk.iter().step_by(step).take(96).copied().collect();
                            if !captured.is_empty() {
                                while captured.len() < 96 {
                                    captured.push(0.0);
                                }
                                tel.audio_scope = captured;
                            }
                        }
                    }
                }
            } else {
                for s in tel.audio_scope.iter_mut() {
                    *s *= 0.85;
                }
            }
            tel.audio_scope.clone()
        };

        let amp_scale = (scope_rect.height() * 0.44).max(4.0);
        let pts: Vec<Pos2> = samples
            .iter()
            .enumerate()
            .map(|(i, &s)| {
                let x = scope_rect.left()
                    + ((i as f32) / ((samples.len() - 1).max(1) as f32)) * scope_rect.width();
                let y = scope_rect.center().y - s.clamp(-1.0, 1.0) * amp_scale;
                Pos2::new(x, y)
            })
            .collect();
        if pts.len() >= 2 {
            painter.add(Shape::line(pts, Stroke::new(1.1, p.green)));
        }
        painter.rect_stroke(
            scope_rect,
            CornerRadius::same(2),
            Stroke::new(0.8, p.border_dim),
            egui::StrokeKind::Inside,
        );
    }
}

fn render_world_radio_tab(
    ui: &mut egui::Ui,
    ctrl: &ArgusController,
    st: &mut AppState,
    p: &GuiPalette,
) {
    let mut chosen: Option<usize> = None;
    ScrollArea::vertical()
        .id_salt("world_radio_scroll")
        .show(ui, |ui| {
            for (idx, station) in st.world_radios.iter().enumerate() {
                let active = idx == st.active_world_radio_idx;
                let resp = card_frame(p, active).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        pill(ui, &station.country_code, p.bg_primary, p.yellow);
                        ui.add(
                            egui::Label::new(
                                RichText::new(&station.name)
                                    .strong()
                                    .size(12.0)
                                    .color(if active { p.yellow } else { p.fg_primary }),
                            )
                            .truncate(),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!("{} {}k", station.codec, station.bitrate))
                                    .monospace()
                                    .size(10.5)
                                    .color(p.fg_muted),
                            );
                        });
                    });
                });
                if resp.response.interact(egui::Sense::click()).clicked() {
                    chosen = Some(idx);
                }
                ui.add_space(2.0);
            }
        });
    if let Some(idx) = chosen {
        ctrl.select_world_radio(st, idx, true);
    }
}

fn render_df_eam_tab(ui: &mut egui::Ui, st: &AppState, p: &GuiPalette) {
    ui.columns(2, |cols| {
        cols[0].label(
            RichText::new(t("DF/TDoA & RBN HF", "DF/TDoA & RBN HF"))
                .strong()
                .size(12.0)
                .color(p.yellow),
        );
        cols[0].add_space(4.0);
        ScrollArea::vertical()
            .id_salt("df_fixes_scroll")
            .show(&mut cols[0], |ui| {
                for fix in &st.df_fixes {
                    card_frame(p, false).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            pill(ui, &fix.mode, p.bg_primary, p.yellow);
                            ui.label(
                                RichText::new(format!(
                                    "{:.1} kHz -> {:.3}, {:.3} (+/-{:.0} km)",
                                    fix.frequency_khz, fix.est_lat, fix.est_lon, fix.radius_km
                                ))
                                .monospace()
                                .size(11.0)
                                .color(p.fg_primary),
                            );
                        });
                        ui.label(
                            RichText::new(format!(
                                "{} {}",
                                fix.receivers.len(),
                                t("alıcı korelasyonu", "receivers correlated")
                            ))
                            .size(10.5)
                            .color(p.fg_secondary),
                        );
                    });
                    ui.add_space(3.0);
                }
                ui.add_space(6.0);
                ui.label(
                    RichText::new("RBN HF PROPAGATION")
                        .strong()
                        .size(11.5)
                        .color(p.cyan),
                );
                ui.add_space(2.0);
                for spot in st.hf_prop_spots.iter().take(25) {
                    ui.label(
                        RichText::new(format!(
                            "{} -> {} | {:.1}kHz ({}) | {}dB {}wpm",
                            spot.spotter,
                            spot.dx_call,
                            spot.freq_khz,
                            spot.band,
                            spot.snr_db,
                            spot.wpm
                        ))
                        .monospace()
                        .size(10.5)
                        .color(p.fg_secondary),
                    );
                }
            });

        cols[1].label(
            RichText::new("HFGCS EAM (eam.watch)")
                .strong()
                .size(12.0)
                .color(p.red),
        );
        cols[1].add_space(4.0);
        ScrollArea::vertical()
            .id_salt("eam_scroll")
            .show(&mut cols[1], |ui| {
                for eam in st.eam_messages.iter().rev() {
                    card_frame(p, eam.is_flash_override).show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            pill(
                                ui,
                                if eam.is_flash_override {
                                    "SKYKING"
                                } else {
                                    &eam.preamble
                                },
                                p.bg_primary,
                                if eam.is_flash_override {
                                    p.red
                                } else {
                                    p.yellow
                                },
                            );
                            ui.label(
                                RichText::new(format!(
                                    "{} | {:.0} kHz | {} | {}ch",
                                    eam.timestamp.format("%H:%M:%SZ"),
                                    eam.frequency_khz,
                                    eam.auth_station,
                                    eam.length_chars
                                ))
                                .monospace()
                                .size(10.5)
                                .color(p.fg_secondary),
                            );
                        });
                        ui.label(
                            RichText::new(&eam.content)
                                .monospace()
                                .size(11.0)
                                .color(p.fg_primary),
                        );
                    });
                    ui.add_space(3.0);
                }
            });
    });
}
