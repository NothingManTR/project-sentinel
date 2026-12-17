use crate::map::globe::TacticalGlobe;
use crate::map::projection::MapProjection;
use argus_core::types::{MarineGridSample, WindGridSample};
use argus_runtime::world_vectors::is_land_bitmap;
use eframe::egui::{Color32, Painter, Pos2, Rect, Stroke};
use std::time::Instant;

const MAX_PARTICLES: usize = 640;
const TRAIL_LEN: usize = 7;

#[derive(Clone, Copy)]
struct FlowParticle {
    lat: f32,
    lon: f32,
    age: f32,
    max_age: f32,
    speed_kts: f32,
    trail_lat: [f32; TRAIL_LEN],
    trail_lon: [f32; TRAIL_LEN],
    head: u8,
    count: u8,
    active: bool,
}

impl Default for FlowParticle {
    fn default() -> Self {
        Self {
            lat: 0.0,
            lon: 0.0,
            age: 0.0,
            max_age: 3.0,
            speed_kts: 0.0,
            trail_lat: [0.0; TRAIL_LEN],
            trail_lon: [0.0; TRAIL_LEN],
            head: 0,
            count: 0,
            active: false,
        }
    }
}

impl FlowParticle {
    #[inline]
    fn reset(&mut self, lat: f32, lon: f32, max_age: f32) {
        self.lat = lat;
        self.lon = lon;
        self.age = 0.0;
        self.max_age = max_age;
        self.speed_kts = 0.0;
        self.trail_lat[0] = lat;
        self.trail_lon[0] = lon;
        self.head = 0;
        self.count = 1;
        self.active = true;
    }

    #[inline]
    fn push_trail(&mut self, lat: f32, lon: f32) {
        let next = ((self.head as usize) + 1) % TRAIL_LEN;
        self.trail_lat[next] = lat;
        self.trail_lon[next] = lon;
        self.head = next as u8;
        if (self.count as usize) < TRAIL_LEN {
            self.count += 1;
        }
    }

    #[inline]
    fn trail_point(&self, age_idx: usize) -> (f32, f32) {
        let len = self.count as usize;
        let idx = ((self.head as usize) + TRAIL_LEN + 1 - len + age_idx) % TRAIL_LEN;
        (self.trail_lat[idx], self.trail_lon[idx])
    }
}

/// 60 FPS GPU-dostu sıfır-tahsisli rüzgar (10m / 250hPa Jetstream) ve deniz akıntısı parçacık adveksiyon motoru.
pub struct WeatherFlowSystem {
    particles: Vec<FlowParticle>,
    rng: u32,
    last_step: Option<Instant>,
    last_mode: u8,
    frame_accum: f32,
}

impl Default for WeatherFlowSystem {
    fn default() -> Self {
        Self::new()
    }
}

impl WeatherFlowSystem {
    pub fn new() -> Self {
        Self {
            particles: vec![FlowParticle::default(); MAX_PARTICLES],
            rng: 0x9E37_79B9,
            last_step: None,
            last_mode: 0,
            frame_accum: 0.0,
        }
    }

    #[inline]
    fn next_rand_01(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = if x == 0 { 0x6D2B_79F5 } else { x };
        (self.rng as f32) / (u32::MAX as f32)
    }

