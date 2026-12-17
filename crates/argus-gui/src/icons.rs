use eframe::egui::{
    self, Color32, CornerRadius, FontId, Mesh, Pos2, Rect, Response, Role, Sense, Shape, Stroke,
    StrokeKind, Ui, Vec2, WidgetInfo,
};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Globe,
    Map2D,
    Radar,
    Naval,
    Satellite,
    Spectrum,
    Osint,
    Cyber,
    Seismic,
    Camera,
    Graph,
    Briefcase,
    Cockpit,
    Cpu,
    Search,
    Sparkles,
    Play,
    Pause,
    Stop,
    VolumeOn,
    VolumeMute,
    Layers,
    Compass,
    Target,
    Refresh,
    Download,
    Pin,
    Shield,
    Alert,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Affiliation {
    Friendly,
    Hostile,
    Neutral,
    Unknown,
}

#[inline]
fn pt(c: Pos2, r: f32, x: f32, y: f32) -> Pos2 {
    Pos2::new(c.x + r * x, c.y + r * y)
}

fn draw_arc(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    start_rad: f32,
    end_rad: f32,
    steps: usize,
    stroke: Stroke,
) {
    let n = steps.max(4);
    let pts: Vec<Pos2> = (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let a = start_rad + (end_rad - start_rad) * t;
            Pos2::new(center.x + radius * a.cos(), center.y + radius * a.sin())
        })
        .collect();
    painter.add(Shape::line(pts, stroke));
}

fn draw_ellipse(
    painter: &egui::Painter,
    center: Pos2,
    rx: f32,
    ry: f32,
    steps: usize,
    stroke: Stroke,
) {
    let n = steps.max(8);
    let pts: Vec<Pos2> = (0..n)
        .map(|i| {
            let a = (i as f32 / n as f32) * TAU;
            Pos2::new(center.x + rx * a.cos(), center.y + ry * a.sin())
        })
        .collect();
    painter.add(Shape::closed_line(pts, stroke));
}

