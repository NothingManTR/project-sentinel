use crate::icons::{draw_icon, icon_button, Icon};
use crate::theme::GuiPalette;
use crate::widgets::{glass_frame, inline_stat, pane_toolbar};
use argus_core::i18n::t;
use argus_core::state::AppState;
use argus_core::types::ActiveView;
use eframe::egui::{
    self, Align2, Color32, ColorImage, CornerRadius, FontId, Pos2, Rect, RichText, ScrollArea,
    Stroke, TextEdit, TextureHandle, TextureOptions, Vec2,
};
use parking_lot::Mutex;
use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use tokio::sync::Semaphore;

const CACHE_TTL_SECS: u64 = 30;
const MAX_CONCURRENT_FETCHES: usize = 6;
const TILE_SURFACE: Color32 = Color32::from_rgb(11, 15, 22);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ContinentFilter {
    All,
    Europe,
    AsiaPacific,
    NorthAmerica,
}

impl ContinentFilter {
    fn label(self) -> &'static str {
        match self {
            ContinentFilter::All => t("Tümü", "All"),
            ContinentFilter::Europe => t("Avrupa", "Europe"),
            ContinentFilter::AsiaPacific => t("Asya-Pasifik", "Asia-Pacific"),
            ContinentFilter::NorthAmerica => t("K. Amerika", "N. America"),
        }
    }
}

