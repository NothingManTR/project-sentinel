use crate::icons::{icon_button, Icon};
use crate::theme::GuiPalette;
use crate::views::GuiLocalState;
use crate::widgets::{glass_frame, inline_stat, pane_toolbar, pill};
use argus_core::i18n::t;
use argus_core::ontology::{EntityKind, LinkKind, OntologyNode};
use argus_core::state::AppState;
use argus_core::types::ActiveView;
use argus_runtime::ArgusController;
use eframe::egui::epaint::CubicBezierShape;
use eframe::egui::{
    self, Align2, Color32, FontId, Label, Pos2, Rect, RichText, ScrollArea, Sense, Shape, Stroke,
    TextEdit, Vec2,
};
use std::collections::HashMap;
use std::f32::consts::TAU;
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Debug)]
struct PhysNode {
    pos: Pos2,
    vel: Vec2,
    pinned: bool,
}

#[derive(Default)]
struct GraphPhysics {
    nodes: HashMap<String, PhysNode>,
    dragging_id: Option<String>,
    selected_node_id: Option<String>,
    last_center_id: Option<String>,
    kinetic_energy: f32,
}

static GRAPH_PHYSICS: OnceLock<Mutex<GraphPhysics>> = OnceLock::new();

pub fn render_graph_view(
    ui: &mut egui::Ui,
    ctrl: &ArgusController,
    st: &mut AppState,
    local: &mut GuiLocalState,
    p: &GuiPalette,
) {
    let center_id = st
        .graph_center_id
        .clone()
        .or_else(|| st.selected_target_id.clone())
        .or_else(|| st.ontology.top_connected_node_id());

    let avail_w = ui.available_width();
    let search_id = egui::Id::unique("v3_graph_search");
    let pause_id = egui::Id::unique("v3_graph_paused");
    let labels_id = egui::Id::unique("v3_graph_labels");
    let insp_collapsed_id = egui::Id::unique("v3_graph_insp_collapsed");

    let mut search = ui
        .ctx()
        .data_mut(|d| d.get_temp::<String>(search_id))
        .unwrap_or_default();
    let mut paused = ui
        .ctx()
        .data_mut(|d| d.get_temp::<bool>(pause_id))
        .unwrap_or(false);
    let mut show_labels = ui
        .ctx()
        .data_mut(|d| d.get_temp::<bool>(labels_id))
        .unwrap_or(true);
    let mut insp_collapsed = ui
        .ctx()
        .data_mut(|d| d.get_temp::<bool>(insp_collapsed_id))
        .unwrap_or(false);

    let ego_opt = center_id
        .as_deref()
        .map(|cid| st.ontology.ego_graph(cid, st.graph_max_hops.max(1)));

    let mut fit_requested = false;
    let mut jump_node_id: Option<String> = None;

    // Single 28px toolbar
    pane_toolbar(ui, p, |ui| {
        let sw = if avail_w < 500.0 { 84.0 } else { 112.0 };
        let resp = ui.add(
            TextEdit::singleline(&mut search)
                .hint_text(t("Varlık ara...", "Find entity..."))
                .desired_width(sw),
        );
        if resp.changed() {
            ui.ctx()
                .data_mut(|d| d.insert_temp(search_id, search.clone()));
        }
        if !search.trim().is_empty() && resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            let q = search.trim().to_lowercase();
            if let Some(found) = st
                .ontology
                .nodes
                .values()
                .find(|n| {
                    n.label.to_lowercase().contains(&q)
                        || n.id.to_lowercase().contains(&q)
                        || n.subtitle.to_lowercase().contains(&q)
                })
            {
                jump_node_id = Some(found.id.clone());
            }
        }
        if !search.is_empty()
            && ui
                .add(egui::Button::new(RichText::new("x").size(10.5).color(p.fg_muted)).frame(false))
                .clicked()
        {
            search.clear();
            ui.ctx().data_mut(|d| d.insert_temp(search_id, search.clone()));
        }

        if icon_button(
            ui,
            Icon::Compass,
            if avail_w < 460.0 { "" } else { "Fit" },
            p.cyan,
            false,
        )
        .on_hover_text(t("Grafiği Sığdır", "Fit Graph"))
        .clicked()
        {
            fit_requested = true;
        }

        if icon_button(
            ui,
            if paused { Icon::Play } else { Icon::Pause },
            if avail_w < 500.0 {
                ""
            } else if paused {
                "Play"
            } else {
                "Pause"
            },
            p.yellow,
            paused,
        )
        .on_hover_text(t("Fiziği Duraklat/Devam", "Pause/Resume Physics"))
        .clicked()
        {
            paused = !paused;
            ui.ctx().data_mut(|d| d.insert_temp(pause_id, paused));
        }

        if icon_button(
            ui,
            Icon::Osint,
            if avail_w < 540.0 { "" } else { "Labels" },
            p.cyan,
            show_labels,
        )
        .on_hover_text(t("Etiketleri Göster/Gizle", "Toggle Labels"))
        .clicked()
        {
            show_labels = !show_labels;
            ui.ctx().data_mut(|d| d.insert_temp(labels_id, show_labels));
        }

        if icon_button(
            ui,
            Icon::Layers,
            if st.graph_max_hops <= 1 { "1H" } else { "2H" },
            p.fg_secondary,
            st.graph_max_hops >= 2,
        )
        .on_hover_text(t("Ego Derinliği (1/2 Hop)", "Ego Depth (1/2 Hop)"))
        .clicked()
        {
            st.graph_max_hops = if st.graph_max_hops <= 1 { 2 } else { 1 };
        }

        if avail_w >= 460.0
            && icon_button(
                ui,
                Icon::Download,
                if avail_w < 580.0 { "" } else { "STIX" },
                p.fg_secondary,
                false,
            )
            .on_hover_text("STIX 2.1 + GraphML")
            .clicked()
        {
            ctrl.execute_palette_command(st, argus_runtime::PaletteCommand::ExportOntologyStix);
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let (nc, ec) = ego_opt
                .as_ref()
                .map(|e| (e.nodes.len(), e.links.len()))
                .unwrap_or((st.ontology.nodes.len(), st.ontology.links.len()));
            inline_stat(ui, "E", &format!("{}", ec), p.fg_secondary, p);
            inline_stat(ui, "N", &format!("{}", nc), p.cyan, p);
        });
    });

    let phys_mutex = GRAPH_PHYSICS.get_or_init(|| Mutex::new(GraphPhysics::default()));

    if let Some(jid) = jump_node_id {
        st.graph_center_id = Some(jid.clone());
        local.graph_pan = Vec2::ZERO;
        if let Ok(mut phys) = phys_mutex.lock() {
            phys.selected_node_id = Some(jid);
            phys.kinetic_energy = 10.0;
        }
    }

    let Some(cid) = center_id else {
        let canvas_size = ui.available_size().max(Vec2::splat(200.0));
        let (rect, _) = ui.allocate_exact_size(canvas_size, Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 4.0, Color32::from_rgb(8, 11, 16));
        draw_dot_grid(&painter, rect);
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            t(
                "Canlı korelasyonlar oluştukça ontoloji grafiği otomatik dolar.",
                "Ontology graph populates automatically as live correlations arrive.",
            ),
            FontId::proportional(12.5),
            p.fg_muted,
        );
        return;
    };

    let ego = ego_opt.unwrap_or_else(|| st.ontology.ego_graph(&cid, st.graph_max_hops.max(1)));
    if local.graph_zoom <= 0.1 {
        local.graph_zoom = 1.0;
    }

    // Full-bleed interactive graph canvas (100% of pane below toolbar)
    let canvas_size = ui.available_size().max(Vec2::splat(200.0));
    let (rect, resp) = ui.allocate_exact_size(canvas_size, Sense::click_and_drag());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, Color32::from_rgb(8, 11, 16));
    draw_dot_grid(&painter, rect);

    let mut next_center: Option<String> = None;
    let mut map_focus: Option<(f64, f64)> = None;
    let mut selected_node_snapshot: Option<(OntologyNode, bool)> = None;
    let mut inspector_rect: Option<Rect> = None;

    {
        let mut phys = phys_mutex.lock().unwrap_or_else(|e| e.into_inner());

        if phys.last_center_id.as_deref() != Some(cid.as_str()) {
            phys.last_center_id = Some(cid.clone());
            phys.kinetic_energy = 12.0;
        }

        // Seed newly discovered nodes deterministically
        let node_count = ego.nodes.len();
        if phys.nodes.len() > 600 {
            let active_ids: std::collections::HashSet<&str> =
                ego.nodes.iter().map(|n| n.id.as_str()).collect();
            phys.nodes.retain(|k, _| active_ids.contains(k.as_str()));
        }
        for (idx, n) in ego.nodes.iter().enumerate() {
            phys.nodes.entry(n.id.clone()).or_insert_with(|| {
                if n.id == cid {
                    PhysNode {
                        pos: Pos2::ZERO,
                        vel: Vec2::ZERO,
                        pinned: false,
                    }
                } else {
                    let ang = (idx as f32 / (node_count.max(1) as f32)) * TAU
                        + (seed_hash(&n.id) % 360) as f32 * 0.005;
                    let rad = 115.0 + ((seed_hash(&n.id) % 85) as f32);
                    PhysNode {
                        pos: Pos2::new(ang.cos() * rad, ang.sin() * rad),
                        vel: Vec2::ZERO,
                        pinned: false,
                    }
                }
            });
        }

        if fit_requested && !ego.nodes.is_empty() {
            let mut min_x = f32::INFINITY;
            let mut max_x = f32::NEG_INFINITY;
            let mut min_y = f32::INFINITY;
            let mut max_y = f32::NEG_INFINITY;
            for n in &ego.nodes {
                if let Some(pn) = phys.nodes.get(&n.id) {
                    min_x = min_x.min(pn.pos.x);
                    max_x = max_x.max(pn.pos.x);
                    min_y = min_y.min(pn.pos.y);
                    max_y = max_y.max(pn.pos.y);
                }
            }
            if min_x.is_finite() && max_x.is_finite() {
                let span_x = (max_x - min_x).max(80.0);
                let span_y = (max_y - min_y).max(80.0);
                let fit_zoom = ((rect.width() * 0.78) / span_x)
                    .min((rect.height() * 0.78) / span_y)
                    .clamp(0.35, 2.2);
                let mid = Pos2::new((min_x + max_x) * 0.5, (min_y + max_y) * 0.5);
                local.graph_zoom = fit_zoom;
                local.graph_pan = -mid.to_vec2() * fit_zoom;
            } else {
                local.graph_pan = Vec2::ZERO;
                local.graph_zoom = 1.0;
            }
        }

        // Precompute overlay bounds if a node is selected so canvas interaction yields to overlay
        if let Some(ref sel_id) = phys.selected_node_id {
            if let Some(n) = ego.nodes.iter().find(|x| &x.id == sel_id) {
                let pinned = phys.nodes.get(sel_id).is_some_and(|pn| pn.pinned);
                selected_node_snapshot = Some((n.clone(), pinned));
                let ov_w = 296.0_f32.min((rect.width() - 20.0).max(176.0));
                let ov_h = if insp_collapsed {
                    34.0
                } else {
                    (rect.height() * 0.56).clamp(124.0, 265.0)
                };
                inspector_rect = Some(Rect::from_min_size(
                    Pos2::new(rect.left() + 10.0, rect.bottom() - ov_h - 10.0),
                    Vec2::new(ov_w, ov_h),
                ));
            }
        }

        let ptr_pos = resp
            .interact_pointer_pos()
            .or_else(|| ui.input(|i| i.pointer.hover_pos()));
        let ptr_over_inspector = inspector_rect
            .is_some_and(|ir| ptr_pos.is_some_and(|sp| ir.contains(sp)));

        if resp.hovered() && !ptr_over_inspector {
            let sy = ui.input(|i| i.smooth_scroll_delta.y);
            if sy.abs() > 0.1 {
                let old_zoom = local.graph_zoom;
                let new_zoom = (old_zoom * (1.0 + sy * 0.0022)).clamp(0.35, 3.0);
                if let Some(hp) = ptr_pos {
                    let world_under_cursor = (hp - rect.center() - local.graph_pan) / old_zoom;
                    local.graph_pan = hp - rect.center() - world_under_cursor * new_zoom;
                }
                local.graph_zoom = new_zoom;
            }
        }

        let origin = rect.center() + local.graph_pan;
        let zoom = local.graph_zoom;
        let world_to_screen = |wp: Pos2| -> Pos2 { origin + wp.to_vec2() * zoom };
        let screen_to_world = |sp: Pos2| -> Pos2 { Pos2::ZERO + (sp - origin) / zoom };

        let node_radius = |n: &OntologyNode| -> f32 {
            let base = if n.id == cid {
                8.8
            } else if n.priority {
                7.4
            } else {
                6.2
            };
            base * zoom.clamp(0.75, 1.35)
        };

        let hit_node_at = |sp: Pos2, phys_ref: &GraphPhysics| -> Option<String> {
            let mut best: Option<(String, f32)> = None;
            for n in &ego.nodes {
                if let Some(pn) = phys_ref.nodes.get(&n.id) {
                    let np = world_to_screen(pn.pos);
                    let dist = sp.distance(np);
                    let hit_r = node_radius(n) + 7.0;
                    if dist <= hit_r && best.as_ref().is_none_or(|(_, bd)| dist < *bd) {
                        best = Some((n.id.clone(), dist));
                    }
                }
            }
            best.map(|(id, _)| id)
        };

        if !ptr_over_inspector {
            if resp.drag_started() {
                if let Some(sp) = ptr_pos {
                    if let Some(hit_id) = hit_node_at(sp, &phys) {
                        phys.dragging_id = Some(hit_id.clone());
                        phys.selected_node_id = Some(hit_id.clone());
                        if let Some(pn) = phys.nodes.get_mut(&hit_id) {
                            pn.pinned = true;
                            pn.vel = Vec2::ZERO;
                        }
                    }
                }
            }

            if resp.dragged() {
                if let Some(drag_id) = phys.dragging_id.clone() {
                    if let Some(sp) = ptr_pos {
                        let wp = screen_to_world(sp);
                        if let Some(pn) = phys.nodes.get_mut(&drag_id) {
                            pn.pos = wp;
                            pn.vel = Vec2::ZERO;
                            pn.pinned = true;
                        }
                        phys.kinetic_energy = phys.kinetic_energy.max(3.0);
                    }
                } else {
                    local.graph_pan += resp.drag_delta();
                }
            }

            if resp.drag_stopped() {
                phys.dragging_id = None;
            }

            if resp.double_clicked() {
                if let Some(sp) = ptr_pos {
                    if let Some(hit_id) = hit_node_at(sp, &phys) {
                        next_center = Some(hit_id);
                    }
                }
            } else if resp.clicked() {
                if let Some(sp) = ptr_pos {
                    if let Some(hit_id) = hit_node_at(sp, &phys) {
                        phys.selected_node_id = Some(hit_id);
                        insp_collapsed = false;
                        ui.ctx().data_mut(|d| d.insert_temp(insp_collapsed_id, false));
                    } else {
                        phys.selected_node_id = None;
                    }
                }
            }
        }

        // Fruchterman-Reingold / Spring Physics step (when not paused)
        if !paused && ego.nodes.len() > 1 {
            let dt_scale = (ui.input(|i| i.predicted_dt).clamp(0.008, 0.033)) * 60.0;
            let mut forces: HashMap<String, Vec2> =
                ego.nodes.iter().map(|n| (n.id.clone(), Vec2::ZERO)).collect();

            const K_REPULSE: f32 = 26_000.0;
            for (i, node_a) in ego.nodes.iter().enumerate() {
                let id_a = &node_a.id;
                let pos_a = phys.nodes.get(id_a).map(|pn| pn.pos).unwrap_or(Pos2::ZERO);
                for (j, node_b) in ego.nodes.iter().enumerate().skip(i + 1) {
                    let id_b = &node_b.id;
                    let pos_b = phys.nodes.get(id_b).map(|pn| pn.pos).unwrap_or(Pos2::ZERO);
                    let mut delta = pos_a - pos_b;
                    if delta.length_sq() < 1.0 {
                        let angle = ((i * 37 + j * 17) as f32) * 0.7;
                        delta = Vec2::new(angle.cos(), angle.sin()) * 4.0;
                    }
                    let dist_sq = delta.length_sq().max(36.0);
                    let dist = dist_sq.sqrt();
                    let rep = (delta / dist) * (K_REPULSE / dist_sq);
                    if let Some(fa) = forces.get_mut(id_a) {
                        *fa += rep;
                    }
                    if let Some(fb) = forces.get_mut(id_b) {
                        *fb -= rep;
                    }
                }
            }

            const K_SPRING: f32 = 0.058;
            for link in &ego.links {
                let (Some(pa), Some(pb)) =
                    (phys.nodes.get(&link.from_id), phys.nodes.get(&link.to_id))
                else {
                    continue;
                };
                let delta = pb.pos - pa.pos;
                let dist = delta.length().max(1.0);
                let rest_len = 132.0 - (link.provenance.confidence * 18.0);
                let stretch = dist - rest_len;
                let spring_f = (delta / dist) * (K_SPRING * stretch);
                if let Some(fa) = forces.get_mut(&link.from_id) {
                    *fa += spring_f;
                }
                if let Some(fb) = forces.get_mut(&link.to_id) {
                    *fb -= spring_f;
                }
            }

            let mut total_ke = 0.0f32;
            for n in &ego.nodes {
                let is_dragged = phys.dragging_id.as_deref() == Some(n.id.as_str());
                let Some(pn) = phys.nodes.get_mut(&n.id) else {
                    continue;
                };
                if pn.pinned || is_dragged {
                    pn.vel = Vec2::ZERO;
                    continue;
                }
                let grav_k = if n.id == cid { 0.065 } else { 0.024 };
                let center_pull = (Pos2::ZERO - pn.pos) * grav_k;
                let f = forces.get(&n.id).copied().unwrap_or(Vec2::ZERO) + center_pull;
                pn.vel = (pn.vel + f * dt_scale * 0.14) * 0.84;
                let spd = pn.vel.length();
                if spd > 20.0 {
                    pn.vel = (pn.vel / spd) * 20.0;
                }
                pn.pos += pn.vel * dt_scale;
                total_ke += pn.vel.length_sq();
            }
            phys.kinetic_energy = total_ke;
            if total_ke > 0.08 || phys.dragging_id.is_some() {
                ui.ctx().request_repaint();
            }
        }

        // Delicate quadratic Bezier edges
        let hovered_node = if ptr_over_inspector {
            None
        } else {
            ptr_pos.and_then(|sp| hit_node_at(sp, &phys))
        };
        let active_node_id = hovered_node
            .as_deref()
            .or(phys.selected_node_id.as_deref());

        let mut pair_index: HashMap<(&str, &str), usize> = HashMap::new();
        let mut visual_links: Vec<(&argus_core::ontology::OntologyLink, usize)> = Vec::new();
        for link in &ego.links {
            let key = if link.from_id <= link.to_id {
                (link.from_id.as_str(), link.to_id.as_str())
            } else {
                (link.to_id.as_str(), link.from_id.as_str())
            };
            if let Some(&idx) = pair_index.get(&key) {
                let entry = &mut visual_links[idx];
                entry.1 += 1;
                if link.provenance.confidence > entry.0.provenance.confidence {
                    entry.0 = link;
                }
            } else {
                pair_index.insert(key, visual_links.len());
                visual_links.push((link, 1));
            }
        }

        let mut placed_edge_rects: Vec<Rect> = Vec::new();
        let default_edge_col = Color32::from_rgba_unmultiplied(110, 152, 185, 60);

        for (link, link_count) in visual_links {
            let (Some(pa), Some(pb)) =
                (phys.nodes.get(&link.from_id), phys.nodes.get(&link.to_id))
            else {
                continue;
            };
            let a = world_to_screen(pa.pos);
            let b = world_to_screen(pb.pos);
            let delta = b - a;
            let len = delta.length();
            if len < 4.0 {
                continue;
            }

            let dir = delta / len;
            let perp = Vec2::new(-dir.y, dir.x);
            let dir_sign = if link.from_id <= link.to_id { 1.0 } else { -1.0 };
            let curve_offset = dir_sign * 14.0 * zoom.clamp(0.65, 1.4);
            let ctrl_pt = (a + delta * 0.5) + perp * curve_offset;
            // Degree-elevated quadratic Bezier -> exact cubic control points
            let c1 = a.lerp(ctrl_pt, 2.0 / 3.0);
            let c2 = b.lerp(ctrl_pt, 2.0 / 3.0);

            let touches_active = active_node_id
                .is_some_and(|aid| aid == link.from_id || aid == link.to_id);
            let accent = link_color(link.kind, p);
            let (stroke_w, edge_col) = if touches_active {
                (
                    1.8,
                    Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 220),
                )
            } else {
                (1.0, default_edge_col)
            };

            painter.add(Shape::CubicBezier(CubicBezierShape::from_points_stroke(
                [a, c1, c2, b],
                false,
                Color32::TRANSPARENT,
                Stroke::new(stroke_w, edge_col),
            )));

            // Relation pill ONLY on edges touching hovered or selected node
            if touches_active {
                let mid = a.lerp(ctrl_pt, 0.5).lerp(ctrl_pt.lerp(b, 0.5), 0.5);
                if rect.contains(mid) {
                    let lbl = if link_count > 1 {
                        format!("{} (x{})", link_short_tag(link.kind), link_count)
                    } else {
                        link_short_tag(link.kind).to_string()
                    };
                    let galley = painter.layout_no_wrap(
                        lbl,
                        FontId::monospace(9.0),
                        Color32::from_rgb(225, 235, 248),
                    );
                    let bg_rect =
                        Rect::from_center_size(mid, galley.size() + Vec2::new(8.0, 3.0));
                    if !placed_edge_rects
                        .iter()
                        .any(|r| r.intersects(bg_rect.expand(2.0)))
                    {
                        painter.rect_filled(
                            bg_rect,
                            3.0,
                            Color32::from_rgba_unmultiplied(12, 17, 25, 215),
                        );
                        painter.rect_stroke(
                            bg_rect,
                            3.0,
                            Stroke::new(
                                1.0,
                                Color32::from_rgba_unmultiplied(
                                    accent.r(),
                                    accent.g(),
                                    accent.b(),
                                    130,
                                ),
                            ),
                            egui::StrokeKind::Inside,
                        );
                        painter.galley(
                            bg_rect.min + Vec2::new(4.0, 1.5),
                            galley,
                            Color32::from_rgb(225, 235, 248),
                        );
                        placed_edge_rects.push(bg_rect);
                    }
                }
            }
        }

        // Crisp 6..9px nodes + collision-culled labels
        let mut label_candidates: Vec<(u8, Pos2, f32, Color32, bool, String)> =
            Vec::with_capacity(ego.nodes.len());
        let mut placed_label_rects: Vec<Rect> = Vec::with_capacity(ego.nodes.len() * 2);

        for n in &ego.nodes {
            let Some(pn) = phys.nodes.get(&n.id) else {
                continue;
            };
            let pt = world_to_screen(pn.pos);
            let rad = node_radius(n);
            let is_center = n.id == cid;
            let is_sel = phys.selected_node_id.as_deref() == Some(n.id.as_str());
            let is_hover = hovered_node.as_deref() == Some(n.id.as_str());
            let is_threat_cyber = n.kind == EntityKind::CyberAsset
                && (n.id.starts_with("cyber:cve:")
                    || n.id.starts_with("cyber:malware:")
                    || n.id.starts_with("cyber:urlscan:")
                    || n.subtitle.contains("Feodo")
                    || n.subtitle.contains("Malicious"));
            let col = if is_threat_cyber {
                p.red
            } else {
                entity_color(n.kind, p)
            };

            let glow_alpha = if is_sel || is_hover { 95 } else { 35 };
            painter.circle_stroke(
                pt,
                rad + 3.0,
                Stroke::new(
                    if is_sel || is_hover { 3.5 } else { 2.5 },
                    Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), glow_alpha),
                ),
            );
            painter.circle_filled(pt, rad, Color32::from_rgb(10, 14, 20));
            painter.circle_stroke(
                pt,
                rad,
                Stroke::new(if is_sel || is_hover || is_center { 2.0 } else { 1.5 }, col),
            );
            if is_center || pn.pinned {
                painter.circle_filled(pt, 2.2, if pn.pinned { p.yellow } else { col });
            }

            placed_label_rects.push(Rect::from_center_size(pt, Vec2::splat(rad * 2.0 + 4.0)));

            let prio = if is_hover {
                0
            } else if is_sel {
                1
            } else if is_center {
                2
            } else if n.priority {
                3
            } else {
                4
            };
            if show_labels || prio <= 1 {
                let lbl_col = if is_sel || is_hover {
                    p.fg_primary
                } else if is_center {
                    col
                } else {
                    p.fg_secondary
                };
                let text = if is_sel || is_hover {
                    truncate_label(&n.label, 24)
                } else {
                    truncate_label(&n.label, 16)
                };
                label_candidates.push((prio, pt, rad, lbl_col, is_center || is_sel, text));
            }
        }

        label_candidates.sort_by_key(|(prio, ..)| *prio);
        for (prio, pt, rad, lbl_col, bold, text) in label_candidates {
            let lbl_pos = Pos2::new(pt.x, pt.y + rad + 4.0);
            let galley = painter.layout_no_wrap(
                text,
                FontId::proportional(if bold { 11.0 } else { 10.5 }),
                lbl_col,
            );
            let lbl_rect = Rect::from_center_size(
                Pos2::new(lbl_pos.x, lbl_pos.y + galley.size().y * 0.5),
                galley.size() + Vec2::new(6.0, 2.0),
            );
            let collides = placed_label_rects
                .iter()
                .any(|r| r.intersects(lbl_rect.expand(2.0)));
            if prio <= 1 || !collides {
                painter.rect_filled(
                    lbl_rect,
                    2.5,
                    Color32::from_rgba_unmultiplied(8, 11, 16, 190),
                );
                painter.galley(lbl_rect.min + Vec2::new(3.0, 1.0), galley, lbl_col);
                placed_label_rects.push(lbl_rect);
            }
        }

        if selected_node_snapshot.is_none() && rect.width() >= 340.0 {
            painter.text(
                rect.right_bottom() + Vec2::new(-10.0, -8.0),
                Align2::RIGHT_BOTTOM,
                t(
                    "Tık: İncele | Çift Tık: Merkez | Sürükle: Sabitle | Tekerlek: Zoom",
                    "Click: Inspect | DblClick: Center | Drag: Pin | Scroll: Zoom",
                ),
                FontId::proportional(10.0),
                Color32::from_rgba_unmultiplied(p.fg_muted.r(), p.fg_muted.g(), p.fg_muted.b(), 180),
            );
        }
    }

    // Compact floating smoked-glass bottom-left inspector overlay (only when a node is selected)
    if let (Some((sel_node, pinned)), Some(ov_rect)) = (selected_node_snapshot, inspector_rect) {
        let mut close_inspector = false;
        ui.scope_builder(egui::UiBuilder::new().max_rect(ov_rect), |ui| {
            glass_frame(p, 218).show(ui, |ui| {
                ui.set_width((ov_rect.width() - 20.0).max(120.0));
                let is_threat_sel = sel_node.kind == EntityKind::CyberAsset
                    && (sel_node.id.starts_with("cyber:cve:")
                        || sel_node.id.starts_with("cyber:malware:")
                        || sel_node.id.starts_with("cyber:urlscan:")
                        || sel_node.subtitle.contains("Feodo")
                        || sel_node.subtitle.contains("Malicious"));
                let col = if is_threat_sel {
                    p.red
                } else {
                    entity_color(sel_node.kind, p)
                };

                ui.horizontal(|ui| {
                    let (drect, _) = ui.allocate_exact_size(Vec2::new(9.0, 14.0), Sense::hover());
                    ui.painter().circle_filled(drect.center(), 3.5, col);
                    ui.label(
                        RichText::new(sel_node.kind.short_tag())
                            .monospace()
                            .size(10.0)
                            .color(col),
                    );
                    ui.add(
                        Label::new(
                            RichText::new(&sel_node.label)
                                .strong()
                                .size(12.0)
                                .color(p.fg_primary),
                        )
                        .truncate(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("x").size(11.0).color(p.fg_muted),
                                )
                                .frame(false),
                            )
                            .clicked()
                        {
                            close_inspector = true;
                        }
                        let col_lbl = if insp_collapsed { "+" } else { "-" };
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(col_lbl).size(11.0).color(p.fg_secondary),
                                )
                                .frame(false),
                            )
                            .clicked()
                        {
                            insp_collapsed = !insp_collapsed;
                            ui.ctx()
                                .data_mut(|d| d.insert_temp(insp_collapsed_id, insp_collapsed));
                        }
                    });
                });

                if !insp_collapsed {
                    if !sel_node.subtitle.is_empty() {
                        ui.add(
                            Label::new(
                                RichText::new(&sel_node.subtitle)
                                    .size(10.5)
                                    .color(p.fg_secondary),
                            )
                            .truncate(),
                        );
                    }
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("CONF {:.0}%", sel_node.provenance.confidence * 100.0))
                                .monospace()
                                .size(10.0)
                                .color(p.green),
                        );
                        if !sel_node.provenance.sources.is_empty() {
                            ui.add(
                                Label::new(
                                    RichText::new(sel_node.provenance.sources.join(", "))
                                        .monospace()
                                        .size(10.0)
                                        .color(p.fg_muted),
                                )
                                .truncate(),
                            );
                        }
                    });

                    // Neighbor hops
                    let neighbors: Vec<&argus_core::ontology::OntologyLink> = ego
                        .links
                        .iter()
                        .filter(|l| l.from_id == sel_node.id || l.to_id == sel_node.id)
                        .collect();

                    // Cyber Enrichment Tags (Shodan InternetDB Ports/CVEs, urlscan, FeodoTracker C2)
                    let cyber_intel = collect_node_cyber_intel(&sel_node, &ego.nodes, &neighbors, st);
                    if !cyber_intel.is_empty() {
                        ui.add_space(3.0);
                        render_node_cyber_intel_badges(ui, &cyber_intel, p);
                    }

                    if !neighbors.is_empty() {
                        ui.add_space(2.0);
                        ScrollArea::vertical()
                            .id_salt("v3_graph_insp_hops")
                            .max_height(68.0)
                            .show(ui, |ui| {
                                for link in neighbors {
                                    let other_id = if link.from_id == sel_node.id {
                                        &link.to_id
                                    } else {
                                        &link.from_id
                                    };
                                    let other_lbl = ego
                                        .nodes
                                        .iter()
                                        .find(|n| &n.id == other_id)
                                        .map(|n| n.label.as_str())
                                        .unwrap_or(other_id.as_str());
                                    let lcol = link_color(link.kind, p);
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(link_short_tag(link.kind))
                                                .monospace()
                                                .size(9.5)
                                                .color(lcol),
                                        );
                                        if ui
                                            .add(
                                                Label::new(
                                                    RichText::new(other_lbl)
                                                        .size(10.5)
                                                        .color(p.fg_primary),
                                                )
                                                .sense(Sense::click())
                                                .truncate(),
                                            )
                                            .clicked()
                                        {
                                            if let Ok(mut phys) = phys_mutex.lock() {
                                                phys.selected_node_id = Some(other_id.clone());
                                            }
                                        }
                                    });
                                }
                            });
                    }

                    ui.add_space(3.0);
                    ui.horizontal(|ui| {
                        if let (Some(lat), Some(lon)) = (sel_node.lat, sel_node.lon) {
                            if icon_button(
                                ui,
                                Icon::Target,
                                t("Harita", "Focus Map"),
                                p.cyan,
                                false,
                            )
                            .clicked()
                            {
                                map_focus = Some((lat, lon));
                            }
                        }
                        if sel_node.id != cid
                            && icon_button(
                                ui,
                                Icon::Compass,
                                t("Merkez", "Center"),
                                p.yellow,
                                false,
                            )
                            .clicked()
                        {
                            next_center = Some(sel_node.id.clone());
                        }
                        if icon_button(
                            ui,
                            Icon::Pin,
                            if pinned {
                                t("Çöz", "Unpin")
                            } else {
                                t("Sabitle", "Pin")
                            },
                            p.fg_secondary,
                            pinned,
                        )
                        .clicked()
                        {
                            if let Ok(mut phys) = phys_mutex.lock() {
                                if let Some(pn) = phys.nodes.get_mut(&sel_node.id) {
                                    pn.pinned = !pn.pinned;
                                    if !pn.pinned {
                                        phys.kinetic_energy = 8.0;
                                    }
                                }
                            }
                        }
                    });
                }
            });
        });

        if close_inspector {
            if let Ok(mut phys) = phys_mutex.lock() {
                phys.selected_node_id = None;
            }
        }
    }

    if let Some(nc) = next_center {
        st.graph_center_id = Some(nc.clone());
        local.graph_pan = Vec2::ZERO;
        if let Ok(mut phys) = phys_mutex.lock() {
            phys.selected_node_id = Some(nc);
            phys.kinetic_energy = 12.0;
        }
    }

    if let Some((lat, lon)) = map_focus {
        st.map_center_lat = lat;
        st.map_center_lon = lon;
        st.map_zoom = st.map_zoom.max(6.0);
        st.active_view = ActiveView::Geoint;
    }
}

