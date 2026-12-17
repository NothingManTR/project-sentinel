use crate::icons::{draw_icon, icon_button, Icon};
use crate::theme::GuiPalette;
use crate::widgets::{inline_stat, pane_toolbar, pill};
use argus_core::geo::{haversine_nm, initial_bearing_deg};
use argus_core::i18n::t;
use argus_core::state::AppState;
use argus_core::types::{Domain, TargetTrack};
use argus_runtime::ArgusController;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, RichText, Sense, Shape, Stroke,
    StrokeKind, Vec2,
};

fn active_air_target(st: &mut AppState) -> Option<TargetTrack> {
    st.inspected_target()
        .filter(|t| t.domain == Domain::Air)
        .or_else(|| st.air_targets.iter().find(|t| t.is_military).cloned())
        .or_else(|| st.air_targets.iter().next().cloned())
}

pub fn render_cockpit_view(ui: &mut egui::Ui, st: &mut AppState, p: &GuiPalette) {
    let target = active_air_target(st);

    pane_toolbar(ui, p, |ui| {
        if icon_button(
            ui,
            Icon::Target,
            t("Sonraki Hedef", "Next Target"),
            p.cyan,
            false,
        )
        .clicked()
        {
            ArgusController::cycle_cockpit_target(st);
        }
        ui.separator();
        if let Some(ref tr) = target {
            pill(
                ui,
                &tr.callsign,
                p.bg_primary,
                if tr.is_military { p.red } else { p.cyan },
            );
            inline_stat(ui, "ICAO", &tr.id, p.fg_primary, p);
            inline_stat(
                ui,
                "CLASS",
                tr.airframe_or_vessel_class.as_deref().unwrap_or("AIRCRAFT"),
                p.fg_secondary,
                p,
            );
            inline_stat(
                ui,
                "POS",
                &format!("{:.3}, {:.3}", tr.geo.lat, tr.geo.lon),
                p.cyan,
                p,
            );
        } else {
            ui.label(
                RichText::new(t("ADS-B KOKPIT KILIDI BEKLENIYOR", "AWAITING ADS-B TARGET LOCK"))
                    .size(11.0)
                    .color(p.fg_muted),
            );
        }
    });

    let Some(tr) = target else {
        ui.centered_and_justified(|ui| {
            ui.label(
                RichText::new(t(
                    "Kokpit icin canli ADS-B hava hedefi bekleniyor...",
                    "Waiting for live ADS-B air target for cockpit lock...",
                ))
                .size(12.5)
                .color(p.fg_muted),
            );
        });
        return;
    };

    ui.add_space(4.0);
    let avail = ui.available_size();
    let strip_h = 30.0;
    let gap = 8.0;
    let inst_h = (avail.y - strip_h - 8.0).clamp(210.0, 540.0);
    let col_w = ((avail.x - gap) * 0.5).max(200.0);

    ui.horizontal(|ui| {
        draw_pfd_instrument(ui, &tr, p, Vec2::new(col_w, inst_h), false);
        ui.add_space(gap);
        draw_tcas_scope(ui, &tr, st, p, Vec2::new(col_w, inst_h), false);
    });

    ui.add_space(4.0);
    let (sep_rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width().max(20.0), 1.0),
        Sense::hover(),
    );
    ui.painter().line_segment(
        [sep_rect.left_center(), sep_rect.right_center()],
        Stroke::new(1.0, p.border_dim),
    );
    ui.add_space(3.0);

    let alt_ft = tr.geo.alt_m.unwrap_or(0.0) * 3.28084;
    let spd_kts = tr.speed_kts.unwrap_or(0.0);
    let vs_fpm = tr.vertical_rate_fpm.unwrap_or(0.0);
    let hdg_deg = tr.heading_deg.unwrap_or(0.0);

    ui.horizontal(|ui| {
        inline_stat(ui, "GS", &format!("{:.0} KT", spd_kts), p.green, p);
        inline_stat(ui, "ALT", &format!("{:.0} FT", alt_ft), p.cyan, p);
        inline_stat(ui, "FL", &format!("FL{:03.0}", alt_ft / 100.0), p.fg_primary, p);
        inline_stat(
            ui,
            "V/S",
            &format!("{:+.0} FPM", vs_fpm),
            if vs_fpm >= 0.0 { p.green } else { p.yellow },
            p,
        );
        inline_stat(ui, "HDG", &format!("{:03.0}", hdg_deg), p.yellow, p);
        inline_stat(
            ui,
            "SQK",
            tr.squawk.as_deref().unwrap_or("----"),
            if matches!(tr.squawk.as_deref(), Some("7500" | "7600" | "7700")) {
                p.red
            } else {
                p.fg_secondary
            },
            p,
        );
        if let Some(ref op) = tr.operator_country {
            inline_stat(ui, "OP", op, p.fg_secondary, p);
        }
    });
}

