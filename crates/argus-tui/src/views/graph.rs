//! Faz 1 (Gotham Terminal): Etkileşimli Taktik Ontoloji & Link Analizi Görünümü (`L` tuşu -> `ActiveView::Graph`)
//! Palantir Gotham Graph + OpenCTI Investigation + Maltego radyal bağlantı analizinden uyarlanmıştır.

use argus_core::mouse::HitTarget;
use argus_core::ontology::{EntityKind, LinkKind, OntologyNode};
use argus_core::state::AppState;
use argus_core::theme::*;
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    symbols::Marker,
    text::{Line, Span},
    widgets::{
        canvas::{Canvas, Line as CanvasLine},
        Block, BorderType, Borders, Clear, Paragraph, Wrap,
    },
    Frame,
};
use std::f64::consts::PI;

fn entity_color(kind: EntityKind, priority: bool) -> Color {
    match kind {
        EntityKind::SanctionedEntity => TELETEXT_RED,
        EntityKind::Aircraft => if priority { Color::Rgb(238, 152, 56) } else { TELETEXT_CYAN },
        EntityKind::Vessel => if priority { TELETEXT_RED } else { TELETEXT_GREEN },
        EntityKind::MilitaryBase => TELETEXT_YELLOW,
        EntityKind::CyberAsset => TELETEXT_MAGENTA,
        EntityKind::ConflictEvent => TELETEXT_RED,
        EntityKind::Geofence => TELETEXT_YELLOW,
        EntityKind::Satellite => TELETEXT_MAGENTA,
        EntityKind::Organization => TELETEXT_GREEN,
        EntityKind::TacticalPoi => TELETEXT_YELLOW,
        EntityKind::InfraSite | EntityKind::Country => TELETEXT_CYAN,
    }
}

fn link_color(kind: LinkKind) -> Color {
    match kind {
        LinkKind::SanctionedMatch | LinkKind::BreachedGeofence => TELETEXT_RED,
        LinkKind::AarPairedWith | LinkKind::DepartedNearBase => TELETEXT_YELLOW,
        LinkKind::StsTransferredWith | LinkKind::CoTravelerWith => Color::Rgb(238, 152, 56),
        LinkKind::ResolvesTo => TELETEXT_MAGENTA,
        LinkKind::OwnedBy => TELETEXT_GREEN,
        LinkKind::LocatedNearPoi => TELETEXT_YELLOW,
        _ => TELETEXT_CYAN,
    }
}

