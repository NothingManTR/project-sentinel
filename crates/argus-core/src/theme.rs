use parking_lot::RwLock;
use ratatui::buffer::Buffer;
use ratatui::style::Color;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::{Instant, SystemTime};

/// Oturakli, Dusuk Pariltili C4ISR Muharebe ve Muhendislik Paleti (Mat Grafit & Celik Mavi — Baz Palet)
pub const BG_PRIMARY: Color = Color::Rgb(15, 17, 21); // Ana arka plan (Mat grafit)
pub const BG_PANEL: Color = Color::Rgb(21, 24, 30); // Panel zemini (Koyu arduvaz)
pub const BG_SURFACE: Color = Color::Rgb(30, 35, 43); // Baslik / Kart yuzeyi
pub const BG_HIGHLIGHT: Color = Color::Rgb(44, 54, 68); // Secili satir / aktif oge vurgusu
pub const BORDER_DIM: Color = Color::Rgb(52, 59, 70); // Pasif cerceve cizgisi
pub const BORDER_ACTIVE: Color = Color::Rgb(110, 134, 160); // Aktif odak cercevesi (Fircalanmis celik)

pub const FG_PRIMARY: Color = Color::Rgb(220, 224, 230); // Birincil metin (Yumusak kirik beyaz)
pub const FG_SECONDARY: Color = Color::Rgb(148, 156, 168); // Ikincil etiket (Mat gumus)
pub const FG_MUTED: Color = Color::Rgb(96, 105, 118); // Pasif metin

/// Desature Edilmis, Goz Yormayan Taktik Semantik Vurgu Renkleri
pub const TELETEXT_YELLOW: Color = Color::Rgb(204, 170, 96); // Basliklar, secili vurgu (Mat pirinc)
pub const TELETEXT_CYAN: Color = Color::Rgb(118, 162, 194); // Sivil hava hedefleri, koordinat, telemetri (Celik mavi)
pub const TELETEXT_GREEN: Color = Color::Rgb(106, 170, 128); // Deniz hedefleri, aktif baglanti (Ada cayi yesili)
pub const TELETEXT_RED: Color = Color::Rgb(196, 94, 90); // Askeri / Acil hedefler (Mat kiremit kirmizisi)
pub const TELETEXT_MAGENTA: Color = Color::Rgb(152, 132, 178); // Uydu yorungeleri (Mat lavanta-arduvaz)
pub const TELETEXT_WHITE: Color = Color::Rgb(220, 224, 230); // Govde metni
pub const TELETEXT_BLACK: Color = Color::Rgb(15, 17, 21); // Koyu kontrast zemin

/// Terminal Sensör Optik Görünüm Modu (`T` tuşu veya `Alt+1..6`)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SensorOptics {
    #[default]
    Graphite,
    Nvg,
    FlirIronbow,
    CrtAmber,
    Noir,
    OmarchyLive,
}

impl SensorOptics {
    pub fn next(self) -> Self {
        match self {
            SensorOptics::Graphite => SensorOptics::Nvg,
            SensorOptics::Nvg => SensorOptics::FlirIronbow,
            SensorOptics::FlirIronbow => SensorOptics::CrtAmber,
            SensorOptics::CrtAmber => SensorOptics::Noir,
            SensorOptics::Noir => SensorOptics::OmarchyLive,
            SensorOptics::OmarchyLive => SensorOptics::Graphite,
        }
    }

    pub fn from_digit(d: u8) -> Option<Self> {
        match d {
            1 => Some(SensorOptics::Graphite),
            2 => Some(SensorOptics::Nvg),
            3 => Some(SensorOptics::FlirIronbow),
            4 => Some(SensorOptics::CrtAmber),
            5 => Some(SensorOptics::Noir),
            6 => Some(SensorOptics::OmarchyLive),
            _ => None,
        }
    }

