use crate::widgets::icon_pack::{
    bottom_legend, classify_sea_class, resolve_air_glyph, resolve_air_icon, resolve_layer_glyph,
    resolve_sea_glyph, AirClass, MapIconKind, SeaClass,
};
use crate::widgets::world_vectors::{
    is_land_bitmap, NE_10M_REGIONAL_COASTS, NE_50M_BORDERS, NE_50M_COASTLINES, NE_50M_LAKES,
};
use argus_core::geo::{
    bearing_sector_tr, dest_point, haversine_km, haversine_nm, initial_bearing_deg,
    radar_horizon_km,
};
use argus_core::mouse::HitTarget;
use argus_core::state::AppState;
use argus_core::theme::*;
use argus_core::types::{Domain, MapIconPack, MapRenderStyle};
use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Modifier, Style},
    symbols::Marker,
    widgets::{
        canvas::{Canvas, Circle, Context, Line as CanvasLine},
        Block, Clear, Widget,
    },
    Frame,
};
use std::sync::{Mutex, OnceLock};

type MapCacheKey = (u16, u16, u64, u64, u64, u64, u64, u8, usize, u64, u64);

fn map_base_cache() -> &'static Mutex<Vec<(MapCacheKey, Buffer)>> {
    static CACHE: OnceLock<Mutex<Vec<(MapCacheKey, Buffer)>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(Vec::with_capacity(4)))
}

// =========================================================================
// BOĞAZLAR VE MARMARA ULTRA-YÜKSEK ÇÖZÜNÜRLÜKLÜ DETAY SEGMENTLERİ
// (Her biri tek ve kesintisiz kıyı hattıdır; asla kara üzerinden atlama yapmaz)
// =========================================================================

pub const BOGAZ_AVRUPA_VE_HALIC: &[(f64, f64)] = &[
    (26.65, 40.40), (27.10, 40.62), (27.51, 40.98), (28.00, 41.04), (28.25, 41.06),
    (28.55, 41.01), (28.68, 40.97), (28.80, 40.97), (28.91, 40.98), (28.98, 41.01),
    (28.985, 41.017), (28.950, 41.030), (28.935, 41.045), (28.975, 41.024),
    (28.985, 41.028), (29.006, 41.041), (29.027, 41.047), (29.043, 41.067),
    (29.055, 41.085), (29.054, 41.104), (29.068, 41.121), (29.049, 41.143),
    (29.055, 41.166), (29.088, 41.178), (29.105, 41.205), (29.112, 41.235),
    (29.080, 41.250), (28.800, 41.300),
];

pub const BOGAZ_ANADOLU_VE_IZMIT: &[(f64, f64)] = &[
    (29.350, 41.180), (29.152, 41.218), (29.130, 41.202), (29.091, 41.173),
    (29.095, 41.132), (29.098, 41.115), (29.068, 41.099), (29.059, 41.074),
    (29.045, 41.043), (29.015, 41.025), (29.006, 41.021), (29.018, 41.001),
    (29.037, 40.969), (29.135, 40.925), (29.235, 40.875), (29.345, 40.785),
    (29.520, 40.765), (29.920, 40.760), (29.830, 40.718), (29.620, 40.690),
    (29.515, 40.725), (29.270, 40.655), (28.825, 40.535), (29.150, 40.430),
    (28.880, 40.375), (27.970, 40.355), (27.850, 40.520), (27.790, 40.400),
    (26.685, 40.345),
];

pub const CANAKKALE_AVRUPA: &[(f64, f64)] = &[
    (26.70, 40.43), (26.63, 40.34), (26.50, 40.28), (26.38, 40.18),
    (26.38, 40.14), (26.25, 40.08), (26.17, 40.04),
];

pub const CANAKKALE_ANADOLU: &[(f64, f64)] = &[
    (26.75, 40.39), (26.68, 40.34), (26.55, 40.26), (26.42, 40.20),
    (26.40, 40.15), (26.32, 40.10), (26.20, 40.01),
];

pub const ADALAR_BUYUKADA: &[(f64, f64)] = &[
    (29.115, 40.870), (29.132, 40.875), (29.126, 40.848), (29.112, 40.858), (29.115, 40.870),
];
pub const ADALAR_HEYBELI: &[(f64, f64)] = &[
    (29.088, 40.875), (29.102, 40.882), (29.096, 40.865), (29.088, 40.875),
];

pub const TACTICAL_CITIES: &[(&str, f64, f64, f64)] = &[
    ("ISTANBUL", 28.9784, 41.0082, 0.7),
    ("ANKARA", 32.8597, 39.9334, 0.7),
    ("IZMIR", 27.1428, 38.4237, 1.2),
    ("ANTALYA", 30.7133, 36.8969, 1.5),
    ("ADANA", 35.3213, 37.0000, 1.6),
    ("TRABZON", 39.7168, 41.0027, 1.6),
    ("DIYARBAKIR", 40.2306, 37.9144, 1.6),
    ("CANAKKALE", 26.4086, 40.1553, 2.0),
    ("GOLCUK", 29.8300, 40.7180, 2.5),
    ("ATHENS", 23.7275, 37.9838, 1.0),
    ("SOFIA", 23.3219, 42.6977, 1.2),
    ("BUCHAREST", 26.1025, 44.4268, 1.2),
    ("ODESSA", 30.7233, 46.4825, 1.2),
    ("SEVASTOPOL", 33.5225, 44.6166, 1.4),
    ("KYIV", 30.5234, 50.4501, 1.0),
    ("TBILISI", 44.8271, 41.7151, 1.2),
    ("BAKU", 49.8671, 40.4093, 1.2),
    ("TEHRAN", 51.3890, 35.6892, 0.9),
    ("BAGHDAD", 44.3661, 33.3152, 1.0),
    ("DAMASCUS", 36.2765, 33.5138, 1.2),
    ("BEIRUT", 35.5018, 33.8938, 1.4),
    ("NICOSIA", 33.3823, 35.1856, 1.4),
    ("TEL AVIV", 34.7818, 32.0853, 1.2),
    ("CAIRO", 31.2357, 30.0444, 0.8),
    ("RIYADH", 46.6753, 24.7136, 0.9),
    ("DUBAI", 55.2708, 25.2048, 1.0),
    ("MOSCOW", 37.6173, 55.7558, 0.7),
    ("WARSAW", 21.0122, 52.2297, 1.0),
    ("BERLIN", 13.4050, 52.5200, 0.8),
    ("ROME", 12.4964, 41.9028, 0.8),
    ("PARIS", 2.3522, 48.8566, 0.8),
    ("MADRID", -3.7038, 40.4168, 0.9),
    ("LONDON", -0.1278, 51.5074, 0.7),
    ("STOCKHOLM", 18.0686, 59.3293, 1.0),
    ("NEW YORK", -74.0060, 40.7128, 0.7),
    ("WASHINGTON", -77.0369, 38.9072, 0.7),
    ("LOS ANGELES", -118.2437, 34.0522, 0.8),
    ("SAO PAULO", -46.6333, -23.5505, 0.8),
    ("BEIJING", 116.4074, 39.9042, 0.7),
    ("TAIPEI", 121.5654, 25.0330, 1.0),
    ("SEOUL", 126.9780, 37.5665, 0.9),
    ("TOKYO", 139.6917, 35.6895, 0.7),
    ("SINGAPORE", 103.8198, 1.3521, 0.9),
    ("SYDNEY", 151.2093, -33.8688, 0.8),
];

#[inline]
fn draw_polyline_f64(ctx: &mut Context, pts: &[(f64, f64)], color: Color) {
    for window in pts.windows(2) {
        ctx.draw(&CanvasLine {
            x1: window[0].0,
            y1: window[0].1,
            x2: window[1].0,
            y2: window[1].1,
            color,
        });
    }
}

/// Görüş alanı (Bounding Box) içinde kalan Natural Earth vektör segmentlerini çizer
#[inline]
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn draw_culled_vectors(
    ctx: &mut Context,
    dataset: &[(f32, f32, f32, f32, &[(f32, f32)])],
    x_min: f64,
    x_max: f64,
    y_min: f64,
    y_max: f64,
    min_seg_deg: f32,
    color: Color,
) {
    let xmin_f = x_min as f32;
    let xmax_f = x_max as f32;
    let ymin_f = y_min as f32;
    let ymax_f = y_max as f32;

    for &(bx1, by1, bx2, by2, pts) in dataset.iter() {
        if bx2 < xmin_f || bx1 > xmax_f || by2 < ymin_f || by1 > ymax_f {
            continue;
        }
        if pts.len() < 2 {
            continue;
        }
        let mut prev = pts[0];
        let last_idx = pts.len() - 1;
        for (i, &cur) in pts.iter().enumerate().skip(1) {
            if i != last_idx
                && (cur.0 - prev.0).abs() < min_seg_deg
                && (cur.1 - prev.1).abs() < min_seg_deg
            {
                continue;
            }
            if !((prev.0 < xmin_f && cur.0 < xmin_f)
                || (prev.0 > xmax_f && cur.0 > xmax_f)
                || (prev.1 < ymin_f && cur.1 < ymin_f)
                || (prev.1 > ymax_f && cur.1 > ymax_f))
            {
                ctx.draw(&CanvasLine {
                    x1: prev.0 as f64,
                    y1: prev.1 as f64,
                    x2: cur.0 as f64,
                    y2: cur.1 as f64,
                    color,
                });
            }
            prev = cur;
        }
    }
}

#[inline]
#[allow(clippy::too_many_arguments)]
fn put_overlay_str(
    buf: &mut Buffer,
    area: Rect,
    x: u16,
    y: u16,
    text: &str,
    fg: Color,
    bg_opt: Option<Color>,
    bold: bool,
) {
    if y < area.y || y >= area.y.saturating_add(area.height) {
        return;
    }
    let right = area.x.saturating_add(area.width);
    for (i, ch) in text.chars().enumerate() {
        let cx = x.saturating_add(i as u16);
        if cx >= right {
            break;
        }
        if cx >= area.x {
            let cell = &mut buf[(cx, y)];
            let mut s = cell.style().fg(fg);
            if let Some(bg) = bg_opt {
                s = s.bg(bg);
            }
            if bold {
                s = s.add_modifier(Modifier::BOLD);
            }
            cell.set_char(ch).set_style(s);
        }
    }
}

pub fn screen_to_lon_lat(area: Rect, state: &AppState, col: u16, row: u16) -> Option<(f64, f64)> {
    if area.width < 8 || area.height < 5 {
        return None;
    }
    if col < area.x
        || col >= area.x.saturating_add(area.width)
        || row < area.y
        || row >= area.y.saturating_add(area.height.saturating_sub(1))
    {
        return None;
    }
    let zoom = state.map_zoom.clamp(0.25, 50.0);
    let w = (area.width as f64).max(10.0);
    let h = (area.height as f64).max(5.0);
    let cos_lat = state.map_center_lat.to_radians().cos().abs().clamp(0.15, 1.0);
    let raw_y_half = 45.0 / zoom;
    let y_half = raw_y_half.clamp(0.005, 85.0);
    let x_half = (raw_y_half * (w / (h * 2.0)) / cos_lat).clamp(0.005, 180.0);

    let x_min = (state.map_center_lon - x_half).max(-180.0);
    let x_max = (state.map_center_lon + x_half).min(180.0);
    let y_min = (state.map_center_lat - y_half).clamp(-88.0, 88.0);
    let y_max = (state.map_center_lat + y_half).clamp(-88.0, 88.0);

    let nx = ((col - area.x) as f64 + 0.5) / (area.width as f64);
    let ny = ((row - area.y) as f64 + 0.5) / (area.height as f64);
    let lon = (x_min + nx * (x_max - x_min)).clamp(-180.0, 180.0);
    let lat = (y_max - ny * (y_max - y_min)).clamp(-85.0, 85.0);
    Some((lon, lat))
}