    /// Parçacık adveksiyonunu günceller (`mode`: `0=Off`, `1=Surface10m`, `2=Jetstream250hPa`, `3=MarineCurrents`).
    pub fn step(
        &mut self,
        mode: u8,
        wind_grid: &[WindGridSample],
        marine_grid: &[MarineGridSample],
        vis_bounds: (f64, f64, f64, f64),
    ) {
        if mode == 0 {
            self.last_mode = 0;
            self.last_step = None;
            return;
        }
        let has_data = match mode {
            1 | 2 => !wind_grid.is_empty(),
            3 => !marine_grid.is_empty(),
            _ => false,
        };
        if !has_data {
            self.last_step = None;
            return;
        }

        let now = Instant::now();
        let dt = self
            .last_step
            .map(|t| now.duration_since(t).as_secs_f32().clamp(0.004, 0.06))
            .unwrap_or(0.016);
        self.last_step = Some(now);

        let mode_changed = self.last_mode != mode;
        self.last_mode = mode;

        self.frame_accum += dt;
        let record_trail = self.frame_accum >= 0.045 || mode_changed;
        if record_trail {
            self.frame_accum = 0.0;
        }

        let (min_lon, max_lon, min_lat, max_lat) = vis_bounds;
        let lat_lo = (min_lat as f32).clamp(-78.0, 78.0);
        let lat_hi = (max_lat as f32).clamp(lat_lo + 1.0, 78.0);
        let lon_span = (max_lon - min_lon).clamp(4.0, 360.0) as f32;
        let lon_lo = min_lon as f32;

        // Görünüm ölçeğine göre adveksiyon hız çarpanı (harita derecesi/sn)
        let deg_scale = match mode {
            1 => 0.042,
            2 => 0.024,
            3 => 0.14,
            _ => 0.03,
        } * (lon_span / 60.0).clamp(0.18, 2.2);

        for idx in 0..MAX_PARTICLES {
            if mode_changed || !self.particles[idx].active {
                let r_lat = self.next_rand_01();
                let r_lon = self.next_rand_01();
                let r_age = self.next_rand_01();
                let slat = lat_lo + r_lat * (lat_hi - lat_lo);
                let slon = wrap_lon_f32(lon_lo + r_lon * lon_span);
                self.particles[idx].reset(slat, slon, 1.8 + r_age * 2.8);
                self.particles[idx].age = r_age * 1.4;
                if mode == 3 && is_land_bitmap(slat as f64, slon as f64) {
                    self.particles[idx].active = false;
                }
                continue;
            }

            let p = &mut self.particles[idx];
            p.age += dt;
            if p.age >= p.max_age
                || p.lat < lat_lo - 4.0
                || p.lat > lat_hi + 4.0
                || !p.lat.is_finite()
                || !p.lon.is_finite()
            {
                let r_lat = self.next_rand_01();
                let r_lon = self.next_rand_01();
                let r_age = self.next_rand_01();
                let slat = lat_lo + r_lat * (lat_hi - lat_lo);
                let slon = wrap_lon_f32(lon_lo + r_lon * lon_span);
                self.particles[idx].reset(slat, slon, 2.0 + r_age * 2.8);
                if mode == 3 && is_land_bitmap(slat as f64, slon as f64) {
                    self.particles[idx].active = false;
                }
                continue;
            }

            let sample = match mode {
                1 => sample_wind(wind_grid, p.lat as f64, p.lon as f64, false),
                2 => sample_wind(wind_grid, p.lat as f64, p.lon as f64, true),
                3 => sample_marine(marine_grid, p.lat as f64, p.lon as f64),
                _ => None,
            };

            let Some((u_east, v_north, spd)) = sample else {
                p.active = false;
                continue;
            };

            p.speed_kts = spd as f32;
            let cos_lat = (p.lat as f64).to_radians().cos().abs().max(0.25) as f32;
            let dlat = (v_north as f32) * deg_scale * dt;
            let dlon = ((u_east as f32) * deg_scale * dt) / cos_lat;

            let new_lat = (p.lat + dlat).clamp(-82.0, 82.0);
            let new_lon = wrap_lon_f32(p.lon + dlon);

            if mode == 3 && is_land_bitmap(new_lat as f64, new_lon as f64) {
                p.active = false;
                continue;
            }

            p.lat = new_lat;
            p.lon = new_lon;
            if record_trail {
                p.push_trail(new_lat, new_lon);
            }
        }
    }

