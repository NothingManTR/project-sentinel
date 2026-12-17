use crate::icons::{icon_button, Icon};
use crate::theme::GuiPalette;
use crate::widgets::{inline_stat, pane_toolbar, pill};
use argus_core::i18n::t;
use argus_core::state::AppState;
use argus_runtime::ArgusController;
use eframe::egui::text::LayoutJob;
use eframe::egui::{
    self, Color32, CornerRadius, FontId, Frame, Margin, RichText, ScrollArea, Sense, Stroke,
    TextEdit, TextFormat, Vec2,
};

pub fn render_notepad_view(ui: &mut egui::Ui, st: &mut AppState, p: &GuiPalette) {
    let preview_id = egui::Id::unique("notepad_show_preview");
    let mut show_preview = ui
        .ctx()
        .data_mut(|d| d.get_temp::<bool>(preview_id).unwrap_or(true));

    let word_count = st.notepad.content.split_whitespace().count();
    let files = st.notepad.files.clone();

    pane_toolbar(ui, p, |ui| {
        if icon_button(ui, Icon::Download, t("Kaydet", "Save"), p.green, false).clicked() {
            ArgusController::run_notepad_action(st, 0);
        }
        if icon_button(ui, Icon::Briefcase, t("Yeni", "New"), p.cyan, false).clicked() {
            ArgusController::run_notepad_action(st, 1);
        }
        if icon_button(ui, Icon::Refresh, "", p.yellow, false)
            .on_hover_text(t("Arşivi Yenile", "Refresh Archive"))
            .clicked()
        {
            ArgusController::run_notepad_action(st, 2);
        }

        ui.separator();

        // Compact file archive selector
        let mut load_idx: Option<usize> = None;
        egui::ComboBox::from_id_salt("notepad_archive_combo")
            .selected_text(
                RichText::new(&st.notepad.active_file)
                    .monospace()
                    .size(11.0)
                    .color(p.fg_primary),
            )
            .width(130.0)
            .show_ui(ui, |ui| {
                for (idx, fname) in files.iter().enumerate() {
                    if ui
                        .selectable_label(idx == st.notepad.selected_file_idx, fname)
                        .clicked()
                    {
                        load_idx = Some(idx);
                    }
                }
            });
        if let Some(idx) = load_idx {
            st.notepad.selected_file_idx = idx;
            if let Some(fname) = st.notepad.files.get(idx).cloned() {
                let path = std::path::Path::new("reports").join(&fname);
                if let Ok(txt) = std::fs::read_to_string(&path) {
                    st.notepad.content = txt;
                    st.notepad.active_file = fname;
                }
            }
        }

        if icon_button(ui, Icon::Sparkles, "MD", p.magenta, false)
            .on_hover_text(t("Markdown Raporu Oluştur", "Export Markdown Report"))
            .clicked()
        {
            let _ = st.export_intelligence_report();
        }
        if icon_button(ui, Icon::Globe, "HTML", p.cyan, false)
            .on_hover_text(t("HTML Brifing Paketi", "Export HTML Briefing"))
            .clicked()
        {
            let _ = st.export_html_briefing_deck();
        }
        if icon_button(
            ui,
            Icon::Osint,
            t("Önizleme", "Preview"),
            p.yellow,
            show_preview,
        )
        .clicked()
        {
            show_preview = !show_preview;
        }

        if ui.available_width() > 110.0 {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                inline_stat(ui, "WORDS", &format!("{}", word_count), p.fg_secondary, p);
                if !st.notepad.status_message.is_empty() {
                    inline_stat(ui, "STATE", &st.notepad.status_message, p.green, p);
                }
            });
        }
    });

    ui.ctx().data_mut(|d| d.insert_temp(preview_id, show_preview));

    // Live Case Link Tags Strip (insertable & detected [[TAGS]])
    let active_ach_id = st
        .ach_cases
        .get(st.active_ach_case_idx)
        .map(|c| c.id.clone());
    let active_case_id = st.active_case.id.clone();
    let inspected_tag = st
        .selected_target_id
        .as_ref()
        .map(|id| format!("TARGET-{}", id));

    let inline_tags = extract_case_tags(&st.notepad.content);
    ui.add_space(3.0);
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(t("VAKA ETİKETLERİ:", "CASE LINKS:"))
                .size(10.0)
                .strong()
                .color(p.fg_muted),
        );
        if let Some(ref cid) = active_ach_id {
            if ui
                .selectable_label(false, RichText::new(format!("+ [[{}]]", cid)).monospace().size(10.5).color(p.cyan))
                .on_hover_text(t("Nota aktif ACH vaka referansı ekle", "Insert active ACH case link"))
                .clicked()
            {
                append_tag(&mut st.notepad.content, cid);
            }
        }
        if active_ach_id.as_deref() != Some(active_case_id.as_str())
            && ui
                .selectable_label(false, RichText::new(format!("+ [[{}]]", active_case_id)).monospace().size(10.5).color(p.yellow))
                .clicked()
        {
            append_tag(&mut st.notepad.content, &active_case_id);
        }
        if let Some(ref tgt) = inspected_tag {
            if ui
                .selectable_label(false, RichText::new(format!("+ [[{}]]", tgt)).monospace().size(10.5).color(p.green))
                .clicked()
            {
                append_tag(&mut st.notepad.content, tgt);
            }
        }
        for tag in inline_tags.iter().take(6) {
            pill(ui, tag, p.bg_primary, p.magenta);
        }
    });

    ui.add_space(3.0);
    let (sep_r, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width().max(20.0), 1.0),
        Sense::hover(),
    );
    ui.painter().line_segment(
        [sep_r.left_center(), sep_r.right_center()],
        Stroke::new(1.0, p.border_dim),
    );
    ui.add_space(4.0);

    let avail = ui.available_size();
    let split_preview = show_preview && avail.x >= 520.0;
    let h = avail.y.max(180.0);

    if split_preview {
        let gap = 10.0;
        let half_w = ((avail.x - gap - 2.0) * 0.5).max(180.0);
        ui.horizontal(|ui| {
            // Left: Clean borderless dark editor
            ui.allocate_ui(Vec2::new(half_w, h), |ui| {
                Frame::new()
                    .fill(p.bg_primary)
                    .inner_margin(Margin::symmetric(4, 2))
                    .show(ui, |ui| {
                        ScrollArea::vertical()
                            .id_salt("notepad_editor_scroll")
                            .show(ui, |ui| {
                                ui.add(
                                    TextEdit::multiline(&mut st.notepad.content)
                                        .frame(Frame::NONE)
                                        .font(egui::TextStyle::Monospace)
                                        .hint_text(t(
                                            "# Taktik Brifing Notları\n- Gözlem...\n[[CASE-ID]]",
                                            "# Tactical Briefing Notes\n- Observation...\n[[CASE-ID]]",
                                        ))
                                        .desired_width(f32::INFINITY)
                                        .desired_rows(26),
                                );
                            });
                    });
            });

            // Hairline vertical divider
            let (div_r, _) = ui.allocate_exact_size(Vec2::new(1.0, h), Sense::hover());
            ui.painter().line_segment(
                [div_r.center_top(), div_r.center_bottom()],
                Stroke::new(1.0, p.border_dim),
            );
            ui.add_space(gap - 1.0);

            // Right: Rendered Markdown Preview
            ui.allocate_ui(Vec2::new(half_w, h), |ui| {
                ScrollArea::vertical()
                    .id_salt("notepad_preview_scroll")
                    .show(ui, |ui| {
                        render_markdown_briefing(ui, &st.notepad.content, p);
                    });
            });
        });
    } else if show_preview && avail.x < 520.0 {
        ScrollArea::vertical()
            .id_salt("notepad_preview_only_scroll")
            .show(ui, |ui| {
                render_markdown_briefing(ui, &st.notepad.content, p);
            });
    } else {
        Frame::new()
            .fill(p.bg_primary)
            .inner_margin(Margin::symmetric(4, 2))
            .show(ui, |ui| {
                ScrollArea::vertical()
                    .id_salt("notepad_editor_only_scroll")
                    .show(ui, |ui| {
                        ui.add(
                            TextEdit::multiline(&mut st.notepad.content)
                                .frame(Frame::NONE)
                                .font(egui::TextStyle::Monospace)
                                .hint_text(t(
                                    "# Taktik Brifing Notları\n- Gözlem...\n[[CASE-ID]]",
                                    "# Tactical Briefing Notes\n- Observation...\n[[CASE-ID]]",
                                ))
                                .desired_width(f32::INFINITY)
                                .desired_rows(28),
                        );
                    });
            });
    }
}