fn draw_dot_grid(painter: &egui::Painter, rect: Rect) {
    let dot_col = Color32::from_rgba_unmultiplied(148, 163, 184, 18);
    let step = 32.0;
    let mut x = rect.left() + step * 0.5;
    while x < rect.right() {
        let mut y = rect.top() + step * 0.5;
        while y < rect.bottom() {
            painter.circle_filled(Pos2::new(x, y), 1.0, dot_col);
            y += step;
        }
        x += step;
    }
}

fn seed_hash(s: &str) -> u32 {
    let mut h: u32 = 2166136261;
    for b in s.bytes() {
        h ^= b as u32;
        h = h.wrapping_mul(16777619);
    }
    h
}

fn truncate_label(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count <= max_chars {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max_chars.saturating_sub(2)).collect();
        out.push_str("..");
        out
    }
}

fn entity_color(kind: EntityKind, p: &GuiPalette) -> Color32 {
    match kind {
        EntityKind::Aircraft => p.cyan,
        EntityKind::Vessel => p.green,
        EntityKind::Organization
        | EntityKind::Country
        | EntityKind::MilitaryBase
        | EntityKind::InfraSite => p.yellow,
        EntityKind::SanctionedEntity | EntityKind::ConflictEvent => p.red,
        EntityKind::Satellite | EntityKind::CyberAsset => p.magenta,
        EntityKind::Geofence | EntityKind::TacticalPoi => p.fg_secondary,
    }
}

