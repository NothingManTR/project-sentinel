use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use image::ImageEncoder;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::Semaphore;

pub const RAINVIEWER_MAX_ZOOM: u8 = 7;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum BasemapStyle {
    #[default]
    EsriDarkHybrid = 0,
    OsmTacticalDark = 1,
    EsriSatelliteHybrid = 2,
    OpenTopoRelief = 3,
    VectorOnly = 4,
    NasaBlackMarble = 5,
    NasaViirsTrueColor = 6,
    EoxS2Cloudless = 7,
}

impl BasemapStyle {
    pub fn all() -> [BasemapStyle; 8] {
        [
            Self::EsriDarkHybrid,
            Self::OsmTacticalDark,
            Self::EsriSatelliteHybrid,
            Self::OpenTopoRelief,
            Self::VectorOnly,
            Self::NasaBlackMarble,
            Self::NasaViirsTrueColor,
            Self::EoxS2Cloudless,
        ]
    }

    pub fn slug(self) -> &'static str {
        match self {
            Self::EsriDarkHybrid => "esri_dark_hybrid",
            Self::OsmTacticalDark => "osm_tactical_dark",
            Self::EsriSatelliteHybrid => "esri_sat_hybrid",
            Self::OpenTopoRelief => "open_topo_relief",
            Self::VectorOnly => "vector",
            Self::NasaBlackMarble => "nasa_black_marble",
            Self::NasaViirsTrueColor => "nasa_viirs_truecolor",
            Self::EoxS2Cloudless => "eox_s2_cloudless",
        }
    }

    pub fn label(self) -> &'static str {
        use argus_core::i18n::t;
        match self {
            Self::EsriDarkHybrid => t("Esri Karanlık", "Esri Dark"),
            Self::OsmTacticalDark => t("OSM Taktik", "OSM Dark"),
            Self::EsriSatelliteHybrid => t("Uydu Hibrit", "Satellite"),
            Self::OpenTopoRelief => t("Topo Rölyef", "Topo"),
            Self::VectorOnly => t("Vektör", "Vector"),
            Self::NasaBlackMarble => t("NASA Gece", "NASA Black Marble"),
            Self::NasaViirsTrueColor => t("NASA VIIRS", "NASA VIIRS"),
            Self::EoxS2Cloudless => t("S2 Bulutsuz", "EOX S2 Cloudless"),
        }
    }

    pub fn max_zoom(self) -> u8 {
        match self {
            Self::EsriDarkHybrid => 16,
            Self::OsmTacticalDark => 18,
            Self::EsriSatelliteHybrid => 18,
            Self::OpenTopoRelief => 17,
            Self::VectorOnly => 18,
            Self::NasaBlackMarble => 8,
            Self::NasaViirsTrueColor => 9,
            Self::EoxS2Cloudless => 14,
        }
    }

    pub fn tile_url(self, z: u8, x: u32, y: u32) -> Option<String> {
        match self {
            Self::EsriDarkHybrid => Some(format!(
                "https://server.arcgisonline.com/ArcGIS/rest/services/Canvas/World_Dark_Gray_Base/MapServer/tile/{}/{}/{}",
                z, y, x
            )),
            Self::OsmTacticalDark => Some(format!(
                "https://tile.openstreetmap.org/{}/{}/{}.png",
                z, x, y
            )),
            Self::EsriSatelliteHybrid => Some(format!(
                "https://server.arcgisonline.com/ArcGIS/rest/services/World_Imagery/MapServer/tile/{}/{}/{}",
                z, y, x
            )),
            Self::OpenTopoRelief => Some(format!(
                "https://a.tile.opentopomap.org/{}/{}/{}.png",
                z, x, y
            )),
            Self::VectorOnly => None,
            Self::NasaBlackMarble => Some(format!(
                "https://gibs.earthdata.nasa.gov/wmts/epsg3857/best/VIIRS_Black_Marble/default/default/GoogleMapsCompatible_Level8/{}/{}/{}.png",
                z, y, x
            )),
            Self::NasaViirsTrueColor => Some(format!(
                "https://gibs.earthdata.nasa.gov/wmts/epsg3857/best/VIIRS_SNPP_CorrectedReflectance_TrueColor/default/default/GoogleMapsCompatible_Level9/{}/{}/{}.jpg",
                z, y, x
            )),
            Self::EoxS2Cloudless => Some(format!(
                "https://tiles.maps.eox.at/wmts/1.0.0/s2cloudless-2024_3857/default/GoogleMapsCompatible/{}/{}/{}.jpg",
                z, y, x
            )),
        }
    }

    pub fn overlay_url(self, z: u8, x: u32, y: u32) -> Option<String> {
        match self {
            Self::EsriDarkHybrid => Some(format!(
                "https://services.arcgisonline.com/ArcGIS/rest/services/Canvas/World_Dark_Gray_Reference/MapServer/tile/{}/{}/{}",
                z, y, x
            )),
            Self::EsriSatelliteHybrid => Some(format!(
                "https://services.arcgisonline.com/ArcGIS/rest/services/Reference/World_Boundaries_and_Places/MapServer/tile/{}/{}/{}",
                z, y, x
            )),
            Self::OsmTacticalDark
            | Self::OpenTopoRelief
            | Self::VectorOnly
            | Self::NasaBlackMarble
            | Self::NasaViirsTrueColor
            | Self::EoxS2Cloudless => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TileKey {
    pub style: BasemapStyle,
    pub z: u8,
    pub x: u32,
    pub y: u32,
}

struct DecodedTile {
    key: TileKey,
    image: Option<ColorImage>,
}

/// Asenkron disk + GPU LRU slippy-tile önbellek yöneticisi (UI iş parçacığını asla bloklamaz)
pub struct TileCacheManager {
    pub rainviewer: RainViewerOverlayCache,
    textures: HashMap<TileKey, TextureHandle>,
    order: VecDeque<TileKey>,
    inflight: HashSet<TileKey>,
    failed: HashSet<TileKey>,
    rx: Receiver<DecodedTile>,
    tx: Sender<DecodedTile>,
    client: reqwest::Client,
    sem: Arc<Semaphore>,
    disk_root: PathBuf,
    cap: usize,
}

impl Default for TileCacheManager {
    fn default() -> Self {
        Self::new()
    }
}

fn cache_root_dir(subdir: &str) -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_CACHE_HOME") {
        let trimmed = xdg.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed).join("argus-osint").join(subdir);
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
        .join(subdir)
}

