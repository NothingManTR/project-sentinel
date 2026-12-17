use crate::icons::{draw_icon, Icon};
use crate::map::HybridMapWidget;
use crate::theme::GuiPalette;
use crate::views::cctv_wall::{active_pip_camera_idx, render_cctv_pip_card, render_cctv_wall_view};
use crate::views::cockpit::render_cockpit_pip;
use crate::views::GuiLocalState;
use crate::widgets::PhotoTextureCache;
use argus_core::i18n::t;
use argus_core::state::AppState;
use argus_core::theme::SensorOptics;
use argus_core::types::ActiveView;
use argus_runtime::ArgusController;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, HighlightState, Id, Margin, Pos2, Rect, Response,
    RichText, Role, Sense, Stroke, Ui, Vec2, Visuals, WidgetInfo, WidgetText,
};
use egui_tiles::{
    Behavior, Container, Linear, LinearDir, SimplificationOptions, TabState, Tile, TileId, Tiles,
    Tree, UiResponse,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PaneKind {
    SpatialMap,
    AirRadar,
    MaritimeFleet,
    SigintSpectrum,
    SatPolar,
    OsintIntel,
    TelegramNews,
    CiiGeopolitics,
    CyberMasint,
    CyberRecon,
    MasintSensors,
    CctvWall,
    OntologyGraph,
    AchWorkbench,
    TacticalNotepad,
    ToolsSunCalc,
    PfdCockpit,
    SensorOps,
}

impl PaneKind {
    pub fn all() -> &'static [PaneKind] {
        &[
            PaneKind::SpatialMap,
            PaneKind::AirRadar,
            PaneKind::MaritimeFleet,
            PaneKind::SigintSpectrum,
            PaneKind::SatPolar,
            PaneKind::TelegramNews,
            PaneKind::CiiGeopolitics,
            PaneKind::OsintIntel,
            PaneKind::CyberRecon,
            PaneKind::MasintSensors,
            PaneKind::CctvWall,
            PaneKind::OntologyGraph,
            PaneKind::AchWorkbench,
            PaneKind::TacticalNotepad,
            PaneKind::ToolsSunCalc,
            PaneKind::PfdCockpit,
            PaneKind::SensorOps,
        ]
    }

    pub fn title(self) -> &'static str {
        match self {
            PaneKind::SpatialMap => t("GEOINT Harita (2D/3D)", "GEOINT Map (2D/3D)"),
            PaneKind::AirRadar => t("Hava (ADS-B)", "Air (ADS-B)"),
            PaneKind::MaritimeFleet => t("Deniz (AIS)", "Sea (AIS)"),
            PaneKind::SigintSpectrum => "SIGINT / SDR",
            PaneKind::SatPolar => t("Uydu / SGP4", "Sat / SGP4"),
            PaneKind::OsintIntel => "OSINT / CII-32",
            PaneKind::TelegramNews => t("Telegram (35+) & Haberler", "Telegram (35+) & News"),
            PaneKind::CiiGeopolitics => t("CII-32 Jeopolitik", "CII-32 Geopolitics"),
            PaneKind::CyberMasint => t("Siber & MASINT", "Cyber & MASINT"),
            PaneKind::CyberRecon => t("Siber / LEI", "Cyber / LEI"),
            PaneKind::MasintSensors => t("MASINT / Afet", "MASINT / Seismic"),
            PaneKind::CctvWall => t("Global CCTV Duvarı", "Global CCTV Wall"),
            PaneKind::OntologyGraph => t("Ontoloji Grafiği", "Ontology Graph"),
            PaneKind::AchWorkbench => t("ACH Vaka Masası", "ACH Workbench"),
            PaneKind::TacticalNotepad => t("Taktik Notlar", "Tactical Notes"),
            PaneKind::ToolsSunCalc => t("Araçlar / SunCalc", "Tools / SunCalc"),
            PaneKind::PfdCockpit => t("PFD Kokpit", "PFD Cockpit"),
            PaneKind::SensorOps => t("Sensör Ops", "Sensor Ops"),
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            PaneKind::SpatialMap => Icon::Globe,
            PaneKind::AirRadar => Icon::Radar,
            PaneKind::MaritimeFleet => Icon::Naval,
            PaneKind::SigintSpectrum => Icon::Spectrum,
            PaneKind::SatPolar => Icon::Satellite,
            PaneKind::OsintIntel | PaneKind::TelegramNews => Icon::Osint,
            PaneKind::CiiGeopolitics => Icon::Globe,
            PaneKind::CyberMasint | PaneKind::CyberRecon => Icon::Cyber,
            PaneKind::MasintSensors => Icon::Seismic,
            PaneKind::CctvWall => Icon::Camera,
            PaneKind::OntologyGraph => Icon::Graph,
            PaneKind::AchWorkbench => Icon::Briefcase,
            PaneKind::TacticalNotepad => Icon::Osint,
            PaneKind::ToolsSunCalc => Icon::Compass,
            PaneKind::PfdCockpit => Icon::Cockpit,
            PaneKind::SensorOps => Icon::Cpu,
        }
    }

    pub fn to_active_view(self) -> ActiveView {
        match self {
            PaneKind::SpatialMap => ActiveView::Geoint,
            PaneKind::AirRadar => ActiveView::AirTracks,
            PaneKind::MaritimeFleet => ActiveView::SeaTracks,
            PaneKind::SigintSpectrum => ActiveView::Sigint,
            PaneKind::SatPolar => ActiveView::Satint,
            PaneKind::OsintIntel | PaneKind::TelegramNews | PaneKind::CiiGeopolitics => {
                ActiveView::Osint
            }
            PaneKind::CyberMasint | PaneKind::CyberRecon => ActiveView::Cyberint,
            PaneKind::MasintSensors => ActiveView::Masint,
            PaneKind::CctvWall => ActiveView::Masint,
            PaneKind::OntologyGraph => ActiveView::Graph,
            PaneKind::AchWorkbench => ActiveView::Workbench,
            PaneKind::TacticalNotepad => ActiveView::Notepad,
            PaneKind::ToolsSunCalc => ActiveView::Calculator,
            PaneKind::PfdCockpit => ActiveView::Cockpit,
            PaneKind::SensorOps => ActiveView::SystemOps,
        }
    }

    pub fn from_active_view(v: ActiveView) -> Self {
        match v {
            ActiveView::Dashboard | ActiveView::Geoint => PaneKind::SpatialMap,
            ActiveView::AirTracks => PaneKind::AirRadar,
            ActiveView::SeaTracks => PaneKind::MaritimeFleet,
            ActiveView::Sigint => PaneKind::SigintSpectrum,
            ActiveView::Osint => PaneKind::OsintIntel,
            ActiveView::Cyberint => PaneKind::CyberRecon,
            ActiveView::Satint => PaneKind::SatPolar,
            ActiveView::Masint => PaneKind::MasintSensors,
            ActiveView::Notepad => PaneKind::TacticalNotepad,
            ActiveView::Calculator => PaneKind::ToolsSunCalc,
            ActiveView::Cockpit => PaneKind::PfdCockpit,
            ActiveView::Graph => PaneKind::OntologyGraph,
            ActiveView::Workbench => PaneKind::AchWorkbench,
            ActiveView::SystemOps => PaneKind::SensorOps,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkspacePreset {
    GothamCommand,
    TheatreFullMap,
    JointAirSea,
    SigintSpaceLab,
    AnalystDesk,
}

impl WorkspacePreset {
    pub fn all() -> &'static [WorkspacePreset] {
        &[
            WorkspacePreset::GothamCommand,
            WorkspacePreset::JointAirSea,
            WorkspacePreset::SigintSpaceLab,
            WorkspacePreset::TheatreFullMap,
            WorkspacePreset::AnalystDesk,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            WorkspacePreset::GothamCommand => t("Harita", "Map"),
            WorkspacePreset::JointAirSea => "Radar",
            WorkspacePreset::SigintSpaceLab => "SIGINT",
            WorkspacePreset::TheatreFullMap => t("İstihbarat", "Intel"),
            WorkspacePreset::AnalystDesk => t("Analiz", "Analyst"),
        }
    }

    pub fn next(self) -> Self {
        match self {
            WorkspacePreset::GothamCommand => WorkspacePreset::JointAirSea,
            WorkspacePreset::JointAirSea => WorkspacePreset::SigintSpaceLab,
            WorkspacePreset::SigintSpaceLab => WorkspacePreset::TheatreFullMap,
            WorkspacePreset::TheatreFullMap => WorkspacePreset::AnalystDesk,
            WorkspacePreset::AnalystDesk => WorkspacePreset::GothamCommand,
        }
    }
}

pub struct WorkspaceState {
    pub tree: Tree<PaneKind>,
    pub preset: WorkspacePreset,
    pub show_cockpit_pip: bool,
    pub show_cctv_pip: bool,
    pub cctv_pip_idx: usize,
    pub harita_drawer_open: bool,
    pub harita_drawer_tab: usize,
    last_cctv_inline_pip: Option<usize>,
    last_workspace_rect: Option<Rect>,
    last_map_rect: Option<Rect>,
}

impl Default for WorkspaceState {
    fn default() -> Self {
        Self::new()
    }
}

impl WorkspaceState {
    pub fn new() -> Self {
        let preset = WorkspacePreset::GothamCommand;
        let tree = build_preset_tree(preset);
        Self {
            tree,
            preset,
            show_cockpit_pip: false,
            show_cctv_pip: false,
            cctv_pip_idx: 0,
            harita_drawer_open: false,
            harita_drawer_tab: 0,
            last_cctv_inline_pip: None,
            last_workspace_rect: None,
            last_map_rect: None,
        }
    }

    pub fn workspace_rect(&self) -> Option<Rect> {
        self.last_workspace_rect
    }

    pub fn apply_preset(&mut self, preset: WorkspacePreset, map: &mut HybridMapWidget) {
        self.preset = preset;
        self.tree = build_preset_tree(preset);
        self.last_map_rect = None;
        match preset {
            WorkspacePreset::GothamCommand => {
                map.mode_3d = false;
                self.show_cockpit_pip = false;
            }
            WorkspacePreset::TheatreFullMap => {
                self.show_cockpit_pip = false;
                self.show_cctv_pip = false;
            }
            WorkspacePreset::JointAirSea => {
                map.mode_3d = false;
                self.show_cockpit_pip = true;
            }
            WorkspacePreset::SigintSpaceLab => {
                map.mode_3d = true;
            }
            WorkspacePreset::AnalystDesk => {
                self.show_cockpit_pip = false;
                self.show_cctv_pip = false;
            }
        }
    }

    pub fn focus_or_open_pane(&mut self, kind: PaneKind) {
        let existing = self.tree.tiles.iter().find_map(|(&id, tile)| match tile {
            Tile::Pane(p) if *p == kind => Some(id),
            _ => None,
        });

        if existing.is_some() {
            self.tree
                .make_active(|_, tile| matches!(tile, Tile::Pane(p) if *p == kind));
            return;
        }

        let new_id = self.tree.tiles.insert_pane(kind);

        let existing_tabs_id = self.tree.tiles.iter().find_map(|(&id, tile)| {
            if matches!(tile, Tile::Container(Container::Tabs(_))) {
                Some(id)
            } else {
                None
            }
        });

        if let Some(tabs_id) = existing_tabs_id {
            if let Some(Tile::Container(Container::Tabs(tabs))) = self.tree.tiles.get_mut(tabs_id) {
                tabs.children.push(new_id);
                tabs.set_active(new_id);
            }
        } else if let Some(root_id) = self.tree.root {
            let root_is_map = matches!(
                self.tree.tiles.get(root_id),
                Some(Tile::Pane(PaneKind::SpatialMap))
            );
            if root_is_map && kind != PaneKind::SpatialMap {
                let bottom_tabs = self.tree.tiles.insert_tab_tile(vec![new_id]);
                let split = self.tree.tiles.insert_container(Linear::new_binary(
                    LinearDir::Vertical,
                    [root_id, bottom_tabs],
                    0.60,
                ));
                self.tree.root = Some(split);
            } else {
                let tabs_root = self.tree.tiles.insert_tab_tile(vec![root_id, new_id]);
                self.tree.root = Some(tabs_root);
            }
        } else {
            self.tree.root = Some(new_id);
        }

        self.tree
            .make_active(|_, tile| matches!(tile, Tile::Pane(p) if *p == kind));
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &mut self,
        ui: &mut Ui,
        ctx: &egui::Context,
        ctrl: &ArgusController,
        st: &mut AppState,
        map: &mut HybridMapWidget,
        photos: &mut PhotoTextureCache,
        local: &mut GuiLocalState,
        p: &GuiPalette,
    ) {
        self.last_workspace_rect = Some(ui.max_rect());
        self.last_map_rect = None;
        let optics = st.sensor_optics;
        let mut behavior = ArgusTileBehavior {
            ctx,
            ctrl,
            st,
            map,
            photos,
            local,
            p,
            optics,
            last_map_rect: &mut self.last_map_rect,
        };
        self.tree.ui(&mut behavior, ui);
    }

    pub fn render_floating_pips(
        &mut self,
        ctx: &egui::Context,
        st: &mut AppState,
        p: &GuiPalette,
    ) {
        // Sync inline PiP pin from CCTV Wall when user clicks "Open PiP"
        let inline_pip = active_pip_camera_idx();
        if inline_pip != self.last_cctv_inline_pip {
            self.last_cctv_inline_pip = inline_pip;
            if let Some(idx) = inline_pip {
                self.cctv_pip_idx = idx;
                self.show_cctv_pip = true;
            }
        }

        let screen = ctx.content_rect();
        let ws_rect = self.last_workspace_rect.unwrap_or(screen);
        let is_obsidian = st.sensor_optics == SensorOptics::Graphite;

        let hud_bg = if is_obsidian {
            Color32::from_rgba_unmultiplied(0x0b, 0x0f, 0x16, 228)
        } else {
            p.glass_fill(228)
        };
        let hud_border = if is_obsidian {
            Color32::from_rgb(0x1c, 0x25, 0x33)
        } else {
            p.border_dim
        };
        let hud_accent = if is_obsidian {
            Color32::from_rgb(0x38, 0xbd, 0xf8)
        } else {
            p.cyan
        };
        let hud_fg = if is_obsidian {
            Color32::from_rgb(0xe6, 0xed, 0xf5)
        } else {
            p.fg_primary
        };
        let hud_muted = if is_obsidian {
            Color32::from_rgb(0x64, 0x74, 0x8b)
        } else {
            p.fg_muted
        };

        let hud_frame = egui::Frame::new()
            .fill(hud_bg)
            .stroke(Stroke::new(1.0, hud_border))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::symmetric(6, 5));

        if self.show_cockpit_pip {
            let pip_w = 328.0_f32;
            let pip_h = 176.0_f32;

            // In Air/Sea split layout, anchor inside the map pane's bottom-right so it never overlaps tables
            let anchor_bounds = if self.preset == WorkspacePreset::JointAirSea {
                self.last_map_rect.unwrap_or(ws_rect)
            } else {
                ws_rect
            };
            let right_edge = anchor_bounds.right() - 12.0;
            let bottom_edge = (screen.bottom() - 34.0).min(anchor_bounds.bottom() - 10.0);
            let default_pos = Pos2::new(
                (right_edge - pip_w - 8.0).clamp(anchor_bounds.left() + 10.0, (right_edge - pip_w).max(12.0)),
                (bottom_edge - pip_h - 38.0).clamp(screen.top() + 48.0, (bottom_edge - pip_h).max(48.0)),
            );

            let mut close_clicked = false;
            egui::Window::new(t("PFD KOKPİT", "PFD COCKPIT"))
                .id(Id::unique("floating_cockpit_pip_v3"))
                .title_bar(false)
                .frame(hud_frame)
                .default_pos(default_pos)
                .default_size(Vec2::new(pip_w, pip_h))
                .min_size(Vec2::new(pip_w, pip_h))
                .max_size(Vec2::new(360.0, 224.0))
                .resizable(true)
                .collapsible(false)
                .show(ctx, |ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 2.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("PFD / TCAS")
                                .monospace()
                                .strong()
                                .size(10.0)
                                .color(hud_accent),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if close_x_button(ui, hud_muted, hud_fg) {
                                close_clicked = true;
                            }
                        });
                    });
                    render_cockpit_pip(ui, st, p);
                });
            if close_clicked {
                self.show_cockpit_pip = false;
            }
        }

        if self.show_cctv_pip {
            if !st.cctv_cameras.is_empty() && self.cctv_pip_idx >= st.cctv_cameras.len() {
                self.cctv_pip_idx = 0;
            }
            let pip_w = 300.0_f32;
            let pip_h = 185.0_f32;
            let default_pos = Pos2::new(
                (ws_rect.left() + 12.0).max(16.0),
                (screen.bottom() - pip_h - 34.0).max(screen.top() + 48.0),
            );
            let mut close_clicked = false;
            egui::Window::new(t("CANLI CCTV PiP", "LIVE CCTV PiP"))
                .id(Id::unique("floating_cctv_pip_v3"))
                .title_bar(false)
                .frame(hud_frame)
                .default_pos(default_pos)
                .default_size(Vec2::new(pip_w, pip_h))
                .min_size(Vec2::new(260.0, 165.0))
                .max_size(Vec2::new(380.0, 260.0))
                .resizable(true)
                .collapsible(false)
                .show(ctx, |ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(5.0, 3.0);
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
                        draw_icon(ui.painter(), r.center(), 11.5, Icon::Camera, hud_accent);
                        let cam_tot = st.cctv_cameras.len();
                        let tag = if cam_tot == 0 {
                            "CCTV 0/0".to_string()
                        } else {
                            format!("CCTV {}/{}", self.cctv_pip_idx + 1, cam_tot)
                        };
                        ui.label(RichText::new(tag).monospace().strong().size(10.5).color(hud_fg));
                        if cam_tot > 1 {
                            if ghost_mini_btn(ui, t("Önceki", "Prev"), hud_muted, hud_fg) {
                                self.cctv_pip_idx =
                                    self.cctv_pip_idx.checked_sub(1).unwrap_or(cam_tot - 1);
                            }
                            if ghost_mini_btn(ui, t("Sonraki", "Next"), hud_muted, hud_fg) {
                                self.cctv_pip_idx = (self.cctv_pip_idx + 1) % cam_tot;
                            }
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if close_x_button(ui, hud_muted, hud_fg) {
                                close_clicked = true;
                            }
                        });
                    });
                    render_cctv_pip_card(ui, ctx, st, self.cctv_pip_idx, p);
                });
            if close_clicked {
                self.show_cctv_pip = false;
            }
        }
    }

    /// Floating glass bottom-center pill (`SIGINT / Akış`) + optional 220px collapsible drawer in `Harita` mode.
    pub fn render_harita_drawer(
        &mut self,
        ctx: &egui::Context,
        ctrl: &ArgusController,
        st: &mut AppState,
        local: &mut GuiLocalState,
        p: &GuiPalette,
    ) {
        if self.preset != WorkspacePreset::GothamCommand {
            return;
        }
        let ws_rect = self.last_workspace_rect.unwrap_or_else(|| ctx.content_rect());
        let is_obsidian = st.sensor_optics == SensorOptics::Graphite;
        let glass_bg = if is_obsidian {
            Color32::from_rgba_unmultiplied(0x0b, 0x0f, 0x16, 234)
        } else {
            p.glass_fill(234)
        };
        let border_col = if is_obsidian {
            Color32::from_rgb(0x1c, 0x25, 0x33)
        } else {
            p.border_dim
        };
        let accent = if is_obsidian {
            Color32::from_rgb(0x38, 0xbd, 0xf8)
        } else {
            p.cyan
        };
        let fg_bright = if is_obsidian {
            Color32::from_rgb(0xe6, 0xed, 0xf5)
        } else {
            p.fg_primary
        };
        let fg_muted = if is_obsidian {
            Color32::from_rgb(0x64, 0x74, 0x8b)
        } else {
            p.fg_muted
        };

        if !self.harita_drawer_open {
            let pill_pos = Pos2::new(ws_rect.center().x, ws_rect.bottom() - 11.0);
            egui::Area::new(Id::unique("harita_bottom_pill_v4"))
                .order(egui::Order::Middle)
                .pivot(Align2::CENTER_BOTTOM)
                .fixed_pos(pill_pos)
                .show(ctx, |ui| {
                    let frame = egui::Frame::new()
                        .fill(glass_bg)
                        .stroke(Stroke::new(1.0, border_col))
                        .corner_radius(CornerRadius::same(14))
                        .inner_margin(Margin::symmetric(14, 4));
                    let resp = frame
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);
                                let (ir, _) = ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
                                draw_icon(ui.painter(), ir.center(), 11.5, Icon::Spectrum, accent);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(t("SIGINT / Akış", "SIGINT / Feed"))
                                            .size(11.5)
                                            .strong()
                                            .color(fg_bright),
                                    )
                                    .selectable(false),
                                );
                                // Crisp vector up-chevron
                                let (cr, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                                let c = cr.center();
                                let chev = Stroke::new(1.4, accent);
                                ui.painter().line_segment(
                                    [Pos2::new(c.x - 3.5, c.y + 1.5), Pos2::new(c.x, c.y - 2.0)],
                                    chev,
                                );
                                ui.painter().line_segment(
                                    [Pos2::new(c.x, c.y - 2.0), Pos2::new(c.x + 3.5, c.y + 1.5)],
                                    chev,
                                );
                            });
                        })
                        .response
                        .interact(Sense::click());
                    if resp.hovered() {
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        self.harita_drawer_open = true;
                    }
                });
            return;
        }

        let drawer_w = (ws_rect.width() - 24.0).clamp(480.0, 1140.0);
        let drawer_h = 220.0_f32.min((ws_rect.height() - 100.0).max(160.0));
        let drawer_rect = Rect::from_min_size(
            Pos2::new(
                ws_rect.center().x - drawer_w * 0.5,
                (ws_rect.bottom() - drawer_h - 40.0).max(ws_rect.top() + 56.0),
            ),
            Vec2::new(drawer_w, drawer_h),
        );

        egui::Area::new(Id::unique("harita_bottom_drawer_v4"))
            .order(egui::Order::Middle)
            .fixed_pos(drawer_rect.left_top())
            .show(ctx, |ui| {
                ui.set_min_size(drawer_rect.size());
                ui.set_max_size(drawer_rect.size());
                let frame = egui::Frame::new()
                    .fill(glass_bg)
                    .stroke(Stroke::new(1.0, border_col))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(10, 6));
                frame.show(ui, |ui| {
                    ui.set_min_width(drawer_w - 22.0);
                    ui.set_max_width(drawer_w - 22.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);
                        for (idx, lbl) in [
                            (0usize, "SIGINT / SDR"),
                            (1, t("Telegram & Haber", "Telegram & News")),
                            (2, "CCTV"),
                            (3, t("Hava", "Air")),
                            (4, t("Deniz", "Sea")),
                            (5, t("Uydu", "Sat")),
                        ] {
                            let act = self.harita_drawer_tab == idx;
                            let btn = egui::Button::new(
                                RichText::new(lbl)
                                    .size(11.0)
                                    .strong()
                                    .color(if act { accent } else { fg_muted }),
                            )
                            .fill(if act {
                                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 28)
                            } else {
                                Color32::TRANSPARENT
                            })
                            .stroke(Stroke::NONE)
                            .corner_radius(CornerRadius::same(5));
                            if ui.add(btn).clicked() {
                                self.harita_drawer_tab = idx;
                            }
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if close_x_button(ui, fg_muted, fg_bright) {
                                self.harita_drawer_open = false;
                            }
                        });
                    });
                    ui.separator();
                    let body_h = (drawer_h - 42.0).max(110.0);
                    ui.allocate_ui(Vec2::new(drawer_w - 22.0, body_h), |ui| {
                        match self.harita_drawer_tab {
                            0 => crate::views::sigint::render_sigint_view(ui, ctx, ctrl, st, local, p),
                            1 => crate::views::osint::render_telegram_news_pane(ui, st, local, p),
                            2 => render_cctv_wall_view(ui, ctx, st, p),
                            3 => crate::views::air_tracks::render_air_tracks_view(ui, st, local, p),
                            4 => crate::views::sea_tracks::render_sea_tracks_view(ui, st, local, p),
                            _ => crate::views::satint::render_satint_view(ui, st, local, p),
                        }
                    });
                });
            });
    }
}