/// Compact glassmorphic dual instrument (`328x176px` target envelope) for bottom-right map PiP.
pub fn render_cockpit_pip(ui: &mut egui::Ui, st: &mut AppState, p: &GuiPalette) {
    let target = active_air_target(st);
    let avail = ui.available_size();
    let total_w = avail.x.clamp(250.0, 324.0);

    // Ultra-slim 16px header strip
    let (hdr_rect, _) = ui.allocate_exact_size(Vec2::new(total_w, 16.0), Sense::hover());
    let hp = ui.painter_at(hdr_rect);
    let icon_c = Pos2::new(hdr_rect.left() + 7.0, hdr_rect.center().y);
    draw_icon(&hp, icon_c, 11.5, Icon::Cockpit, p.yellow);

    if let Some(ref tr) = target {
        let cs_col = if tr.is_military { p.red } else { p.cyan };
        let cs_galley = hp.layout_no_wrap(
            tr.callsign.clone(),
            FontId::monospace(10.5),
            cs_col,
        );
        let cs_x = hdr_rect.left() + 17.0;
        hp.galley(
            Pos2::new(cs_x, hdr_rect.center().y - cs_galley.size().y * 0.5),
            cs_galley.clone(),
            cs_col,
        );

        let alt_ft = tr.geo.alt_m.unwrap_or(0.0) * 3.28084;
        let spd_kts = tr.speed_kts.unwrap_or(0.0);
        let meta_txt = format!("FL{:03.0}  {:.0}KT", alt_ft / 100.0, spd_kts);
        let meta_x = cs_x + cs_galley.size().x + 6.0;
        if meta_x + 56.0 < hdr_rect.right() - 46.0 {
            hp.text(
                Pos2::new(meta_x, hdr_rect.center().y),
                Align2::LEFT_CENTER,
                meta_txt,
                FontId::monospace(9.5),
                p.fg_secondary,
            );
        }

        // Right-aligned ultra-compact ghost "Next" button inside 16px strip
        let btn_rect = Rect::from_min_max(
            Pos2::new(hdr_rect.right() - 44.0, hdr_rect.top() + 1.0),
            Pos2::new(hdr_rect.right(), hdr_rect.bottom() - 1.0),
        );
        let btn_resp = ui.interact(
            btn_rect,
            ui.make_persistent_id("cockpit_pip_next_btn"),
            Sense::click(),
        );
        let bg = if btn_resp.hovered() {
            p.bg_highlight
        } else {
            Color32::TRANSPARENT
        };
        let fg = if btn_resp.hovered() { p.cyan } else { p.fg_secondary };
        hp.rect_filled(btn_rect, CornerRadius::same(3), bg);
        if btn_resp.hovered() {
            hp.rect_stroke(
                btn_rect,
                CornerRadius::same(3),
                Stroke::new(1.0, p.border_active),
                StrokeKind::Inside,
            );
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        draw_icon(
            &hp,
            Pos2::new(btn_rect.left() + 8.0, btn_rect.center().y),
            9.5,
            Icon::Target,
            fg,
        );
        hp.text(
            Pos2::new(btn_rect.left() + 15.0, btn_rect.center().y),
            Align2::LEFT_CENTER,
            t("Ileri", "Next"),
            FontId::proportional(9.5),
            fg,
        );
        if btn_resp.clicked() {
            ArgusController::cycle_cockpit_target(st);
        }
    } else {
        hp.text(
            Pos2::new(hdr_rect.left() + 18.0, hdr_rect.center().y),
            Align2::LEFT_CENTER,
            "PFD / TCAS 50NM",
            FontId::monospace(10.0),
            p.fg_secondary,
        );
    }

    let Some(tr) = target else {
        ui.centered_and_justified(|ui| {
            ui.label(
                RichText::new(t("Hava hedefi yok", "No air target lock"))
                    .size(11.0)
                    .color(p.fg_muted),
            );
        });
        return;
    };

    ui.add_space(2.0);
    let rem = ui.available_size();
    let gap = 4.0;
    let pfd_w = ((rem.x - gap) * 0.54).clamp(132.0, 170.0);
    let tcas_w = (rem.x - pfd_w - gap).clamp(112.0, 144.0);
    let inst_h = rem.y.clamp(112.0, 158.0);

    ui.horizontal(|ui| {
        draw_pfd_instrument(ui, &tr, p, Vec2::new(pfd_w, inst_h), true);
        ui.add_space(gap);
        draw_tcas_scope(ui, &tr, st, p, Vec2::new(tcas_w, inst_h), true);
    });
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let k = t.clamp(0.0, 1.0);
    Color32::from_rgb(
        (a.r() as f32 + (b.r() as f32 - a.r() as f32) * k) as u8,
        (a.g() as f32 + (b.g() as f32 - a.g() as f32) * k) as u8,
        (a.b() as f32 + (b.b() as f32 - a.b() as f32) * k) as u8,
    )
}

fn draw_pfd_instrument(
    ui: &mut egui::Ui,
    tr: &TargetTrack,
    p: &GuiPalette,
    size: Vec2,
    compact: bool,
) {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter_at(rect);

    let bezel_bg = Color32::from_rgb(8, 12, 18);
    let tape_bg = Color32::from_rgba_unmultiplied(11, 16, 24, 232);
    painter.rect_filled(rect, CornerRadius::same(4), bezel_bg);

    let alt_ft = tr.geo.alt_m.unwrap_or(0.0) * 3.28084;
    let spd_kts = tr.speed_kts.unwrap_or(0.0);
    let hdg_deg = tr.heading_deg.unwrap_or(0.0);
    let vs_fpm = tr.vertical_rate_fpm.unwrap_or(0.0);
    let pitch_deg = (vs_fpm / 350.0).clamp(-18.0, 18.0) as f32;

    let tape_w = if compact { 38.0 } else { 66.0 };
    let compass_h = if compact { 20.0 } else { 40.0 };
    let pad = if compact { 3.0 } else { 7.0 };
    let horizon_rect = Rect::from_min_max(
        Pos2::new(rect.left() + tape_w + pad, rect.top() + pad),
        Pos2::new(rect.right() - tape_w - pad, rect.bottom() - compass_h - pad),
    );
    let h_painter = ui.painter_at(horizon_rect);
    let hc = horizon_rect.center();
    let px_per_deg = horizon_rect.height() / 42.0;
    let horizon_y =
        (hc.y + pitch_deg * px_per_deg).clamp(horizon_rect.top(), horizon_rect.bottom());

    // Calibrated G1000 sky gradient
    let sky_top_col = Color32::from_rgb(10, 40, 78);
    let sky_hor_col = Color32::from_rgb(30, 96, 158);
    let bands = 10usize;
    let sky_h = (horizon_y - horizon_rect.top()).max(0.0);
    if sky_h > 0.5 {
        for i in 0..bands {
            let t0 = i as f32 / bands as f32;
            let t1 = (i + 1) as f32 / bands as f32;
            let band_rect = Rect::from_min_max(
                Pos2::new(horizon_rect.left(), horizon_rect.top() + sky_h * t0),
                Pos2::new(horizon_rect.right(), horizon_rect.top() + sky_h * t1 + 0.5),
            );
            h_painter.rect_filled(
                band_rect,
                0.0,
                lerp_color(sky_top_col, sky_hor_col, (t0 + t1) * 0.5),
            );
        }
    }

    // Calibrated earth gradient
    let gnd_hor_col = Color32::from_rgb(92, 62, 34);
    let gnd_bot_col = Color32::from_rgb(38, 24, 14);
    let gnd_h = (horizon_rect.bottom() - horizon_y).max(0.0);
    if gnd_h > 0.5 {
        for i in 0..bands {
            let t0 = i as f32 / bands as f32;
            let t1 = (i + 1) as f32 / bands as f32;
            let band_rect = Rect::from_min_max(
                Pos2::new(horizon_rect.left(), horizon_y + gnd_h * t0),
                Pos2::new(horizon_rect.right(), horizon_y + gnd_h * t1 + 0.5),
            );
            h_painter.rect_filled(
                band_rect,
                0.0,
                lerp_color(gnd_hor_col, gnd_bot_col, (t0 + t1) * 0.5),
            );
        }
    }

    // Crisp artificial horizon line
    h_painter.line_segment(
        [
            Pos2::new(horizon_rect.left(), horizon_y),
            Pos2::new(horizon_rect.right(), horizon_y),
        ],
        Stroke::new(1.6, Color32::WHITE),
    );

    // Pitch ladder (-20 .. +20)
    for deg in (-20..=20).step_by(5) {
        if deg == 0 {
            continue;
        }
        let y = horizon_y - (deg as f32) * px_per_deg;
        if y < horizon_rect.top() + 12.0 || y > horizon_rect.bottom() - 6.0 {
            continue;
        }
        let half_w = if deg % 10 == 0 {
            if compact { 16.0 } else { 34.0 }
        } else if compact {
            8.0
        } else {
            16.0
        };
        let stroke = Stroke::new(
            if deg % 10 == 0 { 1.2 } else { 0.9 },
            Color32::from_rgba_unmultiplied(245, 248, 255, 210),
        );
        if deg > 0 {
            h_painter.line_segment([Pos2::new(hc.x - half_w, y), Pos2::new(hc.x - 5.0, y)], stroke);
            h_painter.line_segment([Pos2::new(hc.x + 5.0, y), Pos2::new(hc.x + half_w, y)], stroke);
        } else {
            h_painter.line_segment(
                [Pos2::new(hc.x - half_w, y), Pos2::new(hc.x - half_w * 0.45, y)],
                stroke,
            );
            h_painter.line_segment(
                [Pos2::new(hc.x - half_w * 0.3, y), Pos2::new(hc.x - 5.0, y)],
                stroke,
            );
            h_painter.line_segment(
                [Pos2::new(hc.x + 5.0, y), Pos2::new(hc.x + half_w * 0.3, y)],
                stroke,
            );
            h_painter.line_segment(
                [Pos2::new(hc.x + half_w * 0.45, y), Pos2::new(hc.x + half_w, y)],
                stroke,
            );
        }
        if deg % 10 == 0 && !compact {
            h_painter.text(
                Pos2::new(hc.x + half_w + 4.0, y),
                Align2::LEFT_CENTER,
                format!("{:+}", deg),
                FontId::monospace(9.0),
                Color32::WHITE,
            );
        }
    }

    // Bank-angle arc (-60 .. +60)
    let arc_center = Pos2::new(hc.x, hc.y + horizon_rect.height() * 0.08);
    let bank_r = (horizon_rect.width().min(horizon_rect.height()) * 0.43).max(20.0);
    let arc_pts: Vec<Pos2> = (-60..=60)
        .step_by(5)
        .map(|deg| {
            let rad = (deg as f32).to_radians();
            Pos2::new(
                arc_center.x + bank_r * rad.sin(),
                arc_center.y - bank_r * rad.cos(),
            )
        })
        .collect();
    for seg in arc_pts.windows(2) {
        h_painter.line_segment(
            [seg[0], seg[1]],
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(235, 242, 252, 165)),
        );
    }
    for deg in [-60_i32, -45, -30, -20, -10, 0, 10, 20, 30, 45, 60] {
        let rad = (deg as f32).to_radians();
        let tick_len = if deg == 0 || deg.abs() == 30 || deg.abs() == 60 {
            5.0
        } else {
            3.0
        };
        let p_in = Pos2::new(
            arc_center.x + bank_r * rad.sin(),
            arc_center.y - bank_r * rad.cos(),
        );
        let p_out = Pos2::new(
            arc_center.x + (bank_r + tick_len) * rad.sin(),
            arc_center.y - (bank_r + tick_len) * rad.cos(),
        );
        h_painter.line_segment([p_in, p_out], Stroke::new(1.0, Color32::WHITE));
    }
    let zero_tip = Pos2::new(arc_center.x, arc_center.y - bank_r);
    h_painter.add(Shape::convex_polygon(
        vec![
            zero_tip,
            Pos2::new(zero_tip.x - 3.5, zero_tip.y - 5.0),
            Pos2::new(zero_tip.x + 3.5, zero_tip.y - 5.0),
        ],
        Color32::WHITE,
        Stroke::NONE,
    ));
    h_painter.add(Shape::convex_polygon(
        vec![
            Pos2::new(zero_tip.x, zero_tip.y + 1.5),
            Pos2::new(zero_tip.x - 3.5, zero_tip.y + 6.5),
            Pos2::new(zero_tip.x + 3.5, zero_tip.y + 6.5),
        ],
        p.yellow,
        Stroke::NONE,
    ));

    // Center aircraft boresight reference
    let wing_out = if compact { 18.0 } else { 38.0 };
    let wing_in = if compact { 7.0 } else { 13.0 };
    h_painter.line_segment(
        [Pos2::new(hc.x - wing_out, hc.y), Pos2::new(hc.x - wing_in, hc.y)],
        Stroke::new(2.2, p.yellow),
    );
    h_painter.line_segment(
        [Pos2::new(hc.x + wing_in, hc.y), Pos2::new(hc.x + wing_out, hc.y)],
        Stroke::new(2.2, p.yellow),
    );
    h_painter.circle_stroke(hc, 3.0, Stroke::new(1.8, p.yellow));
    h_painter.rect_stroke(
        horizon_rect,
        CornerRadius::same(2),
        Stroke::new(1.0, p.border_dim),
        StrokeKind::Inside,
    );

    // Left Airspeed Tape
    let spd_rect = Rect::from_min_max(
        Pos2::new(rect.left() + pad * 0.5, horizon_rect.top()),
        Pos2::new(horizon_rect.left() - 2.0, horizon_rect.bottom()),
    );
    let spd_painter = ui.painter_at(spd_rect);
    spd_painter.rect_filled(spd_rect, CornerRadius::same(2), tape_bg);
    let px_per_kt = if compact { 0.85 } else { 1.35 };
    let spd_step = 10;
    let base_spd = ((spd_kts / spd_step as f64).floor() as i32) * spd_step;
    for off in -7..=7 {
        let tick_spd = base_spd + off * spd_step;
        if tick_spd < 0 {
            continue;
        }
        let dy = ((spd_kts - tick_spd as f64) as f32) * px_per_kt;
        let y = spd_rect.center().y + dy;
        if y < spd_rect.top() + 12.0 || y > spd_rect.bottom() - 5.0 {
            continue;
        }
        let major = tick_spd % 20 == 0;
        let tick_w = if major { 6.0 } else { 3.5 };
        spd_painter.line_segment(
            [Pos2::new(spd_rect.right() - tick_w, y), Pos2::new(spd_rect.right(), y)],
            Stroke::new(1.0, p.fg_secondary),
        );
        if major {
            spd_painter.text(
                Pos2::new(spd_rect.right() - tick_w - 2.0, y),
                Align2::RIGHT_CENTER,
                format!("{}", tick_spd),
                FontId::monospace(if compact { 7.5 } else { 9.5 }),
                p.fg_secondary,
            );
        }
    }
    let spd_box = Rect::from_center_size(
        spd_rect.center(),
        Vec2::new(spd_rect.width() - 3.0, if compact { 16.0 } else { 22.0 }),
    );
    spd_painter.rect_filled(spd_box, CornerRadius::same(2), bezel_bg);
    spd_painter.rect_stroke(
        spd_box,
        CornerRadius::same(2),
        Stroke::new(1.0, p.green),
        StrokeKind::Inside,
    );
    spd_painter.text(
        spd_box.center(),
        Align2::CENTER_CENTER,
        format!("{:.0}", spd_kts),
        FontId::monospace(if compact { 9.5 } else { 13.0 }),
        p.green,
    );
    spd_painter.text(
        Pos2::new(spd_rect.center().x, spd_rect.top() + 6.0),
        Align2::CENTER_CENTER,
        if compact { "KT" } else { "GS KT" },
        FontId::monospace(if compact { 7.5 } else { 9.0 }),
        p.fg_muted,
    );
    painter.rect_stroke(
        spd_rect,
        CornerRadius::same(2),
        Stroke::new(1.0, p.border_dim),
        StrokeKind::Inside,
    );

    // Right Altitude & VSI Tape
    let alt_rect = Rect::from_min_max(
        Pos2::new(horizon_rect.right() + 2.0, horizon_rect.top()),
        Pos2::new(rect.right() - pad * 0.5, horizon_rect.bottom()),
    );
    let alt_painter = ui.painter_at(alt_rect);
    alt_painter.rect_filled(alt_rect, CornerRadius::same(2), tape_bg);
    let px_per_100ft = if compact { 2.4 } else { 4.0 };
    let alt_step = 200;
    let base_alt = ((alt_ft / alt_step as f64).floor() as i32) * alt_step;
    for off in -7..=7 {
        let tick_alt = base_alt + off * alt_step;
        if tick_alt < 0 {
            continue;
        }
        let dy = (((alt_ft - tick_alt as f64) / 100.0) as f32) * px_per_100ft;
        let y = alt_rect.center().y + dy;
        if y < alt_rect.top() + 12.0 || y > alt_rect.bottom() - 14.0 {
            continue;
        }
        let major = tick_alt % 1000 == 0 || (!compact && tick_alt % 500 == 0);
        let tick_w = if major { 6.0 } else { 3.5 };
        alt_painter.line_segment(
            [Pos2::new(alt_rect.left(), y), Pos2::new(alt_rect.left() + tick_w, y)],
            Stroke::new(1.0, p.fg_secondary),
        );
        if major {
            alt_painter.text(
                Pos2::new(alt_rect.left() + tick_w + 2.0, y),
                Align2::LEFT_CENTER,
                if compact {
                    format!("{}k", tick_alt / 1000)
                } else {
                    format!("{}", tick_alt)
                },
                FontId::monospace(if compact { 7.5 } else { 9.0 }),
                p.fg_secondary,
            );
        }
    }
    let alt_box = Rect::from_center_size(
        Pos2::new(
            alt_rect.center().x,
            alt_rect.center().y - (if compact { 4.0 } else { 7.0 }),
        ),
        Vec2::new(alt_rect.width() - 3.0, if compact { 16.0 } else { 22.0 }),
    );
    alt_painter.rect_filled(alt_box, CornerRadius::same(2), bezel_bg);
    alt_painter.rect_stroke(
        alt_box,
        CornerRadius::same(2),
        Stroke::new(1.0, p.cyan),
        StrokeKind::Inside,
    );
    alt_painter.text(
        alt_box.center(),
        Align2::CENTER_CENTER,
        format!("{:.0}", alt_ft),
        FontId::monospace(if compact { 8.5 } else { 12.0 }),
        p.cyan,
    );
    alt_painter.text(
        Pos2::new(alt_rect.center().x, alt_rect.bottom() - 6.0),
        Align2::CENTER_CENTER,
        format!("{:+.0}", vs_fpm),
        FontId::monospace(if compact { 7.5 } else { 9.5 }),
        if vs_fpm >= 0.0 { p.green } else { p.yellow },
    );
    alt_painter.text(
        Pos2::new(alt_rect.center().x, alt_rect.top() + 6.0),
        Align2::CENTER_CENTER,
        if compact { "ALT" } else { "ALT FT" },
        FontId::monospace(if compact { 7.5 } else { 9.0 }),
        p.fg_muted,
    );
    painter.rect_stroke(
        alt_rect,
        CornerRadius::same(2),
        Stroke::new(1.0, p.border_dim),
        StrokeKind::Inside,
    );

    // Bottom Heading Tape
    let comp_rect = Rect::from_min_max(
        Pos2::new(horizon_rect.left(), horizon_rect.bottom() + 3.0),
        Pos2::new(horizon_rect.right(), rect.bottom() - pad * 0.5),
    );
    let comp_painter = ui.painter_at(comp_rect);
    comp_painter.rect_filled(comp_rect, CornerRadius::same(2), tape_bg);
    let px_per_hdg_deg = comp_rect.width() / 70.0;
    let base_hdg = ((hdg_deg / 5.0).floor() as i32) * 5;
    for off in -7..=7 {
        let deg_raw = base_hdg + off * 5;
        let deg_norm = deg_raw.rem_euclid(360);
        let diff = deg_raw as f64 - hdg_deg;
        let x = comp_rect.center().x + (diff as f32) * px_per_hdg_deg;
        if x < comp_rect.left() + 5.0 || x > comp_rect.right() - 5.0 {
            continue;
        }
        let major = deg_norm % 10 == 0;
        let th = if major { 5.0 } else { 3.0 };
        comp_painter.line_segment(
            [Pos2::new(x, comp_rect.top()), Pos2::new(x, comp_rect.top() + th)],
            Stroke::new(1.0, p.fg_muted),
        );
        if major && !compact && deg_norm % 20 == 0 {
            comp_painter.text(
                Pos2::new(x, comp_rect.top() + 7.0),
                Align2::CENTER_TOP,
                format!("{:03}", deg_norm),
                FontId::monospace(8.5),
                p.fg_muted,
            );
        }
    }
    comp_painter.text(
        Pos2::new(
            comp_rect.center().x,
            comp_rect.bottom() - if compact { 6.5 } else { 11.0 },
        ),
        Align2::CENTER_CENTER,
        if compact {
            format!("HDG {:03.0}", hdg_deg)
        } else {
            format!(
                "HDG {:03.0} | SQK {}",
                hdg_deg,
                tr.squawk.as_deref().unwrap_or("----")
            )
        },
        FontId::monospace(if compact { 8.5 } else { 11.5 }),
        p.yellow,
    );
    painter.rect_stroke(
        comp_rect,
        CornerRadius::same(2),
        Stroke::new(1.0, p.border_dim),
        StrokeKind::Inside,
    );
    painter.rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(1.0, p.border_dim),
        StrokeKind::Inside,
    );
}