impl TileCacheManager {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        let disk_root = cache_root_dir("tiles");

        // CartoDB "API KEY REQUIRED" ile zehirlenmiş eski disk önbelleğini başlangıçta otomatik temizle
        let _ = std::fs::remove_dir_all(disk_root.join("carto_dark"));

        let client = reqwest::Client::builder()
            .user_agent("ProjectSentinel-ARGUS-OSINT/3.0 (C4ISR Desktop)")
            .timeout(std::time::Duration::from_secs(9))
            .build()
            .unwrap_or_default();

        Self {
            rainviewer: RainViewerOverlayCache::new_with_client(client.clone()),
            textures: HashMap::new(),
            order: VecDeque::new(),
            inflight: HashSet::new(),
            failed: HashSet::new(),
            rx,
            tx,
            client,
            sem: Arc::new(Semaphore::new(8)),
            disk_root,
            cap: 320,
        }
    }

    #[allow(dead_code)]
    pub fn stats(&self) -> (usize, usize, usize) {
        (self.textures.len(), self.inflight.len(), self.failed.len())
    }

    /// Arka plandan gelen dekode edilmiş tile'ları GPU dokusuna yükler.
    pub fn poll_uploads(&mut self, ctx: &egui::Context) -> bool {
        let mut uploaded = false;
        while let Ok(msg) = self.rx.try_recv() {
            self.inflight.remove(&msg.key);
            if let Some(img) = msg.image {
                if self.order.len() >= self.cap {
                    if let Some(old) = self.order.pop_front() {
                        self.textures.remove(&old);
                    }
                }
                let handle = ctx.load_texture(
                    format!(
                        "tile:{}:{}:{}:{}",
                        msg.key.style.slug(),
                        msg.key.z,
                        msg.key.x,
                        msg.key.y
                    ),
                    img,
                    TextureOptions::LINEAR,
                );
                self.textures.insert(msg.key, handle);
                self.order.push_back(msg.key);
                uploaded = true;
            } else {
                self.failed.insert(msg.key);
            }
        }
        uploaded |= self.rainviewer.poll_uploads(ctx);
        uploaded
    }

    pub fn get_texture(&self, key: &TileKey) -> Option<&TextureHandle> {
        self.textures.get(key)
    }

    #[inline]
    pub fn is_cached(&self, key: &TileKey) -> bool {
        self.textures.contains_key(key)
    }

    /// Eksik bir tile varsa arka plan işçi görevini başlatır (disk önbelleği -> HTTP).
    pub fn request_tile(&mut self, key: TileKey, ctx: &egui::Context) {
        if key.style == BasemapStyle::VectorOnly
            || self.textures.contains_key(&key)
            || self.inflight.contains(&key)
            || self.failed.contains(&key)
        {
            return;
        }
        let Some(url) = key.style.tile_url(key.z, key.x, key.y) else {
            return;
        };
        let overlay_url = key.style.overlay_url(key.z, key.x, key.y);
        self.inflight.insert(key);

        let tx = self.tx.clone();
        let client = self.client.clone();
        let sem = Arc::clone(&self.sem);
        let disk_path = self
            .disk_root
            .join(key.style.slug())
            .join(key.z.to_string())
            .join(key.x.to_string())
            .join(format!("{}.png", key.y));
        let repaint_ctx = ctx.clone();

        tokio::spawn(async move {
            let _permit = sem.acquire().await.ok();

            let mut decoded_rgba: Option<image::RgbaImage> = None;

            // 1. Disk önbelleği kontrolü (PNG/JPEG/WebP otomatik algılama)
            if let Ok(cached_bytes) = tokio::fs::read(&disk_path).await {
                decoded_rgba = decode_tile_image_bytes(&cached_bytes);
            }

            // 2. HTTP üzerinden getir (+ gerekiyorsa referans katmanını birleştir)
            if decoded_rgba.is_none() {
                if let Some(base_bytes) = fetch_image_bytes(&client, &url).await {
                    if let Some(mut rgba) = decode_tile_image_bytes(&base_bytes) {
                        let mut disk_bytes = base_bytes;

                        if let Some(ov_url) = overlay_url {
                            if let Some(ov_bytes) = fetch_image_bytes(&client, &ov_url).await {
                                if let Some(ov_rgba) = decode_tile_image_bytes(&ov_bytes) {
                                    alpha_composite_rgba(&mut rgba, &ov_rgba);
                                    if let Some(encoded) = encode_rgba_png(&rgba) {
                                        disk_bytes = encoded;
                                    }
                                }
                            }
                        }

                        if let Some(parent) = disk_path.parent() {
                            let _ = tokio::fs::create_dir_all(parent).await;
                        }
                        let _ = tokio::fs::write(&disk_path, &disk_bytes).await;
                        decoded_rgba = Some(rgba);
                    }
                }
            }

            let final_image = decoded_rgba.map(|mut rgba| {
                if key.style == BasemapStyle::OsmTacticalDark {
                    transform_osm_tactical_dark(&mut rgba);
                }
                let size = [rgba.width() as usize, rgba.height() as usize];
                ColorImage::from_rgba_unmultiplied(size, rgba.as_raw())
            });

            let _ = tx.send(DecodedTile {
                key,
                image: final_image,
            });
            repaint_ctx.request_repaint();
        });
    }

    /// Çocuk tile yüklenirken pürüzsüz görünüm için üst zoom seviyesinden en yakın mevcut tile + UV dilimini döndürür.
    pub fn find_parent_fallback(&self, key: TileKey) -> Option<(&TextureHandle, egui::Rect)> {
        let mut z = key.z;
        let mut x = key.x;
        let mut y = key.y;
        let mut u0 = 0.0_f32;
        let mut v0 = 0.0_f32;
        let mut scale = 1.0_f32;
        for _ in 0..10 {
            if z == 0 {
                break;
            }
            let qx = (x & 1) as f32;
            let qy = (y & 1) as f32;
            u0 = u0 * 0.5 + qx * 0.5;
            v0 = v0 * 0.5 + qy * 0.5;
            scale *= 0.5;
            z -= 1;
            x >>= 1;
            y >>= 1;
            let pkey = TileKey {
                style: key.style,
                z,
                x,
                y,
            };
            if let Some(tex) = self.textures.get(&pkey) {
                let uv = egui::Rect::from_min_max(
                    egui::Pos2::new(u0, v0),
                    egui::Pos2::new(u0 + scale, v0 + scale),
                );
                return Some((tex, uv));
            }
        }
        None
    }

    #[allow(dead_code)]
    pub fn request_rainviewer_tile(
        &mut self,
        host: &str,
        path: &str,
        z: u8,
        x: u32,
        y: u32,
        ctx: &egui::Context,
    ) {
        self.rainviewer.request_tile(host, path, z, x, y, ctx);
    }

    #[allow(dead_code)]
    pub fn get_rainviewer_texture(&self, path: &str, z: u8, x: u32, y: u32) -> Option<&TextureHandle> {
        self.rainviewer.get_texture(path, z, x, y)
    }

    #[allow(dead_code)]
    pub fn find_rainviewer_parent_fallback(
        &self,
        path: &str,
        z: u8,
        x: u32,
        y: u32,
    ) -> Option<(&TextureHandle, egui::Rect)> {
        self.rainviewer.find_parent_fallback(path, z, x, y)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RainViewerTileKey {
    pub path: String,
    pub z: u8,
    pub x: u32,
    pub y: u32,
}

struct DecodedRainViewerTile {
    key: RainViewerTileKey,
    image: Option<ColorImage>,
    permanent_fail: bool,
}

#[inline]
pub fn clamp_tile_coords(z: u8, x: u32, y: u32, max_zoom: u8) -> (u8, u32, u32) {
    let cz = z.min(max_zoom);
    let shift = z.saturating_sub(cz).min(31);
    let max_coord = (1u32 << cz).saturating_sub(1);
    ((cz), (x >> shift).min(max_coord), (y >> shift).min(max_coord))
}

/// RainViewer dinamik radar katmanı URL üreticisi (`max_zoom = 7` sınırına göre ölçekler).
pub fn rainviewer_tile_url(host: &str, path: &str, z: u8, x: u32, y: u32) -> Option<String> {
    let host_clean = host.trim().trim_end_matches('/');
    let path_clean = path.trim().trim_end_matches('/');
    if host_clean.is_empty() || path_clean.is_empty() {
        return None;
    }
    let (cz, cx, cy) = clamp_tile_coords(z, x, y, RAINVIEWER_MAX_ZOOM);
    let slash_path = if path_clean.starts_with('/') {
        path_clean.to_string()
    } else {
        format!("/{}", path_clean)
    };
    Some(format!(
        "{}{}/256/{}/{}/{}/2/1_1.png",
        host_clean, slash_path, cz, cx, cy
    ))
}

fn sanitize_frame_slug(path: &str) -> String {
    path.trim_matches('/')
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// RainViewer radar karoları için hız-dostu asenkron disk + GPU LRU önbelleği (`max_zoom = 7`).
pub struct RainViewerOverlayCache {
    textures: HashMap<RainViewerTileKey, TextureHandle>,
    order: VecDeque<RainViewerTileKey>,
    inflight: HashSet<RainViewerTileKey>,
    failed: HashSet<RainViewerTileKey>,
    rx: Receiver<DecodedRainViewerTile>,
    tx: Sender<DecodedRainViewerTile>,
    client: reqwest::Client,
    sem: Arc<Semaphore>,
    disk_root: PathBuf,
    cap: usize,
    rate_limited_until_secs: Arc<AtomicU64>,
}

impl Default for RainViewerOverlayCache {
    fn default() -> Self {
        Self::new()
    }
}

impl RainViewerOverlayCache {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .user_agent("ProjectSentinel-ARGUS-OSINT/3.0 (C4ISR Desktop)")
            .timeout(std::time::Duration::from_secs(9))
            .build()
            .unwrap_or_default();
        Self::new_with_client(client)
    }

    fn new_with_client(client: reqwest::Client) -> Self {
        let (tx, rx) = mpsc::channel();
        let disk_root = cache_root_dir("rainviewer");
        Self::cleanup_stale_disk_frames(&disk_root, 3 * 3600);
        Self {
            textures: HashMap::new(),
            order: VecDeque::new(),
            inflight: HashSet::new(),
            failed: HashSet::new(),
            rx,
            tx,
            client,
            sem: Arc::new(Semaphore::new(4)),
            disk_root,
            cap: 192,
            rate_limited_until_secs: Arc::new(AtomicU64::new(0)),
        }
    }

    fn cleanup_stale_disk_frames(disk_root: &PathBuf, max_age_secs: u64) {
        let Ok(entries) = std::fs::read_dir(disk_root) else {
            return;
        };
        let now = SystemTime::now();
        for entry in entries.flatten() {
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if meta.is_dir() {
                if let Ok(modified) = meta.modified() {
                    if let Ok(age) = now.duration_since(modified) {
                        if age.as_secs() > max_age_secs {
                            let _ = std::fs::remove_dir_all(entry.path());
                        }
                    }
                }
            }
        }
    }

    #[allow(dead_code)]
    pub fn stats(&self) -> (usize, usize, usize) {
        (self.textures.len(), self.inflight.len(), self.failed.len())
    }

    pub fn poll_uploads(&mut self, ctx: &egui::Context) -> bool {
        let mut uploaded = false;
        while let Ok(msg) = self.rx.try_recv() {
            self.inflight.remove(&msg.key);
            if let Some(img) = msg.image {
                if self.order.len() >= self.cap {
                    if let Some(old) = self.order.pop_front() {
                        self.textures.remove(&old);
                    }
                }
                let handle = ctx.load_texture(
                    format!(
                        "rv:{}:{}:{}:{}",
                        sanitize_frame_slug(&msg.key.path),
                        msg.key.z,
                        msg.key.x,
                        msg.key.y
                    ),
                    img,
                    TextureOptions::LINEAR,
                );
                self.textures.insert(msg.key.clone(), handle);
                self.order.push_back(msg.key);
                uploaded = true;
            } else if msg.permanent_fail {
                self.failed.insert(msg.key);
            }
        }
        uploaded
    }

    pub fn get_texture(&self, path: &str, z: u8, x: u32, y: u32) -> Option<&TextureHandle> {
        if z > RAINVIEWER_MAX_ZOOM {
            return None;
        }
        let key = RainViewerTileKey {
            path: path.trim().trim_end_matches('/').to_string(),
            z,
            x,
            y,
        };
        self.textures.get(&key)
    }

    pub fn request_tile(
        &mut self,
        host: &str,
        path: &str,
        z: u8,
        x: u32,
        y: u32,
        ctx: &egui::Context,
    ) {
        let norm_path = path.trim().trim_end_matches('/');
        let (cz, cx, cy) = clamp_tile_coords(z, x, y, RAINVIEWER_MAX_ZOOM);
        let key = RainViewerTileKey {
            path: norm_path.to_string(),
            z: cz,
            x: cx,
            y: cy,
        };
        if self.textures.contains_key(&key)
            || self.inflight.contains(&key)
            || self.failed.contains(&key)
        {
            return;
        }
        let Some(url) = rainviewer_tile_url(host, norm_path, cz, cx, cy) else {
            return;
        };

        self.inflight.insert(key.clone());

        let tx = self.tx.clone();
        let client = self.client.clone();
        let sem = Arc::clone(&self.sem);
        let rate_limited_until = Arc::clone(&self.rate_limited_until_secs);
        let disk_path = self
            .disk_root
            .join(sanitize_frame_slug(norm_path))
            .join(cz.to_string())
            .join(cx.to_string())
            .join(format!("{}.png", cy));
        let repaint_ctx = ctx.clone();

        tokio::spawn(async move {
            let _permit = sem.acquire().await.ok();

            let mut decoded_rgba: Option<image::RgbaImage> = None;
            if let Ok(cached_bytes) = tokio::fs::read(&disk_path).await {
                decoded_rgba = decode_tile_image_bytes(&cached_bytes);
            }

            let mut permanent_fail = false;
            if decoded_rgba.is_none() {
                let now = now_unix_secs();
                if now >= rate_limited_until.load(Ordering::Relaxed) {
                    if let Ok(resp) = client.get(&url).send().await {
                        let status = resp.status();
                        if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
                            rate_limited_until.store(now + 15, Ordering::Relaxed);
                        } else if status == reqwest::StatusCode::NOT_FOUND
                            || status == reqwest::StatusCode::NO_CONTENT
                        {
                            permanent_fail = true;
                        } else if status.is_success()
                            && content_type_allows_image_decode(resp.headers())
                        {
                            if let Ok(bytes) = resp.bytes().await {
                                if let Some(rgba) = decode_tile_image_bytes(&bytes) {
                                    if let Some(parent) = disk_path.parent() {
                                        let _ = tokio::fs::create_dir_all(parent).await;
                                    }
                                    let _ = tokio::fs::write(&disk_path, &bytes).await;
                                    decoded_rgba = Some(rgba);
                                }
                            }
                        }
                    }
                }
            }

            let final_image = decoded_rgba.map(|rgba| {
                let size = [rgba.width() as usize, rgba.height() as usize];
                ColorImage::from_rgba_unmultiplied(size, rgba.as_raw())
            });

            let _ = tx.send(DecodedRainViewerTile {
                key,
                image: final_image,
                permanent_fail,
            });
            repaint_ctx.request_repaint();
        });
    }

    /// Hem yükleme sırasında hem de `z > 7` yakınlaştırmalarında en yakın üst radar karosunu + UV dilimini döndürür.
    pub fn find_parent_fallback(
        &self,
        path: &str,
        z: u8,
        x: u32,
        y: u32,
    ) -> Option<(&TextureHandle, egui::Rect)> {
        let norm_path = path.trim().trim_end_matches('/');
        let mut cz = z;
        let mut cx = x;
        let mut cy = y;
        let mut u0 = 0.0_f32;
        let mut v0 = 0.0_f32;
        let mut scale = 1.0_f32;

        for _ in 0..12 {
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
            if cz <= RAINVIEWER_MAX_ZOOM {
                let pkey = RainViewerTileKey {
                    path: norm_path.to_string(),
                    z: cz,
                    x: cx,
                    y: cy,
                };
                if let Some(tex) = self.textures.get(&pkey) {
                    let uv = egui::Rect::from_min_max(
                        egui::Pos2::new(u0, v0),
                        egui::Pos2::new(u0 + scale, v0 + scale),
                    );
                    return Some((tex, uv));
                }
            }
        }
        None
    }

    #[allow(dead_code)]
    pub fn prune_unused_frames(&mut self, active_paths: &[&str]) {
        self.textures
            .retain(|k, _| active_paths.contains(&k.path.as_str()));
        self.order
            .retain(|k| active_paths.contains(&k.path.as_str()));
        self.failed
            .retain(|k| active_paths.contains(&k.path.as_str()));
    }
}