pub fn draw_icon(
    painter: &egui::Painter,
    center: Pos2,
    size: f32,
    icon: Icon,
    color: Color32,
) {
    let r = (size * 0.43).max(3.0);
    let sw = (size * 0.105).clamp(1.1, 2.2);
    let stroke = Stroke::new(sw, color);
    let thin = Stroke::new((sw * 0.8).max(1.0), color);
    let fill_soft = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 44);

    match icon {
        Icon::Globe => {
            let subtle_fill = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 20);
            painter.circle_filled(center, r, subtle_fill);
            painter.circle_stroke(center, r, stroke);
            draw_ellipse(painter, center, r * 0.45, r, 20, thin);
            painter.line_segment([pt(center, r, -0.96, 0.0), pt(center, r, 0.96, 0.0)], thin);
            painter.line_segment([pt(center, r, -0.82, -0.46), pt(center, r, 0.82, -0.46)], thin);
            painter.line_segment([pt(center, r, -0.82, 0.46), pt(center, r, 0.82, 0.46)], thin);
        }
        Icon::Map2D => {
            let pts = vec![
                pt(center, r, -0.92, -0.58),
                pt(center, r, -0.30, -0.78),
                pt(center, r, 0.30, -0.56),
                pt(center, r, 0.92, -0.76),
                pt(center, r, 0.92, 0.58),
                pt(center, r, 0.30, 0.78),
                pt(center, r, -0.30, 0.56),
                pt(center, r, -0.92, 0.76),
            ];
            painter.add(Shape::closed_line(pts, stroke));
            painter.line_segment([pt(center, r, -0.30, -0.78), pt(center, r, -0.30, 0.56)], thin);
            painter.line_segment([pt(center, r, 0.30, -0.56), pt(center, r, 0.30, 0.78)], thin);
        }
        Icon::Radar => {
            let sweep_fill = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 28);
            painter.add(Shape::convex_polygon(
                vec![center, pt(center, r, 0.92, -0.04), pt(center, r, 0.66, -0.68)],
                sweep_fill,
                Stroke::NONE,
            ));
            painter.circle_stroke(center, r, stroke);
            painter.circle_stroke(center, r * 0.54, thin);
            let sweep_end = pt(center, r, 0.68, -0.68);
            painter.line_segment([center, sweep_end], stroke);
            painter.line_segment([center, pt(center, r, 0.96, 0.0)], thin);
            painter.circle_filled(center, (sw * 1.1).max(1.6), color);
            painter.circle_filled(pt(center, r, 0.44, -0.24), (sw * 1.15).max(1.6), color);
        }
        Icon::Naval => {
            // Crisp anchor symbol
            painter.circle_stroke(pt(center, r, 0.0, -0.68), r * 0.20, stroke);
            painter.line_segment([pt(center, r, 0.0, -0.48), pt(center, r, 0.0, 0.82)], stroke);
            painter.line_segment([pt(center, r, -0.46, -0.22), pt(center, r, 0.46, -0.22)], stroke);
            draw_arc(painter, pt(center, r, 0.0, 0.14), r * 0.74, 0.18, PI - 0.18, 12, stroke);
            painter.line_segment([pt(center, r, -0.74, 0.24), pt(center, r, -0.54, 0.14)], stroke);
            painter.line_segment([pt(center, r, 0.74, 0.24), pt(center, r, 0.54, 0.14)], stroke);
        }
        Icon::Satellite => {
            // Diagonal satellite body + solar panels + signal arc
            let body = vec![
                pt(center, r, -0.22, -0.02),
                pt(center, r, 0.02, -0.22),
                pt(center, r, 0.26, 0.02),
                pt(center, r, 0.02, 0.22),
            ];
            painter.add(Shape::convex_polygon(body, fill_soft, stroke));
            let wing_tl = vec![
                pt(center, r, -0.86, -0.64),
                pt(center, r, -0.64, -0.86),
                pt(center, r, -0.18, -0.40),
                pt(center, r, -0.40, -0.18),
            ];
            let wing_br = vec![
                pt(center, r, 0.18, 0.40),
                pt(center, r, 0.40, 0.18),
                pt(center, r, 0.86, 0.64),
                pt(center, r, 0.64, 0.86),
            ];
            painter.add(Shape::convex_polygon(wing_tl, fill_soft, thin));
            painter.add(Shape::convex_polygon(wing_br, fill_soft, thin));
            painter.line_segment([pt(center, r, -0.29, -0.29), pt(center, r, -0.10, -0.10)], thin);
            painter.line_segment([pt(center, r, 0.10, 0.10), pt(center, r, 0.29, 0.29)], thin);
            draw_arc(painter, pt(center, r, -0.18, 0.18), r * 0.36, FRAC_PI_2, PI, 6, thin);
            draw_arc(painter, pt(center, r, -0.18, 0.18), r * 0.62, FRAC_PI_2, PI, 8, thin);
        }
        Icon::Spectrum => {
            let heights = [0.35_f32, 0.82, 0.55, 0.96, 0.44];
            let bar_stroke = Stroke::new((sw * 1.15).max(1.5), color);
            for (idx, h) in heights.iter().enumerate() {
                let x = -0.68 + idx as f32 * 0.34;
                painter.line_segment(
                    [pt(center, r, x, 0.72), pt(center, r, x, 0.72 - *h * 1.38)],
                    bar_stroke,
                );
            }
            painter.line_segment([pt(center, r, -0.90, 0.78), pt(center, r, 0.90, 0.78)], thin);
        }
        Icon::Osint => {
            // Intelligence eye
            let top: Vec<Pos2> = (0..=10)
                .map(|i| {
                    let t = i as f32 / 10.0;
                    let x = -0.92 + t * 1.84;
                    let y = -0.56 * (1.0 - (x / 0.92).powi(2));
                    pt(center, r, x, y)
                })
                .collect();
            let bot: Vec<Pos2> = (0..=10)
                .map(|i| {
                    let t = i as f32 / 10.0;
                    let x = -0.92 + t * 1.84;
                    let y = 0.56 * (1.0 - (x / 0.92).powi(2));
                    pt(center, r, x, y)
                })
                .collect();
            painter.add(Shape::line(top, stroke));
            painter.add(Shape::line(bot, stroke));
            painter.circle_stroke(center, r * 0.36, stroke);
            painter.circle_filled(center, r * 0.14, color);
        }
        Icon::Cyber => {
            let rect = Rect::from_min_max(pt(center, r, -0.88, -0.68), pt(center, r, 0.88, 0.68));
            painter.rect_stroke(rect, CornerRadius::same(2), stroke, StrokeKind::Middle);
            painter.add(Shape::line(
                vec![
                    pt(center, r, -0.52, -0.26),
                    pt(center, r, -0.18, 0.02),
                    pt(center, r, -0.52, 0.30),
                ],
                stroke,
            ));
            painter.line_segment([pt(center, r, 0.02, 0.30), pt(center, r, 0.52, 0.30)], stroke);
        }
        Icon::Seismic => {
            let pts = vec![
                pt(center, r, -0.94, 0.06),
                pt(center, r, -0.48, 0.06),
                pt(center, r, -0.32, -0.38),
                pt(center, r, -0.12, 0.68),
                pt(center, r, 0.10, -0.86),
                pt(center, r, 0.32, 0.44),
                pt(center, r, 0.48, -0.18),
                pt(center, r, 0.62, 0.06),
                pt(center, r, 0.94, 0.06),
            ];
            painter.add(Shape::line(pts, stroke));
        }
        Icon::Camera => {
            let body = Rect::from_min_max(pt(center, r, -0.88, -0.46), pt(center, r, 0.30, 0.46));
            painter.rect_filled(body, CornerRadius::same(2), fill_soft);
            painter.rect_stroke(body, CornerRadius::same(2), stroke, StrokeKind::Middle);
            let lens = vec![
                pt(center, r, 0.32, -0.22),
                pt(center, r, 0.86, -0.44),
                pt(center, r, 0.86, 0.44),
                pt(center, r, 0.32, 0.22),
            ];
            painter.add(Shape::convex_polygon(lens, fill_soft, stroke));
            painter.circle_filled(pt(center, r, -0.52, -0.12), (sw * 0.9).max(1.3), color);
        }
        Icon::Graph => {
            let n1 = pt(center, r, -0.62, -0.52);
            let n2 = pt(center, r, 0.62, -0.42);
            let n3 = pt(center, r, -0.18, 0.64);
            let n4 = pt(center, r, 0.68, 0.46);
            painter.line_segment([n1, n2], thin);
            painter.line_segment([n1, n3], thin);
            painter.line_segment([n2, n3], thin);
            painter.line_segment([n2, n4], thin);
            painter.line_segment([n3, n4], thin);
            for node in [n1, n2, n3, n4] {
                painter.circle_filled(node, r * 0.21, fill_soft);
                painter.circle_stroke(node, r * 0.21, stroke);
            }
        }
        Icon::Briefcase => {
            let box_rect = Rect::from_min_max(pt(center, r, -0.88, -0.42), pt(center, r, 0.88, 0.72));
            painter.rect_filled(box_rect, CornerRadius::same(2), fill_soft);
            painter.rect_stroke(box_rect, CornerRadius::same(2), stroke, StrokeKind::Middle);
            let handle = vec![
                pt(center, r, -0.34, -0.42),
                pt(center, r, -0.34, -0.74),
                pt(center, r, 0.34, -0.74),
                pt(center, r, 0.34, -0.42),
            ];
            painter.add(Shape::line(handle, stroke));
            painter.line_segment([pt(center, r, -0.88, 0.08), pt(center, r, 0.88, 0.08)], thin);
            painter.line_segment([pt(center, r, -0.14, 0.08), pt(center, r, 0.14, 0.08)], stroke);
        }
        Icon::Cockpit => {
            painter.circle_stroke(center, r * 0.90, thin);
            painter.line_segment([pt(center, r, -0.78, 0.04), pt(center, r, 0.78, 0.04)], thin);
            painter.line_segment([pt(center, r, -0.28, -0.44), pt(center, r, 0.28, -0.44)], thin);
            painter.line_segment([pt(center, r, -0.22, 0.46), pt(center, r, 0.22, 0.46)], thin);
            painter.add(Shape::line(
                vec![
                    pt(center, r, -0.58, -0.16),
                    pt(center, r, -0.20, -0.16),
                    pt(center, r, 0.0, 0.04),
                    pt(center, r, 0.20, -0.16),
                    pt(center, r, 0.58, -0.16),
                ],
                stroke,
            ));
        }
        Icon::Cpu => {
            let outer = Rect::from_min_max(pt(center, r, -0.54, -0.54), pt(center, r, 0.54, 0.54));
            let inner = Rect::from_min_max(pt(center, r, -0.22, -0.22), pt(center, r, 0.22, 0.22));
            painter.rect_filled(outer, CornerRadius::same(2), fill_soft);
            painter.rect_stroke(outer, CornerRadius::same(2), stroke, StrokeKind::Middle);
            painter.rect_stroke(inner, CornerRadius::same(1), thin, StrokeKind::Middle);
            for offset in [-0.30_f32, 0.0, 0.30] {
                painter.line_segment([pt(center, r, offset, -0.54), pt(center, r, offset, -0.88)], thin);
                painter.line_segment([pt(center, r, offset, 0.54), pt(center, r, offset, 0.88)], thin);
                painter.line_segment([pt(center, r, -0.54, offset), pt(center, r, -0.88, offset)], thin);
                painter.line_segment([pt(center, r, 0.54, offset), pt(center, r, 0.88, offset)], thin);
            }
        }
        Icon::Search => {
            let lens_c = pt(center, r, -0.18, -0.18);
            painter.circle_stroke(lens_c, r * 0.54, stroke);
            painter.line_segment([pt(center, r, 0.22, 0.22), pt(center, r, 0.84, 0.84)], stroke);
        }
        Icon::Sparkles => {
            let star = vec![
                pt(center, r, -0.10, -0.88),
                pt(center, r, 0.08, -0.22),
                pt(center, r, 0.72, -0.06),
                pt(center, r, 0.08, 0.12),
                pt(center, r, -0.10, 0.78),
                pt(center, r, -0.28, 0.12),
                pt(center, r, -0.92, -0.06),
                pt(center, r, -0.28, -0.22),
            ];
            painter.add(Shape::closed_line(star, stroke));
            painter.line_segment([pt(center, r, 0.62, -0.86), pt(center, r, 0.62, -0.44)], thin);
            painter.line_segment([pt(center, r, 0.41, -0.65), pt(center, r, 0.83, -0.65)], thin);
        }
        Icon::Play => {
            let tri = vec![
                pt(center, r, -0.52, -0.74),
                pt(center, r, 0.76, 0.0),
                pt(center, r, -0.52, 0.74),
            ];
            painter.add(Shape::convex_polygon(tri, color, stroke));
        }
        Icon::Pause => {
            let left = Rect::from_min_max(pt(center, r, -0.58, -0.68), pt(center, r, -0.18, 0.68));
            let right = Rect::from_min_max(pt(center, r, 0.18, -0.68), pt(center, r, 0.58, 0.68));
            painter.rect_filled(left, CornerRadius::same(1), color);
            painter.rect_filled(right, CornerRadius::same(1), color);
        }
        Icon::Stop => {
            let sq = Rect::from_min_max(pt(center, r, -0.58, -0.58), pt(center, r, 0.58, 0.58));
            painter.rect_filled(sq, CornerRadius::same(2), color);
        }
        Icon::VolumeOn => {
            let body = vec![
                pt(center, r, -0.82, -0.28),
                pt(center, r, -0.42, -0.28),
                pt(center, r, 0.06, -0.68),
                pt(center, r, 0.06, 0.68),
                pt(center, r, -0.42, 0.28),
                pt(center, r, -0.82, 0.28),
            ];
            painter.add(Shape::convex_polygon(body, fill_soft, stroke));
            draw_arc(painter, pt(center, r, 0.12, 0.0), r * 0.42, -FRAC_PI_4, FRAC_PI_4, 6, stroke);
            draw_arc(painter, pt(center, r, 0.12, 0.0), r * 0.72, -FRAC_PI_4, FRAC_PI_4, 8, thin);
        }
        Icon::VolumeMute => {
            let body = vec![
                pt(center, r, -0.84, -0.28),
                pt(center, r, -0.44, -0.28),
                pt(center, r, 0.04, -0.68),
                pt(center, r, 0.04, 0.68),
                pt(center, r, -0.44, 0.28),
                pt(center, r, -0.84, 0.28),
            ];
            painter.add(Shape::convex_polygon(body, fill_soft, stroke));
            painter.line_segment([pt(center, r, 0.30, -0.32), pt(center, r, 0.84, 0.32)], stroke);
            painter.line_segment([pt(center, r, 0.84, -0.32), pt(center, r, 0.30, 0.32)], stroke);
        }
        Icon::Layers => {
            let top = vec![
                pt(center, r, 0.0, -0.78),
                pt(center, r, 0.86, -0.34),
                pt(center, r, 0.0, 0.10),
                pt(center, r, -0.86, -0.34),
            ];
            painter.add(Shape::convex_polygon(top, fill_soft, stroke));
            painter.add(Shape::line(
                vec![
                    pt(center, r, -0.86, 0.04),
                    pt(center, r, 0.0, 0.48),
                    pt(center, r, 0.86, 0.04),
                ],
                stroke,
            ));
            painter.add(Shape::line(
                vec![
                    pt(center, r, -0.86, 0.40),
                    pt(center, r, 0.0, 0.84),
                    pt(center, r, 0.86, 0.40),
                ],
                thin,
            ));
        }
        Icon::Compass => {
            painter.circle_stroke(center, r * 0.92, stroke);
            let north = vec![
                pt(center, r, 0.42, -0.42),
                pt(center, r, 0.14, 0.14),
                pt(center, r, -0.14, -0.14),
            ];
            let south = vec![
                pt(center, r, -0.42, 0.42),
                pt(center, r, -0.14, -0.14),
                pt(center, r, 0.14, 0.14),
            ];
            painter.add(Shape::convex_polygon(north, color, Stroke::NONE));
            painter.add(Shape::convex_polygon(south, fill_soft, thin));
            painter.circle_filled(center, (sw * 0.85).max(1.2), color);
        }
        Icon::Target => {
            painter.circle_stroke(center, r * 0.66, stroke);
            painter.circle_stroke(center, r * 0.30, thin);
            painter.circle_filled(center, r * 0.12, color);
            painter.line_segment([pt(center, r, 0.0, -0.96), pt(center, r, 0.0, -0.46)], stroke);
            painter.line_segment([pt(center, r, 0.0, 0.46), pt(center, r, 0.0, 0.96)], stroke);
            painter.line_segment([pt(center, r, -0.96, 0.0), pt(center, r, -0.46, 0.0)], stroke);
            painter.line_segment([pt(center, r, 0.46, 0.0), pt(center, r, 0.96, 0.0)], stroke);
        }
        Icon::Refresh => {
            draw_arc(painter, center, r * 0.78, -FRAC_PI_4, 1.35 * PI, 14, stroke);
            painter.add(Shape::line(
                vec![
                    pt(center, r, 0.28, -0.78),
                    pt(center, r, 0.62, -0.54),
                    pt(center, r, 0.34, -0.24),
                ],
                stroke,
            ));
        }
        Icon::Download => {
            painter.line_segment([pt(center, r, 0.0, -0.82), pt(center, r, 0.0, 0.34)], stroke);
            painter.add(Shape::line(
                vec![
                    pt(center, r, -0.42, -0.06),
                    pt(center, r, 0.0, 0.38),
                    pt(center, r, 0.42, -0.06),
                ],
                stroke,
            ));
            painter.add(Shape::line(
                vec![
                    pt(center, r, -0.78, 0.42),
                    pt(center, r, -0.78, 0.78),
                    pt(center, r, 0.78, 0.78),
                    pt(center, r, 0.78, 0.42),
                ],
                stroke,
            ));
        }
        Icon::Pin => {
            draw_arc(painter, pt(center, r, 0.0, -0.24), r * 0.56, PI - 0.32, TAU + 0.32, 12, stroke);
            painter.line_segment([pt(center, r, -0.52, -0.06), pt(center, r, 0.0, 0.88)], stroke);
            painter.line_segment([pt(center, r, 0.52, -0.06), pt(center, r, 0.0, 0.88)], stroke);
            painter.circle_filled(pt(center, r, 0.0, -0.24), r * 0.18, color);
        }
        Icon::Shield => {
            let pts = vec![
                pt(center, r, 0.0, -0.88),
                pt(center, r, 0.76, -0.58),
                pt(center, r, 0.68, 0.18),
                pt(center, r, 0.0, 0.88),
                pt(center, r, -0.68, 0.18),
                pt(center, r, -0.76, -0.58),
            ];
            painter.add(Shape::convex_polygon(pts, fill_soft, stroke));
            painter.add(Shape::line(
                vec![
                    pt(center, r, -0.34, 0.02),
                    pt(center, r, -0.06, 0.30),
                    pt(center, r, 0.40, -0.22),
                ],
                thin,
            ));
        }
        Icon::Alert => {
            let tri = vec![
                pt(center, r, 0.0, -0.84),
                pt(center, r, 0.86, 0.74),
                pt(center, r, -0.86, 0.74),
            ];
            painter.add(Shape::convex_polygon(tri, fill_soft, stroke));
            painter.line_segment([pt(center, r, 0.0, -0.34), pt(center, r, 0.0, 0.24)], stroke);
            painter.circle_filled(pt(center, r, 0.0, 0.48), (sw * 0.95).max(1.4), color);
        }
    }
}

