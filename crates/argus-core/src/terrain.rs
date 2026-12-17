//! Tactical Terrain & RF Line-of-Sight Engine (Terrarium RGB DEM, 4/3 Earth Curvature,
//! 60% 1st Fresnel Zone Clearance, and 360° Raymarched Viewshed).

use crate::geo::{dest_point, geodesic_points, haversine_km};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};

/// Standard 4/3 effective Earth radius (km) accounting for tropospheric refraction.
pub const EFFECTIVE_EARTH_RADIUS_KM: f64 = 6371.0088 * 4.0 / 3.0;
const TILE_DIM: usize = 256;
const TILE_CELLS: usize = TILE_DIM * TILE_DIM;
const MAX_MERCATOR_LAT: f64 = 85.051_128_78;

/// Decodes Mapzen/AWS Terrarium RGB pixel `(R, G, B)` to elevation in meters:
/// `(R * 256 + G + B / 256) - 32768.0`.
#[inline]
pub fn decode_terrarium_rgb(r: u8, g: u8, b: u8) -> f32 {
    (r as f32) * 256.0 + (g as f32) + (b as f32) / 256.0 - 32768.0
}

/// Converts WGS-84 `(lat, lon)` at zoom `z` (`0..=15`) into `(tile_x, tile_y, px_x, px_y)`
/// where `px_x` and `px_y` are sub-pixel coordinates in `0.0..256.0`.
pub fn lat_lon_to_tile_px(lat: f64, lon: f64, z: u8) -> (u32, u32, f64, f64) {
    let z_clamped = z.min(18);
    let n = (1u64 << z_clamped) as f64;
    let lat_c = if lat.is_finite() {
        lat.clamp(-MAX_MERCATOR_LAT, MAX_MERCATOR_LAT)
    } else {
        0.0
    };
    let lon_n = if lon.is_finite() {
        (lon + 180.0).rem_euclid(360.0) - 180.0
    } else {
        0.0
    };
    let x_float = ((lon_n + 180.0) / 360.0) * n;
    let lat_rad = lat_c.to_radians();
    let merc_y = (lat_rad.tan() + 1.0 / lat_rad.cos()).ln() / std::f64::consts::PI;
    let y_float = (1.0 - merc_y) * 0.5 * n;

    let max_idx = (n as i64) - 1;
    let tx = (x_float.floor() as i64).clamp(0, max_idx) as u32;
    let ty = (y_float.floor() as i64).clamp(0, max_idx) as u32;
    let px = ((x_float - tx as f64) * TILE_DIM as f64).clamp(0.0, (TILE_DIM - 1) as f64 + 0.999);
    let py = ((y_float - ty as f64) * TILE_DIM as f64).clamp(0.0, (TILE_DIM - 1) as f64 + 0.999);
    (tx, ty, px, py)
}

/// Decoded `256x256` elevation meter grids indexed by Slippy tile `(z, x, y)`.
#[derive(Debug, Clone)]
pub struct DemTileGrid {
    tiles: HashMap<(u8, u32, u32), Vec<f32>>,
    order: VecDeque<(u8, u32, u32)>,
    max_tiles: usize,
}

impl Default for DemTileGrid {
    fn default() -> Self {
        Self::new(256)
    }
}

impl DemTileGrid {
    pub fn new(max_tiles: usize) -> Self {
        Self {
            tiles: HashMap::new(),
            order: VecDeque::new(),
            max_tiles: max_tiles.max(1),
        }
    }

    pub fn len(&self) -> usize {
        self.tiles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tiles.is_empty()
    }

    pub fn clear(&mut self) {
        self.tiles.clear();
        self.order.clear();
    }

    pub fn get_tile(&self, z: u8, x: u32, y: u32) -> Option<&[f32]> {
        self.tiles.get(&(z, x, y)).map(Vec::as_slice)
    }

