use argus_core::theme::{apply_map_optics_rgb, ironbow_rgb, palette_rgb_for, SensorOptics};
use argus_core::types::ThreatSeverity;
use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Shadow, Stroke,
    TextStyle, Visuals,
};
use std::path::Path;
use std::sync::Arc;

#[derive(Debug, Clone, Copy)]
pub struct GuiPalette {
    pub bg_primary: Color32,
    pub bg_panel: Color32,
    pub bg_surface: Color32,
    pub bg_highlight: Color32,
    pub border_dim: Color32,
    pub border_active: Color32,
    pub fg_primary: Color32,
    pub fg_secondary: Color32,
    pub fg_muted: Color32,
    pub yellow: Color32,
    pub cyan: Color32,
    pub green: Color32,
    pub red: Color32,
    pub magenta: Color32,
}

#[inline]
pub fn rgb_to_c32((r, g, b): (u8, u8, u8)) -> Color32 {
    Color32::from_rgb(r, g, b)
}

impl GuiPalette {
    pub fn for_optics(optics: SensorOptics) -> Self {
        if optics == SensorOptics::Graphite {
            return Self {
                bg_primary: Color32::from_rgb(9, 12, 17),       // #090c11
                bg_panel: Color32::from_rgb(13, 17, 24),        // #0d1118
                bg_surface: Color32::from_rgb(18, 24, 33),      // #121821
                bg_highlight: Color32::from_rgb(25, 34, 48),    // #192230
                border_dim: Color32::from_rgb(28, 37, 51),      // #1c2533
                border_active: Color32::from_rgb(56, 189, 248), // #38bdf8
                fg_primary: Color32::from_rgb(230, 237, 245),   // #e6edf5
                fg_secondary: Color32::from_rgb(148, 163, 184), // #94a3b8
                fg_muted: Color32::from_rgb(100, 116, 139),     // #64748b
                yellow: Color32::from_rgb(245, 158, 11),        // #f59e0b
                cyan: Color32::from_rgb(56, 189, 248),          // #38bdf8
                green: Color32::from_rgb(16, 185, 129),         // #10b981
                red: Color32::from_rgb(244, 63, 94),            // #f43f5e
                magenta: Color32::from_rgb(167, 139, 250),      // #a78bfa
            };
        }
        let p = palette_rgb_for(optics);
        Self {
            bg_primary: rgb_to_c32(p.bg_primary),
            bg_panel: rgb_to_c32(p.bg_panel),
            bg_surface: rgb_to_c32(p.bg_surface),
            bg_highlight: rgb_to_c32(p.bg_highlight),
            border_dim: rgb_to_c32(p.border_dim),
            border_active: rgb_to_c32(p.border_active),
            fg_primary: rgb_to_c32(p.fg_primary),
            fg_secondary: rgb_to_c32(p.fg_secondary),
            fg_muted: rgb_to_c32(p.fg_muted),
            yellow: rgb_to_c32(p.yellow),
            cyan: rgb_to_c32(p.cyan),
            green: rgb_to_c32(p.green),
            red: rgb_to_c32(p.red),
            magenta: rgb_to_c32(p.magenta),
        }
    }

    pub fn severity_color(&self, sev: ThreatSeverity) -> Color32 {
        match sev {
            ThreatSeverity::Emergency => self.red,
            ThreatSeverity::Critical => self.red,
            ThreatSeverity::Warning => self.yellow,
            ThreatSeverity::Advisory => self.cyan,
            ThreatSeverity::Low => self.fg_secondary,
        }
    }

    pub fn defcon_bg(&self, level: Option<u8>) -> Color32 {
        match level {
            Some(1) => Color32::from_rgb(175, 42, 42),
            Some(2) => Color32::from_rgb(165, 72, 42),
            Some(3) => Color32::from_rgb(158, 122, 44),
            Some(4) => Color32::from_rgb(48, 86, 128),
            Some(5) => Color32::from_rgb(40, 92, 64),
            _ => self.bg_highlight,
        }
    }

