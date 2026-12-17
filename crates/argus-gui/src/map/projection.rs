use eframe::egui::{Pos2, Rect};
use std::f64::consts::PI;

pub const MAX_MERCATOR_LAT: f64 = 85.05112878;

/// Web Mercator projeksiyon yardımcısı — `AppState.map_center_lat/lon` ve `map_zoom` ile birebir uyumlu.
/// `map_zoom == 1.0` -> tüm dünya (~360° genişlik) pencereye sığar.
#[derive(Debug, Clone, Copy)]
pub struct MapProjection {
    pub rect: Rect,
    pub zoom: f64,
    pub world_px: f64,
    center_nx: f64,
    center_ny: f64,
}

impl MapProjection {
    pub fn new(rect: Rect, center_lat: f64, center_lon: f64, zoom: f64) -> Self {
        let clamped_lat = center_lat.clamp(-MAX_MERCATOR_LAT, MAX_MERCATOR_LAT);
        let clamped_lon = wrap_lon(center_lon);
        let z = zoom.clamp(0.7, 6000.0);
        // zoom = 1.0 iken tüm dünya genişliği en az rect.width() kadar
        let base_world = (rect.width().max(256.0) as f64).max((rect.height().max(256.0) as f64) * 1.15);
        let world_px = base_world * z;
        let (center_nx, center_ny) = lat_lon_to_norm(clamped_lat, clamped_lon);
        Self {
            rect,
            zoom: z,
            world_px,
            center_nx,
            center_ny,
        }
    }

    /// (lat, lon) -> ekran koordinatı `Pos2` (antimeridyen sarımını otomatik seçer)
    #[inline]
    pub fn lat_lon_to_screen(&self, lat: f64, lon: f64) -> Pos2 {
        let (nx, ny) = lat_lon_to_norm(lat.clamp(-MAX_MERCATOR_LAT, MAX_MERCATOR_LAT), lon);
        let mut dx = nx - self.center_nx;
        if dx > 0.5 {
            dx -= 1.0;
        } else if dx < -0.5 {
            dx += 1.0;
        }
        let dy = ny - self.center_ny;
        let c = self.rect.center();
        Pos2::new(
            c.x + (dx * self.world_px) as f32,
            c.y + (dy * self.world_px) as f32,
        )
    }

    /// Ekran koordinatı -> `(lat, lon)`
    #[inline]
    pub fn screen_to_lat_lon(&self, pos: Pos2) -> (f64, f64) {
        let c = self.rect.center();
        let nx = self.center_nx + ((pos.x - c.x) as f64) / self.world_px;
        let ny = self.center_ny + ((pos.y - c.y) as f64) / self.world_px;
        norm_to_lat_lon(nx, ny)
    }

    /// Mevcut `world_px` için en uygun slippy tile zoom seviyesi (1..=18)
    pub fn slippy_zoom(&self) -> u8 {
        let z = (self.world_px / 256.0).log2().round();
        z.clamp(1.0, 18.0) as u8
    }

    /// Görünür enlem/boylam sınırları `(min_lon, max_lon, min_lat, max_lat)`
    pub fn visible_bounds(&self) -> (f64, f64, f64, f64) {
        let (lat_n, lon_w) = self.screen_to_lat_lon(self.rect.left_top());
        let (lat_s, lon_e) = self.screen_to_lat_lon(self.rect.right_bottom());
        let span_lon = ((self.rect.width() as f64) / self.world_px) * 360.0;
        if span_lon >= 340.0 {
            (-180.0, 180.0, lat_s.min(lat_n), lat_s.max(lat_n))
        } else {
            (lon_w.min(lon_e), lon_w.max(lon_e), lat_s.min(lat_n), lat_s.max(lat_n))
        }
    }