fn classify_cam_continent(cam: &argus_core::types::CctvCamera) -> ContinentFilter {
    let reg = cam.region.to_lowercase();
    let src = cam.source.to_lowercase();
    if reg.contains("asia")
        || reg.contains("singapore")
        || reg.contains("hong kong")
        || reg.contains("tokyo")
        || reg.contains("taiwan")
        || src.contains("sg lta")
        || src.contains("hk td")
    {
        ContinentFilter::AsiaPacific
    } else if reg.contains("america")
        || reg.contains("austin")
        || reg.contains("texas")
        || reg.contains("california")
        || reg.contains("seattle")
        || reg.contains("new york")
        || src.contains("wsdot")
        || src.contains("caltrans")
        || src.contains("austin")
        || src.contains("us ")
    {
        ContinentFilter::NorthAmerica
    } else if reg.contains("europe")
        || reg.contains("avrupa")
        || reg.contains("london")
        || reg.contains("finland")
        || reg.contains("türkiye")
        || reg.contains("turkey")
        || reg.contains("istanbul")
        || src.contains("tfl")
        || src.contains("digitraffic")
    {
        ContinentFilter::Europe
    } else if cam.lon < -30.0 {
        ContinentFilter::NorthAmerica
    } else if cam.lon > 60.0 {
        ContinentFilter::AsiaPacific
    } else {
        ContinentFilter::Europe
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GridLayoutMode {
    TwoByTwo,
    ThreeByTwo,
    ThreeByThree,
}

impl GridLayoutMode {
    fn dims(self) -> (usize, usize) {
        match self {
            GridLayoutMode::TwoByTwo => (2, 2),
            GridLayoutMode::ThreeByTwo => (3, 2),
            GridLayoutMode::ThreeByThree => (3, 3),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum FetchStatus {
    Idle,
    Loading,
    Ready,
    Error(String),
}

struct CacheEntry {
    status: FetchStatus,
    fetched_at: Option<Instant>,
    pending_image: Option<ColorImage>,
    texture: Option<TextureHandle>,
}

impl Default for CacheEntry {
    fn default() -> Self {
        Self {
            status: FetchStatus::Idle,
            fetched_at: None,
            pending_image: None,
            texture: None,
        }
    }
}

struct CctvWallCache {
    client: reqwest::Client,
    semaphore: Arc<Semaphore>,
    entries: HashMap<String, CacheEntry>,
    search_query: String,
    source_filter: String,
    region_filter: String,
    continent_filter: ContinentFilter,
    grid_mode: GridLayoutMode,
    page: usize,
    inline_pip_cam: Option<usize>,
}

impl Default for CctvWallCache {
    fn default() -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(8))
            .user_agent("ArgusOSINT/4.0")
            .build()
            .unwrap_or_default();
        Self {
            client,
            semaphore: Arc::new(Semaphore::new(MAX_CONCURRENT_FETCHES)),
            entries: HashMap::new(),
            search_query: String::new(),
            source_filter: "ALL".to_string(),
            region_filter: "ALL".to_string(),
            continent_filter: ContinentFilter::All,
            grid_mode: GridLayoutMode::ThreeByTwo,
            page: 0,
            inline_pip_cam: None,
        }
    }
}

static CCTV_CACHE: OnceLock<Mutex<CctvWallCache>> = OnceLock::new();

fn cache() -> &'static Mutex<CctvWallCache> {
    CCTV_CACHE.get_or_init(|| Mutex::new(CctvWallCache::default()))
}

/// Accessor so external workspace shell can read the last PiP selection made in the wall.
#[allow(dead_code)]
pub fn active_pip_camera_idx() -> Option<usize> {
    cache().lock().inline_pip_cam
}

/// Pre-fetches the first page of multi-continent CCTV snapshots in background (e.g. during QA warmup)
/// and returns how many of the first 6 cameras already have ready GPU textures.
pub fn prewarm_cctv_page(ctx: &egui::Context, st: &AppState) -> usize {
    upload_pending_textures(ctx);
    let mut ready = 0usize;
    for cam in st.cctv_cameras.iter().take(6) {
        let key = if cam.id.is_empty() {
            cam.snapshot_url.as_str()
        } else {
            cam.id.as_str()
        };
        ensure_fetch(ctx, key, &cam.snapshot_url, false);
        let guard = cache().lock();
        if guard
            .entries
            .get(key)
            .is_some_and(|e| e.texture.is_some())
        {
            ready += 1;
        }
    }
    ready
}

fn ensure_fetch(ctx: &egui::Context, key: &str, url: &str, force: bool) {
    if url.trim().is_empty() {
        return;
    }

    let (client, semaphore) = {
        let mut guard = cache().lock();
        let client = guard.client.clone();
        let semaphore = guard.semaphore.clone();
        let entry = guard.entries.entry(key.to_string()).or_default();

        if entry.status == FetchStatus::Loading {
            return;
        }
        if !force {
            if let Some(ts) = entry.fetched_at {
                if ts.elapsed() < Duration::from_secs(CACHE_TTL_SECS) {
                    return;
                }
            }
        }
        entry.status = FetchStatus::Loading;
        (client, semaphore)
    };

    let Ok(handle) = tokio::runtime::Handle::try_current() else {
        let mut guard = cache().lock();
        if let Some(entry) = guard.entries.get_mut(key) {
            entry.status = FetchStatus::Error("Tokio runtime unavailable".to_string());
            entry.fetched_at = Some(Instant::now());
        }
        return;
    };

    let key_owned = key.to_string();
    let url_owned = url.to_string();
    let ctx_clone = ctx.clone();

    handle.spawn(async move {
        let Ok(_permit) = semaphore.acquire().await else {
            return;
        };

        let result: Result<ColorImage, String> = async {
            let resp = client
                .get(&url_owned)
                .send()
                .await
                .map_err(|e| format!("HTTP: {}", e))?;
            if !resp.status().is_success() {
                return Err(format!("HTTP {}", resp.status().as_u16()));
            }
            let bytes = resp.bytes().await.map_err(|e| format!("Read: {}", e))?;
            if bytes.is_empty() {
                return Err("Empty payload".to_string());
            }

            let decoded = tokio::task::spawn_blocking(move || {
                let img =
                    image::load_from_memory(&bytes).map_err(|e| format!("Decode: {}", e))?;
                let resized = if img.width() > 960 || img.height() > 540 {
                    img.thumbnail(960, 540)
                } else {
                    img
                };
                let rgba = resized.to_rgba8();
                let size = [rgba.width() as usize, rgba.height() as usize];
                Ok::<ColorImage, String>(ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()))
            })
            .await
            .map_err(|e| format!("Task: {}", e))??;

            Ok(decoded)
        }
        .await;

        {
            let mut guard = cache().lock();
            let entry = guard.entries.entry(key_owned).or_default();
            entry.fetched_at = Some(Instant::now());
            match result {
                Ok(img) => {
                    entry.pending_image = Some(img);
                    entry.status = FetchStatus::Ready;
                }
                Err(msg) => {
                    entry.status = FetchStatus::Error(msg);
                }
            }
        }
        ctx_clone.request_repaint();
    });
}

fn upload_pending_textures(ctx: &egui::Context) {
    let mut guard = cache().lock();
    for (key, entry) in guard.entries.iter_mut() {
        if let Some(img) = entry.pending_image.take() {
            if let Some(tex) = entry.texture.as_mut() {
                tex.set(img, TextureOptions::LINEAR);
            } else {
                let tex =
                    ctx.load_texture(format!("cctv_feed_{}", key), img, TextureOptions::LINEAR);
                entry.texture = Some(tex);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_feed_tile(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    key: &str,
    url: &str,
    cam_name: &str,
    cam_source: &str,
    cam_region: &str,
    desired_size: Vec2,
    is_pip: bool,
    p: &GuiPalette,
) -> (FetchStatus, Option<u64>, bool, bool) {
    ensure_fetch(ctx, key, url, false);

    let (rect, _) = ui.allocate_exact_size(desired_size, egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, CornerRadius::same(4), TILE_SURFACE);

    let (tex_id_size, status, age_secs) = {
        let guard = cache().lock();
        if let Some(entry) = guard.entries.get(key) {
            let tex_info = entry.texture.as_ref().map(|t| (t.id(), t.resolution_vec2()));
            let age = entry.fetched_at.map(|ts| ts.elapsed().as_secs());
            (tex_info, entry.status.clone(), age)
        } else {
            (None, FetchStatus::Idle, None)
        }
    };

    if let Some((tex_id, tex_size)) = tex_id_size {
        let aspect = if tex_size.y > 0.0 {
            tex_size.x / tex_size.y
        } else {
            16.0 / 9.0
        };
        let rect_aspect = rect.width() / rect.height().max(1.0);
        let draw_rect = if aspect > rect_aspect {
            let h = rect.width() / aspect;
            Rect::from_center_size(rect.center(), Vec2::new(rect.width(), h))
        } else {
            let w = rect.height() * aspect;
            Rect::from_center_size(rect.center(), Vec2::new(w, rect.height()))
        };
        painter.image(
            tex_id,
            draw_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        draw_icon(
            &painter,
            rect.center() - Vec2::new(0.0, 8.0),
            20.0,
            Icon::Camera,
            p.fg_muted,
        );
        let msg = match &status {
            FetchStatus::Loading | FetchStatus::Idle => t("Bağlanıyor...", "Connecting..."),
            FetchStatus::Error(err) => err.as_str(),
            FetchStatus::Ready => t("Hazır", "Ready"),
        };
        painter.text(
            rect.center() + Vec2::new(0.0, 12.0),
            Align2::CENTER_CENTER,
            msg,
            FontId::proportional(10.5),
            p.fg_muted,
        );
    }

    // Subtle top-left status dot + truncated camera name
    let dot_col = match &status {
        FetchStatus::Ready => p.green,
        FetchStatus::Loading | FetchStatus::Idle => p.yellow,
        FetchStatus::Error(_) => p.red,
    };
    let max_tag_w = (rect.width() - 52.0).max(60.0);
    let galley = painter.layout_no_wrap(
        cam_name.to_string(),
        FontId::proportional(10.5),
        p.fg_primary,
    );
    let label_w = galley.size().x.min(max_tag_w - 22.0);
    let tag_rect = Rect::from_min_size(
        Pos2::new(rect.left() + 6.0, rect.top() + 6.0),
        Vec2::new(label_w + 20.0, 18.0),
    );
    painter.rect_filled(tag_rect, CornerRadius::same(3), p.glass_fill(195));
    painter.circle_filled(
        Pos2::new(tag_rect.left() + 7.0, tag_rect.center().y),
        2.8,
        dot_col,
    );
    let text_clip = Rect::from_min_max(
        Pos2::new(tag_rect.left() + 13.0, tag_rect.top()),
        Pos2::new(tag_rect.right() - 4.0, tag_rect.bottom()),
    );
    ui.painter_at(text_clip).galley(
        Pos2::new(tag_rect.left() + 13.0, tag_rect.center().y - galley.size().y * 0.5),
        galley,
        p.fg_primary,
    );

    if let Some(secs) = age_secs {
        let age_rect = Rect::from_min_size(
            Pos2::new(rect.right() - 38.0, rect.top() + 6.0),
            Vec2::new(32.0, 18.0),
        );
        painter.rect_filled(age_rect, CornerRadius::same(3), p.glass_fill(185));
        painter.text(
            age_rect.center(),
            Align2::CENTER_CENTER,
            format!("{}s", secs),
            FontId::monospace(9.0),
            p.fg_secondary,
        );
    }

    // Bottom hover overlay for PiP & Map pin, or subtle always-visible region/source pill
    let mut toggle_pip = false;
    let mut focus_map = false;
    if ui.rect_contains_pointer(rect) || is_pip {
        let overlay_rect = Rect::from_min_max(
            Pos2::new(rect.left() + 1.0, rect.bottom() - 24.0),
            Pos2::new(rect.right() - 1.0, rect.bottom() - 1.0),
        );
        painter.rect_filled(overlay_rect, CornerRadius::same(3), p.glass_fill(215));
        let inner_rect = overlay_rect.shrink2(Vec2::new(6.0, 2.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(inner_rect), |ui| {
            ui.horizontal(|ui| {
                let reg_txt = if cam_region.is_empty() { cam_source } else { cam_region };
                ui.add(
                    egui::Label::new(RichText::new(reg_txt).size(10.5).color(p.fg_secondary))
                        .truncate(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icon_button(ui, Icon::Pin, "PiP", p.yellow, is_pip).clicked() {
                        toggle_pip = true;
                    }
                    if icon_button(ui, Icon::Target, t("Harita", "Map"), p.cyan, false).clicked() {
                        focus_map = true;
                    }
                });
            });
        });
    } else if !cam_region.is_empty() || !cam_source.is_empty() {
        let badge_txt = match (cam_source.trim().is_empty(), cam_region.trim().is_empty()) {
            (false, false) => format!("{} · {}", cam_source, cam_region),
            (false, true) => cam_source.to_string(),
            (true, false) => cam_region.to_string(),
            _ => String::new(),
        };
        let b_galley = painter.layout_no_wrap(badge_txt, FontId::proportional(9.5), p.fg_secondary);
        let max_bw = (rect.width() - 16.0).max(50.0);
        let bw = (b_galley.size().x + 12.0).min(max_bw);
        let b_rect = Rect::from_min_size(
            Pos2::new(rect.left() + 6.0, rect.bottom() - 23.0),
            Vec2::new(bw, 17.0),
        );
        painter.rect_filled(b_rect, CornerRadius::same(3), p.glass_fill(190));
        let clip_r = Rect::from_min_max(
            Pos2::new(b_rect.left() + 6.0, b_rect.top()),
            Pos2::new(b_rect.right() - 5.0, b_rect.bottom()),
        );
        ui.painter_at(clip_r).galley(
            Pos2::new(b_rect.left() + 6.0, b_rect.center().y - b_galley.size().y * 0.5),
            b_galley,
            p.fg_secondary,
        );
    }

    painter.rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(1.0, if is_pip { p.border_active } else { p.border_dim }),
        egui::StrokeKind::Inside,
    );

    (status, age_secs, toggle_pip, focus_map)
}

pub fn render_cctv_wall_view(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    st: &mut AppState,
    p: &GuiPalette,
) {
    upload_pending_textures(ctx);

    let mut sources = BTreeSet::new();
    let mut regions = BTreeSet::new();
    let mut src_counts: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    let mut eu_cnt = 0usize;
    let mut apac_cnt = 0usize;
    let mut na_cnt = 0usize;
    for cam in &st.cctv_cameras {
        if !cam.source.trim().is_empty() {
            sources.insert(cam.source.clone());
            *src_counts.entry(cam.source.clone()).or_insert(0) += 1;
        }
        if !cam.region.trim().is_empty() {
            regions.insert(cam.region.clone());
        }
        match classify_cam_continent(cam) {
            ContinentFilter::Europe => eu_cnt += 1,
            ContinentFilter::AsiaPacific => apac_cnt += 1,
            ContinentFilter::NorthAmerica => na_cnt += 1,
            ContinentFilter::All => {}
        }
    }

    let mut trigger_refresh = false;
    let (
        mut search_q,
        mut src_filter,
        mut reg_filter,
        mut cont_filter,
        mut grid_mode,
        mut page,
        mut pip_cam,
    ) = {
        let guard = cache().lock();
        (
            guard.search_query.clone(),
            guard.source_filter.clone(),
            guard.region_filter.clone(),
            guard.continent_filter,
            guard.grid_mode,
            guard.page,
            guard.inline_pip_cam,
        )
    };

    let q_lower = search_q.trim().to_lowercase();
    let filtered: Vec<(usize, argus_core::types::CctvCamera)> = st
        .cctv_cameras
        .iter()
        .enumerate()
        .filter(|(_, c)| {
            (cont_filter == ContinentFilter::All || classify_cam_continent(c) == cont_filter)
                && (src_filter == "ALL" || c.source == src_filter)
                && (reg_filter == "ALL" || c.region == reg_filter)
                && (q_lower.is_empty()
                    || c.name.to_lowercase().contains(&q_lower)
                    || c.region.to_lowercase().contains(&q_lower)
                    || c.source.to_lowercase().contains(&q_lower))
        })
        .map(|(i, c)| (i, c.clone()))
        .collect();

    let (base_cols, base_rows) = grid_mode.dims();
    let effective_cols = if ui.available_width() < 540.0 {
        base_cols.min(2)
    } else {
        base_cols
    };
    let per_page = (effective_cols * base_rows).max(1);
    let total_pages = filtered.len().max(1).div_ceil(per_page);
    if page >= total_pages {
        page = total_pages.saturating_sub(1);
    }

    // Single 28px Micro-Toolbar
    pane_toolbar(ui, p, |ui| {
        let avail_w = ui.available_width();
        ui.add(
            TextEdit::singleline(&mut search_q)
                .hint_text(t("Kamera ara...", "Search cam..."))
                .desired_width(if avail_w < 500.0 { 98.0 } else { 130.0 }),
        );

        egui::ComboBox::from_id_salt("cctv_source_filter")
            .selected_text(format!("{}: {}", t("Kaynak", "Src"), src_filter))
            .width(if avail_w < 500.0 { 78.0 } else { 92.0 })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut src_filter, "ALL".to_string(), "ALL");
                for s in &sources {
                    ui.selectable_value(&mut src_filter, s.clone(), s);
                }
            });

        if avail_w >= 540.0 {
            egui::ComboBox::from_id_salt("cctv_region_filter")
                .selected_text(format!("{}: {}", t("Bölge", "Reg"), reg_filter))
                .width(96.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut reg_filter, "ALL".to_string(), "ALL");
                    for r in &regions {
                        ui.selectable_value(&mut reg_filter, r.clone(), r);
                    }
                });
        }

        if ui
            .selectable_label(grid_mode == GridLayoutMode::TwoByTwo, "2x2")
            .clicked()
        {
            grid_mode = GridLayoutMode::TwoByTwo;
            page = 0;
        }
        if ui
            .selectable_label(grid_mode == GridLayoutMode::ThreeByTwo, "3x2")
            .clicked()
        {
            grid_mode = GridLayoutMode::ThreeByTwo;
            page = 0;
        }
        if ui
            .selectable_label(grid_mode == GridLayoutMode::ThreeByThree, "3x3")
            .clicked()
        {
            grid_mode = GridLayoutMode::ThreeByThree;
            page = 0;
        }

        if ui.small_button("<").clicked() && page > 0 {
            page -= 1;
        }
        ui.label(
            RichText::new(format!("{}/{}", page + 1, total_pages))
                .monospace()
                .size(11.0)
                .color(p.fg_secondary),
        );
        if ui.small_button(">").clicked() && page + 1 < total_pages {
            page += 1;
        }

        if icon_button(ui, Icon::Refresh, "", p.cyan, false).clicked() {
            trigger_refresh = true;
        }

        if avail_w >= 700.0 {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                inline_stat(ui, "CAM", &filtered.len().to_string(), p.cyan, p);
            });
        }
    });

    // Continent Filter Chips + Live Multi-Region Source Breakdown Bar
    let chip_bar_bg = Color32::from_rgba_unmultiplied(p.bg_panel.r(), p.bg_panel.g(), p.bg_panel.b(), 210);
    egui::Frame::new()
        .fill(chip_bar_bg)
        .inner_margin(egui::Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                for (cf, cnt) in [
                    (ContinentFilter::All, st.cctv_cameras.len()),
                    (ContinentFilter::Europe, eu_cnt),
                    (ContinentFilter::AsiaPacific, apac_cnt),
                    (ContinentFilter::NorthAmerica, na_cnt),
                ] {
                    let active = cont_filter == cf;
                    let fill = if active {
                        Color32::from_rgba_unmultiplied(p.cyan.r(), p.cyan.g(), p.cyan.b(), 36)
                    } else {
                        p.bg_surface
                    };
                    let stroke = Stroke::new(
                        1.0,
                        if active {
                            Color32::from_rgba_unmultiplied(p.cyan.r(), p.cyan.g(), p.cyan.b(), 160)
                        } else {
                            p.border_dim
                        },
                    );
                    let fg = if active { p.cyan } else { p.fg_secondary };
                    let btn = egui::Button::new(
                        RichText::new(format!("{} ({})", cf.label(), cnt))
                            .size(11.0)
                            .strong()
                            .color(fg),
                    )
                    .fill(fill)
                    .stroke(stroke)
                    .corner_radius(CornerRadius::same(12));
                    if ui.add(btn).clicked() {
                        cont_filter = cf;
                        page = 0;
                    }
                }

                if ui.available_width() >= 220.0 && !src_counts.is_empty() {
                    ui.separator();
                    for (src, cnt) in src_counts.iter().take(6) {
                        let is_src = src_filter == *src;
                        let badge_col = if is_src { p.yellow } else { p.fg_muted };
                        let b = egui::Button::new(
                            RichText::new(format!("{} {}", src, cnt))
                                .monospace()
                                .size(10.0)
                                .color(badge_col),
                        )
                        .fill(if is_src { p.bg_highlight } else { Color32::TRANSPARENT })
                        .stroke(Stroke::new(1.0, p.border_dim))
                        .corner_radius(CornerRadius::same(4));
                        if ui.add(b).clicked() {
                            src_filter = if is_src {
                                "ALL".to_string()
                            } else {
                                src.clone()
                            };
                            page = 0;
                        }
                    }
                }
            });
        });
    ui.add_space(4.0);

    if st.cctv_cameras.is_empty() {
        ui.centered_and_justified(|ui| {
            ui.label(
                RichText::new(t(
                    "CCTV kamera akışı bekleniyor...",
                    "Awaiting public CCTV feed synchronization...",
                ))
                .size(12.0)
                .color(p.fg_muted),
            );
        });
        let mut guard = cache().lock();
        guard.search_query = search_q;
        guard.source_filter = src_filter;
        guard.region_filter = reg_filter;
        guard.continent_filter = cont_filter;
        guard.grid_mode = grid_mode;
        guard.page = page;
        guard.inline_pip_cam = pip_cam;
        return;
    }

    let start = page * per_page;
    let end = (start + per_page).min(filtered.len());
    let visible = &filtered[start..end];

    if trigger_refresh {
        for (_, cam) in visible {
            let key = if cam.id.is_empty() {
                cam.snapshot_url.as_str()
            } else {
                cam.id.as_str()
            };
            ensure_fetch(ctx, key, &cam.snapshot_url, true);
        }
    }

    let mut focus_coords: Option<(f64, f64)> = None;

    ScrollArea::vertical()
        .id_salt("cctv_wall_grid_scroll")
        .show(ui, |ui| {
            if visible.is_empty() {
                ui.add_space(16.0);
                ui.label(
                    RichText::new(t(
                        "Filtreyle eşleşen kamera yok.",
                        "No cameras match the current filter.",
                    ))
                    .color(p.fg_muted),
                );
                return;
            }

            let avail_w = ui.available_width().max(240.0);
            let gap = 6.0;
            let tile_w = ((avail_w - gap * ((effective_cols as f32) - 1.0))
                / (effective_cols as f32))
                .max(130.0);
            let tile_h = (tile_w * 9.0 / 16.0).clamp(84.0, 260.0);

            for row_chunk in visible.chunks(effective_cols) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for (orig_idx, cam) in row_chunk {
                        let is_pip = pip_cam == Some(*orig_idx);
                        let key = if cam.id.is_empty() {
                            cam.snapshot_url.as_str()
                        } else {
                            cam.id.as_str()
                        };
                        let (_, _, toggle_pip, focus_map) = render_feed_tile(
                            ui,
                            ctx,
                            key,
                            &cam.snapshot_url,
                            &cam.name,
                            &cam.source,
                            &cam.region,
                            Vec2::new(tile_w, tile_h),
                            is_pip,
                            p,
                        );
                        if toggle_pip {
                            pip_cam = if is_pip { None } else { Some(*orig_idx) };
                        }
                        if focus_map {
                            focus_coords = Some((cam.lat, cam.lon));
                        }
                    }
                });
                ui.add_space(gap);
            }
        });

    if let Some((lat, lon)) = focus_coords {
        st.map_center_lat = lat;
        st.map_center_lon = lon;
        st.map_zoom = 13.0;
        st.show_cctv_layer = true;
        st.active_view = ActiveView::Geoint;
    }

    if let Some(idx) = pip_cam {
        if idx < st.cctv_cameras.len() {
            let mut open = true;
            egui::Window::new(t("CCTV Canlı PiP", "CCTV Live PiP"))
                .id(egui::Id::unique("cctv_wall_inline_pip"))
                .open(&mut open)
                .default_size([320.0, 220.0])
                .resizable(true)
                .frame(glass_frame(p, 232))
                .show(ctx, |ui| {
                    render_cctv_pip_card(ui, ctx, st, idx, p);
                });
            if !open {
                pip_cam = None;
            }
        } else {
            pip_cam = None;
        }
    }

    {
        let mut guard = cache().lock();
        guard.search_query = search_q;
        guard.source_filter = src_filter;
        guard.region_filter = reg_filter;
        guard.continent_filter = cont_filter;
        guard.grid_mode = grid_mode;
        guard.page = page;
        guard.inline_pip_cam = pip_cam;
    }
}