    pub fn draw_2d(&self, painter: &Painter, proj: &MapProjection, mode: u8) {
        if mode == 0 {
            return;
        }
        let max_jump = proj.rect.width() * 0.35;
        for p in &self.particles {
            if !p.active || p.count < 2 {
                continue;
            }
            let base = flow_color(mode, p.speed_kts);
            let life_fade = (1.0 - (p.age / p.max_age).clamp(0.0, 1.0)).powf(0.45);
            let cnt = p.count as usize;

            let (mut prev_lat, mut prev_lon) = p.trail_point(0);
            let mut prev_px = proj.lat_lon_to_screen(prev_lat as f64, prev_lon as f64);

            for i in 1..cnt {
                let (cur_lat, cur_lon) = p.trail_point(i);
                let cur_px = proj.lat_lon_to_screen(cur_lat as f64, cur_lon as f64);
                let lon_jump = (cur_lon - prev_lon).abs() > 180.0;
                if !lon_jump
                    && (cur_px.x - prev_px.x).abs() < max_jump
                    && (proj.rect.contains(prev_px) || proj.rect.contains(cur_px))
                {
                    let frac = (i as f32) / ((cnt - 1) as f32);
                    let alpha = (frac * 195.0 * life_fade).clamp(12.0, 220.0) as u8;
                    let width = 0.9 + frac * 0.85;
                    let col = Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), alpha);
                    painter.line_segment([prev_px, cur_px], Stroke::new(width, col));
                }
                prev_lat = cur_lat;
                prev_lon = cur_lon;
                prev_px = cur_px;
            }
            let _ = prev_lat;
        }
    }

    pub fn draw_3d(
        &self,
        painter: &Painter,
        globe: &TacticalGlobe,
        center: Pos2,
        earth_r: f32,
        rect: Rect,
        mode: u8,
    ) {
        if mode == 0 {
            return;
        }
        let max_px = earth_r * 0.32;
        for p in &self.particles {
            if !p.active || p.count < 2 {
                continue;
            }
            let base = flow_color(mode, p.speed_kts);
            let life_fade = (1.0 - (p.age / p.max_age).clamp(0.0, 1.0)).powf(0.45);
            let cnt = p.count as usize;

            let (lat0, lon0) = p.trail_point(0);
            let mut prev_gp = globe.project_point(center, earth_r, lat0 as f64, lon0 as f64, 1.003);

            for i in 1..cnt {
                let (clat, clon) = p.trail_point(i);
                let cur_gp = globe.project_point(center, earth_r, clat as f64, clon as f64, 1.003);
                if prev_gp.visible
                    && cur_gp.visible
                    && prev_gp.pos.distance(cur_gp.pos) < max_px
                    && (rect.contains(prev_gp.pos) || rect.contains(cur_gp.pos))
                {
                    let frac = (i as f32) / ((cnt - 1) as f32);
                    let alpha = (frac * 190.0 * life_fade).clamp(12.0, 215.0) as u8;
                    let width = 0.9 + frac * 0.8;
                    let col = Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), alpha);
                    painter.line_segment([prev_gp.pos, cur_gp.pos], Stroke::new(width, col));
                }
                prev_gp = cur_gp;
            }
        }
    }
}

#[inline]
fn wrap_lon_f32(lon: f32) -> f32 {
    ((lon + 180.0).rem_euclid(360.0)) - 180.0
}

#[inline]
fn flow_color(mode: u8, speed_kts: f32) -> Color32 {
    match mode {
        1 => {
            if speed_kts >= 35.0 {
                Color32::from_rgb(250, 204, 21)
            } else if speed_kts >= 18.0 {
                Color32::from_rgb(34, 211, 238)
            } else {
                Color32::from_rgb(56, 189, 248)
            }
        }
        2 => {
            if speed_kts >= 95.0 {
                Color32::from_rgb(249, 115, 22)
            } else if speed_kts >= 60.0 {
                Color32::from_rgb(217, 70, 239)
            } else {
                Color32::from_rgb(139, 92, 246)
            }
        }
        3 => {
            if speed_kts >= 2.0 {
                Color32::from_rgb(45, 212, 191)
            } else {
                Color32::from_rgb(16, 185, 129)
            }
        }
        _ => Color32::from_rgb(56, 189, 248),
    }
}