pub fn render_graph_view(frame: &mut Frame, area: Rect, state: &mut AppState) {
    if area.width < 24 || area.height < 8 {
        return;
    }
    frame.render_widget(Clear, area);

    let center_id = state
        .graph_center_id
        .clone()
        .filter(|id| state.ontology.nodes.contains_key(id))
        .or_else(|| state.ontology.top_connected_node_id());

    if center_id != state.graph_center_id {
        state.graph_center_id = center_id.clone();
    }

    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(6)])
        .split(area);

    use argus_core::i18n::t;
    // Üst Araç Çubuğu
    let hop_lbl = format!(" [1/2: {}-HOP] ", state.graph_max_hops.clamp(1, 2));
    let stix_lbl = " [S: STIX 2.1 + GraphML] ";
    let case_lbl = format!(" [Ctrl+B: {}({})] ", t("Vaka", "Case"), state.active_case.items.len());
    let stats_lbl = format!(
        "  {}: {} {} │ {} {} │ {} ",
        t("ONTOLOJI", "ONTOLOGY"),
        state.ontology.nodes.len(),
        t("Dugum", "Nodes"),
        state.ontology.links.len(),
        t("Baglanti", "Links"),
        t("Enter/Tikla: Pivot │ Oklar: Kenar Sec", "Enter/Click: Pivot │ Arrows: Select Edge")
    );

    let mut bx = root[0].x;
    let right = root[0].x + root[0].width;
    for (lbl, tgt) in [
        (hop_lbl.as_str(), HitTarget::GraphHopToggle),
        (stix_lbl, HitTarget::GraphExportStix),
        (case_lbl.as_str(), HitTarget::CaseAddSelected),
    ] {
        let w = lbl.chars().count() as u16;
        if bx < right {
            state.hit_tester.register(
                Rect { x: bx, y: root[0].y, width: w.min(right - bx), height: 1 },
                tgt,
            );
        }
        bx = bx.saturating_add(w + 1);
    }

    let bar = Line::from(vec![
        Span::styled(
            hop_lbl,
            Style::default()
                .fg(TELETEXT_BLACK)
                .bg(TELETEXT_CYAN)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(" "),
        Span::styled(
            stix_lbl,
            Style::default()
                .fg(TELETEXT_BLACK)
                .bg(TELETEXT_YELLOW)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(" "),
        Span::styled(
            case_lbl,
            Style::default()
                .fg(TELETEXT_GREEN)
                .bg(BG_SURFACE)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(stats_lbl, Style::default().fg(FG_SECONDARY)),
    ]);
    frame.render_widget(
        Paragraph::new(bar).style(Style::default().bg(BG_PANEL)),
        root[0],
    );

    let cols = if root[1].width >= 76 {
        Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(62), Constraint::Percentage(38)])
            .split(root[1])
    } else {
        Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Percentage(55), Constraint::Percentage(45)])
            .split(root[1])
    };

    let Some(ref cid) = center_id else {
        let empty = Paragraph::new(vec![
            Line::from(Span::styled(
                "Ontoloji grafiginde henuz bagli varlik yok.",
                Style::default().fg(TELETEXT_YELLOW).add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(
                "Canli ADS-B/AIS/AAR/Yaptirim akislari geldikce veya F7:SIBER'de [P: Graph Pivot] calistirdiginizda bilgi grafigi otomatik dolacaktir.",
                Style::default().fg(FG_SECONDARY),
            )),
        ])
        .wrap(Wrap { trim: true })
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(BORDER_ACTIVE))
                .title(" [ GOTHAM LINK ANALIZI (L) ] ")
                .style(Style::default().bg(BG_PRIMARY)),
        );
        frame.render_widget(empty, root[1]);
        return;
    };

    let ego = state.ontology.ego_graph(cid, state.graph_max_hops);
    let Some(ref center_node) = ego.center else {
        return;
    };

    // 1. SOL: Radyal Braille + ASCII Bağlantı Haritası
    let graph_block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(BORDER_ACTIVE))
        .title(format!(
            " [ ◆ GOTHAM LINK ANALIZI: [{}] {} ({} Dugum / {} Kenar) ] ",
            center_node.kind.short_tag(),
            center_node.label,
            ego.nodes.len(),
            ego.links.len()
        ))
        .style(Style::default().bg(BG_PRIMARY));
    let canvas_inner = graph_block.inner(cols[0]);
    frame.render_widget(graph_block, cols[0]);

    // Radyal koordinat yerleşimi: Merkez (0,0), komşular çemberde (-100..100)
    let neighbors: Vec<&OntologyNode> = ego
        .nodes
        .iter()
        .filter(|n| n.id != center_node.id)
        .collect();
    let mut positions: std::collections::HashMap<String, (f64, f64)> =
        std::collections::HashMap::new();
    positions.insert(center_node.id.clone(), (0.0, 0.0));

    let n_count = neighbors.len().max(1);
    for (i, nb) in neighbors.iter().enumerate() {
        let is_direct = ego
            .links
            .iter()
            .any(|l| (l.from_id == center_node.id && l.to_id == nb.id) || (l.to_id == center_node.id && l.from_id == nb.id));
        let radius = if is_direct { 64.0 } else { 90.0 };
        let angle = (i as f64) * (2.0 * PI / (n_count as f64)) - PI / 2.0;
        positions.insert(nb.id.clone(), (radius * angle.cos(), radius * angle.sin()));
    }

    let canvas = Canvas::default()
        .marker(Marker::Braille)
        .x_bounds([-112.0, 112.0])
        .y_bounds([-112.0, 112.0])
        .background_color(BG_PRIMARY)
        .paint(|ctx| {
            for link in &ego.links {
                if let (Some(&(x1, y1)), Some(&(x2, y2))) =
                    (positions.get(&link.from_id), positions.get(&link.to_id))
                {
                    ctx.draw(&CanvasLine {
                        x1,
                        y1,
                        x2,
                        y2,
                        color: link_color(link.kind),
                    });
                }
            }
        });
    frame.render_widget(canvas, canvas_inner);

    // Düğüm etiketlerini Canvas üzerine net biçimde bindir
    if canvas_inner.width >= 10 && canvas_inner.height >= 4 {
        let buf = frame.buffer_mut();
        let to_xy = |x: f64, y: f64| -> (u16, u16) {
            let nx = (x + 112.0) / 224.0;
            let ny = (112.0 - y) / 224.0;
            let sx = canvas_inner.x
                + ((nx * (canvas_inner.width as f64)) as u16)
                    .min(canvas_inner.width.saturating_sub(1));
            let sy = canvas_inner.y
                + ((ny * (canvas_inner.height as f64)) as u16)
                    .min(canvas_inner.height.saturating_sub(1));
            (sx, sy)
        };
        let put_badge = |buf: &mut ratatui::buffer::Buffer,
                         cx: u16,
                         cy: u16,
                         text: &str,
                         fg: Color,
                         bg: Color| {
            let w = text.chars().count() as u16;
            let start_x = cx.saturating_sub(w / 2).max(canvas_inner.x);
            let max_x = canvas_inner.x + canvas_inner.width;
            for (i, ch) in text.chars().enumerate() {
                let px = start_x.saturating_add(i as u16);
                if px >= max_x {
                    break;
                }
                buf[(px, cy)]
                    .set_char(ch)
                    .set_style(Style::default().fg(fg).bg(bg).add_modifier(Modifier::BOLD));
            }
        };

        for nb in &neighbors {
            if let Some(&(x, y)) = positions.get(&nb.id) {
                let (sx, sy) = to_xy(x, y);
                let col = entity_color(nb.kind, nb.priority);
                let short_lbl: String = nb.label.chars().take(14).collect();
                let badge = format!("[{}:{}]", nb.kind.short_tag(), short_lbl);
                put_badge(buf, sx, sy, &badge, col, BG_SURFACE);
            }
        }
        let (cx, cy) = to_xy(0.0, 0.0);
        let center_badge = format!(
            " ◆ {}:{} ",
            center_node.kind.short_tag(),
            center_node.label.chars().take(16).collect::<String>()
        );
        put_badge(buf, cx, cy, &center_badge, TELETEXT_BLACK, TELETEXT_YELLOW);
    }

    // 2. SAĞ: Soykütüğü (Provenance) + Tıklanabilir Pivot Kenar Listesi
    let right_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(10), Constraint::Min(6)])
        .split(cols[1]);

    let conf_pct = (center_node.provenance.confidence * 100.0).round() as usize;
    let filled = (conf_pct / 10).min(10);
    let conf_bar = format!(
        "{}{} {}%",
        "█".repeat(filled),
        "░".repeat(10 - filled),
        conf_pct
    );
    let coords_str = match (center_node.lat, center_node.lon) {
        (Some(la), Some(lo)) => format!("{:.4}N, {:.4}E", la, lo),
        _ => "Siber / Cografi Degil".to_string(),
    };

    let prov_lines = vec![
        Line::from(vec![
            Span::styled("Varlik  : ", Style::default().fg(FG_SECONDARY)),
            Span::styled(
                format!("[{}] {}", center_node.kind.short_tag(), center_node.label),
                Style::default()
                    .fg(entity_color(center_node.kind, center_node.priority))
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(vec![
            Span::styled("Kimlik  : ", Style::default().fg(FG_SECONDARY)),
            Span::styled(center_node.id.clone(), Style::default().fg(TELETEXT_CYAN)),
        ]),
        Line::from(vec![
            Span::styled("Detay   : ", Style::default().fg(FG_SECONDARY)),
            Span::styled(center_node.subtitle.clone(), Style::default().fg(FG_PRIMARY)),
        ]),
        Line::from(vec![
            Span::styled("Konum   : ", Style::default().fg(FG_SECONDARY)),
            Span::styled(coords_str, Style::default().fg(TELETEXT_GREEN)),
        ]),
        Line::from(vec![
            Span::styled("Guven   : ", Style::default().fg(FG_SECONDARY)),
            Span::styled(conf_bar, Style::default().fg(TELETEXT_YELLOW).add_modifier(Modifier::BOLD)),
        ]),
        Line::from(vec![
            Span::styled("Kaynak  : ", Style::default().fg(FG_SECONDARY)),
            Span::styled(
                center_node.provenance.sources.join(", "),
                Style::default().fg(TELETEXT_CYAN),
            ),
        ]),
        Line::from(vec![
            Span::styled("Gorulme : ", Style::default().fg(FG_SECONDARY)),
            Span::styled(
                format!(
                    "{} -> {} UTC",
                    center_node.provenance.first_seen.format("%H:%M:%S"),
                    center_node.provenance.last_seen.format("%H:%M:%S")
                ),
                Style::default().fg(FG_MUTED),
            ),
        ]),
    ];

    let prov_p = Paragraph::new(prov_lines)
        .wrap(Wrap { trim: true })
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(BORDER_DIM))
                .title(" [ VARLIK SOYKUTUGU (PROVENANCE) ] ")
                .style(Style::default().bg(BG_PANEL)),
        );
    frame.render_widget(prov_p, right_chunks[0]);

    // Kenar / Komşu Pivot Listesi
    let edge_total = ego.links.len();
    if edge_total > 0 && state.graph_selected_edge >= edge_total {
        state.graph_selected_edge = edge_total - 1;
    }
    let avail_h = right_chunks[1].height.saturating_sub(2) as usize;
    let start = if avail_h > 0 && state.graph_selected_edge >= avail_h {
        state.graph_selected_edge + 1 - avail_h
    } else {
        0
    };
    let mut edge_lines = Vec::new();
    let mut hits: Vec<(u16, usize)> = Vec::new();
    for (vis_i, (orig_i, link)) in ego.links.iter().enumerate().skip(start).take(avail_h).enumerate() {
        let is_sel = orig_i == state.graph_selected_edge;
        let other_id = if link.from_id == center_node.id {
            &link.to_id
        } else {
            &link.from_id
        };
        let other_lbl = state
            .ontology
            .nodes
            .get(other_id)
            .map(|n| format!("[{}] {}", n.kind.short_tag(), n.label))
            .unwrap_or_else(|| other_id.clone());
        let bg = if is_sel { BG_HIGHLIGHT } else { BG_PANEL };
        edge_lines.push(Line::from(vec![
            Span::styled(
                if is_sel { "▸ " } else { "  " },
                Style::default().fg(TELETEXT_YELLOW).bg(bg).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("{:<14} ", link.kind.label()),
                Style::default().fg(link_color(link.kind)).bg(bg).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                other_lbl,
                Style::default().fg(if is_sel { TELETEXT_YELLOW } else { FG_PRIMARY }).bg(bg),
            ),
        ]));
        hits.push((right_chunks[1].y + 1 + vis_i as u16, orig_i));
    }
    for (ry, orig_i) in hits {
        state.hit_tester.register(
            Rect {
                x: right_chunks[1].x + 1,
                y: ry,
                width: right_chunks[1].width.saturating_sub(2),
                height: 1,
            },
            HitTarget::GraphEdgeRow(orig_i),
        );
    }
    if edge_lines.is_empty() {
        edge_lines.push(Line::from(Span::styled(
            "  Bu varlik icin baglanti kenari bulunmuyor.",
            Style::default().fg(FG_MUTED),
        )));
    }

    let edge_p = Paragraph::new(edge_lines).block(
        Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(BORDER_ACTIVE))
            .title(format!(
                " [ BAGLANTILAR ({}) │ Enter/Tikla: Komsuya Pivot ] ",
                edge_total
            ))
            .style(Style::default().bg(BG_PANEL)),
    );
    frame.render_widget(edge_p, right_chunks[1]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use argus_core::config::AppConfig;
    use ratatui::{backend::TestBackend, Terminal};

    #[test]
    fn test_graph_view_renders_wide_and_narrow() {
        let mut st = AppState::new(AppConfig::default());
        st.ontology.upsert_node(
            "air:ae0411",
            EntityKind::Aircraft,
            "FORTE11",
            "RQ-4B",
            Some((43.1, 32.5)),
            true,
            "ADS-B",
            0.92,
        );
        st.ontology.upsert_node(
            "base:INC",
            EntityKind::MilitaryBase,
            "Incirlik AB",
            "NATO Airbase",
            Some((37.0, 35.42)),
            true,
            "BaseCatalog",
            1.0,
        );
        st.ontology.upsert_link(
            "air:ae0411",
            "base:INC",
            LinkKind::DepartedNearBase,
            "Sortie",
            "Fusion",
            0.9,
        );
        st.graph_center_id = Some("air:ae0411".to_string());

        for (w, h) in [(120u16, 34u16), (34u16, 12u16)] {
            let backend = TestBackend::new(w, h);
            let mut terminal = Terminal::new(backend).expect("term");
            terminal
                .draw(|f| {
                    let a = f.area();
                    render_graph_view(f, a, &mut st);
                })
                .expect("draw graph");
        }
    }
}
