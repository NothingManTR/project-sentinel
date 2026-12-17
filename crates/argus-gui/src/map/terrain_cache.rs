use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use image::{Rgba, RgbaImage};
use std::collections::{HashMap, HashSet};
use std::f64::consts::PI;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use tokio::sync::Semaphore;

pub const DEM_TILE_SIZE: usize = 256;
pub const DEM_MIN_ZOOM: u8 = 0;
pub const DEM_MAX_ZOOM: u8 = 15;
const MAX_MERCATOR_LAT: f64 = 85.05112878;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DemTileKey {
    pub z: u8,
    pub x: u32,
    pub y: u32,
}

struct CachedElevTile {
    grid: Arc<Vec<f32>>,
    last_used: AtomicU64,
}

struct CachedHillshadeTex {
    tex: TextureHandle,
    last_used: AtomicU64,
}

struct DecodedDemTile {
    key: DemTileKey,
    grid: Option<Vec<f32>>,
}

fn dem_cache_root_dir() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_CACHE_HOME") {
        let trimmed = xdg.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed).join("argus-osint").join("dem");
        }
    }
    std::env::var("HOME")
        .ok()
        .map(|h| h.trim().to_string())
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".cache")
        .join("argus-osint")
        .join("dem")
}

#[inline]
pub fn clamp_dem_coords(z: u8, x: u32, y: u32) -> (u8, u32, u32) {
    let cz = z.clamp(DEM_MIN_ZOOM, DEM_MAX_ZOOM);
    let max_coord = (1u32 << cz).saturating_sub(1);
    (cz, x.min(max_coord), y.min(max_coord))
}

/// AWS Open Data Terrarium PNG karo URL'si (`z` `0..=15` aralığında sınırlanır).
pub fn terrarium_tile_url(z: u8, x: u32, y: u32) -> String {
    let (cz, cx, cy) = clamp_dem_coords(z, x, y);
    format!(
        "https://s3.amazonaws.com/elevation-tiles-prod/terrarium/{}/{}/{}.png",
        cz, cx, cy
    )
}

/// Terrarium RGB pikselini metre cinsinden yüksekliğe çevirir: `(R*256 + G + B/256) - 32768.0`.
#[inline]
pub fn decode_terrarium_rgb(r: u8, g: u8, b: u8) -> f32 {
    (r as f32) * 256.0 + (g as f32) + (b as f32) / 256.0 - 32768.0
}

/// 256x256 Terrarium PNG baytlarını 65536 elemanlı `f32` yükseklik ızgarasına çözer.
pub fn decode_terrarium_png(bytes: &[u8]) -> Option<Vec<f32>> {
    if bytes.is_empty() {
        return None;
    }
    let img = image::load_from_memory(bytes)
        .or_else(|_| image::load_from_memory_with_format(bytes, image::ImageFormat::Png))
        .ok()?;
    let rgb = img.to_rgb8();
    if rgb.width() != DEM_TILE_SIZE as u32 || rgb.height() != DEM_TILE_SIZE as u32 {
        return None;
    }
    let mut grid = Vec::with_capacity(DEM_TILE_SIZE * DEM_TILE_SIZE);
    for px in rgb.pixels() {
        grid.push(decode_terrarium_rgb(px[0], px[1], px[2]));
    }
    Some(grid)
}