pub fn icon_button(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    accent: Color32,
    selected: bool,
) -> Response {
    let icon_sz = 13.0_f32;
    let pad_x = if label.is_empty() { 5.0 } else { 7.0 };
    let pad_y = 3.5_f32;
    let gap = if label.is_empty() { 0.0 } else { 5.0 };

    let font_id = FontId::proportional(12.0);
    let galley = if label.is_empty() {
        None
    } else {
        Some(ui.painter().layout_no_wrap(label.to_string(), font_id, accent))
    };

    let text_w = galley.as_ref().map_or(0.0, |g| g.size().x);
    let text_h = galley.as_ref().map_or(icon_sz, |g| g.size().y);
    let total_w = pad_x * 2.0 + icon_sz + gap + text_w;
    let total_h = (pad_y * 2.0 + text_h.max(icon_sz)).clamp(22.0, 24.0);

    let (rect, resp) = ui.allocate_exact_size(Vec2::new(total_w, total_h), Sense::click());
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), label));

    if ui.is_rect_visible(rect) {
        let hovered = resp.hovered();
        let active = resp.is_pointer_button_down_on();
        let visuals = ui.visuals();

        let (bg, border, fg) = if selected {
            (
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 38),
                Stroke::new(
                    1.0,
                    Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 135),
                ),
                accent,
            )
        } else if active {
            (
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 46),
                Stroke::new(1.0, accent),
                accent,
            )
        } else if hovered {
            (
                visuals.widgets.hovered.bg_fill,
                visuals.widgets.hovered.bg_stroke,
                visuals.widgets.hovered.fg_stroke.color,
            )
        } else {
            (
                Color32::TRANSPARENT,
                Stroke::NONE,
                visuals.widgets.inactive.fg_stroke.color,
            )
        };

        let painter = ui.painter();
        let radius = CornerRadius::same(6);
        if bg != Color32::TRANSPARENT {
            painter.rect_filled(rect, radius, bg);
        }
        if border != Stroke::NONE {
            painter.rect_stroke(rect, radius, border, StrokeKind::Inside);
        }

        let icon_center = if label.is_empty() {
            rect.center()
        } else {
            Pos2::new(rect.left() + pad_x + icon_sz * 0.5, rect.center().y)
        };
        let icon_color = if selected || active || hovered { accent } else { fg };
        draw_icon(painter, icon_center, icon_sz, icon, icon_color);

        if let Some(g) = galley {
            let text_pos = Pos2::new(
                rect.left() + pad_x + icon_sz + gap,
                rect.center().y - g.size().y * 0.5,
            );
            painter.galley(text_pos, g, fg);
        }
    }

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    resp
}

