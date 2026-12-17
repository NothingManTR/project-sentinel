use crate::theme::GuiPalette;
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Mesh, Pos2, Rect, Shape, Stroke, Vec2};

/// GPU vektör sparkline grafiği (ör. API gecikme geçmişi, CII trend, EVI hızı)
pub fn draw_sparkline(
    ui: &mut egui::Ui,
    values: &[u64],
    size: Vec2,
    line_color: Color32,
    bg_color: Color32,
) {
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, CornerRadius::same(3), bg_color);

    if values.is_empty() {
        return;
    }

    let max_v = values.iter().copied().max().unwrap_or(1).max(1) as f32;
    let min_v = values.iter().copied().min().unwrap_or(0) as f32;
    let span = (max_v - min_v).max(1.0);

    let pad = 2.0;
    let w = (rect.width() - pad * 2.0).max(1.0);
    let h = (rect.height() - pad * 2.0).max(1.0);

    if values.len() == 1 {
        let y = rect.bottom() - pad - h * 0.5;
        painter.line_segment(
            [Pos2::new(rect.left() + pad, y), Pos2::new(rect.right() - pad, y)],
            Stroke::new(1.5, line_color),
        );
        return;
    }

    let step = w / ((values.len() - 1) as f32);
    let pts: Vec<Pos2> = values
        .iter()
        .enumerate()
        .map(|(i, &v)| {
            let x = rect.left() + pad + (i as f32) * step;
            let norm = ((v as f32) - min_v) / span;
            let y = rect.bottom() - pad - norm * h;
            Pos2::new(x, y)
        })
        .collect();

    let base_y = rect.bottom() - pad;
    let area_fill = Color32::from_rgba_unmultiplied(line_color.r(), line_color.g(), line_color.b(), 28);
    let mut area_mesh = Mesh::default();
    for (idx, &p) in pts.iter().enumerate() {
        area_mesh.colored_vertex(p, area_fill);
        area_mesh.colored_vertex(Pos2::new(p.x, base_y), Color32::TRANSPARENT);
        if idx > 0 {
            let i = (idx * 2) as u32;
            area_mesh.add_triangle(i - 2, i, i - 1);
            area_mesh.add_triangle(i, i + 1, i - 1);
        }
    }
    painter.add(Shape::mesh(area_mesh));

    for seg in pts.windows(2) {
        painter.line_segment([seg[0], seg[1]], Stroke::new(1.4, line_color));
    }
    if let Some(&last) = pts.last() {
        painter.circle_filled(last, 2.0, line_color);
    }
}

/// Yatay seviye göstergesi (CII 0..100, RSSI, Kp indeksi, Güven skoru)
pub fn draw_bar_gauge(
    ui: &mut egui::Ui,
    fraction: f32,
    size: Vec2,
    fill_color: Color32,
    bg_color: Color32,
    border_color: Color32,
) {
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let painter = ui.painter_at(rect);
    let radius = CornerRadius::same(3);
    painter.rect_filled(rect, radius, bg_color);
    let f = fraction.clamp(0.0, 1.0);
    if f > 0.0 {
        let filled = Rect::from_min_max(
            rect.min,
            Pos2::new(rect.left() + rect.width() * f, rect.bottom()),
        );
        painter.rect_filled(filled, radius, fill_color);
    }
    painter.rect_stroke(rect, radius, Stroke::new(1.0, border_color), egui::StrokeKind::Inside);
}

/// 5 eksenli (0.0..=1.0 normalize) örümcek/radar çokgen grafiği (CII-32 boyut analizi vb.)
#[allow(dead_code)]
pub fn draw_pentagon_radar(
    ui: &mut egui::Ui,
    axes: [(&str, f32); 5],
    size: f32,
    accent: Color32,
    p: &GuiPalette,
) {
    let side = size.max(120.0);
    let alloc_w = (side * 1.24).min(ui.available_width().max(side));
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(alloc_w, side), egui::Sense::hover());
    let painter = ui.painter();

    let center = rect.center();
    let radius = (side * 0.28).max(24.0);
    let label_radius = radius + 10.0;

    let vertex_dir = |i: usize| -> Vec2 {
        let angle = -std::f32::consts::FRAC_PI_2
            + (i as f32) * std::f32::consts::TAU / 5.0;
        Vec2::new(angle.cos(), angle.sin())
    };

    // Eş merkezli 4 beşgen ızgara halkası
    for (ring_idx, frac) in [0.25_f32, 0.50, 0.75, 1.00].iter().enumerate() {
        let ring_pts: Vec<Pos2> = (0..5)
            .map(|i| center + vertex_dir(i) * (radius * *frac))
            .collect();
        let ring_col = if ring_idx == 3 {
            Color32::from_rgba_unmultiplied(
                p.border_active.r(),
                p.border_active.g(),
                p.border_active.b(),
                110,
            )
        } else {
            p.border_dim
        };
        painter.add(Shape::closed_line(ring_pts, Stroke::new(1.0, ring_col)));
    }

    // 5 radyal eksen çizgisi
    for i in 0..5 {
        let outer = center + vertex_dir(i) * radius;
        painter.line_segment([center, outer], Stroke::new(1.0, p.border_dim));
    }

    // Normalize edilmiş veri poligonu (Mesh ile içbükey/dışbükey güvenli dolgu)
    let data_pts: [Pos2; 5] = std::array::from_fn(|i| {
        let norm = axes[i].1.clamp(0.0, 1.0);
        center + vertex_dir(i) * (radius * norm.max(0.04))
    });

    let fill_col = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 68);
    let mut mesh = Mesh::default();
    mesh.colored_vertex(center, fill_col);
    for &pt in &data_pts {
        mesh.colored_vertex(pt, fill_col);
    }
    for i in 0..5_u32 {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % 5);
    }
    painter.add(Shape::mesh(mesh));

    // Veri poligonu dış çizgisi ve köşe noktaları
    painter.add(Shape::closed_line(
        data_pts.to_vec(),
        Stroke::new(1.8, accent),
    ));
    for &pt in &data_pts {
        painter.circle_filled(pt, 3.2, accent);
        painter.circle_stroke(pt, 3.2, Stroke::new(1.0, p.bg_primary));
    }

    // Eksen etiketleri
    let label_font = FontId::proportional(11.0);
    for (i, (label, val)) in axes.iter().enumerate() {
        let dir = vertex_dir(i);
        let pos = center + dir * label_radius;
        let align = match i {
            0 => Align2::CENTER_BOTTOM,
            1 => Align2::LEFT_CENTER,
            2 => Align2::LEFT_TOP,
            3 => Align2::RIGHT_TOP,
            _ => Align2::RIGHT_CENTER,
        };
        let pct = (val.clamp(0.0, 1.0) * 100.0).round() as u32;
        painter.text(
            pos,
            align,
            format!("{} ({})", label, pct),
            label_font.clone(),
            p.fg_secondary,
        );
    }

    if resp.hovered() {
        resp.on_hover_ui(|ui| {
            for (label, val) in axes {
                ui.label(format!("{}: {:.0}%", label, val.clamp(0.0, 1.0) * 100.0));
            }
        });
    }
}