/// Horn 3x3 eğim operatörüyle Taktik Kabartma (Hillshade) RGBA bindirme görüntüsü üretir.
/// Düz alanlar şeffaftır (`alpha = 0`), kuzeybatıdan aydınlanan yamaçlar vurgulanır,
/// güneydoğuya bakan yamaçlar gölgelendirilir.
pub fn compute_hillshade_rgba(elev: &[f32], z: u8, ty: u32) -> Option<RgbaImage> {
    if elev.len() != DEM_TILE_SIZE * DEM_TILE_SIZE {
        return None;
    }

    let cz = z.clamp(DEM_MIN_ZOOM, DEM_MAX_ZOOM);
    let n = (1u64 << cz) as f64;
    let cy = (ty as u64).min((1u64 << cz).saturating_sub(1));
    let ny = (cy as f64 + 0.5) / n;
    let lat_rad = (PI * (1.0 - 2.0 * ny)).sinh().atan();
    let cos_lat = lat_rad.cos().abs().max(0.15);
    let cell_size_m = ((40_075_016.686 * cos_lat) / (DEM_TILE_SIZE as f64 * n)).max(0.5) as f32;
    let inv_8_cell = 1.0 / (8.0 * cell_size_m);

    // Kuzeybatı güneş konumu: azimut 315°, yükseklik 45°
    let sun_az = 315.0_f32.to_radians();
    let sun_alt = 45.0_f32.to_radians();
    let sx = sun_az.sin() * sun_alt.cos();
    let sy = sun_az.cos() * sun_alt.cos();
    let sz = sun_alt.sin();
    let flat_shade = sz;
    let z_factor = if cz <= 8 { 2.4_f32 } else { 1.6_f32 };

    let mut out = RgbaImage::new(DEM_TILE_SIZE as u32, DEM_TILE_SIZE as u32);
    for py in 0..DEM_TILE_SIZE {
        let y_m = py.saturating_sub(1);
        let y_p = (py + 1).min(DEM_TILE_SIZE - 1);
        for px in 0..DEM_TILE_SIZE {
            let x_m = px.saturating_sub(1);
            let x_p = (px + 1).min(DEM_TILE_SIZE - 1);

            let a = elev[y_m * DEM_TILE_SIZE + x_m];
            let b = elev[y_m * DEM_TILE_SIZE + px];
            let c = elev[y_m * DEM_TILE_SIZE + x_p];
            let d = elev[py * DEM_TILE_SIZE + x_m];
            let f = elev[py * DEM_TILE_SIZE + x_p];
            let g = elev[y_p * DEM_TILE_SIZE + x_m];
            let h = elev[y_p * DEM_TILE_SIZE + px];
            let i = elev[y_p * DEM_TILE_SIZE + x_p];

            let dz_dx = ((c + 2.0 * f + i) - (a + 2.0 * d + g)) * inv_8_cell;
            let dz_dy = ((g + 2.0 * h + i) - (a + 2.0 * b + c)) * inv_8_cell;
            if !dz_dx.is_finite() || !dz_dy.is_finite() {
                out.put_pixel(px as u32, py as u32, Rgba([0, 0, 0, 0]));
                continue;
            }

            // Tile y güneye arttığı için dZ/dNorth = -dz/dy, normal_North = +dz/dy
            let nx = -dz_dx * z_factor;
            let ny_up = dz_dy * z_factor;
            let nz = 1.0_f32;
            let inv_len = 1.0 / (nx * nx + ny_up * ny_up + nz * nz).sqrt();
            let shade = (nx * sx + ny_up * sy + nz * sz) * inv_len;
            let diff = shade - flat_shade;

            let pixel = if diff.abs() < 1e-4 {
                Rgba([0, 0, 0, 0])
            } else if diff > 0.0 {
                let t = (diff / (1.0 - flat_shade)).clamp(0.0, 1.0);
                let alpha = (t * 145.0).round() as u8;
                Rgba([225, 238, 255, alpha])
            } else {
                let t = (-diff / flat_shade).clamp(0.0, 1.0);
                let alpha = (t * 180.0).round() as u8;
                Rgba([6, 10, 18, alpha])
            };
            out.put_pixel(px as u32, py as u32, pixel);
        }
    }

    Some(out)
}

#[inline]
fn lat_lon_to_norm(lat: f64, lon: f64) -> (f64, f64) {
    let wrapped_lon = (lon + 180.0).rem_euclid(360.0) / 360.0;
    let lat_rad = lat.clamp(-MAX_MERCATOR_LAT, MAX_MERCATOR_LAT).to_radians();
    let ny = (1.0 - (lat_rad.tan() + 1.0 / lat_rad.cos()).ln() / PI) * 0.5;
    (wrapped_lon.clamp(0.0, 0.999_999_999), ny.clamp(0.0, 0.999_999_999))
}

