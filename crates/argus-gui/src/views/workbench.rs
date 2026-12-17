use crate::icons::{icon_button, Icon};
use crate::theme::GuiPalette;
use crate::views::GuiLocalState;
use crate::widgets::sparkline::draw_bar_gauge;
use crate::widgets::{inline_stat, pane_toolbar, pill};
use argus_core::i18n::t;
use argus_core::state::AppState;
use argus_core::tradecraft::{
    AchHypothesis, AchRating, AdmiraltyGrade, SourceReliability, WepLikelihood,
};
use argus_runtime::ArgusController;
use eframe::egui::{
    self, Color32, CornerRadius, Frame, Margin, RichText, ScrollArea, Stroke, TextEdit, Vec2,
};

pub fn render_workbench_view(
    ui: &mut egui::Ui,
    ctrl: &ArgusController,
    st: &mut AppState,
    local: &mut GuiLocalState,
    p: &GuiPalette,
) {
    if st.ach_cases.is_empty() {
        st.ach_cases
            .push(argus_core::tradecraft::AchCase::default());
        st.active_ach_case_idx = 0;
    }
    if st.active_ach_case_idx >= st.ach_cases.len() {
        st.active_ach_case_idx = 0;
    }

    let hyp_toggle_id = egui::Id::unique("ach_toggle_add_hyp");
    let ev_toggle_id = egui::Id::unique("ach_toggle_add_ev");
    let drawer_id = egui::Id::unique("ach_bottom_drawer_mode");

    let mut show_add_hyp = ui
        .ctx()
        .data_mut(|d| d.get_temp::<bool>(hyp_toggle_id).unwrap_or(false));
    let mut show_add_ev = ui
        .ctx()
        .data_mut(|d| d.get_temp::<bool>(ev_toggle_id).unwrap_or(false));
    let mut drawer_mode = ui
        .ctx()
        .data_mut(|d| d.get_temp::<u8>(drawer_id).unwrap_or(0));

    let active_idx = st.active_ach_case_idx;
    let summaries = st.ach_cases[active_idx].evaluate_hypotheses();
    let leading = st.ach_cases[active_idx].leading_hypothesis_idx();

    let (lead_code, lead_frac) = leading
        .and_then(|li| {
            let h = st.ach_cases[active_idx].hypotheses.get(li)?;
            let s = summaries.iter().find(|s| s.hypothesis_idx == li)?;
            Some((h.short_code.clone(), wep_fraction(s.likelihood)))
        })
        .unwrap_or_else(|| ("-".to_string(), 0.5));

    let avail_w = ui.available_width();
    let compact = avail_w < 540.0;
    let lead_txt = format!("{} {:.0}%", lead_code, lead_frac * 100.0);

    // Single 28px toolbar
    pane_toolbar(ui, p, |ui| {
        if compact {
            ui.spacing_mut().item_spacing.x = 2.0;
        }
        let full_label = format!(
            "{}: {}",
            st.ach_cases[active_idx].id, st.ach_cases[active_idx].title
        );
        let max_chars = if avail_w < 560.0 { 16 } else { 22 };
        let cur_label = if full_label.chars().count() > max_chars {
            let prefix: String = full_label.chars().take(max_chars.saturating_sub(3)).collect();
            format!("{}...", prefix)
        } else {
            full_label
        };
        let combo_w = (avail_w * 0.22).clamp(76.0, 140.0);
        egui::ComboBox::from_id_salt("ach_case_selector")
            .selected_text(RichText::new(cur_label).size(11.0).color(p.fg_primary))
            .width(combo_w)
            .show_ui(ui, |ui| {
                for i in 0..st.ach_cases.len() {
                    let lbl = format!("{}: {}", st.ach_cases[i].id, st.ach_cases[i].title);
                    if ui
                        .selectable_label(st.active_ach_case_idx == i, lbl)
                        .clicked()
                    {
                        st.active_ach_case_idx = i;
                    }
                }
            });

        if icon_button(
            ui,
            Icon::Sparkles,
            if compact { "+H" } else { t("+ Hip", "+ Hyp") },
            p.yellow,
            show_add_hyp,
        )
        .on_hover_text(t("Yeni Hipotez Ekle", "Add Hypothesis"))
        .clicked()
        {
            show_add_hyp = !show_add_hyp;
            if show_add_hyp {
                show_add_ev = false;
            }
        }
        if icon_button(
            ui,
            Icon::Briefcase,
            if compact { t("+K", "+E") } else { t("+ Kanıt", "+ Ev") },
            p.cyan,
            show_add_ev,
        )
        .on_hover_text(t("Yeni Kanıt Ekle", "Add Evidence"))
        .clicked()
        {
            show_add_ev = !show_add_ev;
            if show_add_ev {
                show_add_hyp = false;
            }
        }

        let pin_lbl = if compact { "" } else { "Ctrl+B" };
        if icon_button(ui, Icon::Pin, pin_lbl, p.fg_secondary, false)
            .on_hover_text(t(
                "Seçili hedefi aktif vakaya ekle (Ctrl+B)",
                "Pin selected target into active case (Ctrl+B)",
            ))
            .clicked()
        {
            ctrl.add_selected_to_case(st);
        }

        if icon_button(ui, Icon::Shield, "", p.green, drawer_mode == 1)
            .on_hover_text(t("İddia Doğrula (V)", "Verify Claim (V)"))
            .clicked()
        {
            ArgusController::run_claim_verification(st);
            drawer_mode = if drawer_mode == 1 { 0 } else { 1 };
        }
        if icon_button(
            ui,
            Icon::Compass,
            "",
            p.magenta,
            st.ai_analysis_running || drawer_mode == 2,
        )
        .on_hover_text(t("OI Senaryo Tahmini (O)", "OI Scenario Forecast (O)"))
        .clicked()
        {
            ctrl.spawn_oi_forecast(st);
            drawer_mode = 2;
        }
        if icon_button(ui, Icon::Download, "", p.yellow, false)
            .on_hover_text(t("ICD 203 Markdown Dışa Aktar", "Export ICD 203 Markdown"))
            .clicked()
        {
            ctrl.workbench_export_icd203(st);
        }

        if ui.available_width() > 48.0 {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if compact {
                    ui.label(
                        RichText::new(&lead_txt)
                            .monospace()
                            .strong()
                            .size(11.0)
                            .color(p.green),
                    );
                } else {
                    inline_stat(ui, "SCORE", &lead_txt, p.green, p);
                    inline_stat(
                        ui,
                        "EV",
                        &format!("{}", st.ach_cases[active_idx].evidence.len()),
                        p.cyan,
                        p,
                    );
                }
            });
        }
    });

    // Collapsible 1-line inline add row ONLY when toggled ON
    if show_add_ev || show_add_hyp {
        Frame::new()
            .fill(p.bg_panel)
            .stroke(Stroke::new(1.0, p.border_dim))
            .inner_margin(Margin::symmetric(8, 4))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if show_add_ev {
                        ui.label(
                            RichText::new(t("Kanıt:", "Evidence:"))
                                .size(11.0)
                                .strong()
                                .color(p.cyan),
                        );
                        let resp = ui.add(
                            TextEdit::singleline(&mut local.new_ev_text)
                                .hint_text(t(
                                    "Gözlem / kanıt özeti...",
                                    "Observation / evidence summary...",
                                ))
                                .desired_width((ui.available_width() - 160.0).max(120.0)),
                        );
                        let enter = resp.lost_focus()
                            && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if (ui.button(t("Ekle", "Add")).clicked() || enter)
                            && !local.new_ev_text.trim().is_empty()
                        {
                            let txt = local.new_ev_text.trim().to_string();
                            local.new_ev_text.clear();
                            st.ach_cases[active_idx].add_evidence(
                                "ANALYST",
                                AdmiraltyGrade::default(),
                                None,
                                txt,
                            );
                            ctrl.persist_active_ach_case(st);
                        }
                        if ui.button(t("+ Yeni Vaka", "+ New Case")).clicked() {
                            ctrl.workbench_new_case(st);
                        }
                    } else if show_add_hyp {
                        ui.label(
                            RichText::new(t("Hipotez:", "Hypothesis:"))
                                .size(11.0)
                                .strong()
                                .color(p.yellow),
                        );
                        let resp = ui.add(
                            TextEdit::singleline(&mut local.new_hyp_text)
                                .hint_text(t("Hipotez başlığı...", "Hypothesis title..."))
                                .desired_width((ui.available_width() - 120.0).max(120.0)),
                        );
                        let enter = resp.lost_focus()
                            && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if (ui.button(t("Ekle", "Add")).clicked() || enter)
                            && !local.new_hyp_text.trim().is_empty()
                        {
                            let txt = local.new_hyp_text.trim().to_string();
                            local.new_hyp_text.clear();
                            let next_n = st.ach_cases[active_idx].hypotheses.len() + 1;
                            st.ach_cases[active_idx].hypotheses.push(AchHypothesis {
                                id: format!("h{}", next_n),
                                short_code: format!("H{}", next_n),
                                title: txt,
                            });
                            ctrl.persist_active_ach_case(st);
                        }
                    }
                });
            });
    }

    ui.ctx().data_mut(|d| {
        d.insert_temp(hyp_toggle_id, show_add_hyp);
        d.insert_temp(ev_toggle_id, show_add_ev);
        d.insert_temp(drawer_id, drawer_mode);
    });

    ui.add_space(4.0);

    let avail = ui.available_size();
    let wide_layout = avail.x >= 720.0;
    let footer_h = if drawer_mode != 0 {
        118.0
    } else if wide_layout {
        44.0
    } else {
        56.0
    };
    let matrix_h = (avail.y - footer_h - 8.0).max(avail.y * 0.75).max(180.0);

    // PRIMARY WORKSPACE (>= 75% height): Interactive Color-Coded ACH Probability Heatmap Matrix
    let mut toggle_cell: Option<(usize, usize)> = None;
    let mut cycle_adm: Option<(usize, bool)> = None;

    Frame::new()
        .fill(p.bg_primary)
        .stroke(Stroke::new(1.0, p.border_dim))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ScrollArea::both()
                .id_salt("ach_heatmap_matrix_scroll")
                .max_height(matrix_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let case = &st.ach_cases[active_idx];
                    let hyp_n = case.hypotheses.len().max(1) as f32;
                    let inner_w = (avail.x - 24.0).max(260.0);
                    let fixed_w = 38.0 + (hyp_n + 1.0) * 4.0 + 10.0;
                    let rem_w = (inner_w - fixed_w).max(160.0);
                    let hyp_w = (rem_w * 0.48 / hyp_n).clamp(48.0, 74.0);
                    let ev_col_w = (rem_w - hyp_w * hyp_n).clamp(100.0, 200.0);
                    let cell_w = (hyp_w - 2.0).max(46.0);

                    egui::Grid::new("ach_heatmap_grid_v3")
                        .striped(true)
                        .spacing([4.0, 4.0])
                        .show(ui, |ui| {
                            // Header Row: STANAG | EVIDENCE | Hypothesis Probability Headers
                            ui.label(
                                RichText::new("ADM")
                                    .monospace()
                                    .strong()
                                    .size(10.5)
                                    .color(p.fg_muted),
                            );
                            ui.allocate_ui(Vec2::new(ev_col_w, 34.0), |ui| {
                                ui.set_max_width(ev_col_w);
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new(t("KANIT / GÖZLEM", "EVIDENCE / INTEL"))
                                            .strong()
                                            .size(11.0)
                                            .color(p.fg_secondary),
                                    );
                                    ui.label(
                                        RichText::new(t(
                                            "Hücreye tıkla: ++ / + / · / - / --",
                                            "Click cell: ++ / + / · / - / --",
                                        ))
                                        .size(9.5)
                                        .color(p.fg_muted),
                                    );
                                });
                            });

                            for (h_idx, h) in case.hypotheses.iter().enumerate() {
                                let summary = summaries.iter().find(|s| s.hypothesis_idx == h_idx);
                                let is_lead = leading == Some(h_idx);
                                let prob = summary.map_or(0.5, |s| wep_fraction(s.likelihood));
                                let accent = if is_lead {
                                    p.green
                                } else {
                                    summary.map_or(p.cyan, |s| wep_color(s.likelihood, p))
                                };
                                let inc = summary.map_or(0.0, |s| s.inconsistency);
                                let sup = summary.map_or(0.0, |s| s.support);
                                let wep_lbl = summary.map_or("-", |s| s.likelihood.label_tr());

                                let col_resp = ui
                                    .allocate_ui(Vec2::new(hyp_w, 38.0), |ui| {
                                        ui.set_max_width(hyp_w);
                                        ui.vertical(|ui| {
                                            ui.spacing_mut().item_spacing = Vec2::new(2.0, 2.0);
                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    RichText::new(&h.short_code)
                                                        .monospace()
                                                        .strong()
                                                        .size(11.0)
                                                        .color(accent),
                                                );
                                                ui.label(
                                                    RichText::new(format!("{:.0}%", prob * 100.0))
                                                        .monospace()
                                                        .strong()
                                                        .size(10.0)
                                                        .color(accent),
                                                );
                                            });
                                            draw_bar_gauge(
                                                ui,
                                                prob,
                                                Vec2::new((hyp_w - 4.0).max(38.0), 5.0),
                                                accent,
                                                p.bg_surface,
                                                p.border_dim,
                                            );
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&h.title)
                                                        .size(9.5)
                                                        .color(p.fg_muted),
                                                )
                                                .truncate(),
                                            );
                                        });
                                    })
                                    .response;

                                col_resp.on_hover_text(format!(
                                    "{}: {}\nWEP: {}\nInconsistency: {:.1} | Support: {:.1}",
                                    h.short_code, h.title, wep_lbl, inc, sup
                                ));
                            }
                            ui.end_row();

                            if case.evidence.is_empty() {
                                ui.label(RichText::new("--").monospace().color(p.fg_muted));
                                ui.allocate_ui(Vec2::new(ev_col_w, 24.0), |ui| {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(t(
                                                "Kanıt yok — '+ Kanıt' veya Ctrl+B ile ekleyin",
                                                "No evidence yet — add via '+ Ev' or Ctrl+B",
                                            ))
                                            .size(11.0)
                                            .color(p.fg_muted),
                                        )
                                        .truncate(),
                                    );
                                });
                                for _ in 0..case.hypotheses.len() {
                                    let btn = egui::Button::new(
                                        RichText::new("·")
                                            .monospace()
                                            .size(11.5)
                                            .color(p.fg_muted),
                                    )
                                    .fill(p.bg_surface)
                                    .stroke(Stroke::new(1.0, p.border_dim))
                                    .corner_radius(CornerRadius::same(4));
                                    ui.add_sized(Vec2::new(cell_w, 22.0), btn);
                                }
                                ui.end_row();
                            }

                            for (ev_idx, ev) in case.evidence.iter().enumerate() {
                                let adm_col = admiralty_color(ev.grade, p);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 2.0;
                                    let src_code = &ev.grade.code()[..1];
                                    let inf_code = &ev.grade.code()[1..];
                                    let src_btn = egui::Button::new(
                                        RichText::new(src_code)
                                            .monospace()
                                            .strong()
                                            .size(10.0)
                                            .color(p.bg_primary),
                                    )
                                    .fill(adm_col)
                                    .corner_radius(CornerRadius::same(3));
                                    if ui
                                        .add_sized(Vec2::new(18.0, 20.0), src_btn)
                                        .on_hover_text(t(
                                            "Kaynak (A-F): tıkla değiştir",
                                            "Source (A-F): click to cycle",
                                        ))
                                        .clicked()
                                    {
                                        cycle_adm = Some((ev_idx, true));
                                    }

                                    let inf_btn = egui::Button::new(
                                        RichText::new(inf_code)
                                            .monospace()
                                            .strong()
                                            .size(10.0)
                                            .color(adm_col),
                                    )
                                    .fill(p.bg_surface)
                                    .stroke(Stroke::new(1.0, adm_col))
                                    .corner_radius(CornerRadius::same(3));
                                    if ui
                                        .add_sized(Vec2::new(18.0, 20.0), inf_btn)
                                        .on_hover_text(t(
                                            "Bilgi (1-6): tıkla değiştir",
                                            "Credibility (1-6): click to cycle",
                                        ))
                                        .clicked()
                                    {
                                        cycle_adm = Some((ev_idx, false));
                                    }
                                });

                                let ev_resp = ui
                                    .allocate_ui(Vec2::new(ev_col_w, 22.0), |ui| {
                                        ui.set_max_width(ev_col_w);
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new(format!("E{}", ev_idx + 1))
                                                    .monospace()
                                                    .strong()
                                                    .size(10.5)
                                                    .color(p.cyan),
                                            );
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&ev.summary)
                                                        .size(11.5)
                                                        .color(p.fg_primary),
                                                )
                                                .truncate(),
                                            );
                                        });
                                    })
                                    .response;
                                ev_resp.on_hover_text(format!(
                                    "[{} | {}] {}",
                                    ev.source,
                                    ev.grade.code(),
                                    ev.summary
                                ));

                                for hyp_idx in 0..case.hypotheses.len() {
                                    let rating = case.rating_at(ev_idx, hyp_idx);
                                    let (fg, bg, border) = ach_heat_style(rating, p);
                                    let btn = egui::Button::new(
                                        RichText::new(rating.symbol().trim())
                                            .monospace()
                                            .strong()
                                            .size(11.5)
                                            .color(fg),
                                    )
                                    .fill(bg)
                                    .stroke(Stroke::new(1.0, border))
                                    .corner_radius(CornerRadius::same(4));
                                    if ui.add_sized(Vec2::new(cell_w, 22.0), btn).clicked() {
                                        toggle_cell = Some((ev_idx, hyp_idx));
                                    }
                                }
                                ui.end_row();
                            }
                        });
                });
        });

    if let Some((r, c)) = toggle_cell {
        ctrl.workbench_toggle_ach_cell(st, r, c);
    }
    if let Some((r, is_src)) = cycle_adm {
        st.ach_cursor_row = r;
        ctrl.workbench_cycle_admiralty(st, is_src);
    }

    ui.add_space(4.0);

    // Compact Diagnosticity & Disconfirmation Ranking Strip
    let mut ranked = summaries;
    ranked.sort_by(|a, b| {
        a.inconsistency
            .total_cmp(&b.inconsistency)
            .then_with(|| b.support.total_cmp(&a.support))
    });

    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(t("SIRALAMA:", "RANKING:"))
                .size(10.5)
                .strong()
                .color(p.fg_muted),
        );
        for s in &ranked {
            let h = &st.ach_cases[active_idx].hypotheses[s.hypothesis_idx];
            let is_lead = leading == Some(s.hypothesis_idx);
            let col = if is_lead {
                p.green
            } else {
                wep_color(s.likelihood, p)
            };
            pill(
                ui,
                &format!(
                    "{} {:.0}% (-{:.1}/+{:.1})",
                    h.short_code,
                    wep_fraction(s.likelihood) * 100.0,
                    s.inconsistency,
                    s.support
                ),
                p.bg_primary,
                col,
            );
        }
        if st.last_claim_verification.is_some()
            && icon_button(ui, Icon::Shield, "Claim", p.green, drawer_mode == 1).clicked()
        {
            drawer_mode = if drawer_mode == 1 { 0 } else { 1 };
            ui.ctx().data_mut(|d| d.insert_temp(drawer_id, drawer_mode));
        }
        if (st.ai_last_report.is_some() || st.ai_analysis_running)
            && icon_button(ui, Icon::Sparkles, "OI", p.magenta, drawer_mode == 2).clicked()
        {
            drawer_mode = if drawer_mode == 2 { 0 } else { 2 };
            ui.ctx().data_mut(|d| d.insert_temp(drawer_id, drawer_mode));
        }
    });

    if drawer_mode == 1 {
        if let Some(ref rep) = st.last_claim_verification {
            Frame::new()
                .fill(p.bg_surface)
                .stroke(Stroke::new(1.0, p.border_dim))
                .corner_radius(CornerRadius::same(4))
                .inner_margin(Margin::symmetric(8, 5))
                .show(ui, |ui| {
                    ScrollArea::vertical()
                        .id_salt("ach_claim_drawer")
                        .max_height(84.0)
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                pill(ui, &rep.suggested_admiralty, p.bg_primary, p.cyan);
                                ui.label(
                                    RichText::new(&rep.verdict)
                                        .strong()
                                        .size(11.5)
                                        .color(p.fg_primary),
                                );
                            });
                            for s in rep.supporting_evidence.iter().take(3) {
                                ui.label(
                                    RichText::new(format!("[+] {}", s))
                                        .size(10.5)
                                        .color(p.green),
                                );
                            }
                            for c in rep.conflicting_evidence.iter().take(2) {
                                ui.label(
                                    RichText::new(format!("[-] {}", c))
                                        .size(10.5)
                                        .color(p.red),
                                );
                            }
                        });
                });
        }
    } else if drawer_mode == 2 {
        Frame::new()
            .fill(p.bg_surface)
            .stroke(Stroke::new(1.0, p.border_dim))
            .corner_radius(CornerRadius::same(4))
            .inner_margin(Margin::symmetric(8, 5))
            .show(ui, |ui| {
                ScrollArea::vertical()
                    .id_salt("ach_oi_drawer")
                    .max_height(84.0)
                    .show(ui, |ui| {
                        if st.ai_analysis_running {
                            ui.label(
                                RichText::new(t(
                                    "OI senaryo simülasyonu çalışıyor...",
                                    "Running OI scenario forecast...",
                                ))
                                .size(11.0)
                                .color(p.yellow),
                            );
                        } else if let Some((ts, ref text)) = st.ai_last_report {
                            ui.label(
                                RichText::new(format!("OI FORECAST ({})", ts.format("%H:%MZ")))
                                    .size(10.5)
                                    .strong()
                                    .color(p.cyan),
                            );
                            for line in text.lines().take(8) {
                                let trimmed = line.trim();
                                if !trimmed.is_empty() {
                                    ui.label(
                                        RichText::new(trimmed)
                                            .size(11.0)
                                            .color(p.fg_secondary),
                                    );
                                }
                            }
                        }
                    });
            });
    }
}