fn draw_tcas_scope(
    ui: &mut egui::Ui,
    own: &TargetTrack,
    st: &AppState,
    p: &GuiPalette,
    size: Vec2,
    compact: bool,
) {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter_at(rect);

    let scope_bg = Color32::from_rgb(7, 11, 17);
    painter.rect_filled(rect, CornerRadius::same(4), scope_bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(1.0, p.border_dim),
        StrokeKind::Inside,
    );

    let center = Pos2::new(
        rect.center().x,
        rect.center().y - if compact { 5.0 } else { 8.0 },
    );
    let radius = (rect.width().min(rect.height()) * (if compact { 0.40 } else { 0.43 })).max(36.0);

    // Concentric TCAS range rings (10 / 25 / 50 NM)
    for (frac, lbl, col) in [
        (0.2, "10", p.red),
        (0.5, "25", p.yellow),
        (1.0, "50NM", p.cyan),
    ] {
        let r = radius * frac;
        painter.circle_stroke(
            center,
            r,
            Stroke::new(
                1.0,
                Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 95),
            ),
        );
        if !compact || frac >= 0.45 {
            painter.text(
                Pos2::new(center.x + 2.5, center.y - r + 1.0),
                Align2::LEFT_TOP,
                lbl,
                FontId::monospace(if compact { 7.0 } else { 8.5 }),
                p.fg_muted,
            );
        }
    }

    painter.line_segment(
        [
            Pos2::new(center.x - radius, center.y),
            Pos2::new(center.x + radius, center.y),
        ],
        Stroke::new(0.8, p.border_dim),
    );
    painter.line_segment(
        [
            Pos2::new(center.x, center.y - radius),
            Pos2::new(center.x, center.y + radius),
        ],
        Stroke::new(0.8, p.border_dim),
    );
    for deg in (0..360).step_by(30) {
        let rad = (deg as f32).to_radians();
        let p_in = Pos2::new(
            center.x + (radius - 3.5) * rad.sin(),
            center.y - (radius - 3.5) * rad.cos(),
        );
        let p_out = Pos2::new(
            center.x + radius * rad.sin(),
            center.y - radius * rad.cos(),
        );
        painter.line_segment([p_in, p_out], Stroke::new(1.0, p.border_active));
    }

    // Ownship chevron
    let own_pts = vec![
        Pos2::new(center.x, center.y - 5.0),
        Pos2::new(center.x + 4.0, center.y + 4.0),
        Pos2::new(center.x - 4.0, center.y + 4.0),
    ];
    painter.add(Shape::convex_polygon(own_pts, p.yellow, Stroke::NONE));

    let own_hdg = own.heading_deg.unwrap_or(0.0);
    let own_alt_ft = own.geo.alt_m.unwrap_or(0.0) * 3.28084;

    let mut contacts = 0usize;
    let mut alerts = 0usize;
    let label_limit = if compact { 5 } else { 18 };
    for other in st.air_targets.iter() {
        if other.id == own.id {
            continue;
        }
        let dist_nm = haversine_nm(own.geo.lat, own.geo.lon, other.geo.lat, other.geo.lon);
        if dist_nm > 50.0 {
            continue;
        }
        contacts += 1;
        let brg = initial_bearing_deg(own.geo.lat, own.geo.lon, other.geo.lat, other.geo.lon);
        let rel_rad = (brg - own_hdg).to_radians();
        let r = ((dist_nm / 50.0) as f32) * radius;
        let pt = Pos2::new(
            center.x + r * (rel_rad.sin() as f32),
            center.y - r * (rel_rad.cos() as f32),
        );
        let d_alt_fl =
            (((other.geo.alt_m.unwrap_or(0.0) * 3.28084) - own_alt_ft) / 100.0).round() as i32;
        let is_ra = dist_nm < 10.0 && d_alt_fl.abs() <= 15;
        let is_ta = !is_ra && dist_nm < 25.0 && d_alt_fl.abs() <= 30;
        let threat_col = if is_ra {
            alerts += 1;
            p.red
        } else if is_ta {
            alerts += 1;
            p.yellow
        } else {
            p.cyan
        };

        if is_ra || is_ta {
            painter.circle_filled(
                pt,
                if is_ra { 7.5 } else { 6.0 },
                Color32::from_rgba_unmultiplied(threat_col.r(), threat_col.g(), threat_col.b(), 38),
            );
            painter.circle_stroke(
                pt,
                if is_ra { 6.5 } else { 5.0 },
                Stroke::new(1.0, threat_col),
            );
        }

        if is_ra {
            painter.rect_filled(
                Rect::from_center_size(pt, Vec2::splat(6.0)),
                CornerRadius::same(1),
                p.red,
            );
        } else {
            painter.circle_filled(pt, if compact { 2.4 } else { 3.2 }, threat_col);
        }

        if contacts <= label_limit {
            let tag = if compact {
                format!("{:+03}", d_alt_fl)
            } else {
                format!("{} {:+03}", other.callsign, d_alt_fl)
            };
            painter.text(
                Pos2::new(pt.x + 4.0, pt.y - 2.0),
                Align2::LEFT_BOTTOM,
                tag,
                FontId::monospace(if compact { 7.0 } else { 9.0 }),
                threat_col,
            );
        }
    }

    painter.text(
        Pos2::new(rect.left() + 5.0, rect.bottom() - 4.0),
        Align2::LEFT_BOTTOM,
        format!("TCAS 50NM: {}  RA/TA: {}", contacts, alerts),
        FontId::monospace(if compact { 7.5 } else { 10.0 }),
        if alerts > 0 { p.yellow } else { p.green },
    );
}