fn quatrefoil_outline(center: Pos2, size: f32) -> (Vec<Pos2>, [(Pos2, f32); 4]) {
    let d = size * 0.30;
    let lobe_r = size * 0.48;
    // Lobes at Top, Right, Bottom, Left
    let centers = [
        Pos2::new(center.x, center.y - d),
        Pos2::new(center.x + d, center.y),
        Pos2::new(center.x, center.y + d),
        Pos2::new(center.x - d, center.y),
    ];

    // Intersection between Top (0, -d) and Right (d, 0) lies at (u, -u)
    // 2u^2 - 2du + d^2 - lobe_r^2 = 0 => u = (d + sqrt(2*lobe_r^2 - d^2)) / 2
    let disc = (2.0 * lobe_r * lobe_r - d * d).max(0.0).sqrt();
    let u = (d + disc) * 0.5;
    // Angle from Top lobe center (0, -d) to (u, -u) is atan2(d - u, u)
    let top_end = (d - u).atan2(u); // slightly negative/positive near -PI/4..0
    let top_start = -PI - top_end;

    let mut pts = Vec::with_capacity(36);
    let steps = 8_usize;
    for (lobe_idx, &lc) in centers.iter().enumerate() {
        let rot = lobe_idx as f32 * FRAC_PI_2;
        let a0 = top_start + rot;
        let a1 = top_end + rot;
        for s in 0..steps {
            let t = s as f32 / steps as f32;
            let a = a0 + (a1 - a0) * t;
            pts.push(Pos2::new(lc.x + lobe_r * a.cos(), lc.y + lobe_r * a.sin()));
        }
    }
    let lobes = [
        (centers[0], lobe_r),
        (centers[1], lobe_r),
        (centers[2], lobe_r),
        (centers[3], lobe_r),
    ];
    (pts, lobes)
}