    pub fn short_tag(self) -> &'static str {
        use crate::i18n::t;
        match self {
            SensorOptics::Graphite => t("GRAFIT", "GRAPHITE"),
            SensorOptics::Nvg => "NVG",
            SensorOptics::FlirIronbow => "FLIR",
            SensorOptics::CrtAmber => "CRT",
            SensorOptics::Noir => "NOIR",
            SensorOptics::OmarchyLive => "OMARCHY",
        }
    }

    pub fn label(self) -> &'static str {
        use crate::i18n::t;
        match self {
            SensorOptics::Graphite => t("MAT GRAFIT (Varsayilan C4ISR)", "MATTE GRAPHITE (Default C4ISR)"),
            SensorOptics::Nvg => t("NVG (Fosfor Yesil Gece Gorusu)", "NVG (Phosphor Green Night Vision)"),
            SensorOptics::FlirIronbow => t("FLIR IRONBOW (Termal Kizilotesi)", "FLIR IRONBOW (Thermal Infrared)"),
            SensorOptics::CrtAmber => t("CRT AMBER (Fosfor Radar Monitoru)", "CRT AMBER (Phosphor Radar Monitor)"),
            SensorOptics::Noir => t("NOIR (Yuksek Kontrast Monokrom)", "NOIR (High Contrast Monochrome)"),
            SensorOptics::OmarchyLive => t("OMARCHY CANLI TEMA (~/.local/state/omarchy)", "OMARCHY LIVE THEME (~/.local/state/omarchy)"),
        }
    }

    pub fn cache_id(self) -> u8 {
        match self {
            SensorOptics::Graphite => 0,
            SensorOptics::Nvg => 1,
            SensorOptics::FlirIronbow => 2,
            SensorOptics::CrtAmber => 3,
            SensorOptics::Noir => 4,
            SensorOptics::OmarchyLive => 5,
        }
    }
}

/// Çalışma zamanı tam semantik renk paleti
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemePalette {
    pub bg_primary: Color,
    pub bg_panel: Color,
    pub bg_surface: Color,
    pub bg_highlight: Color,
    pub border_dim: Color,
    pub border_active: Color,
    pub fg_primary: Color,
    pub fg_secondary: Color,
    pub fg_muted: Color,
    pub yellow: Color,
    pub cyan: Color,
    pub green: Color,
    pub red: Color,
    pub magenta: Color,
}

impl ThemePalette {
    pub const fn graphite() -> Self {
        Self {
            bg_primary: BG_PRIMARY,
            bg_panel: BG_PANEL,
            bg_surface: BG_SURFACE,
            bg_highlight: BG_HIGHLIGHT,
            border_dim: BORDER_DIM,
            border_active: BORDER_ACTIVE,
            fg_primary: FG_PRIMARY,
            fg_secondary: FG_SECONDARY,
            fg_muted: FG_MUTED,
            yellow: TELETEXT_YELLOW,
            cyan: TELETEXT_CYAN,
            green: TELETEXT_GREEN,
            red: TELETEXT_RED,
            magenta: TELETEXT_MAGENTA,
        }
    }

    pub const fn nvg() -> Self {
        Self {
            bg_primary: Color::Rgb(4, 14, 7),
            bg_panel: Color::Rgb(7, 22, 11),
            bg_surface: Color::Rgb(12, 34, 18),
            bg_highlight: Color::Rgb(22, 58, 32),
            border_dim: Color::Rgb(24, 74, 38),
            border_active: Color::Rgb(86, 224, 116),
            fg_primary: Color::Rgb(166, 248, 178),
            fg_secondary: Color::Rgb(92, 184, 108),
            fg_muted: Color::Rgb(48, 108, 60),
            yellow: Color::Rgb(204, 255, 132),
            cyan: Color::Rgb(112, 240, 168),
            green: Color::Rgb(78, 232, 110),
            red: Color::Rgb(230, 255, 190), // NVG hotspot parlak beyaz-yesil
            magenta: Color::Rgb(138, 220, 152),
        }
    }

    pub const fn flir_ironbow() -> Self {
        Self {
            bg_primary: Color::Rgb(11, 6, 22),
            bg_panel: Color::Rgb(18, 9, 36),
            bg_surface: Color::Rgb(32, 14, 58),
            bg_highlight: Color::Rgb(62, 22, 86),
            border_dim: Color::Rgb(74, 28, 102),
            border_active: Color::Rgb(245, 148, 42),
            fg_primary: Color::Rgb(255, 226, 176),
            fg_secondary: Color::Rgb(212, 134, 144),
            fg_muted: Color::Rgb(124, 74, 136),
            yellow: Color::Rgb(255, 232, 92),
            cyan: Color::Rgb(164, 92, 212),
            green: Color::Rgb(228, 112, 76),
            red: Color::Rgb(255, 248, 212), // En sicak termal cekirdek (beyaz-sari)
            magenta: Color::Rgb(214, 68, 132),
        }
    }