pub fn content_type_is_image(headers: &reqwest::header::HeaderMap) -> bool {
    headers
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|ct| ct.trim().to_ascii_lowercase().starts_with("image/"))
}

pub fn content_type_allows_image_decode(headers: &reqwest::header::HeaderMap) -> bool {
    if content_type_is_image(headers) {
        return true;
    }
    match headers
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
    {
        None => true,
        Some(ct) => {
            let lower = ct.trim().to_ascii_lowercase();
            lower.starts_with("application/octet-stream")
                || lower.starts_with("binary/octet-stream")
        }
    }
}

pub fn decode_tile_image_bytes(bytes: &[u8]) -> Option<image::RgbaImage> {
    if bytes.is_empty() {
        return None;
    }
    if let Ok(img) = image::load_from_memory(bytes) {
        return Some(img.to_rgba8());
    }
    for fmt in [
        image::ImageFormat::Png,
        image::ImageFormat::Jpeg,
        image::ImageFormat::WebP,
    ] {
        if let Ok(img) = image::load_from_memory_with_format(bytes, fmt) {
            return Some(img.to_rgba8());
        }
    }
    None
}

async fn fetch_image_bytes(client: &reqwest::Client, url: &str) -> Option<Vec<u8>> {
    let resp = client.get(url).send().await.ok()?;
    if !resp.status().is_success() || !content_type_allows_image_decode(resp.headers()) {
        return None;
    }
    resp.bytes().await.ok().map(|b| b.to_vec())
}