pub fn render_p100_map(frame: &mut Frame, area: Rect, state: &mut AppState) {
    if area.width < 8 || area.height < 5 {
        return;
    }
    let icon_pack = state.map_icon_pack;

    state.map_last_rect = (area.x, area.y, area.width, area.height);
    state.hit_tester.register(area, HitTarget::MapCanvas);

    let zoom = state.map_zoom.clamp(0.25, 50.0);
    let w = (area.width as f64).max(10.0);
    let h = (area.height as f64).max(5.0);

    let lat_rad = state.map_center_lat.to_radians();
    let cos_lat = lat_rad.cos().abs().clamp(0.15, 1.0);

    let raw_y_half = 45.0 / zoom;
    let y_half = raw_y_half.clamp(0.005, 85.0);
    let x_half = (raw_y_half * (w / (h * 2.0)) / cos_lat).clamp(0.005, 180.0);

    let x_min = (state.map_center_lon - x_half).max(-180.0);
    let x_max = (state.map_center_lon + x_half).min(180.0);
    let y_min = (state.map_center_lat - y_half).clamp(-88.0, 88.0);
    let y_max = (state.map_center_lat + y_half).clamp(-88.0, 88.0);

    frame.render_widget(Clear, area);

    let (ocean_bg, land_bg, mut coast_col, mut border_col, lake_col, grid_col) = match state.map_style {
        MapRenderStyle::HalfBlockTerrain => (
            Color::Rgb(13, 17, 23),
            Color::Rgb(24, 30, 32),
            Color::Rgb(92, 146, 140),
            Color::Rgb(54, 72, 84),
            Color::Rgb(58, 108, 142),
            Color::Rgb(22, 28, 36),
        ),
        MapRenderStyle::HalfBlockDarkTile => (
            Color::Rgb(12, 15, 20),
            Color::Rgb(22, 26, 33),
            Color::Rgb(116, 148, 180),
            Color::Rgb(56, 68, 84),
            Color::Rgb(68, 104, 140),
            Color::Rgb(22, 26, 34),
        ),
        MapRenderStyle::HalfBlockSatellite => (
            Color::Rgb(12, 19, 28),
            Color::Rgb(28, 36, 30),
            Color::Rgb(126, 156, 118),
            Color::Rgb(72, 88, 68),
            Color::Rgb(60, 108, 148),
            Color::Rgb(20, 28, 38),
        ),
        MapRenderStyle::BrailleVector => (
            Color::Rgb(13, 16, 22),
            Color::Rgb(19, 24, 32),
            Color::Rgb(110, 158, 190),
            Color::Rgb(54, 74, 96),
            Color::Rgb(66, 116, 158),
            Color::Rgb(22, 28, 38),
        ),
    };
    if !state.map_high_contrast {
        if let Color::Rgb(r, g, b) = coast_col {
            coast_col = Color::Rgb((r as u16 * 7 / 10) as u8, (g as u16 * 7 / 10) as u8, (b as u16 * 7 / 10) as u8);
        }
        if let Color::Rgb(r, g, b) = border_col {
            border_col = Color::Rgb((r as u16 * 7 / 10) as u8, (g as u16 * 7 / 10) as u8, (b as u16 * 7 / 10) as u8);
        }
    }

    let st_lon = state.station_lon;
    let st_lat = state.station_lat;
    let cables_on = (state.geoint_layers & 256 != 0) && !state.subsea_cables.is_empty();
    let cable_count = if cables_on { state.subsea_cables.len() } else { 0 };
    let style_tag: u8 = match state.map_style {
        MapRenderStyle::HalfBlockTerrain => 0,
        MapRenderStyle::HalfBlockDarkTile => 1,
        MapRenderStyle::HalfBlockSatellite => 2,
        MapRenderStyle::BrailleVector => 3,
    } | if cables_on { 8 } else { 0 }
      | if state.map_high_contrast { 16 } else { 0 };
    let cache_key: MapCacheKey = (
        area.width,
        area.height,
        x_min.to_bits(),
        x_max.to_bits(),
        y_min.to_bits(),
        y_max.to_bits(),
        zoom.to_bits(),
        style_tag,
        cable_count,
        st_lon.to_bits(),
        st_lat.to_bits(),
    );

    // 1 + 2. Katman: Onbellekli Vektor + Kara/Deniz Maskesi (Ayni harita cercevesinde 0.03 ms blitleme!)
    let mut hit_cache = false;
    if let Ok(mut guard) = map_base_cache().lock() {
        if let Some(pos) = guard.iter().position(|(k, _)| *k == cache_key) {
            let entry = guard.remove(pos);
            let dst = frame.buffer_mut();
            for row in 0..area.height {
                for col in 0..area.width {
                    dst[(area.x + col, area.y + row)] = entry.1[(col, row)].clone();
                }
            }
            guard.push(entry);
            hit_cache = true;
        }
    }

    if !hit_cache {
        let local_rect = Rect {
            x: 0,
            y: 0,
            width: area.width,
            height: area.height,
        };
        let mut base_buf = Buffer::empty(local_rect);
        let min_seg_deg = (((x_max - x_min) / (w * 2.5)).min((y_max - y_min) / (h * 5.0)) * 0.55) as f32;

        let canvas = Canvas::default()
            .marker(Marker::Braille)
            .x_bounds([x_min, x_max])
            .y_bounds([y_min, y_max])
            .block(Block::default().style(Style::default().bg(ocean_bg)))
            .paint(|ctx| {
                // A. Adaptif Enlem/Boylam Izgarası
                let step = if x_half > 60.0 {
                    30.0
                } else if x_half > 20.0 {
                    10.0
                } else if x_half > 6.0 {
                    2.0
                } else if x_half > 1.5 {
                    0.5
                } else if x_half > 0.4 {
                    0.1
                } else {
                    0.02
                };

                let mut curr_lon = (x_min / step).floor() * step;
                let end_lon = (x_max / step).ceil() * step;
                while curr_lon <= end_lon {
                    ctx.draw(&CanvasLine {
                        x1: curr_lon,
                        y1: y_min,
                        x2: curr_lon,
                        y2: y_max,
                        color: grid_col,
                    });
                    curr_lon += step;
                }

                let mut curr_lat = (y_min / step).floor() * step;
                let end_lat = (y_max / step).ceil() * step;
                while curr_lat <= end_lat {
                    ctx.draw(&CanvasLine {
                        x1: x_min,
                        y1: curr_lat,
                        x2: x_max,
                        y2: curr_lat,
                        color: grid_col,
                    });
                    curr_lat += step;
                }

                // B. Uluslararası Ülke Sınırları (Natural Earth 1:50m)
                draw_culled_vectors(ctx, NE_50M_BORDERS, x_min, x_max, y_min, y_max, min_seg_deg, border_col);
                // C. Küresel Göller ve İç Denizler
                draw_culled_vectors(ctx, NE_50M_LAKES, x_min, x_max, y_min, y_max, min_seg_deg, lake_col);
                // C2. K-1 Küresel Denizaltı Fiber Kabloları (Opsiyonel Bit 8)
                if cables_on {
                    let cable_col = Color::Rgb(58, 128, 126);
                    for cable in &state.subsea_cables {
                        for seg in &cable.lines {
                            for pair in seg.windows(2) {
                                let (x1, y1) = pair[0];
                                let (x2, y2) = pair[1];
                                if (x1 - x2).abs() > 180.0
                                    || x1.max(x2) < x_min
                                    || x1.min(x2) > x_max
                                    || y1.max(y2) < y_min
                                    || y1.min(y2) > y_max
                                {
                                    continue;
                                }
                                ctx.draw(&CanvasLine { x1, y1, x2, y2, color: cable_col });
                            }
                        }
                    }
                }
                // D. Küresel Kıyı Şeritleri ve Adalar
                draw_culled_vectors(ctx, NE_50M_COASTLINES, x_min, x_max, y_min, y_max, min_seg_deg, coast_col);
                // E. Bölgesel Ultra-Yüksek Çözünürlüklü Kıyılar (1:10m)
                if zoom >= 1.2 {
                    draw_culled_vectors(ctx, NE_10M_REGIONAL_COASTS, x_min, x_max, y_min, y_max, min_seg_deg, coast_col);
                }
                // F. İstanbul & Çanakkale Boğazları Mikro-Vektörleri
                if zoom >= 1.8 {
                    let fine_col = Color::Rgb(116, 174, 166);
                    draw_polyline_f64(ctx, BOGAZ_AVRUPA_VE_HALIC, fine_col);
                    draw_polyline_f64(ctx, BOGAZ_ANADOLU_VE_IZMIT, fine_col);
                    draw_polyline_f64(ctx, CANAKKALE_AVRUPA, fine_col);
                    draw_polyline_f64(ctx, CANAKKALE_ANADOLU, fine_col);
                    draw_polyline_f64(ctx, ADALAR_BUYUKADA, fine_col);
                    draw_polyline_f64(ctx, ADALAR_HEYBELI, fine_col);
                }
                // G. Taktik Menzil Halkaları
                let ring_step_km = if zoom >= 20.0 {
                    5.0
                } else if zoom >= 8.0 {
                    25.0
                } else if zoom >= 3.0 {
                    100.0
                } else if zoom >= 1.2 {
                    250.0
                } else {
                    1000.0
                };
                for r_mult in 1..=3 {
                    let deg_radius = (ring_step_km * (r_mult as f64)) / 111.0;
                    if deg_radius < x_half.max(y_half) * 1.4 {
                        ctx.draw(&Circle {
                            x: st_lon,
                            y: st_lat,
                            radius: deg_radius,
                            color: Color::Rgb(38, 52, 68),
                        });
                    }
                }
            });

        canvas.render(local_rect, &mut base_buf);

        let w_f = area.width.max(1) as f64;
        let h_f = area.height.max(1) as f64;
        for row in 0..area.height {
            let lat = y_max - ((row as f64 + 0.5) / h_f) * (y_max - y_min);
            for col in 0..area.width {
                let lon = x_min + ((col as f64 + 0.5) / w_f) * (x_max - x_min);
                if is_land_bitmap(lon, lat) {
                    let cell = &mut base_buf[(col, row)];
                    let s = cell.style().bg(land_bg);
                    cell.set_style(s);
                }
            }
        }

        let dst = frame.buffer_mut();
        for row in 0..area.height {
            for col in 0..area.width {
                dst[(area.x + col, area.y + row)] = base_buf[(col, row)].clone();
            }
        }

        if let Ok(mut guard) = map_base_cache().lock() {
            if guard.len() >= 4 {
                guard.remove(0);
            }
            guard.push((cache_key, base_buf));
        }
    }

    // 3. Katman: Kıyı Noktalarını Silmeyen Saf ASCII Hedef ve Şehir Katmanı
    let to_screen = |lon: f64, lat: f64| -> Option<(u16, u16)> {
        if lon < x_min || lon > x_max || lat < y_min || lat > y_max {
            return None;
        }
        let nx = (lon - x_min) / (x_max - x_min).max(1e-9);
        let ny = (y_max - lat) / (y_max - y_min).max(1e-9);
        let sx = area.x + ((nx * (area.width as f64)) as u16).min(area.width.saturating_sub(1));
        let sy = area.y + ((ny * (area.height as f64)) as u16).min(area.height.saturating_sub(1));
        if sy >= area.y + area.height.saturating_sub(1) {
            return None;
        }
        Some((sx, sy))
    };

    for (name, c_lon, c_lat, min_z) in TACTICAL_CITIES.iter() {
        if zoom >= *min_z {
            if let Some((sx, sy)) = to_screen(*c_lon, *c_lat) {
                put_overlay_str(
                    frame.buffer_mut(),
                    area,
                    sx,
                    sy,
                    ".",
                    Color::Rgb(225, 190, 85),
                    None,
                    true,
                );
                if zoom >= 1.5 {
                    put_overlay_str(
                        frame.buffer_mut(),
                        area,
                        sx.saturating_add(1),
                        sy,
                        name,
                        Color::Rgb(165, 180, 195),
                        None,
                        false,
                    );
                }
            }
        }
    }
    if let Some((sx, sy)) = to_screen(st_lon, st_lat) {
        put_overlay_str(
            frame.buffer_mut(),
            area,
            sx,
            sy,
            "X",
            TELETEXT_YELLOW,
            None,
            true,
        );
    }

    let dvr_snap = state.dvr.active_snapshot().cloned();

    // Canlı Depremler [Katman 5] — sıfır kopyalama
    if state.geoint_layers & 16 != 0 {
        let q_sym = resolve_layer_glyph(icon_pack, MapIconKind::Earthquake);
        let mut q_hits: Vec<(u16, u16, u16, usize)> = Vec::new();
        let buf = frame.buffer_mut();
        for (idx, quake) in state.earthquakes.iter().enumerate() {
            if let Some((sx, sy)) = to_screen(quake.lon, quake.lat) {
                let col = if quake.mag >= 5.5 {
                    TELETEXT_RED
                } else {
                    TELETEXT_YELLOW
                };
                let w_hit: u16 = if zoom >= 2.0 {
                    let label = format!("{}M{:.1}", q_sym, quake.mag);
                    put_overlay_str(buf, area, sx, sy, &label, col, None, true);
                    (label.chars().count() as u16).max(1)
                } else {
                    put_overlay_str(buf, area, sx, sy, &q_sym, col, None, true);
                    (q_sym.chars().count() as u16).max(1)
                };
                q_hits.push((sx, sy, w_hit, idx));
            }
        }
        for (sx, sy, w_hit, idx) in q_hits {
            state.hit_tester.register(
                Rect {
                    x: sx,
                    y: sy,
                    width: w_hit.min(area.x.saturating_add(area.width).saturating_sub(sx)),
                    height: 1,
                },
                HitTarget::MapTarget(50, idx),
            );
        }
    }

    // NASA FIRMS Termal Noktalar [Katman 4] — sıfır kopyalama
    if state.geoint_layers & 8 != 0 {
        let f_sym = resolve_layer_glyph(icon_pack, MapIconKind::Fire);
        let mut f_hits: Vec<(u16, u16, usize)> = Vec::new();
        let buf = frame.buffer_mut();
        for (idx, fire) in state.firms_fires.iter().enumerate() {
            if let Some((sx, sy)) = to_screen(fire.lon, fire.lat) {
                put_overlay_str(
                    buf,
                    area,
                    sx,
                    sy,
                    &f_sym,
                    Color::Rgb(206, 122, 74),
                    None,
                    true,
                );
                f_hits.push((sx, sy, idx));
            }
        }
        for (sx, sy, idx) in f_hits {
            state.hit_tester.register(
                Rect { x: sx, y: sy, width: 1, height: 1 },
                HitTarget::MapTarget(51, idx),
            );
        }
    }

    // GDELT / ACLED Silahli Catisma Olaylari [Termal/Afet Katmanlariyla birlikte] — sıfır kopyalama
    if (state.geoint_layers & 8 != 0) || (state.geoint_layers & 16 != 0) {
        let c_sym = resolve_layer_glyph(icon_pack, MapIconKind::Conflict);
        let mut c_hits: Vec<(u16, u16, usize)> = Vec::new();
        let buf = frame.buffer_mut();
        for (idx, ev) in state.acled_events.iter().enumerate() {
            if let Some((sx, sy)) = to_screen(ev.lon, ev.lat) {
                let col = if ev.fatalities > 0 {
                    TELETEXT_RED
                } else {
                    Color::Rgb(235, 130, 52)
                };
                put_overlay_str(buf, area, sx, sy, &c_sym, col, None, true);
                c_hits.push((sx, sy, idx));
            }
        }
        for (sx, sy, idx) in c_hits {
            state.hit_tester.register(
                Rect { x: sx, y: sy, width: 1, height: 1 },
                HitTarget::MapTarget(52, idx),
            );
        }
    }

    // Safecast Radyasyon [Katman 7] — sıfır kopyalama
    if state.geoint_layers & 64 != 0 {
        let r_sym = resolve_layer_glyph(icon_pack, MapIconKind::Radiation);
        let mut r_hits: Vec<(u16, u16, usize)> = Vec::new();
        let buf = frame.buffer_mut();
        for (idx, rad) in state.radiation_measurements.iter().enumerate() {
            if let Some((sx, sy)) = to_screen(rad.lon, rad.lat) {
                put_overlay_str(buf, area, sx, sy, &r_sym, TELETEXT_GREEN, None, true);
                r_hits.push((sx, sy, idx));
            }
        }
        for (sx, sy, idx) in r_hits {
            state.hit_tester.register(
                Rect { x: sx, y: sy, width: 1, height: 1 },
                HitTarget::MapTarget(53, idx),
            );
        }
    }

    // Gunes Gece/Gunduz Terminatori [Bit 12 = 4096] (DVR replay zamanina senkron)
    if state.geoint_layers & (1 << 12) != 0 {
        let solar_ts = dvr_snap
            .as_ref()
            .map(|s| s.timestamp)
            .unwrap_or_else(chrono::Utc::now);
        let (curve, _) = argus_core::geo::solar_terminator_curve(solar_ts, 96);
        let buf = frame.buffer_mut();
        for &(tlon, tlat) in &curve {
            if let Some((sx, sy)) = to_screen(tlon, tlat) {
                if matches!(buf[(sx, sy)].symbol(), " " | "▀") {
                    put_overlay_str(buf, area, sx, sy, "~", Color::Rgb(165, 130, 62), None, false);
                }
            }
        }
    }

    // W-1 Cephe Hatlari + W-2 Stratejik Askeri Usler + S-4 Roket Rampalari [Bit 13 = 8192]
    if state.geoint_layers & (1 << 13) != 0 {
        let buf = frame.buffer_mut();
        for fz in &state.frontline_zones {
            if fz.polygon.len() < 2 {
                continue;
            }
            let (col, sym) = match fz.faction.as_str() {
                "OCCUPIED" => (TELETEXT_RED, "="),
                "CONTESTED" => (TELETEXT_YELLOW, "~"),
                "LIBERATED" => (TELETEXT_GREEN, "-"),
                _ => (TELETEXT_MAGENTA, ":"),
            };
            let mut sum_lon = 0.0;
            let mut sum_lat = 0.0;
            let mut cnt = 0usize;
            for pair in fz.polygon.windows(2) {
                let (lon1, lat1) = pair[0];
                let (lon2, lat2) = pair[1];
                sum_lon += lon1;
                sum_lat += lat1;
                cnt += 1;
                if (lon1 - lon2).abs() > 180.0
                    || lon1.max(lon2) < x_min
                    || lon1.min(lon2) > x_max
                    || lat1.max(lat2) < y_min
                    || lat1.min(lat2) > y_max
                {
                    continue;
                }
                let steps = 10;
                for s in 0..=steps {
                    let f = (s as f64) / (steps as f64);
                    let plon = lon1 + (lon2 - lon1) * f;
                    let plat = lat1 + (lat2 - lat1) * f;
                    if let Some((sx, sy)) = to_screen(plon, plat) {
                        if buf[(sx, sy)].symbol() == " " || s == 0 {
                            put_overlay_str(buf, area, sx, sy, sym, col, None, true);
                        }
                    }
                }
            }
            if zoom >= 2.2 && cnt > 0 && !fz.name.is_empty() {
                let clon = sum_lon / (cnt as f64);
                let clat = sum_lat / (cnt as f64);
                if let Some((cx, cy)) = to_screen(clon, clat) {
                    let short: String = fz.name.chars().take(12).collect();
                    let tag = format!("[{}]", short);
                    put_overlay_str(buf, area, cx, cy, &tag, col, Some(BG_PRIMARY), true);
                }
            }
        }
        let b_air = resolve_layer_glyph(icon_pack, MapIconKind::MilBaseAir);
        let b_nav = resolve_layer_glyph(icon_pack, MapIconKind::MilBaseNaval);
        let b_msl = resolve_layer_glyph(icon_pack, MapIconKind::MilBaseMissile);
        let r_pad = resolve_layer_glyph(icon_pack, MapIconKind::RocketPad);
        for base in &state.military_bases {
            if let Some((sx, sy)) = to_screen(base.lon, base.lat) {
                let (sym, col) = match base.kind.as_str() {
                    "NAVAL" => (&b_nav, Color::Rgb(95, 168, 224)),
                    "MISSILE/RADAR" => (&b_msl, TELETEXT_MAGENTA),
                    _ => (&b_air, TELETEXT_YELLOW),
                };
                if zoom >= 2.2 {
                    let lbl = format!("{}{}", sym, base.code);
                    put_overlay_str(buf, area, sx, sy, &lbl, col, None, true);
                } else {
                    put_overlay_str(buf, area, sx, sy, sym, col, None, true);
                }
            }
        }
        for launch in &state.rocket_launches {
            if launch.lat.abs() > 0.01 || launch.lon.abs() > 0.01 {
                if let Some((sx, sy)) = to_screen(launch.lon, launch.lat) {
                    put_overlay_str(buf, area, sx, sy, &r_pad, Color::Rgb(240, 140, 56), None, true);
                }
            }
        }
    }

    // S-1 NGA MSI NAVAREA/ASAM + S-2 SondeHub Balonlar + S-3 APRS/OGN [Bit 14 = 16384]
    if state.geoint_layers & (1 << 14) != 0 {
        let buf = frame.buffer_mut();
        let mw_sym = resolve_layer_glyph(icon_pack, MapIconKind::MaritimeWarn);
        let bln_sym = resolve_layer_glyph(icon_pack, MapIconKind::Balloon);
        let aprs_sym = resolve_layer_glyph(icon_pack, MapIconKind::AprsTrack);
        let ogn_sym = resolve_layer_glyph(icon_pack, MapIconKind::OgnGlider);
        for mw in &state.maritime_warnings {
            let col = if mw.kind == "ASAM" {
                TELETEXT_RED
            } else {
                Color::Rgb(236, 152, 64)
            };
            if mw.polygon.len() >= 2 {
                for pair in mw.polygon.windows(2) {
                    let (lon1, lat1) = pair[0];
                    let (lon2, lat2) = pair[1];
                    if (lon1 - lon2).abs() > 180.0
                        || lon1.max(lon2) < x_min
                        || lon1.min(lon2) > x_max
                        || lat1.max(lat2) < y_min
                        || lat1.min(lat2) > y_max
                    {
                        continue;
                    }
                    let steps = 8;
                    for s in 0..=steps {
                        let f = (s as f64) / (steps as f64);
                        let plon = lon1 + (lon2 - lon1) * f;
                        let plat = lat1 + (lat2 - lat1) * f;
                        if let Some((sx, sy)) = to_screen(plon, plat) {
                            if buf[(sx, sy)].symbol() == " " {
                                put_overlay_str(buf, area, sx, sy, ":", col, None, false);
                            }
                        }
                    }
                }
            }
            if let Some((sx, sy)) = to_screen(mw.center_lon, mw.center_lat) {
                put_overlay_str(buf, area, sx, sy, &mw_sym, col, None, true);
            }
        }
        for b in &state.strat_balloons {
            if let Some((sx, sy)) = to_screen(b.lon, b.lat) {
                put_overlay_str(buf, area, sx, sy, &bln_sym, Color::Rgb(120, 228, 224), None, true);
            }
        }
        for ap in state.aprs_tracks.iter() {
            if let Some((sx, sy)) = to_screen(ap.lon, ap.lat) {
                let (sym, col) = if ap.source == "OGN" {
                    (&ogn_sym, Color::Rgb(158, 232, 92))
                } else if ap.kind.contains("SAR") {
                    (&aprs_sym, TELETEXT_RED)
                } else {
                    (&aprs_sym, TELETEXT_GREEN)
                };
                put_overlay_str(buf, area, sx, sy, sym, col, None, true);
            }
        }
    }

    // S-7 GDACS/EONET Afetler & S-10 Aviation METAR [Bit 15 = 32768]
    if state.geoint_layers & (1 << 15) != 0 {
        let buf = frame.buffer_mut();
        let haz_sym = resolve_layer_glyph(icon_pack, MapIconKind::NaturalHazard);
        let metar_sym = resolve_layer_glyph(icon_pack, MapIconKind::Metar);
        for ev in &state.natural_events {
            if let Some((sx, sy)) = to_screen(ev.lon, ev.lat) {
                let col = if ev.alert_level == "RED" {
                    TELETEXT_RED
                } else {
                    Color::Rgb(238, 152, 56)
                };
                put_overlay_str(buf, area, sx, sy, &haz_sym, col, None, true);
            }
        }
        if zoom >= 1.8 {
            for m in &state.metar_reports {
                if let Some((sx, sy)) = to_screen(m.lon, m.lat) {
                    let col = match m.flight_cat.as_str() {
                        "LIFR" => TELETEXT_MAGENTA,
                        "IFR" => TELETEXT_RED,
                        "MVFR" => TELETEXT_CYAN,
                        _ => TELETEXT_GREEN,
                    };
                    if metar_sym.is_empty() {
                        put_overlay_str(buf, area, sx, sy, &m.icao, col, None, false);
                    } else {
                        let lbl = format!("{}{}", metar_sym, m.icao);
                        put_overlay_str(buf, area, sx, sy, &lbl, col, None, false);
                    }
                }
            }
        }
    }

    // Faz 3 [Bit 16]: GNSS Butunluk Izgarasi (adsb.lol NIC/NACp 1x1 deg)
    if state.geoint_layers & (1u32 << 16) != 0 {
        let buf = frame.buffer_mut();
        for cell in &state.gnss_grid {
            if let Some((sx, sy)) = to_screen(cell.lon, cell.lat) {
                let (sym, col) = match cell.severity {
                    3 => (if zoom >= 3.0 { "G3" } else { "▓" }, TELETEXT_RED),
                    2 => (if zoom >= 3.0 { "G2" } else { "▒" }, Color::Rgb(238, 152, 56)),
                    _ => (if zoom >= 3.0 { "G1" } else { "░" }, TELETEXT_YELLOW),
                };
                put_overlay_str(buf, area, sx, sy, sym, col, None, true);
            }
        }
    }

    // Faz 3 [Bit 17]: NOAA NHC Siklonlar & WFIGS Buyuk Yangin Poligonlari
    if state.geoint_layers & (1u32 << 17) != 0 {
        let buf = frame.buffer_mut();
        for cyc in &state.cyclones {
            for &(flon, flat) in &cyc.forecast_track {
                if let Some((fx, fy)) = to_screen(flon, flat) {
                    put_overlay_str(buf, area, fx, fy, "·", TELETEXT_MAGENTA, None, true);
                }
            }
            if let Some((sx, sy)) = to_screen(cyc.lon, cyc.lat) {
                let tag = format!("@{}({})", cyc.name, cyc.category);
                put_overlay_str(buf, area, sx, sy, &tag, TELETEXT_RED, Some(BG_PRIMARY), true);
            }
        }
        for fire in &state.fire_perimeters {
            for pair in fire.polygon.windows(2) {
                let (lon1, lat1) = pair[0];
                let (lon2, lat2) = pair[1];
                if (lon1 - lon2).abs() > 180.0 {
                    continue;
                }
                for s in 0..=8 {
                    let f = (s as f64) / 8.0;
                    if let Some((sx, sy)) = to_screen(lon1 + (lon2 - lon1) * f, lat1 + (lat2 - lat1) * f) {
                        put_overlay_str(buf, area, sx, sy, ":", Color::Rgb(240, 128, 48), None, true);
                    }
                }
            }
            if let Some((cx, cy)) = to_screen(fire.center_lon, fire.center_lat) {
                let tag = if zoom >= 2.2 {
                    format!("^{}", fire.name.chars().take(10).collect::<String>())
                } else {
                    "^".to_string()
                };
                put_overlay_str(buf, area, cx, cy, &tag, Color::Rgb(245, 148, 52), None, true);
            }
        }
    }

    // Faz 3 [Bit 18]: Kuresel Kritik Altyapi (IXP / Veri Merkezi / Baraj / Nukleer)
    if state.geoint_layers & (1u32 << 18) != 0 {
        let buf = frame.buffer_mut();
        for site in &state.infra_sites {
            if let Some((sx, sy)) = to_screen(site.lon, site.lat) {
                let (sym, col) = match site.kind.as_str() {
                    "NUCLEAR" => ("¤", TELETEXT_MAGENTA),
                    "DAM" => ("≈", Color::Rgb(92, 172, 240)),
                    _ => ("◆", TELETEXT_CYAN),
                };
                if zoom >= 2.2 {
                    let lbl = format!("{}{}", sym, site.id);
                    put_overlay_str(buf, area, sx, sy, &lbl, col, None, false);
                } else {
                    put_overlay_str(buf, area, sx, sy, sym, col, None, true);
                }
            }
        }
    }

    // Faz 3 [Bit 20]: Dunya Radyosu Canli Yayin Istasyonlari
    if state.geoint_layers & (1u32 << 20) != 0 && zoom >= 1.4 {
        let mut wr_hits: Vec<(u16, u16, u16, usize)> = Vec::new();
        {
            let buf = frame.buffer_mut();
            for (idx, stn) in state.world_radios.iter().enumerate() {
                if let Some((sx, sy)) = to_screen(stn.lon, stn.lat) {
                    let is_act = state.world_radio_playing && state.active_world_radio_idx == idx;
                    let (lbl, col) = if is_act {
                        (format!("[FM:{}]", stn.country_code), TELETEXT_YELLOW)
                    } else if zoom >= 3.5 {
                        (format!("~{}", stn.country_code), TELETEXT_GREEN)
                    } else {
                        ("~".to_string(), TELETEXT_GREEN)
                    };
                    put_overlay_str(buf, area, sx, sy, &lbl, col, if is_act { Some(BG_PRIMARY) } else { None }, is_act);
                    wr_hits.push((sx, sy, (lbl.chars().count() as u16).max(1), idx));
                }
            }
        }
        for (sx, sy, w_hit, idx) in wr_hits {
            state.hit_tester.register(
                Rect {
                    x: sx,
                    y: sy,
                    width: w_hit.min((area.x + area.width).saturating_sub(sx)),
                    height: 1,
                },
                HitTarget::SelectWorldRadio(idx),
            );
        }
    }

    // 3.5 Katman: Canlı Rota İzleri (Sıfır kopyalama, yalnız zoom >= 1.2 görünümünde) & EW Jamming
    if zoom >= 1.2 {
        let buf = frame.buffer_mut();
        for trail in state.target_trails.values() {
            if trail.len() < 2 {
                continue;
            }
            for &(tlon, tlat) in &trail[..trail.len() - 1] {
                if let Some((sx, sy)) = to_screen(tlon, tlat) {
                    if buf[(sx, sy)].symbol() == " " {
                        put_overlay_str(buf, area, sx, sy, ".", Color::Rgb(45, 115, 165), None, false);
                    }
                }
            }
        }
    }
    if state.geoint_layers & (1 << 5) != 0 {
        for &(jlat, jlon, _, _) in &state.gps_jamming_zones {
            if let Some((sx, sy)) = to_screen(jlon, jlat) {
                put_overlay_str(
                    frame.buffer_mut(),
                    area,
                    sx,
                    sy,
                    "[JAM]",
                    Color::Rgb(184, 96, 136),
                    None,
                    true,
                );
            }
        }
    }

    if let Some(ref snap) = dvr_snap {
        // DVR Replay Modu: normal canli air_targets/sea_targets yerine gecmis snapshot izlerini ciz
        let buf = frame.buffer_mut();
        for pt in &snap.tracks {
            let show = match pt.domain {
                Domain::Air => (state.geoint_layers & 1) != 0,
                Domain::Sea => (state.geoint_layers & 2) != 0,
                _ => true,
            };
            if !show {
                continue;
            }
            if let Some((sx, sy)) = to_screen(pt.lon as f64, pt.lat as f64) {
                let is_selected = state.selected_target_id.as_deref() == Some(pt.id.as_str());
                match pt.domain {
                    Domain::Sea => {
                        let is_warship = pt.is_military || pt.callsign.starts_with("TCG");
                        let sea_cls = if is_warship {
                            SeaClass::Warship
                        } else {
                            SeaClass::Merchant
                        };
                        let glyph = resolve_sea_glyph(icon_pack, sea_cls, Some(pt.hdg_deg as f64));
                        let col = if is_selected {
                            TELETEXT_YELLOW
                        } else if is_warship {
                            TELETEXT_RED
                        } else {
                            TELETEXT_GREEN
                        };
                        let text = if is_selected {
                            format!("[{} {}]", glyph, pt.callsign)
                        } else if zoom >= 2.5 || is_warship {
                            format!("{}{}", glyph, pt.callsign)
                        } else {
                            glyph.into_owned()
                        };
                        put_overlay_str(buf, area, sx, sy, &text, col, None, true);
                    }
                    _ => {
                        let col = if is_selected {
                            TELETEXT_YELLOW
                        } else if pt.is_military {
                            Color::Rgb(210, 132, 82)
                        } else {
                            TELETEXT_CYAN
                        };
                        let air_cls = if pt.is_military {
                            AirClass::Fighter
                        } else {
                            AirClass::NarrowBody
                        };
                        let glyph = resolve_air_glyph(icon_pack, air_cls, Some(pt.hdg_deg as f64));
                        let text = if is_selected {
                            if icon_pack != MapIconPack::Classic {
                                format!("[{} {}]", glyph, pt.callsign)
                            } else {
                                format!("[+ {}]", pt.callsign)
                            }
                        } else if icon_pack != MapIconPack::Classic {
                            if (pt.is_military && zoom >= 2.5) || zoom >= 3.2 {
                                format!("{}{}", glyph, pt.callsign)
                            } else {
                                glyph.into_owned()
                            }
                        } else if pt.is_military || zoom >= 2.5 {
                            format!("+{}", pt.callsign)
                        } else {
                            "+".to_string()
                        };
                        put_overlay_str(buf, area, sx, sy, &text, col, None, true);
                    }
                }
            }
        }
    } else {
        let now_utc = chrono::Utc::now();
        // Deniz Araçları [Katman 2] — Önbellekli & sıfır kopyalamalı + Smooth Dead Reckoning
        if state.geoint_layers & 2 != 0 {
            state.ensure_sea_indices();
            let mut reg_hits: Vec<(u16, u16, u16, usize)> = Vec::with_capacity(256);
            let buf = frame.buffer_mut();
            for (sorted_pos, &buf_idx) in state.cached_sea_indices.iter().enumerate() {
                let Some(track) = state.sea_targets.get(buf_idx) else {
                    continue;
                };
                let (dr_lat, dr_lon) = track.extrapolated_pos(now_utc);
                if let Some((sx, sy)) = to_screen(dr_lon, dr_lat) {
                    let is_selected = state.selected_target_id.as_deref() == Some(track.id.as_str());
                    let sea_cls = classify_sea_class(track);
                    let is_warship = sea_cls == SeaClass::Warship;
                    let glyph = resolve_sea_glyph(icon_pack, sea_cls, track.heading_deg);
                    let col = if is_selected {
                        TELETEXT_YELLOW
                    } else if is_warship {
                        TELETEXT_RED
                    } else {
                        TELETEXT_GREEN
                    };
                    let w_hit: u16 = if is_selected {
                        let text = format!("[{} {}]", glyph, track.callsign);
                        put_overlay_str(buf, area, sx, sy, &text, col, None, true);
                        (text.chars().count() as u16).max(1)
                    } else if zoom >= 2.5 || is_warship {
                        let text = format!("{}{}", glyph, track.callsign);
                        put_overlay_str(buf, area, sx, sy, &text, col, None, true);
                        (text.chars().count() as u16).max(1)
                    } else {
                        put_overlay_str(buf, area, sx, sy, &glyph, col, None, true);
                        (glyph.chars().count() as u16).max(1)
                    };
                    reg_hits.push((sx, sy, w_hit, sorted_pos));
                }
            }
            for (sx, sy, w_hit, sorted_pos) in reg_hits {
                state.hit_tester.register(
                    Rect {
                        x: sx,
                        y: sy,
                        width: w_hit.min((area.x + area.width).saturating_sub(sx)),
                        height: 1,
                    },
                    HitTarget::MapTarget(21, sorted_pos),
                );
            }
        }

        // Hava Araçları [Katman 1] — Tek tarama + önbellekli indeks + hücre bazlı tekilleştirilmiş hit-test
        if state.geoint_layers & 1 != 0 {
            state.ensure_air_indices();
            let gw = area.width as usize;
            let gh = area.height as usize;
            let mut cell_hit: Vec<Option<HitTarget>> = vec![None; gw * gh];
            let mut vis_civ: Vec<(usize, usize, u16, u16)> = Vec::with_capacity(2048);
            let mut vis_mil: Vec<(usize, usize, u16, u16)> = Vec::with_capacity(256);
            let mut vis_sel: Option<(usize, usize, u16, u16)> = None;

            for (sorted_pos, &buf_idx) in state.cached_air_indices.iter().enumerate() {
                let Some(track) = state.air_targets.get(buf_idx) else {
                    continue;
                };
                let (dr_lat, dr_lon) = track.extrapolated_pos(now_utc);
                if let Some((sx, sy)) = to_screen(dr_lon, dr_lat) {
                    if state.selected_target_id.as_deref() == Some(track.id.as_str()) {
                        vis_sel = Some((sorted_pos, buf_idx, sx, sy));
                    } else if track.is_military {
                        vis_mil.push((sorted_pos, buf_idx, sx, sy));
                    } else {
                        vis_civ.push((sorted_pos, buf_idx, sx, sy));
                    }
                }
            }

            let buf = frame.buffer_mut();
            let mut mark_cell = |sx: u16, sy: u16, w: u16, sorted_pos: usize| {
                let rx = (sx - area.x) as usize;
                let ry = (sy - area.y) as usize;
                let max_w = (w as usize).min(gw.saturating_sub(rx));
                for dx in 0..max_w {
                    cell_hit[ry * gw + rx + dx] = Some(HitTarget::MapTarget(20, sorted_pos));
                }
            };

            let use_pack = icon_pack != MapIconPack::Classic;
            for (sorted_pos, buf_idx, sx, sy) in vis_civ {
                let Some(track) = state.air_targets.get(buf_idx) else {
                    continue;
                };
                let w = if use_pack {
                    let (glyph, gcol) = resolve_air_icon(icon_pack, track);
                    if zoom >= 3.2 {
                        let text = format!("{}{}", glyph, track.callsign);
                        put_overlay_str(buf, area, sx, sy, &text, gcol, None, true);
                        (text.chars().count() as u16).max(1)
                    } else {
                        put_overlay_str(buf, area, sx, sy, &glyph, gcol, None, true);
                        (glyph.chars().count() as u16).max(1)
                    }
                } else if zoom >= 2.5 {
                    let text = format!("+{}", track.callsign);
                    put_overlay_str(buf, area, sx, sy, &text, TELETEXT_CYAN, None, true);
                    (text.chars().count() as u16).max(1)
                } else {
                    put_overlay_str(buf, area, sx, sy, "+", TELETEXT_CYAN, None, true);
                    1
                };
                mark_cell(sx, sy, w, sorted_pos);
            }

            let mil_col = Color::Rgb(210, 132, 82);
            for (sorted_pos, buf_idx, sx, sy) in vis_mil {
                let Some(track) = state.air_targets.get(buf_idx) else {
                    continue;
                };
                let w = if use_pack {
                    let (glyph, gcol) = resolve_air_icon(icon_pack, track);
                    if zoom >= 2.5 {
                        let text = format!("{}{}", glyph, track.callsign);
                        put_overlay_str(buf, area, sx, sy, &text, gcol, None, true);
                        (text.chars().count() as u16).max(1)
                    } else {
                        put_overlay_str(buf, area, sx, sy, &glyph, gcol, None, true);
                        (glyph.chars().count() as u16).max(1)
                    }
                } else {
                    let text = format!("+{}", track.callsign);
                    put_overlay_str(buf, area, sx, sy, &text, mil_col, None, true);
                    (text.chars().count() as u16).max(1)
                };
                mark_cell(sx, sy, w, sorted_pos);
            }

            if let Some((sorted_pos, buf_idx, sx, sy)) = vis_sel {
                if let Some(track) = state.air_targets.get(buf_idx) {
                    let text = if use_pack {
                        let (glyph, _) = resolve_air_icon(icon_pack, track);
                        format!("[{} {}]", glyph, track.callsign)
                    } else {
                        format!("[+ {}]", track.callsign)
                    };
                    put_overlay_str(buf, area, sx, sy, &text, TELETEXT_YELLOW, None, true);
                    let w = (text.chars().count() as u16).max(1);
                    mark_cell(sx, sy, w, sorted_pos);
                }
            }

            for ry in 0..gh {
                let mut rx = 0usize;
                while rx < gw {
                    if let Some(target) = cell_hit[ry * gw + rx] {
                        let mut rx2 = rx + 1;
                        while rx2 < gw && cell_hit[ry * gw + rx2] == Some(target) {
                            rx2 += 1;
                        }
                        state.hit_tester.register(
                            Rect {
                                x: area.x + rx as u16,
                                y: area.y + ry as u16,
                                width: (rx2 - rx) as u16,
                                height: 1,
                            },
                            target,
                        );
                        rx = rx2;
                    } else {
                        rx += 1;
                    }
                }
            }
        }
    }

    // Uydular (*) ve 90 Dakikalik Yörünge İzi (Ground Track) [Katman 3]
    if state.geoint_layers & 4 != 0 {
        let sel_sat_idx = if state.selected_domain == 3 {
            Some(state.selected_row)
        } else {
            None
        };
        if let Some(sidx) = sel_sat_idx {
            if let Some(sat) = state.satellites.get(sidx) {
                let buf = frame.buffer_mut();
                for &(glon, glat) in &sat.ground_track {
                    if let Some((gx, gy)) = to_screen(glon, glat) {
                        if buf[(gx, gy)].symbol() == " " {
                            put_overlay_str(buf, area, gx, gy, ".", TELETEXT_MAGENTA, None, true);
                        }
                    }
                }
            }
        }
        let sat_sym = resolve_layer_glyph(icon_pack, MapIconKind::Satellite);
        for (idx, sat) in state.satellites.iter().enumerate() {
            if let Some((sx, sy)) = to_screen(sat.lon, sat.lat) {
                let is_sel = sel_sat_idx == Some(idx);
                let text = format!("{}{}", sat_sym, sat.name);
                put_overlay_str(
                    frame.buffer_mut(),
                    area,
                    sx,
                    sy,
                    &text,
                    if is_sel { TELETEXT_YELLOW } else { TELETEXT_MAGENTA },
                    None,
                    true,
                );
                let w_hit = (text.chars().count() as u16).max(1);
                state.hit_tester.register(
                    Rect {
                        x: sx,
                        y: sy,
                        width: w_hit.min((area.x + area.width).saturating_sub(sx)),
                        height: 1,
                    },
                    HitTarget::MapTarget(3, idx),
                );
            }
        }
    }

    // A-3: OpenWeatherMap Anlık Meteoroloji İstasyonları (Opsiyonel Bit 9)
    if state.geoint_layers & 512 != 0 {
        for wp in state.weather_points.iter().chain(state.station_weather.iter()) {
            if let Some((sx, sy)) = to_screen(wp.lon, wp.lat) {
                let lbl = format!("{:.0}C/{:.0}kt", wp.temp_c, wp.wind_kts);
                put_overlay_str(frame.buffer_mut(), area, sx, sy, &lbl, TELETEXT_CYAN, Some(BG_SURFACE), false);
            }
        }
    }

    // N-4: Canlı NOTAM / SIGMET / Çatışma Hava Sahası / GPS-JAM Çokgenleri (Opsiyonel Bit 11)
    if state.geoint_layers & (1 << 11) != 0 {
        for (w_idx, aw) in state.airspace_warnings.iter().enumerate() {
            let col = match aw.kind.as_str() {
                "NOTAM-CONFLICT" => TELETEXT_RED,
                "GPS-JAM" => TELETEXT_MAGENTA,
                _ => TELETEXT_YELLOW,
            };
            for pair in aw.polygon.windows(2) {
                let (lon1, lat1) = pair[0];
                let (lon2, lat2) = pair[1];
                if (lon1 - lon2).abs() > 180.0 {
                    continue;
                }
                let steps = 16;
                for s in 0..=steps {
                    let f = (s as f64) / (steps as f64);
                    let plon = lon1 + (lon2 - lon1) * f;
                    let plat = lat1 + (lat2 - lat1) * f;
                    if let Some((sx, sy)) = to_screen(plon, plat) {
                        let buf = frame.buffer_mut();
                        let sym = if s == 0 { "+" } else { ":" };
                        if buf[(sx, sy)].symbol() == " " || s == 0 {
                            put_overlay_str(buf, area, sx, sy, sym, col, None, true);
                        }
                    }
                }
            }
            if let Some((cx, cy)) = to_screen(aw.center_lon, aw.center_lat) {
                let tag = match aw.kind.as_str() {
                    "NOTAM-CONFLICT" => "[!NTM]",
                    "GPS-JAM" => "[!JAM]",
                    _ => "[!SIG]",
                };
                put_overlay_str(frame.buffer_mut(), area, cx, cy, tag, col, Some(BG_PRIMARY), true);
                state.hit_tester.register(
                    Rect {
                        x: cx,
                        y: cy,
                        width: (tag.chars().count() as u16).min((area.x + area.width).saturating_sub(cx)),
                        height: 1,
                    },
                    HitTarget::MapTarget(54, w_idx),
                );
            }
        }
    }

    // K-4: Çoklu-Sensör Füzyon Kriz Kümeleri (Bit 10)
    if state.geoint_layers & 1024 != 0 {
        for (f_idx, fc) in state.fusion_clusters.iter().enumerate() {
            if let Some((sx, sy)) = to_screen(fc.lon, fc.lat) {
                let lbl = format!("[FUZ:{}]", fc.score);
                put_overlay_str(frame.buffer_mut(), area, sx, sy, &lbl, TELETEXT_RED, Some(BG_PRIMARY), true);
                state.hit_tester.register(
                    Rect {
                        x: sx,
                        y: sy,
                        width: (lbl.chars().count() as u16).min((area.x + area.width).saturating_sub(sx)),
                        height: 1,
                    },
                    HitTarget::MapTarget(55, f_idx),
                );
            }
        }
    }

    // A-2: Seçili Uçağın Planlı Kalkış -> Uçak -> Varış Büyük Daire Rota Yayı
    if let Some(sel_id) = &state.selected_target_id {
        if let Some(track) = state.air_targets.iter().find(|t| &t.id == sel_id) {
            let cs_key = track.callsign.trim().to_uppercase();
            if let Some(sched) = state.flight_schedule_cache.get(&cs_key) {
                let draw_arc = |frame: &mut Frame, lon1: f64, lat1: f64, lon2: f64, lat2: f64, col: Color| {
                    let steps = 28;
                    for s in 1..steps {
                        let f = (s as f64) / (steps as f64);
                        let p_lon = lon1 + (lon2 - lon1) * f;
                        let p_lat = lat1 + (lat2 - lat1) * f;
                        if let Some((sx, sy)) = to_screen(p_lon, p_lat) {
                            let buf = frame.buffer_mut();
                            if buf[(sx, sy)].symbol() == " " {
                                put_overlay_str(buf, area, sx, sy, ".", col, None, true);
                            }
                        }
                    }
                };
                if let (Some(olat), Some(olon)) = (sched.origin_lat, sched.origin_lon) {
                    if (olon - track.geo.lon).abs() < 180.0 {
                        draw_arc(frame, olon, olat, track.geo.lon, track.geo.lat, TELETEXT_GREEN);
                    }
                    if let Some((ox, oy)) = to_screen(olon, olat) {
                        let tag = format!("[{}]", sched.origin_code.as_deref().unwrap_or("ORIG"));
                        put_overlay_str(frame.buffer_mut(), area, ox, oy, &tag, TELETEXT_GREEN, Some(BG_PRIMARY), true);
                    }
                }
                if let (Some(dlat), Some(dlon)) = (sched.dest_lat, sched.dest_lon) {
                    if (track.geo.lon - dlon).abs() < 180.0 {
                        draw_arc(frame, track.geo.lon, track.geo.lat, dlon, dlat, TELETEXT_YELLOW);
                    }
                    if let Some((dx, dy)) = to_screen(dlon, dlat) {
                        let tag = format!("[{}]", sched.dest_code.as_deref().unwrap_or("DEST"));
                        put_overlay_str(frame.buffer_mut(), area, dx, dy, &tag, TELETEXT_YELLOW, Some(BG_PRIMARY), true);
                    }
                }
            }
        }
    }

    // KiwiSDR HF Radyo Alıcıları [Katman 8 / Bit 7 — Opsiyonel]
    if state.geoint_layers & 128 != 0 {
        let sdr_sym = resolve_layer_glyph(icon_pack, MapIconKind::SdrNode);
        for (idx, node) in state.sdr_nodes.iter().enumerate() {
            if let (Some(nlat), Some(nlon)) = (node.lat, node.lon) {
                if let Some((sx, sy)) = to_screen(nlon, nlat) {
                    let is_active = state.active_sdr_idx == idx;
                    let (label, col) = if is_active {
                        (format!("[{}]", sdr_sym), TELETEXT_YELLOW)
                    } else {
                        (sdr_sym.to_string(), TELETEXT_GREEN)
                    };
                    put_overlay_str(frame.buffer_mut(), area, sx, sy, &label, col, None, true);
                    let w_hit = (label.chars().count() as u16).max(1);
                    state.hit_tester.register(
                        Rect {
                            x: sx,
                            y: sy,
                            width: w_hit.min((area.x + area.width).saturating_sub(sx)),
                            height: 1,
                        },
                        HitTarget::MapSdrNode(idx),
                    );
                }
            }
        }
    }

    // Stratejik Bogaz Kapilari (Deniz katmani acik ve zoom >= 1.5)
    if (state.geoint_layers & 2) != 0 && zoom >= 1.5 {
        for (g_idx, gate) in state.strait_gates.iter().enumerate() {
            if let Some((gx, gy)) = to_screen(gate.center_lon, gate.center_lat) {
                let tag = format!("║[{}]", gate.id);
                put_overlay_str(
                    frame.buffer_mut(),
                    area,
                    gx,
                    gy,
                    &tag,
                    TELETEXT_YELLOW,
                    Some(BG_PRIMARY),
                    true,
                );
                let tw = tag.chars().count() as u16;
                state.hit_tester.register(
                    Rect {
                        x: gx,
                        y: gy,
                        width: tw.min((area.x + area.width).saturating_sub(gx)),
                        height: 1,
                    },
                    HitTarget::StraitGate(g_idx),
                );
            }
        }
    }

    // AIS Dark-Ship (Dead Reckoning) hedefleri [Katman 2 - Deniz]
    if (state.geoint_layers & 2) != 0 {
        for ds in &state.dark_ships {
            if (ds.last_lon - ds.dr_lon).abs() < 180.0 {
                let steps = 8;
                for s in 1..steps {
                    let f = (s as f64) / (steps as f64);
                    let plon = ds.last_lon + (ds.dr_lon - ds.last_lon) * f;
                    let plat = ds.last_lat + (ds.dr_lat - ds.last_lat) * f;
                    if let Some((sx, sy)) = to_screen(plon, plat) {
                        let buf = frame.buffer_mut();
                        if buf[(sx, sy)].symbol() == " " {
                            put_overlay_str(buf, area, sx, sy, ".", TELETEXT_RED, None, true);
                        }
                    }
                }
            }
            if let Some((sx, sy)) = to_screen(ds.dr_lon, ds.dr_lat) {
                let dark_sym = resolve_layer_glyph(icon_pack, MapIconKind::DarkShip);
                let tag = format!("[{}DARK]", dark_sym);
                put_overlay_str(
                    frame.buffer_mut(),
                    area,
                    sx,
                    sy,
                    &tag,
                    TELETEXT_RED,
                    Some(BG_PRIMARY),
                    true,
                );
            }
        }
    }

    // Tanker-Avci Havada Yakit Ikmali (AAR) ciftleri [Katman 1 - Hava]
    if (state.geoint_layers & 1) != 0 {
        for pair in &state.aar_pairs {
            let t_pos = state
                .air_targets
                .iter()
                .find(|t| t.id == pair.tanker_id)
                .map(|t| (t.geo.lon, t.geo.lat));
            let r_pos = state
                .air_targets
                .iter()
                .find(|t| t.id == pair.receiver_id)
                .map(|t| (t.geo.lon, t.geo.lat));

            let (mid_lon, mid_lat) =
                if let (Some((lon1, lat1)), Some((lon2, lat2))) = (t_pos, r_pos) {
                    if (lon1 - lon2).abs() < 180.0 {
                        let steps = 12;
                        for s in 1..steps {
                            let f = (s as f64) / (steps as f64);
                            let plon = lon1 + (lon2 - lon1) * f;
                            let plat = lat1 + (lat2 - lat1) * f;
                            if let Some((sx, sy)) = to_screen(plon, plat) {
                                let buf = frame.buffer_mut();
                                if buf[(sx, sy)].symbol() == " " {
                                    put_overlay_str(
                                        buf,
                                        area,
                                        sx,
                                        sy,
                                        ".",
                                        TELETEXT_YELLOW,
                                        None,
                                        true,
                                    );
                                }
                            }
                        }
                        ((lon1 + lon2) * 0.5, (lat1 + lat2) * 0.5)
                    } else {
                        (pair.lon, pair.lat)
                    }
                } else {
                    (pair.lon, pair.lat)
                };

            if let Some((mx, my)) = to_screen(mid_lon, mid_lat) {
                put_overlay_str(
                    frame.buffer_mut(),
                    area,
                    mx,
                    my,
                    "[AAR]",
                    TELETEXT_YELLOW,
                    Some(BG_PRIMARY),
                    true,
                );
            }
        }
    }

    // SENTINEL v2: OSM Overpass Taktik POI Tesisleri (Katman 18 ile birlikte)
    if !state.tactical_pois.is_empty() && (state.geoint_layers & (1u32 << 18)) != 0 {
        let buf = frame.buffer_mut();
        for poi in state.tactical_pois.iter().take(60) {
            if let Some((px, py)) = to_screen(poi.lon, poi.lat) {
                let (sym, col) = match poi.category.as_str() {
                    "MILITARY" => ("◆", TELETEXT_RED),
                    "RADAR" => ("◎", TELETEXT_MAGENTA),
                    "AIRFIELD" => ("△", TELETEXT_YELLOW),
                    "PORT" => ("◈", TELETEXT_CYAN),
                    _ => ("▣", TELETEXT_GREEN),
                };
                put_overlay_str(buf, area, px, py, sym, col, None, true);
                if zoom >= 3.5 {
                    let short: String = poi.name.chars().take(12).collect();
                    put_overlay_str(
                        buf,
                        area,
                        px.saturating_add(1),
                        py,
                        &short,
                        col,
                        Some(BG_PRIMARY),
                        false,
                    );
                }
            }
        }
    }

    // SENTINEL v2: KiwiSDR Çoklu-Alıcı DF/TDoA Konum Kestirme Halkası ([DF-FIX])
    if let Some(fix) = state.df_fixes.first() {
        let buf = frame.buffer_mut();
        for i in 0..=24 {
            let brg = (i as f64) * 15.0;
            let (rlat, rlon) = dest_point(fix.est_lat, fix.est_lon, brg, fix.radius_km);
            if let Some((sx, sy)) = to_screen(rlon, rlat) {
                if buf[(sx, sy)].symbol() == " " {
                    put_overlay_str(buf, area, sx, sy, "·", TELETEXT_GREEN, None, true);
                }
            }
        }
        if let Some((fx, fy)) = to_screen(fix.est_lon, fix.est_lat) {
            put_overlay_str(
                buf,
                area,
                fx,
                fy,
                "[DF-FIX]",
                TELETEXT_BLACK,
                Some(TELETEXT_GREEN),
                true,
            );
        }
    }

    // SENTINEL v3: Geoparsed Public Telegram OSINT Pinleri (Cyan nokta)
    if !state.telegram_posts.is_empty() {
        let buf = frame.buffer_mut();
        for tg in state.telegram_posts.iter().rev().take(24) {
            if let (Some(la), Some(lo)) = (tg.lat, tg.lon) {
                if let Some((px, py)) = to_screen(lo, la) {
                    let col = if tg.is_breaking { TELETEXT_RED } else { TELETEXT_CYAN };
                    put_overlay_str(buf, area, px, py, "◉", col, None, true);
                }
            }
        }
    }

    // SENTINEL v3: Yüksek Öncelikli Çoklu-Alan Yakınsama (Convergence) Kart İşaretçileri
    if !state.convergence_cards.is_empty() {
        let buf = frame.buffer_mut();
        for c in state.convergence_cards.iter().take(6) {
            if let (Some(la), Some(lo)) = (c.lat, c.lon) {
                if let Some((px, py)) = to_screen(lo, la) {
                    let badge = format!("[C:{}]", c.score);
                    put_overlay_str(
                        buf,
                        area,
                        px,
                        py,
                        &badge,
                        TELETEXT_BLACK,
                        Some(if c.score >= 75 { TELETEXT_RED } else { TELETEXT_YELLOW }),
                        true,
                    );
                }
            }
        }
    }

    // SENTINEL v3: Opsiyonel Açık Trafik CCTV Kamera Pinleri
    if state.show_cctv_layer && !state.cctv_cameras.is_empty() {
        let buf = frame.buffer_mut();
        for cam in state.cctv_cameras.iter().take(48) {
            if let Some((px, py)) = to_screen(cam.lon, cam.lat) {
                put_overlay_str(buf, area, px, py, "▣", TELETEXT_GREEN, None, true);
            }
        }
    }

    // Taktik Cetvel, Jeodezik Tehdit Halkasi, Mach ETA ve Radar Ufku LOS
    if let Some(ref ruler) = state.tactical_ruler {
        if let Some(r_km) = ruler.threat_ring_km {
            let mut ring_pts = Vec::with_capacity(37);
            for i in 0..=36 {
                let brg = (i as f64) * 10.0;
                ring_pts.push(dest_point(ruler.pin_a.0, ruler.pin_a.1, brg, r_km));
            }
            let buf = frame.buffer_mut();
            for seg in ring_pts.windows(2) {
                let (lat1, lon1) = seg[0];
                let (lat2, lon2) = seg[1];
                if let Some((sx, sy)) = to_screen(lon1, lat1) {
                    if buf[(sx, sy)].symbol() == " " {
                        put_overlay_str(buf, area, sx, sy, ".", TELETEXT_RED, None, true);
                    }
                }
                if (lon1 - lon2).abs() < 180.0 {
                    for sub in 1..=2 {
                        let f = (sub as f64) / 3.0;
                        let ilon = lon1 + (lon2 - lon1) * f;
                        let ilat = lat1 + (lat2 - lat1) * f;
                        if let Some((sx, sy)) = to_screen(ilon, ilat) {
                            if buf[(sx, sy)].symbol() == " " {
                                put_overlay_str(buf, area, sx, sy, ".", TELETEXT_RED, None, false);
                            }
                        }
                    }
                }
            }
        }

        if let Some(ref pb) = ruler.pin_b {
            if (ruler.pin_a.1 - pb.1).abs() < 180.0 {
                let buf = frame.buffer_mut();
                let steps = 32;
                for s in 1..steps {
                    let f = (s as f64) / (steps as f64);
                    let plon = ruler.pin_a.1 + (pb.1 - ruler.pin_a.1) * f;
                    let plat = ruler.pin_a.0 + (pb.0 - ruler.pin_a.0) * f;
                    if let Some((sx, sy)) = to_screen(plon, plat) {
                        if buf[(sx, sy)].symbol() == " " {
                            put_overlay_str(buf, area, sx, sy, ".", TELETEXT_YELLOW, None, true);
                        }
                    }
                }
            }
            if let Some((bx, by)) = to_screen(pb.1, pb.0) {
                put_overlay_str(
                    frame.buffer_mut(),
                    area,
                    bx,
                    by,
                    "[B]",
                    TELETEXT_BLACK,
                    Some(TELETEXT_CYAN),
                    true,
                );
            }
        }
        if let Some((ax, ay)) = to_screen(ruler.pin_a.1, ruler.pin_a.0) {
            put_overlay_str(
                frame.buffer_mut(),
                area,
                ax,
                ay,
                "[A]",
                TELETEXT_BLACK,
                Some(TELETEXT_YELLOW),
                true,
            );
        }

        let (b_lat, b_lon, b_name) = match &ruler.pin_b {
            Some(pb) => (pb.0, pb.1, pb.2.as_str()),
            None => (state.map_center_lat, state.map_center_lon, "MRK"),
        };
        let d_km = haversine_km(ruler.pin_a.0, ruler.pin_a.1, b_lat, b_lon);
        let d_nm = haversine_nm(ruler.pin_a.0, ruler.pin_a.1, b_lat, b_lon);
        let brg = initial_bearing_deg(ruler.pin_a.0, ruler.pin_a.1, b_lat, b_lon);
        let sec = bearing_sector_tr(brg);

        let fmt_eta = |speed_kmh: f64| -> String {
            let mins = (d_km / speed_kmh) * 60.0;
            if mins < 1.0 {
                format!("{:.0}sn", (mins * 60.0).round())
            } else if mins < 60.0 {
                format!("{:.1}dk", mins)
            } else {
                let total = mins.round() as u64;
                format!("{}s{:02}d", total / 60, total % 60)
            }
        };
        let target_alt_m = state
            .selected_target_id
            .as_ref()
            .and_then(|id| {
                state
                    .air_targets
                    .iter()
                    .find(|t| &t.id == id)
                    .or_else(|| state.sea_targets.iter().find(|t| &t.id == id))
            })
            .and_then(|t| t.geo.alt_m)
            .unwrap_or(0.0)
            .max(0.0);
        let los_km = radar_horizon_km(30.0, target_alt_m);
        let ring_txt = ruler
            .threat_ring_km
            .map(|r| format!(" | Halka:{:.0}km", r))
            .unwrap_or_default();

        let ruler_hud = format!(
            " CETVEL [{}->{}]: {:.1}km({:.1}NM) {:03.0}deg {} | M0.85:{} M1.6:{} M4.5:{} | LOS:{:.0}km{} ",
            ruler.pin_a.2,
            b_name,
            d_km,
            d_nm,
            brg,
            sec,
            fmt_eta(903.0),
            fmt_eta(1700.0),
            fmt_eta(4780.0),
            los_km,
            ring_txt,
        );
        let hud_y = if dvr_snap.is_some() && area.height >= 4 {
            area.y + 1
        } else {
            area.y
        };
        let max_hud_w = area.width.saturating_sub(2) as usize;
        let clipped_hud: String = ruler_hud.chars().take(max_hud_w).collect();
        put_overlay_str(
            frame.buffer_mut(),
            area,
            area.x + 1,
            hud_y,
            &clipped_hud,
            TELETEXT_YELLOW,
            Some(BG_SURFACE),
            true,
        );
    }

    // Faz 1: Nearby Radar Halkasi (25–1000 km)
    if let Some(r_km) = state.nearby_radius_km {
        let (c_lat, c_lon) = state
            .inspected_target()
            .map(|t| (t.geo.lat, t.geo.lon))
            .unwrap_or((state.map_center_lat, state.map_center_lon));
        let mut ring_pts = Vec::with_capacity(37);
        for i in 0..=36 {
            ring_pts.push(dest_point(c_lat, c_lon, (i as f64) * 10.0, r_km));
        }
        let buf = frame.buffer_mut();
        for seg in ring_pts.windows(2) {
            let (lat1, lon1) = seg[0];
            let (lat2, lon2) = seg[1];
            if let Some((sx, sy)) = to_screen(lon1, lat1) {
                if buf[(sx, sy)].symbol() == " " {
                    put_overlay_str(buf, area, sx, sy, "·", TELETEXT_GREEN, None, true);
                }
            }
            if (lon1 - lon2).abs() < 180.0 {
                let ilon = (lon1 + lon2) * 0.5;
                let ilat = (lat1 + lat2) * 0.5;
                if let Some((sx, sy)) = to_screen(ilon, ilat) {
                    if buf[(sx, sy)].symbol() == " " {
                        put_overlay_str(buf, area, sx, sy, ".", TELETEXT_GREEN, None, false);
                    }
                }
            }
        }
        let (n_lat, n_lon) = ring_pts[0];
        if let Some((nx, ny)) = to_screen(n_lon, n_lat) {
            let tag = format!("[Y:{:.0}km]", r_km);
            put_overlay_str(buf, area, nx, ny, &tag, TELETEXT_BLACK, Some(TELETEXT_GREEN), true);
        }
    }

    // Faz 2 [Bit 19]: Taktik Cizim Tahtasi (Whiteboard) Kayitli Sekiller + Aktif Taslak + Arac Cubugu
    if (state.geoint_layers & (1u32 << 19) != 0) || state.whiteboard.active {
        use argus_core::whiteboard::{AnnotationKind, DrawTool};
        let buf = frame.buffer_mut();
        for ann in &state.whiteboard.annotations {
            if ann.points.is_empty() {
                continue;
            }
            let col = match ann.color.as_str() {
                "red" => TELETEXT_RED,
                "cyan" => TELETEXT_CYAN,
                "green" => TELETEXT_GREEN,
                "magenta" => TELETEXT_MAGENTA,
                _ => TELETEXT_YELLOW,
            };
            match ann.kind {
                AnnotationKind::Pin => {
                    let (lon, lat) = ann.points[0];
                    if let Some((sx, sy)) = to_screen(lon, lat) {
                        let lbl = format!("[P:{}]", ann.name.chars().take(12).collect::<String>());
                        put_overlay_str(buf, area, sx, sy, &lbl, TELETEXT_BLACK, Some(col), true);
                    }
                }
                AnnotationKind::Route => {
                    for pair in ann.points.windows(2) {
                        let (lon1, lat1) = pair[0];
                        let (lon2, lat2) = pair[1];
                        if (lon1 - lon2).abs() > 180.0 {
                            continue;
                        }
                        for s in 0..=16 {
                            let f = (s as f64) / 16.0;
                            if let Some((sx, sy)) = to_screen(lon1 + (lon2 - lon1) * f, lat1 + (lat2 - lat1) * f) {
                                let sym = if s == 0 || s == 16 { "+" } else { "·" };
                                put_overlay_str(buf, area, sx, sy, sym, col, None, true);
                            }
                        }
                    }
                    if let Some(&(lon, lat)) = ann.points.first() {
                        if let Some((sx, sy)) = to_screen(lon, lat) {
                            let lbl = format!("[{}]", ann.name.chars().take(12).collect::<String>());
                            put_overlay_str(buf, area, sx, sy, &lbl, col, Some(BG_PRIMARY), true);
                        }
                    }
                }
                AnnotationKind::Polygon => {
                    let mut sum_lon = 0.0;
                    let mut sum_lat = 0.0;
                    for pair in ann.points.windows(2) {
                        let (lon1, lat1) = pair[0];
                        let (lon2, lat2) = pair[1];
                        if (lon1 - lon2).abs() > 180.0 {
                            continue;
                        }
                        for s in 0..=16 {
                            let f = (s as f64) / 16.0;
                            if let Some((sx, sy)) = to_screen(lon1 + (lon2 - lon1) * f, lat1 + (lat2 - lat1) * f) {
                                let sym = if s == 0 { "+" } else { ":" };
                                put_overlay_str(buf, area, sx, sy, sym, col, None, true);
                            }
                        }
                    }
                    let count = ann.points.len().max(1) as f64;
                    for &(lon, lat) in &ann.points {
                        sum_lon += lon;
                        sum_lat += lat;
                    }
                    if let Some((cx, cy)) = to_screen(sum_lon / count, sum_lat / count) {
                        let tag = if ann.geofence_alert {
                            format!("[GF:{}]", ann.name.chars().take(12).collect::<String>())
                        } else {
                            format!("[{}]", ann.name.chars().take(12).collect::<String>())
                        };
                        put_overlay_str(buf, area, cx, cy, &tag, col, Some(BG_PRIMARY), true);
                    }
                }
            }
        }

        // Aktif taslak noktalari (sari vurgulu)
        if !state.whiteboard.draft_points.is_empty() {
            for pair in state.whiteboard.draft_points.windows(2) {
                let (lon1, lat1) = pair[0];
                let (lon2, lat2) = pair[1];
                if (lon1 - lon2).abs() > 180.0 {
                    continue;
                }
                for s in 1..14 {
                    let f = (s as f64) / 14.0;
                    if let Some((sx, sy)) = to_screen(lon1 + (lon2 - lon1) * f, lat1 + (lat2 - lat1) * f) {
                        put_overlay_str(buf, area, sx, sy, "·", TELETEXT_YELLOW, None, true);
                    }
                }
            }
            for (i, &(lon, lat)) in state.whiteboard.draft_points.iter().enumerate() {
                if let Some((sx, sy)) = to_screen(lon, lat) {
                    let tag = format!("[{}]", i + 1);
                    put_overlay_str(buf, area, sx, sy, &tag, TELETEXT_BLACK, Some(TELETEXT_YELLOW), true);
                }
            }
        }

        // Cizim modu ust arac cubugu (tiklanabilir)
        if state.whiteboard.active && area.height >= 4 {
            let bar_y = if state.tactical_ruler.is_some() || dvr_snap.is_some() {
                area.y + 1
            } else {
                area.y
            };
            let tool = state.whiteboard.tool;
            let bar_items: [(&str, HitTarget, bool); 5] = [
                ("[PIN]", HitTarget::SelectDrawTool(0), tool == DrawTool::Pin),
                ("[ROTA]", HitTarget::SelectDrawTool(1), tool == DrawTool::Route),
                ("[GEOFENCE]", HitTarget::SelectDrawTool(2), tool == DrawTool::Geofence),
                ("[Enter:BITIR]", HitTarget::FinishDraw, !state.whiteboard.draft_points.is_empty()),
                ("[G:GEOJSON]", HitTarget::ExportGeoJson, !state.whiteboard.annotations.is_empty()),
            ];
            let mut bx = area.x + 1;
            let max_bx = area.x + area.width.saturating_sub(1);
            let hdr = format!(" CIZIM({}): ", state.whiteboard.draft_points.len());
            let hw = hdr.chars().count() as u16;
            if bx + hw < max_bx {
                put_overlay_str(frame.buffer_mut(), area, bx, bar_y, &hdr, TELETEXT_BLACK, Some(TELETEXT_YELLOW), true);
                bx += hw;
            }
            for (lbl, target, active) in bar_items {
                let bw = lbl.chars().count() as u16;
                if bx + bw <= max_bx {
                    let (fg, bg) = if active {
                        (TELETEXT_BLACK, TELETEXT_CYAN)
                    } else {
                        (FG_PRIMARY, BG_SURFACE)
                    };
                    put_overlay_str(frame.buffer_mut(), area, bx, bar_y, lbl, fg, Some(bg), true);
                    state.hit_tester.register(
                        Rect { x: bx, y: bar_y, width: bw, height: 1 },
                        target,
                    );
                    bx += bw + 1;
                }
            }
        }
    }

    // Y-4: DVR Gunluk Hedef Rota Izi (Secili Hedefin Yuklu Tum DVR Karelerindeki Hareketi)
    if state.dvr.show_track_history {
        if let Some(sel_id) = &state.selected_target_id {
            let hist = state.dvr.extract_track_history(sel_id);
            if hist.len() >= 2 {
                for seg in hist.windows(2) {
                    let (lon1, lat1) = seg[0];
                    let (lon2, lat2) = seg[1];
                    if (lon1 - lon2).abs() > 180.0 {
                        continue;
                    }
                    let steps = 12;
                    for s in 0..=steps {
                        let f = (s as f64) / (steps as f64);
                        let p_lon = lon1 + (lon2 - lon1) * f;
                        let p_lat = lat1 + (lat2 - lat1) * f;
                        if let Some((sx, sy)) = to_screen(p_lon, p_lat) {
                            put_overlay_str(
                                frame.buffer_mut(),
                                area,
                                sx,
                                sy,
                                "·",
                                TELETEXT_MAGENTA,
                                None,
                                true,
                            );
                        }
                    }
                }
                if let Some(&(slon, slat)) = hist.first() {
                    if let Some((sx, sy)) = to_screen(slon, slat) {
                        put_overlay_str(
                            frame.buffer_mut(),
                            area,
                            sx,
                            sy,
                            "[BAS]",
                            TELETEXT_MAGENTA,
                            Some(BG_PRIMARY),
                            true,
                        );
                    }
                }
            }
        }
    }

    // DVR Replay Ust Orta Uyari Seridi
    if let Some(ref snap) = dvr_snap {
        let arch_tag = state
            .dvr
            .active_archive
            .as_deref()
            .map(|a| format!(" {} │", a.trim_start_matches("timeline_").trim_end_matches(".jsonl")))
            .unwrap_or_default();
        let play_tag = if state.dvr.is_playing {
            format!(" ▶{}x", state.dvr.play_speed)
        } else {
            String::new()
        };
        let banner = format!(
            " [<< DVR{}: -{}dk ({}Z) | {} Iz{}] ",
            arch_tag,
            state.dvr.replay_offset_mins,
            snap.timestamp.format("%H:%M"),
            snap.tracks.len(),
            play_tag
        );
        let max_bw = area.width.saturating_sub(2) as usize;
        let clipped: String = banner.chars().take(max_bw).collect();
        let bw = clipped.chars().count() as u16;
        let bx = area.x + area.width.saturating_sub(bw) / 2;
        put_overlay_str(
            frame.buffer_mut(),
            area,
            bx,
            area.y,
            &clipped,
            TELETEXT_BLACK,
            Some(TELETEXT_YELLOW),
            true,
        );
    }

    // 4. Alt Durum Şeridi + Sag Alt DVR Oynatici & Arsiv Kontrol Butonlari
    let fov_km = (2.0 * x_half * 111.0 * cos_lat).max(1.0);
    let legend = bottom_legend(icon_pack, (state.geoint_layers & 128) != 0);
    let bottom_hud = format!(
        " FOV:{:.0}km | Z:{:.1}x | {:.2}N,{:.2}E | {} ",
        fov_km, zoom, state.map_center_lat, state.map_center_lon, legend
    );
    let play_lbl = if state.dvr.is_playing { "[||]" } else { "[>]" };
    let spd_lbl = format!("[{}x]", state.dvr.play_speed);
    let dvr_btns: Vec<(String, HitTarget, bool)> = vec![
        (play_lbl.to_string(), HitTarget::DvrPlayToggle, state.dvr.is_playing),
        (spd_lbl, HitTarget::DvrSpeedCycle, state.dvr.play_speed > 1),
        ("[Arsiv]".to_string(), HitTarget::DvrCycleArchive, state.dvr.active_archive.is_some()),
        ("[Iz]".to_string(), HitTarget::DvrTrackHistoryToggle, state.dvr.show_track_history),
        ("[-60d]".to_string(), HitTarget::DvrStep(-60), state.dvr.replay_offset_mins == 60),
        ("[-15d]".to_string(), HitTarget::DvrStep(-15), state.dvr.replay_offset_mins == 15),
        ("[-5d]".to_string(), HitTarget::DvrStep(-5), state.dvr.replay_offset_mins == 5),
        ("[CANLI]".to_string(), HitTarget::DvrStep(0), state.dvr.replay_offset_mins == 0 && state.dvr.active_archive.is_none()),
    ];
    let btns_total_w: u16 = dvr_btns
        .iter()
        .map(|(l, _, _)| l.chars().count() as u16)
        .sum::<u16>()
        + (dvr_btns.len().saturating_sub(1) as u16);

    let bottom_y = area.y + area.height - 1;
    let right_edge = area.x + area.width.saturating_sub(1);
    let hud_max_w = if area.width > btns_total_w + 6 {
        (area.width - btns_total_w - 3) as usize
    } else {
        0
    };
    let clipped_bottom: String = bottom_hud.chars().take(hud_max_w).collect();
    if !clipped_bottom.is_empty() {
        put_overlay_str(
            frame.buffer_mut(),
            area,
            area.x + 1,
            bottom_y,
            &clipped_bottom,
            FG_SECONDARY,
            Some(BG_PRIMARY),
            false,
        );
    }
    if area.width >= btns_total_w + 2 {
        let mut bx = right_edge.saturating_sub(btns_total_w);
        for (lbl, target, active) in &dvr_btns {
            let bw = lbl.chars().count() as u16;
            let is_live_btn = matches!(target, HitTarget::DvrStep(0));
            let (fg, bg) = if *active {
                (
                    TELETEXT_BLACK,
                    if is_live_btn {
                        TELETEXT_GREEN
                    } else if matches!(target, HitTarget::DvrTrackHistoryToggle) {
                        TELETEXT_MAGENTA
                    } else {
                        TELETEXT_YELLOW
                    },
                )
            } else {
                (FG_PRIMARY, BG_SURFACE)
            };
            put_overlay_str(frame.buffer_mut(), area, bx, bottom_y, lbl, fg, Some(bg), true);
            state.hit_tester.register(
                Rect {
                    x: bx,
                    y: bottom_y,
                    width: bw,
                    height: 1,
                },
                *target,
            );
            bx += bw + 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use argus_core::types::{GeoPoint, TargetTrack};
    use chrono::Utc;

    fn mock_air(cls: &str, mil: bool, hdg: f64) -> TargetTrack {
        TargetTrack {
            id: "abc123".to_string(),
            callsign: "TEST".to_string(),
            domain: Domain::Air,
            geo: GeoPoint::new(40.0, 29.0, Some(10000.0)),
            alt_geom: None,
            speed_kts: Some(450.0),
            heading_deg: Some(hdg),
            vertical_rate_fpm: None,
            squawk: None,
            is_military: mil,
            operator_country: None,
            operator_branch: None,
            airframe_or_vessel_class: Some(cls.to_string()),
            origin: None,
            destination: None,
            vessel_type: None,
            info: String::new(),
            last_seen: Utc::now(),
        }
    }

    #[test]
    fn test_aircraft_platform_shape_classification() {
        assert_eq!(
            resolve_air_icon(MapIconPack::NerdFont, &mock_air("F16", true, 90.0)).0,
            "\u{F0FB}"
        );
        assert_eq!(
            resolve_air_icon(
                MapIconPack::NerdFont,
                &mock_air("RQ-4B Global Hawk", true, 0.0)
            )
            .0,
            "\u{F01E2}"
        );
        assert_eq!(
            resolve_air_icon(MapIconPack::ArgusTactical, &mock_air("C17", true, 120.0)).0,
            "\u{F2013}"
        );
        assert_eq!(
            resolve_air_icon(MapIconPack::ArgusTactical, &mock_air("UH60", true, 45.0)).0,
            "\u{F2040}"
        );
        assert_eq!(
            resolve_air_icon(MapIconPack::ArgusTactical, &mock_air("B789", false, 270.0)).0,
            "\u{F201E}"
        );
        assert_eq!(
            resolve_air_icon(MapIconPack::ArgusTactical, &mock_air("A321", false, 90.0)).0,
            "\u{F2022}"
        );
    }

    #[test]
    fn test_p100_map_frontline_zones_and_narrow_render() {
        use argus_core::config::AppConfig;
        use argus_core::types::FrontlineZone;
        use ratatui::{backend::TestBackend, Terminal};

        let mut state = AppState::new(AppConfig::default());
        state.map_center_lat = 48.0;
        state.map_center_lon = 37.5;
        state.map_zoom = 4.0;
        state.geoint_layers = 1 << 13;
        state.frontline_zones.push(FrontlineZone {
            name: "DONBAS".to_string(),
            faction: "OCCUPIED".to_string(),
            polygon: vec![(37.0, 47.8), (38.0, 47.8), (38.0, 48.2), (37.0, 48.2)],
        });

        let backend = TestBackend::new(60, 20);
        let mut terminal = Terminal::new(backend).expect("test terminal");
        terminal
            .draw(|f| {
                let area = f.area();
                render_p100_map(f, area, &mut state);
            })
            .expect("draw map");
        let buf = terminal.backend().buffer();
        let rendered: String = (0..20)
            .flat_map(|y| (0..60).map(move |x| buf[(x, y)].symbol().to_string()))
            .collect();
        assert!(rendered.contains("DONBAS"), "frontline zone label should render under Bit 13");

        // Narrow terminal must not panic
        let narrow_backend = TestBackend::new(10, 6);
        let mut narrow_term = Terminal::new(narrow_backend).expect("narrow terminal");
        narrow_term
            .draw(|f| {
                let area = f.area();
                render_p100_map(f, area, &mut state);
            })
            .expect("draw narrow map");
    }
}