#[allow(clippy::too_many_arguments)]
pub fn draw_mil2525_marker(
    painter: &egui::Painter,
    center: Pos2,
    size: f32,
    aff: Affiliation,
    heading_deg: Option<f64>,
    fill: Color32,
    stroke_col: Color32,
    selected: bool,
) {
    let s = size.max(5.0);

    // Selection halo + corner target brackets
    if selected {
        let halo_col = Color32::from_rgba_unmultiplied(stroke_col.r(), stroke_col.g(), stroke_col.b(), 185);
        painter.circle_stroke(center, s * 1.42, Stroke::new(1.4, halo_col));
        let b = s * 1.18;
        let t = s * 0.42;
        let bstroke = Stroke::new(1.6, stroke_col);
        for (sx, sy) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let corner = Pos2::new(center.x + sx * b, center.y + sy * b);
            painter.line_segment([corner, Pos2::new(corner.x - sx * t, corner.y)], bstroke);
            painter.line_segment([corner, Pos2::new(corner.x, corner.y - sy * t)], bstroke);
        }
    }

    // Heading leader vector (0 deg = North / up)
    if let Some(hdg) = heading_deg {
        if hdg.is_finite() {
            let rad = (hdg as f32).to_radians();
            let dir = Vec2::new(rad.sin(), -rad.cos());
            let perp = Vec2::new(-dir.y, dir.x);
            let start = center + dir * (s * 0.72);
            let tip = center + dir * (s * 1.72);
            let vec_stroke = Stroke::new(1.5, stroke_col);
            painter.line_segment([start, tip], vec_stroke);
            let head_back = tip - dir * (s * 0.36);
            painter.line_segment([tip, head_back + perp * (s * 0.20)], vec_stroke);
            painter.line_segment([tip, head_back - perp * (s * 0.20)], vec_stroke);
        }
    }

    let frame_stroke = Stroke::new(1.6, stroke_col);
    match aff {
        Affiliation::Friendly => {
            // MIL-STD-2525D Friendly Land/Air/Sea frame: horizontal rectangle
            let rect = Rect::from_center_size(center, Vec2::new(s * 1.50, s * 1.04));
            painter.rect_filled(rect, CornerRadius::same(2), fill);
            painter.rect_stroke(rect, CornerRadius::same(2), frame_stroke, StrokeKind::Middle);
        }
        Affiliation::Hostile => {
            // MIL-STD-2525D Hostile frame: diamond
            let r = s * 0.86;
            let pts = vec![
                Pos2::new(center.x, center.y - r),
                Pos2::new(center.x + r, center.y),
                Pos2::new(center.x, center.y + r),
                Pos2::new(center.x - r, center.y),
            ];
            painter.add(Shape::convex_polygon(pts, fill, frame_stroke));
        }
        Affiliation::Neutral => {
            // MIL-STD-2525D Neutral frame: square
            let rect = Rect::from_center_size(center, Vec2::splat(s * 1.24));
            painter.rect_filled(rect, CornerRadius::same(1), fill);
            painter.rect_stroke(rect, CornerRadius::same(1), frame_stroke, StrokeKind::Middle);
        }
        Affiliation::Unknown => {
            // MIL-STD-2525D Unknown frame: quatrefoil
            let (outline, lobes) = quatrefoil_outline(center, s);
            for (lc, lr) in lobes {
                painter.circle_filled(lc, lr, fill);
            }
            let core = Rect::from_center_size(center, Vec2::splat(s * 0.56));
            painter.rect_filled(core, CornerRadius::ZERO, fill);
            painter.add(Shape::closed_line(outline, frame_stroke));
        }
    }

    // Center position dot
    painter.circle_filled(center, (s * 0.16).clamp(1.6, 3.0), stroke_col);
}