fn encode_rgba_png(rgba: &image::RgbaImage) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let encoder = image::codecs::png::PngEncoder::new(&mut out);
    encoder
        .write_image(
            rgba.as_raw(),
            rgba.width(),
            rgba.height(),
            image::ExtendedColorType::Rgba8,
        )
        .ok()?;
    Some(out)
}

/// RGBA üst katmanı (referans etiketleri) alt harita dokusu üzerine alfa-harmanlar.
pub fn alpha_composite_rgba(base: &mut image::RgbaImage, overlay: &image::RgbaImage) {
    let w = base.width().min(overlay.width());
    let h = base.height().min(overlay.height());
    for y in 0..h {
        for x in 0..w {
            let ov = *overlay.get_pixel(x, y);
            let oa = ov[3];
            if oa == 0 {
                continue;
            }
            let bp = base.get_pixel_mut(x, y);
            if oa == 255 {
                *bp = ov;
                continue;
            }
            let a = oa as f32 / 255.0;
            let inv = 1.0 - a;
            bp[0] = (ov[0] as f32 * a + bp[0] as f32 * inv)
                .round()
                .clamp(0.0, 255.0) as u8;
            bp[1] = (ov[1] as f32 * a + bp[1] as f32 * inv)
                .round()
                .clamp(0.0, 255.0) as u8;
            bp[2] = (ov[2] as f32 * a + bp[2] as f32 * inv)
                .round()
                .clamp(0.0, 255.0) as u8;
            bp[3] = bp[3].max(oa);
        }
    }
}