fn close_x_button(ui: &mut Ui, muted: Color32, bright: Color32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let col = if resp.hovered() { bright } else { muted };
        let r = rect.shrink(4.5);
        let st = Stroke::new(1.3, col);
        ui.painter().line_segment([r.left_top(), r.right_bottom()], st);
        ui.painter().line_segment([r.right_top(), r.left_bottom()], st);
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn ghost_mini_btn(ui: &mut Ui, label: &str, muted: Color32, bright: Color32) -> bool {
    let resp = ui.add(
        egui::Button::new(RichText::new(label).size(10.0).color(muted))
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::NONE),
    );
    if resp.hovered() {
        ui.painter().text(
            resp.rect.center(),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(10.0),
            bright,
        );
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn build_preset_tree(preset: WorkspacePreset) -> Tree<PaneKind> {
    let mut tiles = Tiles::default();
    let root = match preset {
        WorkspacePreset::GothamCommand => tiles.insert_pane(PaneKind::SpatialMap),
        WorkspacePreset::TheatreFullMap => {
            let tg_id = tiles.insert_pane(PaneKind::TelegramNews);
            let cctv_id = tiles.insert_pane(PaneKind::CctvWall);
            let cii_id = tiles.insert_pane(PaneKind::CiiGeopolitics);
            let cm_id = tiles.insert_pane(PaneKind::CyberMasint);
            tiles.insert_tab_tile(vec![tg_id, cctv_id, cii_id, cm_id])
        }
        WorkspacePreset::JointAirSea => {
            let map_id = tiles.insert_pane(PaneKind::SpatialMap);
            let air_id = tiles.insert_pane(PaneKind::AirRadar);
            let sea_id = tiles.insert_pane(PaneKind::MaritimeFleet);
            let right_tabs = tiles.insert_tab_tile(vec![air_id, sea_id]);
            tiles.insert_container(Linear::new_binary(
                LinearDir::Horizontal,
                [map_id, right_tabs],
                0.56,
            ))
        }
        WorkspacePreset::SigintSpaceLab => {
            let map_id = tiles.insert_pane(PaneKind::SpatialMap);
            let sat_id = tiles.insert_pane(PaneKind::SatPolar);
            let top_id = tiles.insert_container(Linear::new_binary(
                LinearDir::Horizontal,
                [map_id, sat_id],
                0.58,
            ));
            let sig_id = tiles.insert_pane(PaneKind::SigintSpectrum);
            tiles.insert_container(Linear::new_binary(
                LinearDir::Vertical,
                [top_id, sig_id],
                0.55,
            ))
        }
        WorkspacePreset::AnalystDesk => {
            let graph_id = tiles.insert_pane(PaneKind::OntologyGraph);
            let ach_id = tiles.insert_pane(PaneKind::AchWorkbench);
            tiles.insert_container(Linear::new_binary(
                LinearDir::Horizontal,
                [graph_id, ach_id],
                0.50,
            ))
        }
    };

    Tree::new(Id::unique("sentinel_dock_tree"), root, tiles)
}

struct ArgusTileBehavior<'a> {
    ctx: &'a egui::Context,
    ctrl: &'a ArgusController,
    st: &'a mut AppState,
    map: &'a mut HybridMapWidget,
    photos: &'a mut PhotoTextureCache,
    local: &'a mut GuiLocalState,
    p: &'a GuiPalette,
    optics: SensorOptics,
    last_map_rect: &'a mut Option<Rect>,
}

impl<'a> ArgusTileBehavior<'a> {
    fn is_obsidian(&self) -> bool {
        self.optics == SensorOptics::Graphite
    }

    fn tab_strip_bg(&self) -> Color32 {
        if self.is_obsidian() {
            Color32::from_rgb(0x0b, 0x0f, 0x16)
        } else {
            self.p.bg_panel
        }
    }

    fn tab_active_fill(&self) -> Color32 {
        if self.is_obsidian() {
            Color32::from_rgb(0x12, 0x18, 0x21)
        } else {
            self.p.bg_surface
        }
    }

    fn hairline_col(&self) -> Color32 {
        if self.is_obsidian() {
            Color32::from_rgb(0x1c, 0x25, 0x33)
        } else {
            self.p.border_dim
        }
    }

    fn accent_col(&self) -> Color32 {
        if self.is_obsidian() {
            Color32::from_rgb(0x38, 0xbd, 0xf8)
        } else {
            self.p.cyan
        }
    }

    fn active_fg(&self) -> Color32 {
        if self.is_obsidian() {
            Color32::from_rgb(0xe6, 0xed, 0xf5)
        } else {
            self.p.fg_primary
        }
    }

    fn muted_fg(&self) -> Color32 {
        if self.is_obsidian() {
            Color32::from_rgb(0x64, 0x74, 0x8b)
        } else {
            self.p.fg_muted
        }
    }
}

impl<'a> Behavior<PaneKind> for ArgusTileBehavior<'a> {
    fn pane_ui(&mut self, ui: &mut Ui, _tile_id: TileId, pane: &mut PaneKind) -> UiResponse {
        if *pane == PaneKind::SpatialMap {
            *self.last_map_rect = Some(ui.max_rect());
        }
        let margin = if *pane == PaneKind::SpatialMap {
            Margin::ZERO
        } else {
            Margin::same(8)
        };
        let frame = egui::Frame::new()
            .fill(self.p.bg_primary)
            .inner_margin(margin);
        frame.show(ui, |ui| match pane {
            PaneKind::SpatialMap => {
                self.map
                    .render_with_photos(ui, self.ctx, self.st, self.photos, self.p);
            }
            PaneKind::AirRadar => {
                crate::views::air_tracks::render_air_tracks_view(ui, self.st, self.local, self.p);
            }
            PaneKind::MaritimeFleet => {
                crate::views::sea_tracks::render_sea_tracks_view(ui, self.st, self.local, self.p);
            }
            PaneKind::SigintSpectrum => {
                crate::views::sigint::render_sigint_view(
                    ui,
                    self.ctx,
                    self.ctrl,
                    self.st,
                    self.local,
                    self.p,
                );
            }
            PaneKind::SatPolar => {
                crate::views::satint::render_satint_view(ui, self.st, self.local, self.p);
            }
            PaneKind::OsintIntel => {
                crate::views::osint::render_osint_view(ui, self.st, self.local, self.p);
            }
            PaneKind::TelegramNews => {
                crate::views::osint::render_telegram_news_pane(ui, self.st, self.local, self.p);
            }
            PaneKind::CiiGeopolitics => {
                crate::views::osint::render_cii_pane(ui, self.st, self.local, self.p);
            }
            PaneKind::CyberMasint => {
                let cm_id = Id::unique("v4_cyber_masint_sub");
                let mut sub = ui.ctx().data_mut(|d| d.get_temp::<usize>(cm_id)).unwrap_or(0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if ui
                        .selectable_label(sub == 0, t("Siber / BGP / GLEIF", "Cyber / BGP / GLEIF"))
                        .clicked()
                    {
                        sub = 0;
                        ui.ctx().data_mut(|d| d.insert_temp(cm_id, sub));
                    }
                    if ui
                        .selectable_label(sub == 1, t("MASINT / Sismik / Termal", "MASINT / Seismic / Thermal"))
                        .clicked()
                    {
                        sub = 1;
                        ui.ctx().data_mut(|d| d.insert_temp(cm_id, sub));
                    }
                });
                ui.add_space(4.0);
                if sub == 0 {
                    crate::views::cyberint::render_cyberint_view(
                        ui,
                        self.ctrl,
                        self.st,
                        self.local,
                        self.p,
                    );
                } else {
                    crate::views::masint::render_masint_view(ui, self.st, self.p);
                }
            }
            PaneKind::CyberRecon => {
                crate::views::cyberint::render_cyberint_view(
                    ui,
                    self.ctrl,
                    self.st,
                    self.local,
                    self.p,
                );
            }
            PaneKind::MasintSensors => {
                crate::views::masint::render_masint_view(ui, self.st, self.p);
            }
            PaneKind::CctvWall => {
                render_cctv_wall_view(ui, self.ctx, self.st, self.p);
            }
            PaneKind::OntologyGraph => {
                crate::views::graph::render_graph_view(
                    ui,
                    self.ctrl,
                    self.st,
                    self.local,
                    self.p,
                );
            }
            PaneKind::AchWorkbench => {
                crate::views::workbench::render_workbench_view(
                    ui,
                    self.ctrl,
                    self.st,
                    self.local,
                    self.p,
                );
            }
            PaneKind::TacticalNotepad => {
                crate::views::notepad::render_notepad_view(ui, self.st, self.p);
            }
            PaneKind::ToolsSunCalc => {
                crate::views::calculator::render_calculator_view(ui, self.st, self.p);
            }
            PaneKind::PfdCockpit => {
                crate::views::cockpit::render_cockpit_view(ui, self.st, self.p);
            }
            PaneKind::SensorOps => {
                crate::views::system_ops::render_system_ops_view(ui, self.st, self.p);
            }
        });
        UiResponse::None
    }

    fn tab_title_for_pane(&mut self, pane: &PaneKind) -> WidgetText {
        RichText::new(pane.title()).size(12.0).into()
    }

    fn tab_ui(
        &mut self,
        tiles: &mut Tiles<PaneKind>,
        ui: &mut Ui,
        id: Id,
        tile_id: TileId,
        state: &TabState,
    ) -> Response {
        let pane_icon = match tiles.get(tile_id) {
            Some(Tile::Pane(p)) => Some(p.icon()),
            _ => None,
        };
        let text = self.tab_title_for_tile(tiles, tile_id);
        let font_id = FontId::proportional(12.0);
        let galley = text.into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, font_id);

        let x_margin = 10.0;
        let icon_w = if pane_icon.is_some() { 12.0 + 5.0 } else { 0.0 };
        let close_btn_size = Vec2::splat(11.0);
        let close_pad = 6.0;
        let button_width = galley.size().x
            + 2.0 * x_margin
            + icon_w
            + f32::from(state.closable) * (close_pad + close_btn_size.x);

        let (_, tab_rect) = ui.allocate_space(Vec2::new(button_width, ui.available_height()));

        let draggable = self.is_tile_draggable(tiles, tile_id);
        let sense = if draggable {
            Sense::click_and_drag()
        } else {
            Sense::click()
        };
        let tab_response = ui.interact(tab_rect, id, sense);
        let tab_response = if draggable {
            tab_response.on_hover_cursor(self.tab_hover_cursor_icon())
        } else {
            tab_response
        };

        tab_response.widget_info(|| {
            WidgetInfo::selected(Role::Button, ui.is_enabled(), state.active, galley.text())
        });

        if ui.is_rect_visible(tab_rect) && !state.is_being_dragged {
            let bg_color = if state.active {
                self.tab_active_fill()
            } else if tab_response.hovered() {
                Color32::from_rgba_unmultiplied(
                    self.tab_active_fill().r(),
                    self.tab_active_fill().g(),
                    self.tab_active_fill().b(),
                    140,
                )
            } else {
                Color32::TRANSPARENT
            };

            ui.painter().rect_filled(tab_rect, CornerRadius::ZERO, bg_color);

            // 1px vertical divider on right edge of each tab
            ui.painter().line_segment(
                [
                    Pos2::new(tab_rect.right(), tab_rect.top() + 5.0),
                    Pos2::new(tab_rect.right(), tab_rect.bottom() - 5.0),
                ],
                Stroke::new(1.0, self.hairline_col()),
            );

            // 2px cyan top accent line on active tab
            if state.active {
                let accent = self.accent_col();
                ui.painter().line_segment(
                    [
                        Pos2::new(tab_rect.left(), tab_rect.top() + 1.0),
                        Pos2::new(tab_rect.right(), tab_rect.top() + 1.0),
                    ],
                    Stroke::new(2.0, accent),
                );
            }

            let fg = if state.active || tab_response.hovered() {
                self.active_fg()
            } else {
                self.muted_fg()
            };

            let mut cursor_x = tab_rect.left() + x_margin;
            if let Some(icon) = pane_icon {
                let icon_col = if state.active {
                    self.accent_col()
                } else {
                    fg
                };
                let icon_center = Pos2::new(cursor_x + 6.0, tab_rect.center().y);
                draw_icon(ui.painter(), icon_center, 11.5, icon, icon_col);
                cursor_x += icon_w;
            }

            let text_pos = Pos2::new(cursor_x, tab_rect.center().y - galley.size().y * 0.5);
            ui.painter().galley(text_pos, galley, fg);

            if state.closable {
                let close_btn_rect = egui::Align2::RIGHT_CENTER
                    .align_size_within_rect(close_btn_size, tab_rect.shrink(x_margin));
                let close_btn_id = ui.auto_id_with("tab_close_btn");
                let close_btn_response = ui
                    .interact(close_btn_rect, close_btn_id, Sense::click_and_drag())
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                close_btn_response
                    .widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), "Close"));

                let x_col = if close_btn_response.hovered() {
                    self.active_fg()
                } else {
                    self.muted_fg()
                };
                let r = close_btn_rect.shrink(2.5);
                let stroke = Stroke::new(1.2, x_col);
                ui.painter().line_segment([r.left_top(), r.right_bottom()], stroke);
                ui.painter().line_segment([r.right_top(), r.left_bottom()], stroke);

                if (close_btn_response.clicked()
                    || tab_response.clicked_by(egui::PointerButton::Middle))
                    && self.on_tab_close(tiles, tile_id)
                {
                    tiles.remove(tile_id);
                }
            }
        }

        self.on_tab_button(tiles, tile_id, tab_response)
    }

    fn is_tab_closable(&self, tiles: &Tiles<PaneKind>, tile_id: TileId) -> bool {
        if tiles.len() <= 1 {
            return false;
        }
        !matches!(tiles.get(tile_id), Some(Tile::Pane(PaneKind::SpatialMap)))
    }

    fn tab_bar_height(&self, _style: &egui::Style) -> f32 {
        26.0
    }

    fn gap_width(&self, _style: &egui::Style) -> f32 {
        1.0
    }

    fn resize_stroke(&self, ui: &Ui, resize_id: Id, resize_state: HighlightState) -> Stroke {
        let idle_stroke = Stroke::new(1.0, self.hairline_col());
        ui.resize_line_stroke(resize_id, resize_state, idle_stroke)
    }

    fn simplification_options(&self) -> SimplificationOptions {
        SimplificationOptions {
            prune_empty_tabs: true,
            prune_empty_containers: true,
            prune_single_child_tabs: false,
            prune_single_child_containers: true,
            all_panes_must_have_tabs: false,
            join_nested_linear_containers: true,
            flatten_tabs_in_tabs: true,
        }
    }

    fn tab_bar_color(&self, _visuals: &Visuals) -> Color32 {
        self.tab_strip_bg()
    }

    fn tab_bg_color(
        &self,
        _visuals: &Visuals,
        _tiles: &Tiles<PaneKind>,
        _tile_id: TileId,
        state: &TabState,
    ) -> Color32 {
        if state.active {
            self.tab_active_fill()
        } else {
            Color32::TRANSPARENT
        }
    }

    fn tab_outline_stroke(
        &self,
        _visuals: &Visuals,
        _tiles: &Tiles<PaneKind>,
        _tile_id: TileId,
        _state: &TabState,
    ) -> Stroke {
        Stroke::NONE
    }

    fn tab_bar_hline_stroke(&self, _visuals: &Visuals) -> Stroke {
        Stroke::new(1.0, self.hairline_col())
    }

    fn tab_text_color(
        &self,
        _visuals: &Visuals,
        _tiles: &Tiles<PaneKind>,
        _tile_id: TileId,
        state: &TabState,
    ) -> Color32 {
        if state.active {
            self.active_fg()
        } else {
            self.muted_fg()
        }
    }

    fn drag_preview_stroke(&self, _visuals: &Visuals) -> Stroke {
        Stroke::new(1.5, self.accent_col())
    }

    fn drag_preview_color(&self, _visuals: &Visuals) -> Color32 {
        let a = self.accent_col();
        Color32::from_rgba_unmultiplied(a.r(), a.g(), a.b(), 44)
    }
}