    /// Kilometreyi mevcut enlemdeki ekran pikseline çevirir (radar halkaları & DF-FIX için)
    pub fn km_to_px(&self, km: f64, at_lat: f64) -> f32 {
        let cos_lat = at_lat.to_radians().cos().abs().max(0.15);
        let earth_circum_km = 40_075.017 * cos_lat;
        ((km / earth_circum_km) * self.world_px) as f32
    }

    /// Ekran ölçek çubuğu için yuvarlatılmış `(mesafe_km, genislik_px)` döndürür.
    pub fn nice_scale_bar(&self, at_lat: f64, target_px: f32) -> (f64, f32) {
        let px_per_km = self.km_to_px(1.0, at_lat).max(1e-5) as f64;
        let raw_km = (target_px as f64) / px_per_km;
        let nice_steps = [
            0.2, 0.5, 1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0,
            5000.0,
        ];
        let chosen_km = nice_steps
            .iter()
            .copied()
            .rfind(|&s| s <= raw_km * 1.15)
            .unwrap_or(0.2);
        let width_px = (chosen_km * px_per_km) as f32;
        let max_px = (target_px * 1.4).max(24.0);
        (chosen_km, width_px.clamp(24.0, max_px))
    }

    /// Bir slippy tile `(z, x, y)` için ekran dikdörtgenini hesaplar
    pub fn tile_screen_rect(&self, z: u8, tx: i32, ty: i32, world_wrap: i32) -> Rect {
        let n = (1u64 << z) as f64;
        let nx0 = (tx as f64) / n + (world_wrap as f64);
        let nx1 = ((tx + 1) as f64) / n + (world_wrap as f64);
        let ny0 = (ty as f64) / n;
        let ny1 = ((ty + 1) as f64) / n;
        let c = self.rect.center();
        let x0 = c.x + ((nx0 - self.center_nx) * self.world_px) as f32;
        let x1 = c.x + ((nx1 - self.center_nx) * self.world_px) as f32;
        let y0 = c.y + ((ny0 - self.center_ny) * self.world_px) as f32;
        let y1 = c.y + ((ny1 - self.center_ny) * self.world_px) as f32;
        Rect::from_min_max(Pos2::new(x0, y0), Pos2::new(x1, y1))
    }
}

#[inline]
pub fn wrap_lon(lon: f64) -> f64 {
    let mut l = (lon + 180.0).rem_euclid(360.0) - 180.0;
    if l == -180.0 && lon > 0.0 {
        l = 180.0;
    }
    l
}

#[inline]
pub fn lat_lon_to_norm(lat: f64, lon: f64) -> (f64, f64) {
    let x = (lon + 180.0) / 360.0;
    let lat_rad = lat.clamp(-MAX_MERCATOR_LAT, MAX_MERCATOR_LAT).to_radians();
    let y = (1.0 - (lat_rad.tan() + 1.0 / lat_rad.cos()).ln() / PI) * 0.5;
    (x, y)
}

#[inline]
pub fn norm_to_lat_lon(nx: f64, ny: f64) -> (f64, f64) {
    let lon = wrap_lon(nx * 360.0 - 180.0);
    let y_clamped = ny.clamp(0.0, 1.0);
    let n = PI - 2.0 * PI * y_clamped;
    let lat = n.sinh().atan().to_degrees();
    (lat, lon)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mercator_roundtrip_istanbul_and_bounds() {
        let rect = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1000.0, 600.0));
        let proj = MapProjection::new(rect, 41.0082, 28.9784, 8.0);
        let pt = proj.lat_lon_to_screen(39.9334, 32.8597);
        let (lat, lon) = proj.screen_to_lat_lon(pt);
        assert!((lat - 39.9334).abs() < 1e-4);
        assert!((lon - 32.8597).abs() < 1e-4);
        assert!(proj.slippy_zoom() >= 4);
        assert!(proj.km_to_px(100.0, 41.0) > 1.0);
        let (km, px) = proj.nice_scale_bar(41.0, 100.0);
        assert!(km >= 0.2);
        assert!(px >= 24.0);
    }
}
