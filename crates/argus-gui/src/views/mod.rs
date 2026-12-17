pub mod air_tracks;
pub mod calculator;
pub mod cctv_wall;
pub mod cockpit;
pub mod cyberint;
pub mod dashboard;
pub mod geoint;
pub mod graph;
pub mod masint;
pub mod notepad;
pub mod osint;
pub mod satint;
pub mod sea_tracks;
pub mod sigint;
pub mod system_ops;
pub mod workbench;

use crate::map::HybridMapWidget;
use crate::theme::GuiPalette;
use crate::widgets::PhotoTextureCache;
use argus_core::state::AppState;
use argus_core::types::ActiveView;
use argus_runtime::ArgusController;
use eframe::egui;

#[derive(Default)]
pub struct GuiLocalState {
    pub air_search: String,
    pub sea_search: String,
    pub sat_search: String,
    pub sdr_search: String,
    pub cyber_input: String,
    pub gleif_input: String,
    pub wallet_input: String,
    pub geoint_layer_drawer_open: bool,
    pub map_basemap: usize,
    pub osint_sub_tab: usize,
    pub cyber_sub_tab: usize,
    pub sat_sub_tab: usize,
    pub graph_zoom: f32,
    pub graph_pan: egui::Vec2,
    pub new_hyp_text: String,
    pub new_ev_text: String,
    pub waterfall_tex: Option<egui::TextureHandle>,
    pub request_harita_jump: bool,
}

#[allow(dead_code, clippy::too_many_arguments)]
pub fn render_active_view(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    ctrl: &ArgusController,
    st: &mut AppState,
    map: &mut HybridMapWidget,
    photos: &mut PhotoTextureCache,
    local: &mut GuiLocalState,
    p: &GuiPalette,
) {
    match st.active_view {
        ActiveView::Dashboard => dashboard::render_dashboard_view(ui, ctx, ctrl, st, map, photos, p),
        ActiveView::Geoint => geoint::render_geoint_view(ui, ctx, ctrl, st, map, photos, local, p),
        ActiveView::AirTracks => air_tracks::render_air_tracks_view(ui, st, local, p),
        ActiveView::SeaTracks => sea_tracks::render_sea_tracks_view(ui, st, local, p),
        ActiveView::Sigint => sigint::render_sigint_view(ui, ctx, ctrl, st, local, p),
        ActiveView::Osint => osint::render_osint_view(ui, st, local, p),
        ActiveView::Cyberint => cyberint::render_cyberint_view(ui, ctrl, st, local, p),
        ActiveView::Satint => satint::render_satint_view(ui, st, local, p),
        ActiveView::Masint => masint::render_masint_view(ui, st, p),
        ActiveView::Notepad => notepad::render_notepad_view(ui, st, p),
        ActiveView::Calculator => calculator::render_calculator_view(ui, st, p),
        ActiveView::Cockpit => cockpit::render_cockpit_view(ui, st, p),
        ActiveView::Graph => graph::render_graph_view(ui, ctrl, st, local, p),
        ActiveView::Workbench => workbench::render_workbench_view(ui, ctrl, st, local, p),
        ActiveView::SystemOps => system_ops::render_system_ops_view(ui, st, p),
    }
}