#[inline]
fn heading_basis(heading_deg: Option<f64>) -> (Vec2, Vec2) {
    let rad = heading_deg
        .filter(|h| h.is_finite())
        .unwrap_or(0.0) as f32;
    let rad = rad.to_radians();
    let fwd = Vec2::new(rad.sin(), -rad.cos());
    let right = Vec2::new(-fwd.y, fwd.x);
    (fwd, right)
}

#[inline]
fn oriented_pt(center: Pos2, fwd: Vec2, right: Vec2, scale: f32, x: f32, y: f32) -> Pos2 {
    Pos2::new(
        center.x + (right.x * x + fwd.x * y) * scale,
        center.y + (right.y * x + fwd.y * y) * scale,
    )
}

#[allow(dead_code)]
#[inline]
fn draw_selection_ring(painter: &egui::Painter, center: Pos2, radius: f32, color: Color32) {
    painter.circle_stroke(
        center,
        radius,
        Stroke::new(
            1.3,
            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 205),
        ),
    );
    painter.circle_stroke(
        center,
        radius * 1.24,
        Stroke::new(
            1.0,
            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 72),
        ),
    );
}

/// Macro-zoom oriented micro chevron/dot for high-density civilian air traffic.
pub fn draw_micro_dart(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    heading_deg: Option<f64>,
    color: Color32,
) {
    let r = radius.max(1.4);
    if let Some(hdg) = heading_deg.filter(|h| h.is_finite()) {
        let (fwd, right) = heading_basis(Some(hdg));
        let pts = vec![
            oriented_pt(center, fwd, right, r, 0.0, 1.12),
            oriented_pt(center, fwd, right, r, 0.72, -0.78),
            oriented_pt(center, fwd, right, r, -0.72, -0.78),
        ];
        painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
    } else {
        painter.circle_filled(center, r * 0.85, color);
    }
}