fn append_tag(content: &mut String, tag: &str) {
    let token = format!("[[{}]]", tag);
    if !content.is_empty() && !content.ends_with('\n') && !content.ends_with(' ') {
        content.push(' ');
    }
    content.push_str(&token);
    content.push(' ');
}

fn extract_case_tags(md: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = md;
    while let Some(start) = rest.find("[[") {
        let after = &rest[start + 2..];
        if let Some(end) = after.find("]]") {
            let tag = after[..end].trim();
            if !tag.is_empty() && !out.iter().any(|x| x == tag) {
                out.push(tag.to_string());
            }
            rest = &after[end + 2..];
        } else {
            break;
        }
    }
    out
}

fn render_markdown_briefing(ui: &mut egui::Ui, md: &str, p: &GuiPalette) {
    if md.trim().is_empty() {
        ui.label(
            RichText::new(t(
                "Brifing önizlemesi burada görünür (# Başlık, ## Alt Başlık, - Madde, > Uyarı).",
                "Briefing preview renders here (# Heading, ## Subheading, - Bullet, > Callout).",
            ))
            .size(12.0)
            .color(p.fg_muted),
        );
        return;
    }

    let lines: Vec<&str> = md.lines().collect();
    let mut i = 0usize;
    let mut in_code_block = false;
    let mut code_buf: Vec<&str> = Vec::new();

    while i < lines.len() {
        let raw = lines[i];
        let trimmed = raw.trim();

        if trimmed.starts_with("```") {
            if in_code_block {
                render_code_block(ui, &code_buf, p);
                code_buf.clear();
                in_code_block = false;
            } else {
                in_code_block = true;
            }
            i += 1;
            continue;
        }
        if in_code_block {
            code_buf.push(raw);
            i += 1;
            continue;
        }

        if trimmed.is_empty() {
            ui.add_space(4.0);
            i += 1;
            continue;
        }

        if trimmed == "---" || trimmed == "===" || trimmed == "***" {
            ui.separator();
            i += 1;
            continue;
        }

        if trimmed.starts_with('|') && trimmed.ends_with('|') {
            let mut tbl_lines = Vec::new();
            while i < lines.len() && lines[i].trim().starts_with('|') {
                tbl_lines.push(lines[i].trim());
                i += 1;
            }
            render_md_table(ui, &tbl_lines, p);
            ui.add_space(4.0);
            continue;
        }

        if trimmed.starts_with('>') {
            let mut callout_lines = Vec::new();
            while i < lines.len() && lines[i].trim().starts_with('>') {
                let body = lines[i].trim().trim_start_matches('>').trim();
                callout_lines.push(body);
                i += 1;
            }
            render_callout(ui, &callout_lines, p);
            ui.add_space(4.0);
            continue;
        }

        if let Some(h1) = trimmed.strip_prefix("# ") {
            ui.add_space(3.0);
            ui.label(RichText::new(h1).strong().size(16.0).color(p.yellow));
            ui.separator();
            i += 1;
            continue;
        }
        if let Some(h2) = trimmed.strip_prefix("## ") {
            ui.add_space(3.0);
            ui.label(RichText::new(h2).strong().size(14.0).color(p.cyan));
            i += 1;
            continue;
        }
        if let Some(h3) = trimmed.strip_prefix("### ") {
            ui.add_space(2.0);
            ui.label(RichText::new(h3).strong().size(12.5).color(p.green));
            i += 1;
            continue;
        }

        if let Some(item) = trimmed.strip_prefix("- ").or_else(|| trimmed.strip_prefix("* ")) {
            ui.horizontal_top(|ui| {
                ui.add_space(4.0);
                ui.label(RichText::new("-").strong().size(12.5).color(p.cyan));
                ui.label(build_inline_job(item, 12.0, p.fg_primary, p));
            });
            i += 1;
            continue;
        }

        if let Some((num_prefix, rest)) = split_numbered_list(trimmed) {
            ui.horizontal_top(|ui| {
                ui.add_space(4.0);
                ui.label(RichText::new(num_prefix).strong().size(12.0).color(p.yellow));
                ui.label(build_inline_job(rest, 12.0, p.fg_primary, p));
            });
            i += 1;
            continue;
        }

        if trimmed.starts_with("ALERT:")
            || trimmed.starts_with("WARNING:")
            || trimmed.starts_with("CRITICAL:")
        {
            render_callout(ui, &[trimmed], p);
            i += 1;
            continue;
        }

        ui.label(build_inline_job(trimmed, 12.0, p.fg_secondary, p));
        i += 1;
    }

    if in_code_block && !code_buf.is_empty() {
        render_code_block(ui, &code_buf, p);
    }
}