    /// 0.0..=1.0 arası yoğunluğu (şelale / ısı haritası) aktif optiğe göre renklendirir.
    pub fn heatmap_color(&self, norm: f32, optics: SensorOptics) -> Color32 {
        let t = norm.clamp(0.0, 1.0);
        match optics {
            SensorOptics::FlirIronbow => rgb_to_c32(ironbow_rgb(t)),
            SensorOptics::Nvg => {
                let r = (t * t * 110.0) as u8;
                let g = (14.0 + t.powf(0.8) * 241.0).min(255.0) as u8;
                let b = (t * t * 100.0) as u8;
                Color32::from_rgb(r, g, b)
            }
            SensorOptics::CrtAmber => {
                let r = (18.0 + t.powf(0.8) * 237.0).min(255.0) as u8;
                let g = (10.0 + t.powf(1.05) * 182.0).min(255.0) as u8;
                let b = (2.0 + t.powf(1.8) * 70.0).min(255.0) as u8;
                Color32::from_rgb(r, g, b)
            }
            SensorOptics::Noir => {
                let c = (16.0 + t * 234.0) as u8;
                Color32::from_rgb(c, c, c.saturating_add(4))
            }
            SensorOptics::Graphite | SensorOptics::OmarchyLive => {
                // Taktik C4ISR Spektrum: Koyu Arduvaz -> Çelik Mavi -> Adaçayı -> Pirinç -> Kiremit
                let raw = if t < 0.35 {
                    let k = t / 0.35;
                    (
                        (18.0 + k * 42.0) as u8,
                        (24.0 + k * 66.0) as u8,
                        (38.0 + k * 96.0) as u8,
                    )
                } else if t < 0.65 {
                    let k = (t - 0.35) / 0.30;
                    (
                        (60.0 + k * 64.0) as u8,
                        (90.0 + k * 84.0) as u8,
                        (134.0 - k * 24.0) as u8,
                    )
                } else if t < 0.85 {
                    let k = (t - 0.65) / 0.20;
                    (
                        (124.0 + k * 86.0) as u8,
                        (174.0 - k * 4.0) as u8,
                        (110.0 - k * 34.0) as u8,
                    )
                } else {
                    let k = (t - 0.85) / 0.15;
                    (
                        (210.0 + k * 35.0) as u8,
                        (170.0 - k * 86.0) as u8,
                        (76.0 - k * 14.0) as u8,
                    )
                };
                if optics == SensorOptics::OmarchyLive {
                    rgb_to_c32(apply_map_optics_rgb(raw, optics))
                } else {
                    rgb_to_c32(raw)
                }
            }
        }
    }

    pub fn tile_tint(&self, optics: SensorOptics) -> Color32 {
        match optics {
            SensorOptics::Graphite => Color32::WHITE,
            SensorOptics::Nvg => Color32::from_rgb(130, 245, 145),
            SensorOptics::FlirIronbow => Color32::from_rgb(230, 155, 195),
            SensorOptics::CrtAmber => Color32::from_rgb(250, 192, 102),
            SensorOptics::Noir => Color32::from_rgb(190, 192, 200),
            SensorOptics::OmarchyLive => {
                let p = palette_rgb_for(optics).fg_primary;
                Color32::from_rgb(
                    ((p.0 as u16 + 255) / 2) as u8,
                    ((p.1 as u16 + 255) / 2) as u8,
                    ((p.2 as u16 + 255) / 2) as u8,
                )
            }
        }
    }

    pub fn glass_fill(&self, alpha: u8) -> Color32 {
        Color32::from_rgba_unmultiplied(self.bg_panel.r(), self.bg_panel.g(), self.bg_panel.b(), alpha)
    }

    pub fn glass_stroke(&self) -> Stroke {
        Stroke::new(
            1.0,
            Color32::from_rgba_unmultiplied(
                ((self.border_dim.r() as u16 + self.border_active.r() as u16) / 2) as u8,
                ((self.border_dim.g() as u16 + self.border_active.g() as u16) / 2) as u8,
                ((self.border_dim.b() as u16 + self.border_active.b() as u16) / 2) as u8,
                115,
            ),
        )
    }

    /// Deep obsidian smoked-glass background for floating studio drawers.
    pub fn drawer_fill(&self, alpha: u8) -> Color32 {
        if self.bg_primary == Color32::from_rgb(9, 12, 17) {
            Color32::from_rgba_unmultiplied(11, 15, 22, alpha)
        } else {
            Color32::from_rgba_unmultiplied(
                self.bg_panel.r().saturating_sub(2),
                self.bg_panel.g().saturating_sub(2),
                self.bg_panel.b().saturating_sub(2),
                alpha,
            )
        }
    }

    /// Crisp 1px hairline border for floating smoked-glass drawers & cards.
    pub fn drawer_stroke(&self) -> Stroke {
        Stroke::new(
            1.0,
            Color32::from_rgba_unmultiplied(
                self.border_dim.r().saturating_add(14),
                self.border_dim.g().saturating_add(16),
                self.border_dim.b().saturating_add(20),
                215,
            ),
        )
    }

    /// Subtle structural 1px divider hairline.
    pub fn hairline_stroke(&self) -> Stroke {
        Stroke::new(
            1.0,
            Color32::from_rgba_unmultiplied(self.border_dim.r(), self.border_dim.g(), self.border_dim.b(), 195),
        )
    }

    /// Soft ambient drop shadow for floating Obsidian Studio drawers and overlays.
    pub fn glass_shadow(&self) -> Shadow {
        Shadow {
            offset: [0, 8],
            blur: 18,
            spread: 0,
            color: Color32::from_black_alpha(118),
        }
    }
}