/// Flightradar24-style swept-wing jet silhouette rotated by `heading_deg`.
#[allow(dead_code)]
pub fn draw_aircraft_vector(
    painter: &egui::Painter,
    center: Pos2,
    size: f32,
    heading_deg: Option<f64>,
    fill: Color32,
    selected: bool,
) {
    let s = size.max(4.0);
    if selected {
        draw_selection_ring(painter, center, s * 1.48, fill);
    }

    let (fwd, right) = heading_basis(heading_deg);
    const SILHOUETTE: [(f32, f32); 16] = [
        (0.0, 1.00),   // 0: nose
        (0.13, 0.42),  // 1: forward fuselage right
        (0.96, -0.14), // 2: wingtip right
        (0.92, -0.30), // 3: trailing wingtip right
        (0.13, -0.06), // 4: aft wing root right
        (0.11, -0.56), // 5: tail root right
        (0.44, -0.82), // 6: stabilizer tip right
        (0.40, -0.94), // 7: trailing stabilizer right
        (0.0, -0.80),  // 8: tailcone
        (-0.40, -0.94),// 9: trailing stabilizer left
        (-0.44, -0.82),// 10: stabilizer tip left
        (-0.11, -0.56),// 11: tail root left
        (-0.13, -0.06),// 12: aft wing root left
        (-0.92, -0.30),// 13: trailing wingtip left
        (-0.96, -0.14),// 14: wingtip left
        (-0.13, 0.42), // 15: forward fuselage left
    ];

    let mut outline_pts = Vec::with_capacity(SILHOUETTE.len());
    let mut mesh = Mesh::default();
    for &(x, y) in &SILHOUETTE {
        let p = oriented_pt(center, fwd, right, s, x, y);
        outline_pts.push(p);
        mesh.colored_vertex(p, fill);
    }

    // Disjoint convex decomposition: fuselage spine, right/left main wings, right/left tailplane.
    const TRIS: [[u32; 3]; 14] = [
        [0, 1, 4],
        [0, 4, 5],
        [0, 5, 8],
        [0, 8, 11],
        [0, 11, 12],
        [0, 12, 15],
        [1, 2, 3],
        [1, 3, 4],
        [15, 12, 13],
        [15, 13, 14],
        [5, 6, 7],
        [5, 7, 8],
        [11, 8, 9],
        [11, 9, 10],
    ];
    for [a, b, c] in TRIS {
        mesh.add_triangle(a, b, c);
    }
    painter.add(Shape::mesh(mesh));

    let outline = Stroke::new(1.2, Color32::from_rgba_unmultiplied(6, 9, 15, 225));
    painter.add(Shape::closed_line(outline_pts, outline));
    let ridge = Color32::from_rgba_unmultiplied(
        ((fill.r() as u16 + 255) / 2) as u8,
        ((fill.g() as u16 + 255) / 2) as u8,
        ((fill.b() as u16 + 255) / 2) as u8,
        215,
    );
    painter.line_segment(
        [
            oriented_pt(center, fwd, right, s, 0.0, 0.74),
            oriented_pt(center, fwd, right, s, 0.0, -0.66),
        ],
        Stroke::new((s * 0.08).clamp(0.9, 1.5), ridge),
    );
}