    pub const fn crt_amber() -> Self {
        Self {
            bg_primary: Color::Rgb(16, 10, 3),
            bg_panel: Color::Rgb(24, 15, 5),
            bg_surface: Color::Rgb(38, 24, 8),
            bg_highlight: Color::Rgb(64, 40, 12),
            border_dim: Color::Rgb(84, 54, 18),
            border_active: Color::Rgb(246, 174, 54),
            fg_primary: Color::Rgb(252, 198, 96),
            fg_secondary: Color::Rgb(192, 132, 48),
            fg_muted: Color::Rgb(114, 76, 28),
            yellow: Color::Rgb(255, 224, 128),
            cyan: Color::Rgb(232, 168, 66),
            green: Color::Rgb(216, 154, 58),
            red: Color::Rgb(255, 130, 56),
            magenta: Color::Rgb(224, 140, 74),
        }
    }

    pub const fn noir() -> Self {
        Self {
            bg_primary: Color::Rgb(8, 8, 10),
            bg_panel: Color::Rgb(16, 16, 18),
            bg_surface: Color::Rgb(28, 28, 32),
            bg_highlight: Color::Rgb(52, 52, 58),
            border_dim: Color::Rgb(66, 66, 74),
            border_active: Color::Rgb(224, 224, 230),
            fg_primary: Color::Rgb(236, 236, 240),
            fg_secondary: Color::Rgb(164, 164, 172),
            fg_muted: Color::Rgb(102, 102, 110),
            yellow: Color::Rgb(250, 250, 250),
            cyan: Color::Rgb(204, 204, 212),
            green: Color::Rgb(186, 186, 194),
            red: Color::Rgb(255, 112, 112), // Noir sinematik tek kirmizi alarm vurgusu
            magenta: Color::Rgb(176, 176, 186),
        }
    }
}

struct OmarchyCache {
    palette: ThemePalette,
    last_mtime: Option<SystemTime>,
    last_check: Instant,
    loaded: bool,
}

static OMARCHY_CACHE: OnceLock<RwLock<OmarchyCache>> = OnceLock::new();

fn omarchy_colors_path() -> Option<PathBuf> {
    let home = std::env::var("HOME").ok()?;
    Some(
        PathBuf::from(home)
            .join(".local/state/omarchy/current/theme/colors.toml"),
    )
}

pub fn parse_hex_rgb(raw: &str) -> Option<Color> {
    let hex = raw.trim().trim_start_matches('#');
    if hex.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(hex.get(0..2)?, 16).ok()?;
    let g = u8::from_str_radix(hex.get(2..4)?, 16).ok()?;
    let b = u8::from_str_radix(hex.get(4..6)?, 16).ok()?;
    Some(Color::Rgb(r, g, b))
}

#[derive(Deserialize, Default)]
struct OmarchyColorsToml {
    accent: Option<String>,
    selection: Option<String>,
    muted: Option<String>,
    background: Option<String>,
    dark_background: Option<String>,
    lighter_background: Option<String>,
    foreground: Option<String>,
    dark_foreground: Option<String>,
    red: Option<String>,
    yellow: Option<String>,
    green: Option<String>,
    cyan: Option<String>,
    magenta: Option<String>,
}

pub fn parse_omarchy_colors_toml(raw: &str) -> Option<ThemePalette> {
    let parsed: OmarchyColorsToml = toml::from_str(raw).ok()?;
    let base = ThemePalette::graphite();
    let get = |opt: &Option<String>, fallback: Color| {
        opt.as_deref()
            .and_then(parse_hex_rgb)
            .unwrap_or(fallback)
    };
    let bg_primary = get(&parsed.dark_background, get(&parsed.background, base.bg_primary));
    let bg_panel = get(&parsed.background, base.bg_panel);
    let bg_surface = get(&parsed.lighter_background, base.bg_surface);
    let bg_highlight = get(&parsed.selection, base.bg_highlight);
    let fg_muted = get(&parsed.muted, base.fg_muted);
    let border_active = get(&parsed.accent, base.border_active);
    Some(ThemePalette {
        bg_primary,
        bg_panel,
        bg_surface,
        bg_highlight,
        border_dim: fg_muted,
        border_active,
        fg_primary: get(&parsed.foreground, base.fg_primary),
        fg_secondary: get(&parsed.dark_foreground, base.fg_secondary),
        fg_muted,
        yellow: get(&parsed.yellow, base.yellow),
        cyan: get(&parsed.cyan, base.cyan),
        green: get(&parsed.green, base.green),
        red: get(&parsed.red, base.red),
        magenta: get(&parsed.magenta, base.magenta),
    })
}