fn load_first_font(candidates: &[&str]) -> Option<FontData> {
    for path in candidates {
        if Path::new(path).exists() {
            if let Ok(bytes) = std::fs::read(path) {
                return Some(FontData::from_owned(bytes));
            }
        }
    }
    None
}

fn apply_typography_and_spacing(ctx: &egui::Context) {
    ctx.all_styles_mut(|s| {
        s.text_styles
            .insert(TextStyle::Heading, FontId::new(15.5, FontFamily::Proportional));
        s.text_styles
            .insert(TextStyle::Body, FontId::new(12.5, FontFamily::Proportional));
        s.text_styles
            .insert(TextStyle::Button, FontId::new(12.0, FontFamily::Proportional));
        s.text_styles
            .insert(TextStyle::Small, FontId::new(10.5, FontFamily::Proportional));
        s.text_styles
            .insert(TextStyle::Monospace, FontId::new(11.5, FontFamily::Monospace));
        s.spacing.item_spacing = egui::vec2(6.0, 4.0);
        s.spacing.button_padding = egui::vec2(8.0, 3.0);
    });
}

/// Sistemdeki Türkçe karakter destekli (ğ, ş, ı, İ, ö, ü, ç) sans, monospace ve sembol fontlarını egui'ye yükler.
pub fn install_tactical_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    let sans_candidates = [
        "/usr/share/fonts/Adwaita/AdwaitaSans-Regular.ttf",
        "/usr/share/fonts/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/TTF/Inter-Regular.ttf",
        "/usr/share/fonts/TTF/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/liberation/LiberationSans-Regular.ttf",
    ];
    if let Some(font_data) = load_first_font(&sans_candidates) {
        fonts
            .font_data
            .insert("tactical_sans".to_owned(), Arc::new(font_data));
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "tactical_sans".to_owned());
    }

    let mono_candidates = [
        "/usr/share/fonts/TTF/JetBrainsMonoNerdFont-Regular.ttf",
        "/usr/share/fonts/Adwaita/AdwaitaMono-Regular.ttf",
        "/usr/share/fonts/TTF/JetBrainsMonoNerdFontMono-Regular.ttf",
        "/usr/share/fonts/TTF/JetBrainsMono-Regular.ttf",
        "/usr/share/fonts/TTF/DejaVuSansMono.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
        "/usr/share/fonts/noto/NotoSansMono-Regular.ttf",
    ];
    if let Some(font_data) = load_first_font(&mono_candidates) {
        fonts
            .font_data
            .insert("tactical_mono".to_owned(), Arc::new(font_data));
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .insert(0, "tactical_mono".to_owned());
    }

    let mono_bold_candidates = [
        "/usr/share/fonts/TTF/JetBrainsMonoNerdFont-Bold.ttf",
        "/usr/share/fonts/Adwaita/AdwaitaMono-Bold.ttf",
        "/usr/share/fonts/TTF/JetBrainsMonoNerdFontMono-Bold.ttf",
    ];
    if let Some(font_data) = load_first_font(&mono_bold_candidates) {
        fonts
            .font_data
            .insert("tactical_mono_bold".to_owned(), Arc::new(font_data));
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .push("tactical_mono_bold".to_owned());
        fonts
            .families
            .entry(FontFamily::Name(Arc::from("mono_bold")))
            .or_default()
            .insert(0, "tactical_mono_bold".to_owned());
    }

    let symbol_candidates = ["/usr/share/fonts/noto/NotoSansSymbols2-Regular.ttf"];
    if let Some(font_data) = load_first_font(&symbol_candidates) {
        fonts
            .font_data
            .insert("tactical_symbols".to_owned(), Arc::new(font_data));
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .push("tactical_symbols".to_owned());
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .push("tactical_symbols".to_owned());
    }

    ctx.set_fonts(fonts);
    apply_typography_and_spacing(ctx);
}