    /// Inserts a pre-decoded `256x256` meter grid (`65536` row-major `f32` samples).
    pub fn insert_tile(&mut self, z: u8, x: u32, y: u32, grid: Vec<f32>) -> bool {
        if grid.len() != TILE_CELLS {
            return false;
        }
        let key = (z, x, y);
        if let std::collections::hash_map::Entry::Occupied(mut e) = self.tiles.entry(key) {
            e.insert(grid);
            return true;
        }
        while self.tiles.len() >= self.max_tiles {
            if let Some(oldest) = self.order.pop_front() {
                self.tiles.remove(&oldest);
            } else {
                break;
            }
        }
        self.order.push_back(key);
        self.tiles.insert(key, grid);
        true
    }

    /// Decodes a `256x256` RGBA buffer (`262144` bytes) encoded with Terrarium RGB and stores it.
    pub fn insert_terrarium_rgba(&mut self, z: u8, x: u32, y: u32, rgba: &[u8]) -> bool {
        if rgba.len() != TILE_CELLS * 4 {
            return false;
        }
        let mut grid = Vec::with_capacity(TILE_CELLS);
        for px in rgba.as_chunks::<4>().0 {
            grid.push(decode_terrarium_rgb(px[0], px[1], px[2]));
        }
        self.insert_tile(z, x, y, grid)
    }

    /// Samples terrain elevation in meters at `(lat, lon)` for a specific zoom `z` using bilinear lookup.
    pub fn sample_elevation_at_zoom_m(&self, lat: f64, lon: f64, z: u8) -> Option<f32> {
        if !lat.is_finite() || !lon.is_finite() {
            return None;
        }
        let (tx, ty, px, py) = lat_lon_to_tile_px(lat, lon, z);
        let grid = self.tiles.get(&(z, tx, ty))?;
        if grid.len() != TILE_CELLS {
            return None;
        }
        let x0 = (px.floor() as usize).min(TILE_DIM - 1);
        let y0 = (py.floor() as usize).min(TILE_DIM - 1);
        let x1 = (x0 + 1).min(TILE_DIM - 1);
        let y1 = (y0 + 1).min(TILE_DIM - 1);
        let fx = (px - x0 as f64).clamp(0.0, 1.0) as f32;
        let fy = (py - y0 as f64).clamp(0.0, 1.0) as f32;

        let v00 = grid[y0 * TILE_DIM + x0];
        let v10 = grid[y0 * TILE_DIM + x1];
        let v01 = grid[y1 * TILE_DIM + x0];
        let v11 = grid[y1 * TILE_DIM + x1];

        if v00.is_finite() && v10.is_finite() && v01.is_finite() && v11.is_finite() {
            let top = v00 + (v10 - v00) * fx;
            let bot = v01 + (v11 - v01) * fx;
            Some(top + (bot - top) * fy)
        } else {
            let nx = (px.round() as usize).min(TILE_DIM - 1);
            let ny = (py.round() as usize).min(TILE_DIM - 1);
            let nearest = grid[ny * TILE_DIM + nx];
            nearest.is_finite().then_some(nearest)
        }
    }

    /// Samples terrain elevation in meters at `(lat, lon)` from the highest-zoom loaded tile.
    pub fn sample_elevation_m(&self, lat: f64, lon: f64) -> Option<f32> {
        if self.tiles.is_empty() || !lat.is_finite() || !lon.is_finite() {
            return None;
        }
        for z in (0..=15u8).rev() {
            if let Some(elev) = self.sample_elevation_at_zoom_m(lat, lon, z) {
                return Some(elev);
            }
        }
        None
    }
}

/// Single sample along a terrain & RF line-of-sight elevation profile.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ElevationProfilePoint {
    pub dist_km: f64,
    pub lat: f64,
    pub lon: f64,
    pub terrain_m: f64,
    pub los_m: f64,
    pub earth_bulge_m: f64,
    pub fresnel_radius_m: f64,
    pub clearance_m: f64,
    pub obstructed: bool,
}

/// Complete terrain & 60% 1st Fresnel zone clearance profile between two 3D points.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ElevationProfileResult {
    pub lat_a: f64,
    pub lon_a: f64,
    pub alt_a_m: f64,
    pub lat_b: f64,
    pub lon_b: f64,
    pub alt_b_m: f64,
    pub total_dist_km: f64,
    pub freq_mhz: f64,
    pub points: Vec<ElevationProfilePoint>,
    pub is_obstructed: bool,
    pub los_clear: bool,
    pub fresnel_60_clear: bool,
    pub first_obstruction_km: Option<f64>,
    pub min_clearance_m: f64,
}