pub fn omarchy_live_palette() -> ThemePalette {
    let lock = OMARCHY_CACHE.get_or_init(|| {
        let mut pal = ThemePalette::graphite();
        let mut mtime = None;
        let mut loaded = false;
        if let Some(path) = omarchy_colors_path() {
            if let Ok(meta) = fs::metadata(&path) {
                mtime = meta.modified().ok();
            }
            if let Ok(raw) = fs::read_to_string(&path) {
                if let Some(p) = parse_omarchy_colors_toml(&raw) {
                    pal = p;
                    loaded = true;
                }
            }
        }
        RwLock::new(OmarchyCache {
            palette: pal,
            last_mtime: mtime,
            last_check: Instant::now(),
            loaded,
        })
    });

    {
        let r = lock.read();
        if r.last_check.elapsed().as_secs() < 2 {
            return r.palette;
        }
    }

    let mut w = lock.write();
    w.last_check = Instant::now();
    if let Some(path) = omarchy_colors_path() {
        let new_mtime = fs::metadata(&path).ok().and_then(|m| m.modified().ok());
        if !w.loaded || new_mtime != w.last_mtime {
            if let Ok(raw) = fs::read_to_string(&path) {
                if let Some(p) = parse_omarchy_colors_toml(&raw) {
                    w.palette = p;
                    w.last_mtime = new_mtime;
                    w.loaded = true;
                }
            }
        }
    }
    w.palette
}

pub fn palette_for(optics: SensorOptics) -> ThemePalette {
    match optics {
        SensorOptics::Graphite => ThemePalette::graphite(),
        SensorOptics::Nvg => ThemePalette::nvg(),
        SensorOptics::FlirIronbow => ThemePalette::flir_ironbow(),
        SensorOptics::CrtAmber => ThemePalette::crt_amber(),
        SensorOptics::Noir => ThemePalette::noir(),
        SensorOptics::OmarchyLive => omarchy_live_palette(),
    }
}

/// FLIR Ironbow termal renk eğrisi (0.0 = soğuk siyah/mor -> 1.0 = sıcak sarı/beyaz)
pub fn ironbow_rgb(t: f32) -> (u8, u8, u8) {
    let t = t.clamp(0.0, 1.0);
    // 5 duraklı Ironbow paleti: (10,6,26) -> (88,16,120) -> (196,42,72) -> (248,148,28) -> (255,248,214)
    const STOPS: [(f32, [f32; 3]); 5] = [
        (0.00, [10.0, 6.0, 26.0]),
        (0.28, [88.0, 16.0, 120.0]),
        (0.56, [196.0, 42.0, 72.0]),
        (0.82, [248.0, 148.0, 28.0]),
        (1.00, [255.0, 248.0, 214.0]),
    ];
    for w in STOPS.windows(2) {
        let (t0, c0) = w[0];
        let (t1, c1) = w[1];
        if t <= t1 {
            let f = ((t - t0) / (t1 - t0).max(1e-5)).clamp(0.0, 1.0);
            return (
                (c0[0] + (c1[0] - c0[0]) * f).round() as u8,
                (c0[1] + (c1[1] - c0[1]) * f).round() as u8,
                (c0[2] + (c1[2] - c0[2]) * f).round() as u8,
            );
        }
    }
    (255, 248, 214)
}