/// Aktif `SensorOptics` paletini `egui::Visuals` olarak uygular.
pub fn apply_gui_theme(ctx: &egui::Context, optics: SensorOptics) -> GuiPalette {
    let p = GuiPalette::for_optics(optics);
    let mut visuals = Visuals::dark();

    visuals.panel_fill = p.bg_primary;
    visuals.window_fill = p.bg_panel;
    visuals.extreme_bg_color = p.bg_primary;
    visuals.faint_bg_color = p.bg_surface;
    visuals.override_text_color = Some(p.fg_primary);

    visuals.window_corner_radius = CornerRadius::same(10);
    visuals.menu_corner_radius = CornerRadius::same(8);
    visuals.window_shadow = p.glass_shadow();
    visuals.popup_shadow = Shadow {
        offset: [0, 6],
        blur: 12,
        spread: 0,
        color: Color32::from_black_alpha(108),
    };
    visuals.window_stroke = p.drawer_stroke();
    visuals.selection.bg_fill = p.bg_highlight;
    visuals.selection.stroke = Stroke::new(
        1.0,
        Color32::from_rgba_unmultiplied(p.border_active.r(), p.border_active.g(), p.border_active.b(), 145),
    );
    visuals.hyperlink_color = p.cyan;
    visuals.warn_fg_color = p.yellow;
    visuals.error_fg_color = p.red;

    visuals.widgets.noninteractive.bg_fill = p.bg_surface;
    visuals.widgets.noninteractive.weak_bg_fill = p.bg_panel;
    visuals.widgets.noninteractive.bg_stroke = p.hairline_stroke();
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.fg_secondary);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(6);

    visuals.widgets.inactive.bg_fill = Color32::TRANSPARENT;
    visuals.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    visuals.widgets.inactive.bg_stroke = Stroke::NONE;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, p.fg_primary);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(6);

    visuals.widgets.hovered.bg_fill = p.bg_highlight;
    visuals.widgets.hovered.weak_bg_fill = p.bg_highlight;
    visuals.widgets.hovered.bg_stroke = Stroke::new(
        1.0,
        Color32::from_rgba_unmultiplied(p.border_active.r(), p.border_active.g(), p.border_active.b(), 110),
    );
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, p.fg_primary);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(6);

    let active_fill = Color32::from_rgba_unmultiplied(p.cyan.r(), p.cyan.g(), p.cyan.b(), 36);
    visuals.widgets.active.bg_fill = active_fill;
    visuals.widgets.active.weak_bg_fill = active_fill;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, p.cyan);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, p.fg_primary);
    visuals.widgets.active.corner_radius = CornerRadius::same(6);

    visuals.widgets.open.bg_fill = p.bg_surface;
    visuals.widgets.open.weak_bg_fill = p.bg_surface;
    visuals.widgets.open.bg_stroke = Stroke::new(
        1.0,
        Color32::from_rgba_unmultiplied(p.border_active.r(), p.border_active.g(), p.border_active.b(), 120),
    );
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, p.fg_primary);
    visuals.widgets.open.corner_radius = CornerRadius::same(6);

    ctx.set_visuals(visuals);
    apply_typography_and_spacing(ctx);
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_all_six_gui_optics_palettes_and_heatmaps() {
        for opt in [
            SensorOptics::Graphite,
            SensorOptics::Nvg,
            SensorOptics::FlirIronbow,
            SensorOptics::CrtAmber,
            SensorOptics::Noir,
            SensorOptics::OmarchyLive,
        ] {
            let pal = GuiPalette::for_optics(opt);
            assert_ne!(pal.bg_primary, pal.fg_primary);
            let cold = pal.heatmap_color(0.05, opt);
            let hot = pal.heatmap_color(0.95, opt);
            assert_ne!(cold, hot);
            let _ = pal.tile_tint(opt);
            let gf = pal.glass_fill(180);
            assert_eq!(gf.a(), 180);
            let gs = pal.glass_stroke();
            assert_eq!(gs.width, 1.0);
        }
    }

    #[test]
    fn test_graphite_obsidian_studio_palette() {
        let g = GuiPalette::for_optics(SensorOptics::Graphite);
        assert_eq!(g.bg_primary, Color32::from_rgb(9, 12, 17));
        assert_eq!(g.bg_panel, Color32::from_rgb(13, 17, 24));
        assert_eq!(g.bg_surface, Color32::from_rgb(18, 24, 33));
        assert_eq!(g.bg_highlight, Color32::from_rgb(25, 34, 48));
        assert_eq!(g.border_dim, Color32::from_rgb(28, 37, 51));
        assert_eq!(g.border_active, Color32::from_rgb(56, 189, 248));
        assert_eq!(g.fg_primary, Color32::from_rgb(230, 237, 245));
        assert_eq!(g.cyan, Color32::from_rgb(56, 189, 248));
        assert_eq!(g.yellow, Color32::from_rgb(245, 158, 11));
        assert_eq!(g.green, Color32::from_rgb(16, 185, 129));
        assert_eq!(g.red, Color32::from_rgb(244, 63, 94));
        assert_eq!(g.magenta, Color32::from_rgb(167, 139, 250));
    }

    #[test]
    fn test_obsidian_smoked_glass_tokens() {
        let g = GuiPalette::for_optics(SensorOptics::Graphite);
        assert_eq!(g.drawer_fill(238), Color32::from_rgba_unmultiplied(11, 15, 22, 238));
        assert_eq!(g.drawer_stroke().width, 1.0);
        assert_eq!(g.hairline_stroke().width, 1.0);
        assert!(g.glass_shadow().blur > 0);
    }
}