fn split_numbered_list(s: &str) -> Option<(&str, &str)> {
    let dot_idx = s.find(". ")?;
    if dot_idx == 0 || dot_idx > 3 {
        return None;
    }
    if s[..dot_idx].chars().all(|c| c.is_ascii_digit()) {
        Some((&s[..=dot_idx], &s[dot_idx + 2..]))
    } else {
        None
    }
}

fn render_callout(ui: &mut egui::Ui, lines: &[&str], p: &GuiPalette) {
    let joined = lines.join(" ");
    let upper = joined.to_uppercase();
    let accent = if upper.contains("WARNING")
        || upper.contains("CRITICAL")
        || upper.contains("ALERT")
        || upper.contains("CAUTION")
    {
        p.red
    } else if upper.contains("IMPORTANT") || upper.contains("TIP") {
        p.yellow
    } else {
        p.cyan
    };

    let fill = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 22);
    Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0, accent))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(8, 5))
        .show(ui, |ui| {
            for line in lines {
                let clean = line
                    .trim_start_matches("[!NOTE]")
                    .trim_start_matches("[!TIP]")
                    .trim_start_matches("[!IMPORTANT]")
                    .trim_start_matches("[!WARNING]")
                    .trim_start_matches("[!CAUTION]")
                    .trim();
                if !clean.is_empty() {
                    ui.label(build_inline_job(clean, 11.5, p.fg_primary, p));
                }
            }
        });
}