/// Computes a terrain + 4/3 Earth-curvature + 60% 1st Fresnel clearance profile
/// from `(lat_a, lon_a, alt_a_m)` to `(lat_b, lon_b, alt_b_m)` at `freq_mhz`.
#[allow(clippy::too_many_arguments)]
pub fn compute_elevation_profile(
    dem: &DemTileGrid,
    lat_a: f64,
    lon_a: f64,
    alt_a_m: f64,
    lat_b: f64,
    lon_b: f64,
    alt_b_m: f64,
    freq_mhz: f64,
    samples: usize,
) -> ElevationProfileResult {
    let total_dist_km = haversine_km(lat_a, lon_a, lat_b, lon_b);
    let safe_dist_km = if total_dist_km.is_finite() {
        total_dist_km.max(0.0)
    } else {
        0.0
    };
    let total_dist_m = safe_dist_km * 1000.0;
    let r_eff_m = EFFECTIVE_EARTH_RADIUS_KM * 1000.0;
    let lambda_m = if freq_mhz.is_finite() && freq_mhz > 0.0 {
        299.792_458 / freq_mhz
    } else {
        0.0
    };
    let steps = samples.max(16);
    let coords = geodesic_points(lat_a, lon_a, lat_b, lon_b, steps);
    let count = coords.len().saturating_sub(1).max(1);

    let mut points = Vec::with_capacity(coords.len());
    let mut los_clear = true;
    let mut fresnel_60_clear = true;
    let mut first_obstruction_km = None;
    let mut min_clearance_m = f64::INFINITY;

    for (i, &(lon, lat)) in coords.iter().enumerate() {
        let t = (i as f64) / (count as f64);
        let d1_m = total_dist_m * t;
        let d2_m = (total_dist_m - d1_m).max(0.0);
        let dist_km = d1_m / 1000.0;

        let terrain_m = dem.sample_elevation_m(lat, lon).unwrap_or(0.0) as f64;
        let earth_bulge_m = (d1_m * d2_m) / (2.0 * r_eff_m);
        let los_m = alt_a_m + (alt_b_m - alt_a_m) * t;
        let fresnel_radius_m = if total_dist_m > 0.0 && lambda_m > 0.0 {
            ((lambda_m * d1_m * d2_m) / total_dist_m).sqrt()
        } else {
            0.0
        };
        let clearance_m = (los_m - earth_bulge_m) - terrain_m;
        if clearance_m < min_clearance_m {
            min_clearance_m = clearance_m;
        }

        let is_interior = i > 0 && i < count;
        let point_los_blocked = clearance_m < 0.0;
        let point_fresnel_blocked = is_interior && clearance_m < 0.6 * fresnel_radius_m;
        let obstructed = point_los_blocked || point_fresnel_blocked;

        if point_los_blocked {
            los_clear = false;
        }
        if point_fresnel_blocked {
            fresnel_60_clear = false;
        }
        if obstructed && first_obstruction_km.is_none() {
            first_obstruction_km = Some(dist_km);
        }

        points.push(ElevationProfilePoint {
            dist_km,
            lat,
            lon,
            terrain_m,
            los_m,
            earth_bulge_m,
            fresnel_radius_m,
            clearance_m,
            obstructed,
        });
    }

    if !min_clearance_m.is_finite() {
        min_clearance_m = 0.0;
    }

    ElevationProfileResult {
        lat_a,
        lon_a,
        alt_a_m,
        lat_b,
        lon_b,
        alt_b_m,
        total_dist_km: safe_dist_km,
        freq_mhz,
        points,
        is_obstructed: !los_clear || !fresnel_60_clear,
        los_clear,
        fresnel_60_clear,
        first_obstruction_km,
        min_clearance_m,
    }
}