/// Asenkron AWS Terrarium DEM karo indiricisi, disk önbelleği, LRU yükseklik ızgarası ve Taktik Kabartma dokusu yöneticisi.
pub struct TerrariumDemCache {
    elev_grids: HashMap<DemTileKey, CachedElevTile>,
    zoom_counts: [u32; (DEM_MAX_ZOOM as usize) + 1],
    hillshades: HashMap<DemTileKey, CachedHillshadeTex>,
    inflight: HashSet<DemTileKey>,
    failed: HashSet<DemTileKey>,
    rx: Receiver<DecodedDemTile>,
    tx: Sender<DecodedDemTile>,
    client: reqwest::Client,
    sem: Arc<Semaphore>,
    disk_root: PathBuf,
    elev_cap: usize,
    hillshade_cap: usize,
    access_seq: AtomicU64,
}

impl Default for TerrariumDemCache {
    fn default() -> Self {
        Self::new()
    }
}

impl TerrariumDemCache {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        let client = reqwest::Client::builder()
            .user_agent("ProjectSentinel-ARGUS-OSINT/5.0 (C4ISR Desktop)")
            .timeout(std::time::Duration::from_secs(12))
            .build()
            .unwrap_or_default();

        Self {
            elev_grids: HashMap::new(),
            zoom_counts: [0; (DEM_MAX_ZOOM as usize) + 1],
            hillshades: HashMap::new(),
            inflight: HashSet::new(),
            failed: HashSet::new(),
            rx,
            tx,
            client,
            sem: Arc::new(Semaphore::new(6)),
            disk_root: dem_cache_root_dir(),
            elev_cap: 160,
            hillshade_cap: 192,
            access_seq: AtomicU64::new(1),
        }
    }

    #[allow(dead_code)]
    pub fn stats(&self) -> (usize, usize, usize, usize) {
        (
            self.elev_grids.len(),
            self.hillshades.len(),
            self.inflight.len(),
            self.failed.len(),
        )
    }

    #[inline]
    pub fn lat_lon_to_tile(lat: f64, lon: f64, z: u8) -> (u32, u32) {
        let cz = z.clamp(DEM_MIN_ZOOM, DEM_MAX_ZOOM);
        let (nx, ny) = lat_lon_to_norm(lat, lon);
        let n = (1u64 << cz) as f64;
        let max_c = (1u32 << cz).saturating_sub(1);
        let tx = ((nx * n).floor() as u32).min(max_c);
        let ty = ((ny * n).floor() as u32).min(max_c);
        (tx, ty)
    }

    /// Belirli bir `(z, x, y)` Terrarium DEM karosunu bloklamadan talep eder (disk -> S3).
    pub fn request_tile(&mut self, z: u8, x: u32, y: u32, ctx: &egui::Context) {
        let (cz, cx, cy) = clamp_dem_coords(z, x, y);
        let key = DemTileKey {
            z: cz,
            x: cx,
            y: cy,
        };
        if self.elev_grids.contains_key(&key)
            || self.inflight.contains(&key)
            || self.failed.contains(&key)
        {
            return;
        }
        self.inflight.insert(key);

        let url = terrarium_tile_url(cz, cx, cy);
        let tx = self.tx.clone();
        let client = self.client.clone();
        let sem = Arc::clone(&self.sem);
        let disk_path = self
            .disk_root
            .join(cz.to_string())
            .join(cx.to_string())
            .join(format!("{}.png", cy));
        let repaint_ctx = ctx.clone();

        tokio::spawn(async move {
            let _permit = sem.acquire().await.ok();

            let mut decoded_grid: Option<Vec<f32>> = None;

            if let Ok(cached_bytes) = tokio::fs::read(&disk_path).await {
                decoded_grid = decode_terrarium_png(&cached_bytes);
            }

            if decoded_grid.is_none() {
                if let Ok(resp) = client.get(&url).send().await {
                    if resp.status().is_success() {
                        if let Ok(bytes) = resp.bytes().await {
                            if let Some(grid) = decode_terrarium_png(&bytes) {
                                if let Some(parent) = disk_path.parent() {
                                    let _ = tokio::fs::create_dir_all(parent).await;
                                }
                                let _ = tokio::fs::write(&disk_path, &bytes).await;
                                decoded_grid = Some(grid);
                            }
                        }
                    }
                }
            }

            let _ = tx.send(DecodedDemTile {
                key,
                grid: decoded_grid,
            });
            repaint_ctx.request_repaint();
        });
    }

    /// Arka plandan çözülmüş DEM yükseklik ızgaralarını bellek LRU önbelleğine alır.
    pub fn poll_uploads(&mut self, _ctx: &egui::Context) -> bool {
        let mut updated = false;
        while let Ok(msg) = self.rx.try_recv() {
            self.inflight.remove(&msg.key);
            if let Some(grid) = msg.grid {
                self.insert_elevation_grid(msg.key.z, msg.key.x, msg.key.y, grid);
                updated = true;
            } else {
                self.failed.insert(msg.key);
            }
        }
        updated
    }

    /// Çözülmüş 256x256 `f32` yükseklik ızgarasını LRU sınırını koruyarak belleğe ekler.
    pub fn insert_elevation_grid(&mut self, z: u8, x: u32, y: u32, grid: Vec<f32>) {
        if grid.len() != DEM_TILE_SIZE * DEM_TILE_SIZE {
            return;
        }
        let (cz, cx, cy) = clamp_dem_coords(z, x, y);
        let key = DemTileKey {
            z: cz,
            x: cx,
            y: cy,
        };
        let seq = self.access_seq.fetch_add(1, Ordering::Relaxed);
        if let Some(existing) = self.elev_grids.get_mut(&key) {
            existing.grid = Arc::new(grid);
            existing.last_used.store(seq, Ordering::Relaxed);
            self.hillshades.remove(&key);
            return;
        }

        if self.elev_grids.len() >= self.elev_cap {
            if let Some(evict_key) = self
                .elev_grids
                .iter()
                .min_by_key(|(_, v)| v.last_used.load(Ordering::Relaxed))
                .map(|(k, _)| *k)
            {
                if self.elev_grids.remove(&evict_key).is_some() {
                    let zi = evict_key.z as usize;
                    self.zoom_counts[zi] = self.zoom_counts[zi].saturating_sub(1);
                }
            }
        }

        self.elev_grids.insert(
            key,
            CachedElevTile {
                grid: Arc::new(grid),
                last_used: AtomicU64::new(seq),
            },
        );
        self.zoom_counts[cz as usize] = self.zoom_counts[cz as usize].saturating_add(1);
    }

    #[allow(dead_code)]
    pub fn get_elevation_grid(&self, z: u8, x: u32, y: u32) -> Option<&[f32]> {
        let (cz, cx, cy) = clamp_dem_coords(z, x, y);
        let key = DemTileKey {
            z: cz,
            x: cx,
            y: cy,
        };
        let entry = self.elev_grids.get(&key)?;
        let seq = self.access_seq.fetch_add(1, Ordering::Relaxed);
        entry.last_used.store(seq, Ordering::Relaxed);
        Some(entry.grid.as_slice())
    }

    /// Önbellekteki en yüksek çözünürlüklü DEM karosundan çift doğrusal (bilinear) yükseklik (metre) örnekler.
    pub fn sample_elevation_m(&self, lat: f64, lon: f64) -> Option<f32> {
        let (nx, ny) = lat_lon_to_norm(lat, lon);
        for z in (DEM_MIN_ZOOM..=DEM_MAX_ZOOM).rev() {
            if self.zoom_counts[z as usize] == 0 {
                continue;
            }
            let n = (1u64 << z) as f64;
            let px_x = nx * n * (DEM_TILE_SIZE as f64);
            let px_y = ny * n * (DEM_TILE_SIZE as f64);
            let max_c = (1u32 << z).saturating_sub(1);
            let tx = ((px_x / DEM_TILE_SIZE as f64).floor() as u32).min(max_c);
            let ty = ((px_y / DEM_TILE_SIZE as f64).floor() as u32).min(max_c);
            let key = DemTileKey { z, x: tx, y: ty };
            let Some(entry) = self.elev_grids.get(&key) else {
                continue;
            };
            let seq = self.access_seq.fetch_add(1, Ordering::Relaxed);
            entry.last_used.store(seq, Ordering::Relaxed);

            let lx = (px_x - (tx as f64) * DEM_TILE_SIZE as f64).clamp(0.0, 255.0);
            let ly = (px_y - (ty as f64) * DEM_TILE_SIZE as f64).clamp(0.0, 255.0);
            let x0 = (lx.floor() as usize).min(255);
            let y0 = (ly.floor() as usize).min(255);
            let x1 = (x0 + 1).min(255);
            let y1 = (y0 + 1).min(255);
            let fx = (lx - x0 as f64) as f32;
            let fy = (ly - y0 as f64) as f32;

            let g = entry.grid.as_slice();
            let v00 = g[y0 * DEM_TILE_SIZE + x0];
            let v10 = g[y0 * DEM_TILE_SIZE + x1];
            let v01 = g[y1 * DEM_TILE_SIZE + x0];
            let v11 = g[y1 * DEM_TILE_SIZE + x1];
            let top = v00 + (v10 - v00) * fx;
            let bot = v01 + (v11 - v01) * fx;
            return Some(top + (bot - top) * fy);
        }
        None
    }

    /// `(z, x, y)` için Horn 3x3 Taktik Kabartma (Hillshade) GPU dokusunu döndürür.
    /// Henüz önbellekte yoksa arka planda DEM karosunu ister ve `None` döner.
    pub fn hillshade_texture(
        &mut self,
        z: u8,
        x: u32,
        y: u32,
        ctx: &egui::Context,
    ) -> Option<&TextureHandle> {
        if z > DEM_MAX_ZOOM {
            return None;
        }
        let max_c = (1u32 << z).saturating_sub(1);
        if x > max_c || y > max_c {
            return None;
        }
        let key = DemTileKey { z, x, y };
        let seq = self.access_seq.fetch_add(1, Ordering::Relaxed);

        if !self.hillshades.contains_key(&key) {
            let grid_arc = match self.elev_grids.get(&key) {
                Some(entry) => {
                    entry.last_used.store(seq, Ordering::Relaxed);
                    Arc::clone(&entry.grid)
                }
                None => {
                    self.request_tile(z, x, y, ctx);
                    return None;
                }
            };

            let rgba = compute_hillshade_rgba(grid_arc.as_slice(), z, y)?;
            let color_img = ColorImage::from_rgba_unmultiplied(
                [DEM_TILE_SIZE, DEM_TILE_SIZE],
                rgba.as_raw(),
            );
            let handle = ctx.load_texture(
                format!("hillshade:{}:{}:{}", z, x, y),
                color_img,
                TextureOptions::LINEAR,
            );

            if self.hillshades.len() >= self.hillshade_cap {
                if let Some(evict_key) = self
                    .hillshades
                    .iter()
                    .min_by_key(|(_, v)| v.last_used.load(Ordering::Relaxed))
                    .map(|(k, _)| *k)
                {
                    self.hillshades.remove(&evict_key);
                }
            }

            self.hillshades.insert(
                key,
                CachedHillshadeTex {
                    tex: handle,
                    last_used: AtomicU64::new(seq),
                },
            );
        }

        self.hillshades.get(&key).map(|e| {
            e.last_used.store(seq, Ordering::Relaxed);
            &e.tex
        })
    }

    /// Çocuk karo yüklenirken veya `z > 15` yakınlaştırmalarında en yakın üst kabartma dokusu + UV dilimini döndürür.
    #[allow(dead_code)]
    pub fn find_parent_hillshade_fallback(
        &self,
        z: u8,
        x: u32,
        y: u32,
    ) -> Option<(&TextureHandle, egui::Rect)> {
        let mut cz = z;
        let mut cx = x;
        let mut cy = y;
        let mut u0 = 0.0_f32;
        let mut v0 = 0.0_f32;
        let mut scale = 1.0_f32;

        for _ in 0..10 {
            if cz == 0 {
                break;
            }
            let qx = (cx & 1) as f32;
            let qy = (cy & 1) as f32;
            u0 = u0 * 0.5 + qx * 0.5;
            v0 = v0 * 0.5 + qy * 0.5;
            scale *= 0.5;
            cz -= 1;
            cx >>= 1;
            cy >>= 1;
            if cz <= DEM_MAX_ZOOM {
                let pkey = DemTileKey {
                    z: cz,
                    x: cx,
                    y: cy,
                };
                if let Some(entry) = self.hillshades.get(&pkey) {
                    let uv = egui::Rect::from_min_max(
                        egui::Pos2::new(u0, v0),
                        egui::Pos2::new(u0 + scale, v0 + scale),
                    );
                    return Some((&entry.tex, uv));
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::ImageEncoder;

    #[test]
    fn test_decode_terrarium_rgb_values() {
        // Sea level (0 m): 128 * 256 + 0 + 0 - 32768 = 0.0
        assert!((decode_terrarium_rgb(128, 0, 0) - 0.0).abs() < 1e-4);
        // 1000 m: 131 * 256 + 232 - 32768 = 1000.0
        assert!((decode_terrarium_rgb(131, 232, 0) - 1000.0).abs() < 1e-4);
        // -100 m: 127 * 256 + 156 - 32768 = -100.0
        assert!((decode_terrarium_rgb(127, 156, 0) + 100.0).abs() < 1e-4);
        // Sub-meter precision: 8848.5 m -> 41616.5 -> R=162, G=144, B=128
        assert!((decode_terrarium_rgb(162, 144, 128) - 8848.5).abs() < 1e-3);
    }

    #[test]
    fn test_decode_terrarium_png_roundtrip() {
        let mut rgb = image::RgbImage::new(DEM_TILE_SIZE as u32, DEM_TILE_SIZE as u32);
        for y in 0..DEM_TILE_SIZE as u32 {
            for x in 0..DEM_TILE_SIZE as u32 {
                if x < 128 {
                    rgb.put_pixel(x, y, image::Rgb([128, 0, 0])); // 0m
                } else {
                    rgb.put_pixel(x, y, image::Rgb([131, 232, 0])); // 1000m
                }
            }
        }
        let mut png_bytes = Vec::new();
        let encoder = image::codecs::png::PngEncoder::new(&mut png_bytes);
        encoder
            .write_image(
                rgb.as_raw(),
                DEM_TILE_SIZE as u32,
                DEM_TILE_SIZE as u32,
                image::ExtendedColorType::Rgb8,
            )
            .unwrap();

        let decoded = decode_terrarium_png(&png_bytes).expect("valid 256x256 terrarium PNG");
        assert_eq!(decoded.len(), DEM_TILE_SIZE * DEM_TILE_SIZE);
        assert!((decoded[0] - 0.0).abs() < 1e-4);
        assert!((decoded[200] - 1000.0).abs() < 1e-4);
    }

    #[test]
    fn test_terrarium_url_clamping() {
        assert_eq!(
            terrarium_tile_url(12, 2345, 1521),
            "https://s3.amazonaws.com/elevation-tiles-prod/terrarium/12/2345/1521.png"
        );
        // z > 15 clamped to 15, x/y clamped to (1<<15)-1 = 32767
        assert_eq!(
            terrarium_tile_url(19, 99999, 100),
            "https://s3.amazonaws.com/elevation-tiles-prod/terrarium/15/32767/100.png"
        );
    }

    #[test]
    fn test_horn_hillshade_flat_and_slopes() {
        // 1. Düz arazi tamamen şeffaf olmalı (alpha == 0)
        let flat = vec![500.0_f32; DEM_TILE_SIZE * DEM_TILE_SIZE];
        let flat_img = compute_hillshade_rgba(&flat, 10, 384).unwrap();
        assert_eq!(flat_img.dimensions(), (256, 256));
        assert_eq!(flat_img.get_pixel(128, 128).0, [0, 0, 0, 0]);

        // 2. Ortada konik bir dağ zirvesi oluştur:
        //    Kuzeybatı yamacı (merkezin sol-üstü: x<128, y<128) güneşe bakar -> parlak vurgu
        //    Güneydoğu yamacı (merkezin sağ-altı: x>128, y>128) gölgede kalır -> koyu gölge
        let mut peak = vec![0.0_f32; DEM_TILE_SIZE * DEM_TILE_SIZE];
        for py in 0..DEM_TILE_SIZE {
            for px in 0..DEM_TILE_SIZE {
                let dx = px as f32 - 128.0;
                let dy = py as f32 - 128.0;
                let dist = (dx * dx + dy * dy).sqrt();
                peak[py * DEM_TILE_SIZE + px] = (2500.0 - dist * 35.0).max(0.0);
            }
        }
        let hs = compute_hillshade_rgba(&peak, 10, 384).unwrap();
        let nw_slope = hs.get_pixel(110, 110).0;
        let se_slope = hs.get_pixel(146, 146).0;

        assert!(nw_slope[3] > 20, "NW sunlit slope should be visible: {:?}", nw_slope);
        assert!(se_slope[3] > 20, "SE shadowed slope should be visible: {:?}", se_slope);
        assert!(
            nw_slope[0] > 180 && nw_slope[2] > 200,
            "NW slope should have bright highlight RGB: {:?}",
            nw_slope
        );
        assert!(
            se_slope[0] < 32 && se_slope[1] < 32 && se_slope[2] < 40,
            "SE slope should have dark shadow RGB: {:?}",
            se_slope
        );
    }

    #[test]
    fn test_sample_elevation_m_and_lru_eviction() {
        let mut cache = TerrariumDemCache::new();
        cache.elev_cap = 2;

        // Tile (z=0, x=0, y=0) -> soldan sağa artan rampa
        let mut grid0 = vec![0.0_f32; DEM_TILE_SIZE * DEM_TILE_SIZE];
        for py in 0..DEM_TILE_SIZE {
            for px in 0..DEM_TILE_SIZE {
                grid0[py * DEM_TILE_SIZE + px] = (px as f32) * 10.0;
            }
        }
        cache.insert_elevation_grid(0, 0, 0, grid0);
        let sampled = cache.sample_elevation_m(0.0, 0.0).expect("should sample (0,0)");
        // lon=0 -> px_x = 128 -> 1280.0m
        assert!((sampled - 1280.0).abs() < 1e-2, "sampled={}", sampled);

        // Daha yüksek zoom (z=1, x=1, y=1) öncelikli olmalı
        let grid1 = vec![420.0_f32; DEM_TILE_SIZE * DEM_TILE_SIZE];
        cache.insert_elevation_grid(1, 1, 1, grid1);
        let hi_res = cache
            .sample_elevation_m(-20.0, 20.0)
            .expect("should sample higher zoom tile");
        assert!((hi_res - 420.0).abs() < 1e-2, "hi_res={}", hi_res);

        // LRU kapasitesi 2 iken 3. tile eklendiğinde en az kullanılan çıkarılmalı
        let grid2 = vec![777.0_f32; DEM_TILE_SIZE * DEM_TILE_SIZE];
        cache.insert_elevation_grid(1, 0, 0, grid2);
        assert_eq!(cache.stats().0, 2);
    }
}