/// Herhangi bir ham harita/piksel RGB değerini aktif sensör optiğine dönüştürür
pub fn apply_map_optics(rgb: (u8, u8, u8), optics: SensorOptics) -> Color {
    let (r, g, b) = rgb;
    if optics == SensorOptics::Graphite {
        return Color::Rgb(r, g, b);
    }
    let luma = (0.299 * (r as f32) + 0.587 * (g as f32) + 0.114 * (b as f32)) / 255.0;
    match optics {
        SensorOptics::Graphite => Color::Rgb(r, g, b),
        SensorOptics::Nvg => {
            let rr = (luma * luma * 110.0).min(230.0) as u8;
            let gg = (10.0 + luma.powf(0.85) * 245.0).min(255.0) as u8;
            let bb = (luma * luma * 120.0).min(200.0) as u8;
            Color::Rgb(rr, gg, bb)
        }
        SensorOptics::FlirIronbow => {
            // Sıcak kırmızı/turuncu hedefleri Ironbow tepesine it
            let heat = ((r as f32 - b as f32).max(0.0) / 255.0) * 0.35;
            let (ir, ig, ib) = ironbow_rgb((luma * 0.92 + heat).min(1.0));
            Color::Rgb(ir, ig, ib)
        }
        SensorOptics::CrtAmber => {
            let rr = (14.0 + luma.powf(0.82) * 241.0).min(255.0) as u8;
            let gg = (8.0 + luma.powf(1.05) * 184.0).min(220.0) as u8;
            let bb = (2.0 + luma.powf(1.8) * 76.0).min(110.0) as u8;
            Color::Rgb(rr, gg, bb)
        }
        SensorOptics::Noir => {
            // Kırmızı kritik hedefleri Noir sinematik aksan olarak koru
            if r > 170 && r.saturating_sub(g) > 65 && r.saturating_sub(b) > 65 {
                return Color::Rgb(245, 92, 92);
            }
            let v = ((luma - 0.5) * 1.18 + 0.5).clamp(0.03, 0.96);
            let c = (v * 255.0) as u8;
            Color::Rgb(c, c, c.saturating_add(4))
        }
        SensorOptics::OmarchyLive => {
            let pal = omarchy_live_palette();
            if let (Color::Rgb(br, bg, bb), Color::Rgb(ar, ag, ab)) = (pal.bg_primary, pal.border_active) {
                // Koyu arka planı Omarchy zeminine, parlak pikselleri hafif tema tonuna yaklaştır
                let mix = (1.0 - luma) * 0.35;
                let rr = ((r as f32) * (1.0 - mix) + (br as f32) * mix + (ar as f32) * luma * 0.08).min(255.0) as u8;
                let gg = ((g as f32) * (1.0 - mix) + (bg as f32) * mix + (ag as f32) * luma * 0.08).min(255.0) as u8;
                let bb_out = ((b as f32) * (1.0 - mix) + (bb as f32) * mix + (ab as f32) * luma * 0.08).min(255.0) as u8;
                Color::Rgb(rr, gg, bb_out)
            } else {
                Color::Rgb(r, g, b)
            }
        }
    }
}

#[inline]
fn remap_color(c: Color, pal: &ThemePalette, optics: SensorOptics) -> Color {
    match c {
        BG_PRIMARY => pal.bg_primary,
        BG_PANEL => pal.bg_panel,
        BG_SURFACE => pal.bg_surface,
        BG_HIGHLIGHT => pal.bg_highlight,
        BORDER_DIM => pal.border_dim,
        BORDER_ACTIVE => pal.border_active,
        FG_PRIMARY => pal.fg_primary,
        FG_SECONDARY => pal.fg_secondary,
        FG_MUTED => pal.fg_muted,
        TELETEXT_YELLOW => pal.yellow,
        TELETEXT_CYAN => pal.cyan,
        TELETEXT_GREEN => pal.green,
        TELETEXT_RED => pal.red,
        TELETEXT_MAGENTA => pal.magenta,
        Color::Rgb(r, g, b) => apply_map_optics((r, g, b), optics),
        other => other,
    }
}

/// `ratatui::style::Color` değerini `(u8, u8, u8)` RGB üçlüsüne çevirir (GUI/doku çizicileri için).
#[inline]
pub fn color_to_rgb(c: Color) -> (u8, u8, u8) {
    match c {
        Color::Rgb(r, g, b) => (r, g, b),
        Color::Black => (15, 17, 21),
        Color::White => (220, 224, 230),
        Color::Red => (196, 94, 90),
        Color::Green => (106, 170, 128),
        Color::Yellow => (204, 170, 96),
        Color::Cyan => (118, 162, 194),
        Color::Magenta => (152, 132, 178),
        _ => (148, 156, 168),
    }
}