/// Ters-mesafe ağırlıklı (IDW) yüzey / jetstream rüzgar vektörü interpolasyonu `(u_east, v_north, speed_kts)`.
fn sample_wind(
    grid: &[WindGridSample],
    lat: f64,
    lon: f64,
    jetstream: bool,
) -> Option<(f64, f64, f64)> {
    if grid.is_empty() {
        return None;
    }
    let cos_lat = lat.to_radians().cos().abs().max(0.2);
    let mut sum_w = 0.0;
    let mut sum_u = 0.0;
    let mut sum_v = 0.0;
    let mut sum_s = 0.0;

    for s in grid {
        let (spd, dir_from) = if jetstream {
            (s.speed_250hpa_kts, s.dir_250hpa_deg)
        } else {
            (s.speed_10m_kts, s.dir_10m_deg)
        };
        if !spd.is_finite() || !dir_from.is_finite() || !s.lat.is_finite() || !s.lon.is_finite() {
            continue;
        }
        let dlat = lat - s.lat;
        let mut dlon = lon - s.lon;
        if dlon > 180.0 {
            dlon -= 360.0;
        } else if dlon < -180.0 {
            dlon += 360.0;
        }
        let d2 = dlat * dlat + (dlon * cos_lat) * (dlon * cos_lat);
        let w = 1.0 / (d2 + 6.0);
        // Meteorolojik rüzgar yönü esiş YÖNÜNDEN olduğu için vektör +180° döner
        let to_rad = (dir_from + 180.0).to_radians();
        sum_w += w;
        sum_u += w * spd * to_rad.sin();
        sum_v += w * spd * to_rad.cos();
        sum_s += w * spd;
    }

    if sum_w <= 0.0 {
        None
    } else {
        Some((sum_u / sum_w, sum_v / sum_w, sum_s / sum_w))
    }
}

fn sample_marine(grid: &[MarineGridSample], lat: f64, lon: f64) -> Option<(f64, f64, f64)> {
    if grid.is_empty() {
        return None;
    }
    let cos_lat = lat.to_radians().cos().abs().max(0.2);
    let mut sum_w = 0.0;
    let mut sum_u = 0.0;
    let mut sum_v = 0.0;
    let mut sum_s = 0.0;
    let mut min_d2 = f64::INFINITY;

    for s in grid {
        if !s.current_speed_kts.is_finite()
            || !s.current_dir_deg.is_finite()
            || !s.lat.is_finite()
            || !s.lon.is_finite()
        {
            continue;
        }
        let dlat = lat - s.lat;
        let mut dlon = lon - s.lon;
        if dlon > 180.0 {
            dlon -= 360.0;
        } else if dlon < -180.0 {
            dlon += 360.0;
        }
        let d2 = dlat * dlat + (dlon * cos_lat) * (dlon * cos_lat);
        if d2 < min_d2 {
            min_d2 = d2;
        }
        if d2 > 450.0 {
            continue;
        }
        let w = 1.0 / (d2 + 4.0);
        let to_rad = s.current_dir_deg.to_radians();
        sum_w += w;
        sum_u += w * s.current_speed_kts * to_rad.sin();
        sum_v += w * s.current_speed_kts * to_rad.cos();
        sum_s += w * s.current_speed_kts;
    }

    if sum_w <= 0.0 || min_d2 > 225.0 {
        None
    } else {
        Some((sum_u / sum_w, sum_v / sum_w, sum_s / sum_w))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_weather_flow_advection_wind_and_marine() {
        let mut sys = WeatherFlowSystem::new();
        let wind = vec![WindGridSample {
            lat: 41.0,
            lon: 29.0,
            speed_10m_kts: 25.0,
            dir_10m_deg: 270.0, // West -> blows East
            speed_250hpa_kts: 110.0,
            dir_250hpa_deg: 270.0,
        }];
        let marine = vec![MarineGridSample {
            lat: 43.2,
            lon: 31.0,
            wave_height_m: 1.2,
            wave_dir_deg: 90.0,
            current_speed_kts: 1.8,
            current_dir_deg: 180.0,
        }];

        let (u10, v10, s10) = sample_wind(&wind, 41.0, 29.0, false).unwrap();
        assert!(u10 > 20.0, "West wind should push East (+u), got {}", u10);
        assert!(v10.abs() < 1.0);
        assert!((s10 - 25.0).abs() < 1e-3);

        let (um, vm, _) = sample_marine(&marine, 43.2, 31.0).unwrap();
        assert!(um.abs() < 0.2);
        assert!(vm < -1.5, "180 deg current should flow South (-v), got {}", vm);

        sys.step(1, &wind, &marine, (20.0, 40.0, 35.0, 48.0));
        sys.step(2, &wind, &marine, (20.0, 40.0, 35.0, 48.0));
        sys.step(3, &wind, &marine, (20.0, 40.0, 35.0, 48.0));
        assert!(sys.particles.iter().all(|p| p.lat.is_finite() && p.lon.is_finite()));
    }
}