/// Emitter / radar site configuration and computed 360° terrain viewshed coverage.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ViewshedSite {
    pub id: String,
    pub name: String,
    pub lat: f64,
    pub lon: f64,
    pub antenna_agl_m: f64,
    pub range_km: f64,
    pub target_agl_m: f64,
    /// `(azimuth_deg, unobstructed_to_max_range)` per ray.
    #[serde(default)]
    pub rays_deg: Vec<(f64, bool)>,
    /// Maximum contiguous unobstructed distance (km) along each azimuth ray.
    #[serde(default)]
    pub ray_distances_km: Vec<f64>,
    /// Closed viewshed polygon vertices `(lon, lat)`.
    #[serde(default)]
    pub polygon: Vec<(f64, f64)>,
}

/// Raymarches 360° around `site` against `dem` using 4/3 Earth-radius curvature,
/// populating `site.rays_deg`, `site.ray_distances_km`, and `site.polygon`.
pub fn compute_viewshed_polygon(
    dem: &DemTileGrid,
    site: &mut ViewshedSite,
    num_rays: usize,
    range_steps: usize,
) -> Vec<(f64, f64)> {
    let rays = num_rays.max(36);
    let steps = range_steps.max(16);
    let max_range_km = if site.range_km.is_finite() && site.range_km > 0.0 {
        site.range_km
    } else {
        1.0
    };
    let r_eff_m = EFFECTIVE_EARTH_RADIUS_KM * 1000.0;
    let site_ground_m = dem.sample_elevation_m(site.lat, site.lon).unwrap_or(0.0) as f64;
    let h_obs = site_ground_m + site.antenna_agl_m.max(0.0);
    let target_agl = site.target_agl_m.max(0.0);

    site.rays_deg.clear();
    site.ray_distances_km.clear();
    site.polygon.clear();
    site.rays_deg.reserve(rays);
    site.ray_distances_km.reserve(rays);
    site.polygon.reserve(rays + 1);

    for r_idx in 0..rays {
        let az_deg = (r_idx as f64) * 360.0 / (rays as f64);
        let mut max_terrain_slope = f64::NEG_INFINITY;
        let mut last_visible_km = 0.0;
        let mut ever_blocked = false;
        let mut clear_to_edge = true;

        for s_idx in 1..=steps {
            let d_km = max_range_km * (s_idx as f64) / (steps as f64);
            let d_m = d_km * 1000.0;
            let (pt_lat, pt_lon) = dest_point(site.lat, site.lon, az_deg, d_km);
            let ground_m = dem.sample_elevation_m(pt_lat, pt_lon).unwrap_or(0.0) as f64;
            let drop_m = (d_m * d_m) / (2.0 * r_eff_m);
            let z_ground_eff = ground_m - drop_m;
            let z_target_eff = z_ground_eff + target_agl;

            let target_slope = (z_target_eff - h_obs) / d_m;
            let terrain_slope = (z_ground_eff - h_obs) / d_m;

            if target_slope >= max_terrain_slope {
                if !ever_blocked {
                    last_visible_km = d_km;
                }
            } else {
                ever_blocked = true;
                if s_idx == steps {
                    clear_to_edge = false;
                }
            }

            if terrain_slope > max_terrain_slope {
                max_terrain_slope = terrain_slope;
            }
        }

        if ever_blocked && last_visible_km < max_range_km {
            clear_to_edge = false;
        }
        let poly_km = if last_visible_km <= 0.0 {
            max_range_km / (steps as f64)
        } else {
            last_visible_km
        };
        let (edge_lat, edge_lon) = dest_point(site.lat, site.lon, az_deg, poly_km);
        site.rays_deg.push((az_deg, clear_to_edge));
        site.ray_distances_km.push(last_visible_km);
        site.polygon.push((edge_lon, edge_lat));
    }

    if let Some(&first) = site.polygon.first() {
        site.polygon.push(first);
    }
    site.polygon.clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_decode_terrarium_rgb() {
        // Sea level: (128 * 256 + 0 + 0) - 32768 = 0.0 m
        assert!((decode_terrarium_rgb(128, 0, 0) - 0.0).abs() < 1e-4);
        // +1000.5 m: 33768.5 -> R=131 (33536), G=232 (+232 = 33768), B=128 (+0.5)
        assert!((decode_terrarium_rgb(131, 232, 128) - 1000.5).abs() < 1e-3);
        // -100 m: 32668 -> R=127 (32512), G=156 (+156 = 32668), B=0
        assert!((decode_terrarium_rgb(127, 156, 0) - (-100.0)).abs() < 1e-3);
    }

    #[test]
    fn test_dem_tile_grid_sampling_and_profile() {
        let mut dem = DemTileGrid::default();
        let (tx, ty, _, _) = lat_lon_to_tile_px(41.0, 29.0, 10);
        // Flat 100 m tile with a 900 m ridge in the middle of the tile
        let mut grid = vec![100.0f32; TILE_CELLS];
        for y in 0..TILE_DIM {
            for x in 120..136 {
                grid[y * TILE_DIM + x] = 900.0;
            }
        }
        assert!(dem.insert_tile(10, tx, ty, grid));
        let elev = dem.sample_elevation_m(41.0, 29.0).unwrap();
        assert!((99.0..=901.0).contains(&elev));

        // Two points inside the same tile across the center ridge
        let prof_blocked = compute_elevation_profile(
            &dem, 41.0, 28.9, 150.0, 41.0, 29.15, 150.0, 2400.0, 64,
        );
        assert!(prof_blocked.total_dist_km > 10.0);
        assert!(prof_blocked.is_obstructed);
        assert!(!prof_blocked.los_clear);
        assert!(prof_blocked.first_obstruction_km.is_some());

        // High altitude link well above ridge & 60% Fresnel
        let prof_clear = compute_elevation_profile(
            &dem, 41.0, 28.9, 1500.0, 41.0, 29.15, 1500.0, 2400.0, 64,
        );
        assert!(prof_clear.los_clear);
        assert!(prof_clear.fresnel_60_clear);
        assert!(!prof_clear.is_obstructed);
    }

    #[test]
    fn test_viewshed_terrain_occlusion() {
        let mut dem = DemTileGrid::default();
        // Pick a tile and place the site near the tile's center (pixel 128, 128)
        let (tx, ty, _, _) = lat_lon_to_tile_px(41.0, 29.0, 11);
        let n = (1u64 << 11) as f64;
        let center_lon = ((tx as f64 + 0.5) / n) * 360.0 - 180.0;
        let merc_y = 1.0 - 2.0 * ((ty as f64 + 0.5) / n);
        let center_lat = (merc_y * std::f64::consts::PI).sinh().atan().to_degrees();

        let mut grid = vec![50.0f32; TILE_CELLS];
        // Put a 1500m mountain ridge ~1.5 km east of the tile center (pixels 148..168)
        for y in 90..=166 {
            for x in 148..=168 {
                grid[y * TILE_DIM + x] = 1500.0;
            }
        }
        dem.insert_tile(11, tx, ty, grid);

        let mut site = ViewshedSite {
            id: "RAD-1".into(),
            name: "Bosphorus Hill".into(),
            lat: center_lat,
            lon: center_lon,
            antenna_agl_m: 30.0,
            range_km: 6.0,
            target_agl_m: 5.0,
            rays_deg: Vec::new(),
            ray_distances_km: Vec::new(),
            polygon: Vec::new(),
        };
        let poly = compute_viewshed_polygon(&dem, &mut site, 72, 30);
        assert_eq!(poly.len(), 73);
        assert_eq!(site.rays_deg.len(), 72);
        // East ray (~90 deg) should be occluded short of 15 km, while West (~270 deg) should be clear
        let east = site
            .rays_deg
            .iter()
            .zip(site.ray_distances_km.iter())
            .find(|((az, _), _)| (*az - 90.0).abs() < 6.0)
            .unwrap();
        let west = site
            .rays_deg
            .iter()
            .zip(site.ray_distances_km.iter())
            .find(|((az, _), _)| (*az - 270.0).abs() < 6.0)
            .unwrap();
        assert!(!east.0 .1, "East ray should be occluded by 1500m ridge");
        assert!(*east.1 < *west.1, "East visible km ({}) should be < West ({})", east.1, west.1);
        assert!(west.0 .1, "West ray should be clear");
    }
}
