pub mod inspector;
pub mod modals;
pub mod sparkline;

use crate::theme::GuiPalette;
use eframe::egui::{self, Color32, CornerRadius, Frame, Margin, RichText, Stroke, TextureHandle, Vec2};
use std::collections::{HashMap, VecDeque};

/// GPU doku önbelleği (uçak fotoğrafları & CCTV kareleri için sınırlı LRU)
pub struct PhotoTextureCache {
    textures: HashMap<String, Option<TextureHandle>>,
    order: VecDeque<String>,
    cap: usize,
}

impl Default for PhotoTextureCache {
    fn default() -> Self {
        Self {
            textures: HashMap::new(),
            order: VecDeque::new(),
            cap: 48,
        }
    }
}

impl PhotoTextureCache {
    pub fn get(&self, key: &str) -> Option<&TextureHandle> {
        self.textures.get(key).and_then(|o| o.as_ref())
    }

    pub fn get_or_decode(
        &mut self,
        ctx: &egui::Context,
        key: &str,
        bytes: &[u8],
    ) -> Option<&TextureHandle> {
        if !self.textures.contains_key(key) {
            if self.order.len() >= self.cap {
                if let Some(old) = self.order.pop_front() {
                    self.textures.remove(&old);
                }
            }
            let handle = image::load_from_memory(bytes).ok().map(|img| {
                let rgba = img.to_rgba8();
                let size = [rgba.width() as usize, rgba.height() as usize];
                let color_image = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                ctx.load_texture(
                    format!("photo:{}", key),
                    color_image,
                    egui::TextureOptions::LINEAR,
                )
            });
            self.textures.insert(key.to_string(), handle);
            self.order.push_back(key.to_string());
        }
        self.textures.get(key).and_then(|o| o.as_ref())
    }
}

pub fn card_frame(p: &GuiPalette, active: bool) -> Frame {
    Frame::new()
        .fill(if active { p.bg_highlight } else { p.bg_surface })
        .stroke(Stroke::new(
            1.0,
            if active {
                Color32::from_rgba_unmultiplied(
                    p.border_active.r(),
                    p.border_active.g(),
                    p.border_active.b(),
                    145,
                )
            } else {
                p.border_dim
            },
        ))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(10, 7))
}

pub fn glass_frame(p: &GuiPalette, alpha: u8) -> Frame {
    Frame::new()
        .fill(p.glass_fill(alpha))
        .stroke(p.glass_stroke())
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(10, 7))
}

pub fn pill(ui: &mut egui::Ui, text: &str, fg: Color32, bg: Color32) {
    let dark_bg = (bg.r() as u16 + bg.g() as u16 + bg.b() as u16) <= 84 && bg.a() == 255;
    let light_fg = (fg.r() as u16 + fg.g() as u16 + fg.b() as u16) > 120;
    let (fill, stroke) = if dark_bg && light_fg {
        (
            Color32::from_rgba_unmultiplied(fg.r(), fg.g(), fg.b(), 26),
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(fg.r(), fg.g(), fg.b(), 68)),
        )
    } else {
        (bg, Stroke::NONE)
    };
    Frame::new()
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(10.5).strong().color(fg));
        });
}

/// Fixed 28px single-line micro-toolbar shared across studio panes.
pub fn pane_toolbar(
    ui: &mut egui::Ui,
    p: &GuiPalette,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    let fill = if p.bg_primary == Color32::from_rgb(9, 12, 17) {
        Color32::from_rgb(13, 18, 26)
    } else {
        p.bg_panel
    };
    let resp = Frame::new()
        .fill(fill)
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.set_height(22.0);
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);
                add_contents(ui);
            });
        });
    let rect = resp.response.rect;
    ui.painter().line_segment(
        [
            egui::pos2(rect.left(), rect.bottom()),
            egui::pos2(rect.right(), rect.bottom()),
        ],
        Stroke::new(1.0, p.border_dim),
    );
}

/// Borderless inline telemetry readout (`LABEL` + strong monospace `VALUE`).
pub fn inline_stat(
    ui: &mut egui::Ui,
    label: &str,
    value: &str,
    color: Color32,
    p: &GuiPalette,
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.label(RichText::new(label).size(10.0).color(p.fg_muted));
        ui.label(
            RichText::new(value)
                .monospace()
                .size(11.0)
                .strong()
                .color(color),
        );
    });
}

pub fn section_header(ui: &mut egui::Ui, title: &str, right_hint: Option<&str>, p: &GuiPalette) {
    let title_rt = RichText::new(title).strong().size(12.5).color(p.yellow);
    if let Some(h) = right_hint {
        let hint_rt = RichText::new(h).size(10.5).color(p.fg_muted);
        let avail_w = ui.available_width();
        let title_w = ui
            .painter()
            .layout_no_wrap(title.to_string(), egui::FontId::proportional(12.5), p.yellow)
            .size()
            .x;
        let hint_w = ui
            .painter()
            .layout_no_wrap(h.to_string(), egui::FontId::proportional(10.5), p.fg_muted)
            .size()
            .x;
        if title_w + hint_w + 20.0 <= avail_w {
            ui.horizontal(|ui| {
                ui.add(egui::Label::new(title_rt).truncate());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add(egui::Label::new(hint_rt).truncate());
                });
            });
        } else {
            ui.add(egui::Label::new(title_rt).truncate());
            ui.add(egui::Label::new(hint_rt).truncate());
        }
    } else {
        ui.add(egui::Label::new(title_rt).truncate());
    }
    ui.add_space(2.0);
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width().max(20.0), 1.0),
        egui::Sense::hover(),
    );
    ui.painter().line_segment(
        [rect.left_center(), rect.right_center()],
        Stroke::new(1.0, p.border_dim),
    );
    ui.add_space(4.0);
}

pub fn kpi_box(ui: &mut egui::Ui, label: &str, value: &str, accent: Color32, p: &GuiPalette) {
    card_frame(p, false).show(ui, |ui| {
        ui.set_min_width(92.0);
        ui.vertical(|ui| {
            ui.label(RichText::new(label).size(10.5).color(p.fg_muted));
            ui.label(RichText::new(value).strong().size(15.5).color(accent));
        });
    });
}