fn render_code_block(ui: &mut egui::Ui, lines: &[&str], p: &GuiPalette) {
    Frame::new()
        .fill(p.bg_surface)
        .stroke(Stroke::new(1.0, p.border_dim))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(8, 5))
        .show(ui, |ui| {
            for l in lines {
                ui.label(RichText::new(*l).monospace().size(11.0).color(p.green));
            }
        });
}

fn render_md_table(ui: &mut egui::Ui, lines: &[&str], p: &GuiPalette) {
    Frame::new()
        .fill(p.bg_surface)
        .stroke(Stroke::new(1.0, p.border_dim))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(8, 5))
        .show(ui, |ui| {
            egui::Grid::new(ui.scope_id().with(lines.len()))
                .striped(true)
                .spacing([10.0, 4.0])
                .show(ui, |ui| {
                    for (row_idx, line) in lines.iter().enumerate() {
                        let cells: Vec<&str> = line
                            .trim_matches('|')
                            .split('|')
                            .map(|c| c.trim())
                            .collect();
                        if cells
                            .iter()
                            .all(|c| c.chars().all(|ch| ch == '-' || ch == ':' || ch == ' '))
                        {
                            continue;
                        }
                        for cell in cells {
                            if row_idx == 0 {
                                ui.label(RichText::new(cell).strong().size(11.0).color(p.yellow));
                            } else {
                                ui.label(build_inline_job(cell, 11.0, p.fg_primary, p));
                            }
                        }
                        ui.end_row();
                    }
                });
        });
}

fn build_inline_job(text: &str, size: f32, base_col: Color32, p: &GuiPalette) -> LayoutJob {
    let mut job = LayoutJob::default();
    let mut rest = text;
    let normal_fmt = TextFormat {
        font_id: FontId::proportional(size),
        color: base_col,
        ..Default::default()
    };
    let bold_fmt = TextFormat {
        font_id: FontId::proportional(size),
        color: p.fg_primary,
        ..Default::default()
    };
    let code_fmt = TextFormat {
        font_id: FontId::monospace((size - 1.0).max(10.0)),
        color: p.cyan,
        background: p.bg_surface,
        ..Default::default()
    };

    while !rest.is_empty() {
        let next_bold = rest.find("**");
        let next_code = rest.find('`');
        if let Some(b) = next_bold.filter(|&b| next_code.is_none_or(|c| b <= c)) {
            if b > 0 {
                job.append(&rest[..b], 0.0, normal_fmt.clone());
            }
            let after = &rest[b + 2..];
            if let Some(end_b) = after.find("**") {
                job.append(&after[..end_b], 0.0, bold_fmt.clone());
                rest = &after[end_b + 2..];
            } else {
                job.append("**", 0.0, normal_fmt.clone());
                rest = after;
            }
        } else if let Some(c) = next_code {
            if c > 0 {
                job.append(&rest[..c], 0.0, normal_fmt.clone());
            }
            let after = &rest[c + 1..];
            if let Some(end_c) = after.find('`') {
                job.append(&after[..end_c], 0.0, code_fmt.clone());
                rest = &after[end_c + 1..];
            } else {
                job.append("`", 0.0, normal_fmt.clone());
                rest = after;
            }
        } else {
            job.append(rest, 0.0, normal_fmt.clone());
            break;
        }
    }
    job
}