fn ach_heat_style(r: AchRating, p: &GuiPalette) -> (Color32, Color32, Color32) {
    match r {
        AchRating::StrongSupport => (
            p.green,
            Color32::from_rgba_unmultiplied(p.green.r(), p.green.g(), p.green.b(), 72),
            p.green,
        ),
        AchRating::Support => (
            p.green,
            Color32::from_rgba_unmultiplied(p.green.r(), p.green.g(), p.green.b(), 32),
            Color32::from_rgba_unmultiplied(p.green.r(), p.green.g(), p.green.b(), 128),
        ),
        AchRating::Neutral => (p.fg_muted, p.bg_surface, p.border_dim),
        AchRating::Inconsistent => (
            p.yellow,
            Color32::from_rgba_unmultiplied(p.yellow.r(), p.yellow.g(), p.yellow.b(), 38),
            Color32::from_rgba_unmultiplied(p.yellow.r(), p.yellow.g(), p.yellow.b(), 140),
        ),
        AchRating::StrongRefute => (
            p.red,
            Color32::from_rgba_unmultiplied(p.red.r(), p.red.g(), p.red.b(), 82),
            p.red,
        ),
    }
}

fn admiralty_color(g: AdmiraltyGrade, p: &GuiPalette) -> Color32 {
    match g.source {
        SourceReliability::A | SourceReliability::B => p.green,
        SourceReliability::C => p.cyan,
        SourceReliability::D => p.yellow,
        SourceReliability::E | SourceReliability::F => p.red,
    }
}

fn wep_fraction(w: WepLikelihood) -> f32 {
    match w {
        WepLikelihood::AlmostCertain => 0.97,
        WepLikelihood::VeryLikely => 0.87,
        WepLikelihood::Likely => 0.67,
        WepLikelihood::RoughlyEven => 0.50,
        WepLikelihood::Unlikely => 0.32,
        WepLikelihood::VeryUnlikely => 0.12,
        WepLikelihood::AlmostNoChance => 0.03,
    }
}

fn wep_color(w: WepLikelihood, p: &GuiPalette) -> Color32 {
    match w {
        WepLikelihood::AlmostCertain | WepLikelihood::VeryLikely => p.green,
        WepLikelihood::Likely | WepLikelihood::RoughlyEven => p.cyan,
        WepLikelihood::Unlikely => p.yellow,
        WepLikelihood::VeryUnlikely | WepLikelihood::AlmostNoChance => p.red,
    }
}