/// MarineTraffic-style pointed ship hull pentagon rotated by `heading_deg`.
#[allow(dead_code)]
pub fn draw_vessel_vector(
    painter: &egui::Painter,
    center: Pos2,
    size: f32,
    heading_deg: Option<f64>,
    fill: Color32,
    selected: bool,
) {
    let s = size.max(3.5);
    if selected {
        draw_selection_ring(painter, center, s * 1.48, fill);
    }

    let (fwd, right) = heading_basis(heading_deg);
    let hull = vec![
        oriented_pt(center, fwd, right, s, 0.0, 1.05),
        oriented_pt(center, fwd, right, s, 0.52, 0.28),
        oriented_pt(center, fwd, right, s, 0.42, -0.88),
        oriented_pt(center, fwd, right, s, -0.42, -0.88),
        oriented_pt(center, fwd, right, s, -0.52, 0.28),
    ];
    let outline = Stroke::new(1.2, Color32::from_rgba_unmultiplied(6, 9, 15, 225));
    painter.add(Shape::convex_polygon(hull, fill, outline));
    let bridge = vec![
        oriented_pt(center, fwd, right, s, 0.26, -0.32),
        oriented_pt(center, fwd, right, s, 0.26, -0.64),
        oriented_pt(center, fwd, right, s, -0.26, -0.64),
        oriented_pt(center, fwd, right, s, -0.26, -0.32),
    ];
    let bridge_col = Color32::from_rgba_unmultiplied(
        ((fill.r() as u16 + 255) / 2) as u8,
        ((fill.g() as u16 + 255) / 2) as u8,
        ((fill.b() as u16 + 255) / 2) as u8,
        220,
    );
    painter.add(Shape::convex_polygon(bridge, bridge_col, Stroke::NONE));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_quatrefoil_outline_points_valid() {
        let (pts, lobes) = quatrefoil_outline(Pos2::new(100.0, 100.0), 12.0);
        assert_eq!(pts.len(), 32);
        assert_eq!(lobes.len(), 4);
        for p in pts {
            assert!(p.x.is_finite() && p.y.is_finite());
        }
    }

    #[test]
    fn test_heading_basis_cardinals() {
        let (fwd_n, right_n) = heading_basis(Some(0.0));
        assert!(fwd_n.x.abs() < 1e-5 && (fwd_n.y + 1.0).abs() < 1e-5);
        assert!((right_n.x - 1.0).abs() < 1e-5 && right_n.y.abs() < 1e-5);

        let (fwd_e, _) = heading_basis(Some(90.0));
        assert!((fwd_e.x - 1.0).abs() < 1e-5 && fwd_e.y.abs() < 1e-5);
    }
}