pub fn render_cctv_pip_card(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    st: &mut AppState,
    cam_idx: usize,
    p: &GuiPalette,
) {
    upload_pending_textures(ctx);

    let Some(cam) = st.cctv_cameras.get(cam_idx).cloned() else {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
            draw_icon(ui.painter(), r.center(), 13.0, Icon::Camera, p.fg_muted);
            ui.label(
                RichText::new(t(
                    "Seçili CCTV akışı mevcut değil.",
                    "Selected CCTV feed is unavailable.",
                ))
                .size(11.5)
                .color(p.fg_muted),
            );
        });
        return;
    };

    let key = if cam.id.is_empty() {
        cam.snapshot_url.as_str()
    } else {
        cam.id.as_str()
    };

    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            ui.add(
                egui::Label::new(
                    RichText::new(&cam.name)
                        .strong()
                        .size(12.0)
                        .color(p.fg_primary),
                )
                .truncate(),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icon_button(ui, Icon::Refresh, "", p.cyan, false).clicked() {
                    ensure_fetch(ctx, key, &cam.snapshot_url, true);
                }
                if icon_button(ui, Icon::Target, t("Harita", "Map"), p.yellow, false).clicked() {
                    st.map_center_lat = cam.lat;
                    st.map_center_lon = cam.lon;
                    st.map_zoom = 13.0;
                    st.show_cctv_layer = true;
                    st.active_view = ActiveView::Geoint;
                }
            });
        });

        ui.add_space(3.0);
        let w = ui.available_width().max(180.0);
        let h = (w * 9.0 / 16.0).clamp(100.0, 240.0);
        let (status, age_secs, _, focus_map) = render_feed_tile(
            ui,
            ctx,
            key,
            &cam.snapshot_url,
            &cam.name,
            &cam.source,
            &cam.region,
            Vec2::new(w, h),
            false,
            p,
        );
        if focus_map {
            st.map_center_lat = cam.lat;
            st.map_center_lon = cam.lon;
            st.map_zoom = 13.0;
            st.show_cctv_layer = true;
            st.active_view = ActiveView::Geoint;
        }

        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!(
                    "{} | {:.3}, {:.3}",
                    if cam.region.is_empty() { "-" } else { &cam.region },
                    cam.lat,
                    cam.lon
                ))
                .monospace()
                .size(10.0)
                .color(p.fg_muted),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (status_label, col) = match status {
                    FetchStatus::Ready => (
                        format!("{} ({}s)", t("CANLI", "LIVE"), age_secs.unwrap_or(0)),
                        p.green,
                    ),
                    FetchStatus::Loading | FetchStatus::Idle => {
                        (t("SENKRON", "SYNCING").to_string(), p.yellow)
                    }
                    FetchStatus::Error(ref e) => (format!("ERR: {}", e), p.red),
                };
                ui.label(RichText::new(status_label).monospace().size(10.0).color(col));
            });
        });
    });
}