/// OpenStreetMap standart gündüz karolarını kalibre edilmiş Obsidian Koyu Arduvaz rampasına dönüştürür:
/// - Okyanus/Su: `#090f18` koyu okyanus
/// - Kara: `#111823` koyu arduvaz
/// - Ara sokaklar: `#1e293b`
/// - Otoyollar / ana arterler: `#334155`
/// - Etiketler / sınırlar: `#94a3b8`..`#cbd5e1` okunabilir gümüş-arduvaz
///
/// Algısal parlaklık `L = 0.2126*r + 0.7152*g + 0.0722*b` ve en fazla %10 doygunluğu azaltılmış
/// kroma ipucu kullanır; doğrudan RGB ters çevirme yapmadığı için neon yapaylıkları engeller.
pub fn transform_osm_tactical_dark(img: &mut image::RgbaImage) {
    for px in img.pixels_mut() {
        let [r, g, b, a] = px.0;
        if a == 0 {
            continue;
        }
        let rf = r as f32 / 255.0;
        let gf = g as f32 / 255.0;
        let bf = b as f32 / 255.0;
        let luma = 0.2126 * rf + 0.7152 * gf + 0.0722 * bf;
        let inv = (1.0 - luma).clamp(0.0, 1.0);
        let max_c = rf.max(gf).max(bf);
        let min_c = rf.min(gf).min(bf);
        let sat = max_c - min_c;

        // En fazla %10 doygunluğu azaltılmış orijinal kroma ipucu
        let cr = (rf - luma) * 0.10 * 255.0;
        let cg = (gf - luma) * 0.10 * 255.0;
        let cb = (bf - luma) * 0.10 * 255.0;

        let (base_r, base_g, base_b) =
            if b > r.saturating_add(16) && g > r.saturating_add(8) && luma > 0.42 {
                // Okyanus / Su kütlesi -> #090f18
                let depth = ((inv - 0.12) * 14.0).clamp(-2.0, 4.0);
                (9.0 + depth, 15.0 + depth, 24.0 + depth * 1.2)
            } else if luma < 0.48 {
                // Koyu yer etiketleri, demiryolları, sınır çizgileri -> #94a3b8..#cbd5e1
                let t = ((inv - 0.52) / 0.48).clamp(0.0, 1.0);
                (118.0 + t * 88.0, 134.0 + t * 84.0, 156.0 + t * 76.0)
            } else if sat > 0.12 && r > b {
                // Ana yollar / otoyollar -> #334155 (neon pembe/camgöbeği yok)
                let t = (inv * 1.4).clamp(0.0, 1.0);
                (44.0 + t * 14.0, 56.0 + t * 16.0, 74.0 + t * 18.0)
            } else if luma >= 0.975 && sat < 0.04 {
                // Beyaz ara sokaklar -> #1e293b
                (30.0, 41.0, 59.0)
            } else if g > r.saturating_add(10) && g > b.saturating_add(4) {
                // Parklar / yeşil alanlar -> soluk arduvaz-yeşil
                (15.0, 24.0, 28.0)
            } else {
                // Kara (#111823) ve kentsel yapı blokları -> inv ile yumuşak rampa
                let t = (inv / 0.45).clamp(0.0, 1.0);
                (17.0 + t * 11.0, 24.0 + t * 14.0, 35.0 + t * 18.0)
            };

        px.0 = [
            (base_r + cr).round().clamp(0.0, 255.0) as u8,
            (base_g + cg).round().clamp(0.0, 255.0) as u8,
            (base_b + cb).round().clamp(0.0, 255.0) as u8,
            a,
        ];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};

    #[test]
    fn test_basemap_urls_have_no_cartodb() {
        for style in BasemapStyle::all() {
            if let Some(u) = style.tile_url(5, 18, 12) {
                assert!(!u.contains("cartocdn"), "unexpected cartocdn url: {}", u);
            }
            if let Some(u) = style.overlay_url(5, 18, 12) {
                assert!(!u.contains("cartocdn"), "unexpected cartocdn overlay: {}", u);
            }
        }
        assert_eq!(BasemapStyle::default(), BasemapStyle::EsriDarkHybrid);
    }

    #[test]
    fn test_osm_tactical_dark_pixel_transform() {
        // 5 piksel: [Okyanus, Kara, Beyaz Sokak, Koyu Etiket, Pembe Otoyol]
        let mut img = RgbaImage::from_fn(5, 1, |x, _| match x {
            0 => Rgba([170, 211, 223, 255]), // OSM Ocean
            1 => Rgba([242, 239, 233, 255]), // OSM Land
            2 => Rgba([255, 255, 255, 255]), // OSM Road
            3 => Rgba([25, 25, 25, 255]),    // OSM Dark Label
            _ => Rgba([232, 146, 162, 255]), // OSM Motorway (salmon/pink)
        });
        transform_osm_tactical_dark(&mut img);

        let ocean = img.get_pixel(0, 0).0;
        let land = img.get_pixel(1, 0).0;
        let road = img.get_pixel(2, 0).0;
        let label = img.get_pixel(3, 0).0;
        let hwy = img.get_pixel(4, 0).0;

        // Okyanus koyu okyanus (#090f18 civarı) ve mavi baskın
        assert!(ocean[2] > ocean[0] && ocean[2] <= 50, "ocean={:?}", ocean);
        // Kara koyu arduvaz (#111823 civarı)
        assert!(land[0] <= 32 && land[1] <= 36 && land[2] <= 48, "land={:?}", land);
        // Beyaz sokak karadan daha açık arduvaz (#1e293b)
        assert!(road[0] > land[0] && road[2] > land[2], "road={:?}", road);
        // Koyu etiket parlak ve okunabilir olmalı
        assert!(label[0] > 180 && label[1] > 190 && label[2] > 200, "label={:?}", label);
        // Otoyol neon camgöbeği/pembe patlaması olmadan sakin arduvaz (#334155 civarı) olmalı
        let hwy_spread = hwy[0].max(hwy[1]).max(hwy[2]) - hwy[0].min(hwy[1]).min(hwy[2]);
        assert!(hwy_spread <= 35 && hwy[2] >= 65 && hwy[2] <= 105, "hwy={:?}", hwy);
    }

    #[test]
    fn test_alpha_composite_rgba() {
        let mut base = RgbaImage::from_pixel(2, 2, Rgba([20, 30, 40, 255]));
        let mut overlay = RgbaImage::from_pixel(2, 2, Rgba([0, 0, 0, 0]));
        overlay.put_pixel(0, 0, Rgba([220, 230, 240, 255]));
        overlay.put_pixel(1, 0, Rgba([200, 100, 50, 128]));

        alpha_composite_rgba(&mut base, &overlay);

        assert_eq!(base.get_pixel(0, 0).0, [220, 230, 240, 255]);
        assert_eq!(base.get_pixel(0, 1).0, [20, 30, 40, 255]);
        let blended = base.get_pixel(1, 0).0;
        assert!(blended[0] > 100 && blended[0] < 130, "blended={:?}", blended);
    }

    #[test]
    fn test_new_eo_basemaps_and_jpeg_png_decoding() {
        assert_eq!(BasemapStyle::all().len(), 8);
        assert_eq!(BasemapStyle::NasaBlackMarble.max_zoom(), 8);
        assert_eq!(BasemapStyle::NasaViirsTrueColor.max_zoom(), 9);
        assert_eq!(BasemapStyle::EoxS2Cloudless.max_zoom(), 14);

        let bm = BasemapStyle::NasaBlackMarble.tile_url(5, 18, 12).unwrap();
        assert!(bm.contains("VIIRS_Black_Marble") && bm.ends_with("/5/12/18.png"));
        let viirs = BasemapStyle::NasaViirsTrueColor.tile_url(6, 30, 20).unwrap();
        assert!(viirs.contains("VIIRS_SNPP_CorrectedReflectance_TrueColor") && viirs.ends_with("/6/20/30.jpg"));
        let eox = BasemapStyle::EoxS2Cloudless.tile_url(10, 500, 300).unwrap();
        assert!(eox.contains("s2cloudless-2024_3857") && eox.ends_with("/10/300/500.jpg"));

        // Verify PNG & JPEG encode/decode cleanly via decode_tile_image_bytes
        let sample = RgbaImage::from_pixel(4, 4, Rgba([42, 128, 210, 255]));
        let png_bytes = encode_rgba_png(&sample).unwrap();
        let decoded_png = decode_tile_image_bytes(&png_bytes).unwrap();
        assert_eq!(decoded_png.get_pixel(0, 0).0, [42, 128, 210, 255]);

        let mut jpg_bytes = Vec::new();
        let rgb = image::DynamicImage::ImageRgba8(sample).to_rgb8();
        let mut cursor = std::io::Cursor::new(&mut jpg_bytes);
        rgb.write_to(&mut cursor, image::ImageFormat::Jpeg).unwrap();
        let decoded_jpg = decode_tile_image_bytes(&jpg_bytes).unwrap();
        assert_eq!(decoded_jpg.dimensions(), (4, 4));
    }

    #[test]
    fn test_rainviewer_url_and_zoom_clamping() {
        let u = rainviewer_tile_url(
            "https://tilecache.rainviewer.com/",
            "/v2/radar/1700000000",
            5,
            18,
            12,
        )
        .unwrap();
        assert_eq!(
            u,
            "https://tilecache.rainviewer.com/v2/radar/1700000000/256/5/18/12/2/1_1.png"
        );

        // z=9 -> clamped to z=7 with parent coordinates (x>>2, y>>2)
        let clamped = rainviewer_tile_url(
            "https://tilecache.rainviewer.com",
            "v2/radar/1700000000",
            9,
            256,
            128,
        )
        .unwrap();
        assert_eq!(
            clamped,
            "https://tilecache.rainviewer.com/v2/radar/1700000000/256/7/64/32/2/1_1.png"
        );
    }

    #[test]
    fn test_content_type_allows_image_and_octet_stream() {
        let mut hdrs = reqwest::header::HeaderMap::new();
        assert!(content_type_allows_image_decode(&hdrs));
        hdrs.insert(
            reqwest::header::CONTENT_TYPE,
            "image/jpeg".parse().unwrap(),
        );
        assert!(content_type_is_image(&hdrs));
        assert!(content_type_allows_image_decode(&hdrs));

        hdrs.insert(
            reqwest::header::CONTENT_TYPE,
            "application/octet-stream".parse().unwrap(),
        );
        assert!(!content_type_is_image(&hdrs));
        assert!(content_type_allows_image_decode(&hdrs));

        hdrs.insert(
            reqwest::header::CONTENT_TYPE,
            "text/html; charset=utf-8".parse().unwrap(),
        );
        assert!(!content_type_allows_image_decode(&hdrs));
    }
}