/// UI'dan bağımsız tam RGB tema paleti (GUI / egui doğrudan tüketir)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemePaletteRgb {
    pub bg_primary: (u8, u8, u8),
    pub bg_panel: (u8, u8, u8),
    pub bg_surface: (u8, u8, u8),
    pub bg_highlight: (u8, u8, u8),
    pub border_dim: (u8, u8, u8),
    pub border_active: (u8, u8, u8),
    pub fg_primary: (u8, u8, u8),
    pub fg_secondary: (u8, u8, u8),
    pub fg_muted: (u8, u8, u8),
    pub yellow: (u8, u8, u8),
    pub cyan: (u8, u8, u8),
    pub green: (u8, u8, u8),
    pub red: (u8, u8, u8),
    pub magenta: (u8, u8, u8),
}

impl ThemePalette {
    pub fn to_rgb(self) -> ThemePaletteRgb {
        ThemePaletteRgb {
            bg_primary: color_to_rgb(self.bg_primary),
            bg_panel: color_to_rgb(self.bg_panel),
            bg_surface: color_to_rgb(self.bg_surface),
            bg_highlight: color_to_rgb(self.bg_highlight),
            border_dim: color_to_rgb(self.border_dim),
            border_active: color_to_rgb(self.border_active),
            fg_primary: color_to_rgb(self.fg_primary),
            fg_secondary: color_to_rgb(self.fg_secondary),
            fg_muted: color_to_rgb(self.fg_muted),
            yellow: color_to_rgb(self.yellow),
            cyan: color_to_rgb(self.cyan),
            green: color_to_rgb(self.green),
            red: color_to_rgb(self.red),
            magenta: color_to_rgb(self.magenta),
        }
    }
}

pub fn palette_rgb_for(optics: SensorOptics) -> ThemePaletteRgb {
    palette_for(optics).to_rgb()
}

/// Herhangi bir ham harita/piksel RGB değerini aktif sensör optiğine `(r, g, b)` olarak dönüştürür.
#[inline]
pub fn apply_map_optics_rgb(rgb: (u8, u8, u8), optics: SensorOptics) -> (u8, u8, u8) {
    color_to_rgb(apply_map_optics(rgb, optics))
}

/// Çizim sonunda tüm terminal tamponunu aktif sensör optik paletine dönüştürür (< 0.05 ms).
pub fn apply_optics_to_buffer(buf: &mut Buffer, optics: SensorOptics) {
    if optics == SensorOptics::Graphite {
        return;
    }
    let pal = palette_for(optics);
    for cell in buf.content.iter_mut() {
        cell.fg = remap_color(cell.fg, &pal, optics);
        cell.bg = remap_color(cell.bg, &pal, optics);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sensor_optics_cycle_and_palettes() {
        let mut o = SensorOptics::Graphite;
        for expected in [
            SensorOptics::Nvg,
            SensorOptics::FlirIronbow,
            SensorOptics::CrtAmber,
            SensorOptics::Noir,
            SensorOptics::OmarchyLive,
            SensorOptics::Graphite,
        ] {
            o = o.next();
            assert_eq!(o, expected);
            let _ = palette_for(o);
        }
        assert_eq!(SensorOptics::from_digit(3), Some(SensorOptics::FlirIronbow));
        assert_eq!(SensorOptics::from_digit(9), None);

        // NVG yeşil kanalı baskın olmalı
        if let Color::Rgb(r, g, b) = apply_map_optics((140, 140, 140), SensorOptics::Nvg) {
            assert!(g > r && g > b);
        } else {
            panic!("expected rgb");
        }

        // FLIR sıcak nokta soğuk noktadan daha parlak olmalı
        let cold = apply_map_optics((10, 15, 30), SensorOptics::FlirIronbow);
        let hot = apply_map_optics((240, 100, 40), SensorOptics::FlirIronbow);
        if let (Color::Rgb(cr, _, _), Color::Rgb(hr, _, _)) = (cold, hot) {
            assert!(hr > cr);
        }
    }

    #[test]
    fn test_parse_omarchy_colors_toml() {
        let sample = r##"
            accent = "#e15a48"
            background = "#12101c"
            dark_background = "#0c0a14"
            foreground = "#f0c4a8"
            red = "#d6453d"
            cyan = "#4a9bb0"
        "##;
        let pal = parse_omarchy_colors_toml(sample).expect("parse omarchy toml");
        assert_eq!(pal.border_active, Color::Rgb(0xe1, 0x5a, 0x48));
        assert_eq!(pal.bg_primary, Color::Rgb(0x0c, 0x0a, 0x14));
        assert_eq!(pal.cyan, Color::Rgb(0x4a, 0x9b, 0xb0));
    }
}