fn link_color(kind: LinkKind, p: &GuiPalette) -> Color32 {
    match kind {
        LinkKind::SanctionedMatch | LinkKind::BreachedGeofence => p.red,
        LinkKind::AarPairedWith | LinkKind::DepartedNearBase | LinkKind::OwnedBy => p.yellow,
        LinkKind::ResolvesTo => p.magenta,
        LinkKind::StsTransferredWith | LinkKind::CoTravelerWith => p.green,
        _ => p.cyan,
    }
}

fn link_short_tag(kind: LinkKind) -> &'static str {
    match kind {
        LinkKind::AarPairedWith => "AAR_PAIR",
        LinkKind::StsTransferredWith => "STS_XFER",
        LinkKind::DepartedNearBase => "BASE_DEP",
        LinkKind::BreachedGeofence => "GEOFENCE",
        LinkKind::SanctionedMatch => "SANCTION",
        LinkKind::CoLocatedWith => "CO_LOC",
        LinkKind::CoTravelerWith => "CONVOY",
        LinkKind::ResolvesTo => "RESOLVES",
        LinkKind::AttributedToCountry => "FLAG_OF",
        LinkKind::OwnedBy => "OWNED_BY",
        LinkKind::LocatedNearPoi => "NEAR_POI",
    }
}

#[derive(Default)]
struct NodeCyberIntel {
    ports: Vec<String>,
    cves: Vec<String>,
    cpes: Vec<String>,
    urlscan_domains: Vec<(String, bool)>,
    feodo_badges: Vec<String>,
}

impl NodeCyberIntel {
    fn is_empty(&self) -> bool {
        self.ports.is_empty()
            && self.cves.is_empty()
            && self.cpes.is_empty()
            && self.urlscan_domains.is_empty()
            && self.feodo_badges.is_empty()
    }
}

fn push_unique(vec: &mut Vec<String>, val: String, cap: usize) {
    if vec.len() < cap && !val.is_empty() && !vec.iter().any(|x| x == &val) {
        vec.push(val);
    }
}

fn collect_node_cyber_intel(
    sel_node: &OntologyNode,
    ego_nodes: &[OntologyNode],
    neighbors: &[&argus_core::ontology::OntologyLink],
    st: &AppState,
) -> NodeCyberIntel {
    let mut intel = NodeCyberIntel::default();
    let key = sel_node
        .id
        .strip_prefix("cyber:")
        .unwrap_or(sel_node.label.as_str());

    // 1. Direct FeodoTracker C2 node or subtitle match
    if (sel_node.provenance.sources.iter().any(|s| s == "FeodoTracker")
        || sel_node.subtitle.contains("Feodo"))
        && !sel_node.subtitle.is_empty()
    {
        push_unique(&mut intel.feodo_badges, sel_node.subtitle.clone(), 4);
    }
    for c2 in &st.feodo_c2s {
        let mal_match = sel_node.id == format!("cyber:malware:{}", c2.malware.to_lowercase());
        if c2.ip == key || c2.ip == sel_node.label || mal_match {
            let badge = format!(
                "C2 {} {}:{} [{}]",
                c2.malware,
                c2.ip,
                c2.port,
                c2.country.as_deref().unwrap_or(&c2.status)
            );
            push_unique(&mut intel.feodo_badges, badge, 4);
        }
    }

    // 2. Direct Shodan / InternetDB cache match
    if let Some(sh) = st
        .shodan_recon_cache
        .get(key)
        .or_else(|| st.shodan_recon_cache.get(&sel_node.label))
    {
        for port in &sh.ports {
            push_unique(&mut intel.ports, format!(":{}", port), 10);
        }
        for cve in &sh.vulns {
            push_unique(&mut intel.cves, cve.clone(), 6);
        }
        for cpe in &sh.cpes {
            push_unique(&mut intel.cpes, cpe.clone(), 3);
        }
    }

    // 3. Last CyberPivot match (InternetDB + urlscan)
    if let Some(ref piv) = st.last_cyber_pivot {
        let matches_pivot = piv.indicator.eq_ignore_ascii_case(key)
            || piv.indicator.eq_ignore_ascii_case(&sel_node.label)
            || piv.resolved_ips.iter().any(|ip| ip == key || ip == &sel_node.label);
        if matches_pivot {
            for rec in &piv.dns_records {
                if let Some(ports_csv) = rec.strip_prefix("PORTS:") {
                    for p_str in ports_csv.split(',') {
                        let p_trim = p_str.trim();
                        if !p_trim.is_empty() {
                            push_unique(&mut intel.ports, format!(":{}", p_trim), 10);
                        }
                    }
                } else if let Some(cpe) = rec.strip_prefix("CPE:") {
                    push_unique(&mut intel.cpes, cpe.trim().to_string(), 3);
                } else if let Some(us) = rec.strip_prefix("URLSCAN:") {
                    let dom = us
                        .trim()
                        .trim_start_matches("https://")
                        .trim_start_matches("http://")
                        .split('/')
                        .next()
                        .unwrap_or("")
                        .to_string();
                    if !dom.is_empty() && !intel.urlscan_domains.iter().any(|(d, _)| d == &dom) {
                        intel.urlscan_domains.push((dom, false));
                    }
                }
            }
            for ioc in &piv.threat_iocs {
                if let Some(cve) = ioc.strip_prefix("InternetDB:") {
                    push_unique(&mut intel.cves, cve.trim().to_string(), 6);
                } else if ioc.starts_with("urlscan:malicious") {
                    if let Some((_, url_part)) = ioc.split_once(' ') {
                        let dom = url_part
                            .trim()
                            .trim_start_matches("https://")
                            .trim_start_matches("http://")
                            .split('/')
                            .next()
                            .unwrap_or(url_part)
                            .to_string();
                        if !dom.is_empty() && !intel.urlscan_domains.iter().any(|(d, _)| d == &dom) {
                            intel.urlscan_domains.push((dom, true));
                        }
                    }
                }
            }
        }
    }

    // 4. Neighbor ontology nodes (InternetDB ports/CVEs, urlscan domains, Feodo malware)
    for link in neighbors {
        let other_id = if link.from_id == sel_node.id {
            &link.to_id
        } else {
            &link.from_id
        };
        let Some(other) = ego_nodes.iter().find(|n| &n.id == other_id) else {
            continue;
        };
        if other.id.starts_with("cyber:port:") || other.subtitle.contains("Open Service Port") {
            let p_tok = other
                .label
                .rsplit(':')
                .next()
                .map(|s| format!(":{}", s.trim_end_matches("/tcp")))
                .unwrap_or_else(|| other.label.clone());
            push_unique(&mut intel.ports, p_tok, 10);
        } else if other.id.starts_with("cyber:cve:") || other.label.starts_with("CVE-") {
            push_unique(&mut intel.cves, other.label.clone(), 6);
        } else if other.id.starts_with("cyber:urlscan:")
            || other.provenance.sources.iter().any(|s| s == "urlscan.io")
            || link.note.contains("urlscan")
        {
            let mal = other.subtitle.contains("Malicious") || link.note.contains("Malicious");
            let dom = other
                .label
                .trim_start_matches("https://")
                .trim_start_matches("http://")
                .split('/')
                .next()
                .unwrap_or(&other.label)
                .to_string();
            if !dom.is_empty() && !intel.urlscan_domains.iter().any(|(d, _)| d == &dom) {
                intel.urlscan_domains.push((dom, mal));
            }
        } else if other.id.starts_with("cyber:malware:")
            || other.provenance.sources.iter().any(|s| s == "FeodoTracker")
        {
            let tag = if other.id.starts_with("cyber:malware:") {
                format!("FEODO {}", other.label)
            } else {
                format!("FEODO {} ({})", other.label, other.subtitle)
            };
            push_unique(&mut intel.feodo_badges, tag, 4);
        }
    }

    intel
}

fn render_node_cyber_intel_badges(ui: &mut egui::Ui, intel: &NodeCyberIntel, p: &GuiPalette) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(4.0, 3.0);
        for feodo in intel.feodo_badges.iter().take(2) {
            pill(ui, &truncate_label(feodo, 28), p.red, p.bg_primary);
        }
        for cve in intel.cves.iter().take(3) {
            pill(ui, cve, p.red, p.bg_primary);
        }
        for port in intel.ports.iter().take(5) {
            pill(ui, port, p.cyan, p.bg_primary);
        }
        for (dom, mal) in intel.urlscan_domains.iter().take(3) {
            let fg = if *mal { p.red } else { p.magenta };
            let lbl = if *mal {
                format!("!{}", truncate_label(dom, 18))
            } else {
                format!("url:{}", truncate_label(dom, 16))
            };
            pill(ui, &lbl, fg, p.bg_primary);
        }
        if let Some(cpe) = intel.cpes.first() {
            pill(ui, &truncate_label(cpe, 24), p.fg_secondary, p.bg_primary);
        }
    });
}
