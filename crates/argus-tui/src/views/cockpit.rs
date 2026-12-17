//! Faz 2: Terminal Kokpit & 50 NM TCAS Taktik Kilit Görünümü (`K` tuşu -> `ActiveView::Cockpit`)
//! Seçili uçağa (veya gemiye) kilitlenerek saf terminalde Braille Yapay Ufuk (PFD),
//! Hız/İrtifa/VSI şeritleri, pusula bandı ve Track-Up 50 NM TCAS radar skobu çizer.

use argus_core::geo::{bearing_sector_tr, haversine_km, haversine_nm, initial_bearing_deg};
use argus_core::mouse::HitTarget;
use argus_core::state::AppState;
use argus_core::theme::*;
use argus_core::types::{Domain, TargetTrack};
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    symbols::Marker,
    text::{Line, Span},
    widgets::{
        canvas::{Canvas, Circle, Line as CanvasLine},
        Block, BorderType, Borders, Paragraph, Wrap,
    },
    Frame,
};

pub fn render_cockpit_view(frame: &mut Frame, area: Rect, state: &mut AppState) {
    if area.width < 36 || area.height < 12 {
        let p = Paragraph::new("KOKPIT ICIN EKRANI GENISLETIN (Esc: Geri)")
            .style(Style::default().fg(TELETEXT_YELLOW).bg(BG_PRIMARY));
        frame.render_widget(p, area);
        return;
    }

    // Seçili hedefi bul (yoksa en yakın askeri veya ilk hava hedefine otomatik kilitlen)
    let target_opt: Option<TargetTrack> = state
        .selected_target_id
        .as_deref()
        .and_then(|id| {
            state
                .air_targets
                .iter()
                .find(|t| t.id == id)
                .or_else(|| state.sea_targets.iter().find(|t| t.id == id))
                .cloned()
        })
        .or_else(|| {
            state
                .air_targets
                .iter()
                .find(|t| t.is_military)
                .or_else(|| state.air_targets.iter().next())
                .cloned()
        });

    let Some(track) = target_opt else {
        let blk = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(BORDER_ACTIVE))
            .title(" [ KOKPIT // PFD & TCAS — HEDEF BEKLENIYOR (K/Esc: Geri) ] ")
            .style(Style::default().bg(BG_PRIMARY));
        let p = Paragraph::new(
            "\n  Aktif hava veya deniz hedefi bekleniyor.\n  Haritadan bir hedef secip [K] tusuna basin.",
        )
        .block(blk)
        .style(Style::default().fg(FG_SECONDARY));
        frame.render_widget(p, area);
        return;
    };

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(26),
            Constraint::Percentage(44),
            Constraint::Percentage(30),
        ])
        .split(area);

    render_left_mission_card(frame, cols[0], state, &track);
    render_center_pfd(frame, cols[1], &track);
    render_right_tcas(frame, cols[2], state, &track);
}

fn render_left_mission_card(frame: &mut Frame, area: Rect, state: &mut AppState, track: &TargetTrack) {
    let now = chrono::Utc::now();
    let (lat, lon) = track.extrapolated_pos(now);
    let alt_ft = track.geo.alt_m.map(|m| m * 3.28084).unwrap_or(0.0);
    let spd_kts = track.speed_kts.unwrap_or(0.0);
    let mach = if track.domain == Domain::Air && spd_kts > 80.0 {
        spd_kts / 600.0
    } else {
        0.0
    };

    // En yakın askeri üs
    let nearest_base = state
        .military_bases
        .iter()
        .map(|b| (b, haversine_km(lat, lon, b.lat, b.lon)))
        .min_by(|a, b| a.1.total_cmp(&b.1));

    // En yakın METAR
    let nearest_metar = state
        .metar_reports
        .iter()
        .map(|m| (m, haversine_km(lat, lon, m.lat, m.lon)))
        .min_by(|a, b| a.1.total_cmp(&b.1));

    let mut lines = vec![
        Line::from(vec![
            Span::styled("CAGRI ADI : ", Style::default().fg(FG_MUTED)),
            Span::styled(
                track.callsign.clone(),
                Style::default()
                    .fg(if track.is_military { TELETEXT_RED } else { TELETEXT_YELLOW })
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(vec![
            Span::styled("ID / SINIF: ", Style::default().fg(FG_MUTED)),
            Span::styled(
                format!(
                    "{} | {}",
                    track.id,
                    track
                        .airframe_or_vessel_class
                        .as_deref()
                        .or(track.vessel_type.as_deref())
                        .unwrap_or("BILINMIYOR")
                ),
                Style::default().fg(FG_PRIMARY),
            ),
        ]),
        Line::from(vec![
            Span::styled("OPERATOR  : ", Style::default().fg(FG_MUTED)),
            Span::styled(
                format!(
                    "{} / {}",
                    track.operator_country.as_deref().unwrap_or("-"),
                    track.operator_branch.as_deref().unwrap_or(if track.is_military { "ASKERI" } else { "SIVIL" })
                ),
                Style::default().fg(TELETEXT_CYAN),
            ),
        ]),
        Line::from(vec![
            Span::styled("SQUAWK    : ", Style::default().fg(FG_MUTED)),
            Span::styled(
                track.squawk.as_deref().unwrap_or("----").to_string(),
                Style::default().fg(if matches!(track.squawk.as_deref(), Some("7700" | "7600" | "7500")) {
                    TELETEXT_RED
                } else {
                    TELETEXT_GREEN
                }),
            ),
        ]),
        Line::from(vec![
            Span::styled("KONUM (DR): ", Style::default().fg(FG_MUTED)),
            Span::styled(format!("{:.4}N, {:.4}E", lat, lon), Style::default().fg(FG_PRIMARY)),
        ]),
        Line::from(vec![
            Span::styled("HIZ / MACH: ", Style::default().fg(FG_MUTED)),
            Span::styled(
                if mach > 0.1 {
                    format!("{:.0} kt (M{:.2})", spd_kts, mach)
                } else {
                    format!("{:.1} kt", spd_kts)
                },
                Style::default().fg(TELETEXT_CYAN),
            ),
        ]),
        Line::from(vec![
            Span::styled("IRTIFA/VSI: ", Style::default().fg(FG_MUTED)),
            Span::styled(
                format!(
                    "{:.0} ft (FL{:03}) | {:+.0} fpm",
                    alt_ft,
                    (alt_ft / 100.0).round() as i32,
                    track.vertical_rate_fpm.unwrap_or(0.0)
                ),
                Style::default().fg(TELETEXT_YELLOW),
            ),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            "--- CEVRE ISTIHBARAT ---",
            Style::default().fg(BORDER_ACTIVE).add_modifier(Modifier::BOLD),
        )),
    ];

    if let Some((b, dist)) = nearest_base {
        let brg = initial_bearing_deg(lat, lon, b.lat, b.lon);
        lines.push(Line::from(vec![
            Span::styled("YAKIN US  : ", Style::default().fg(FG_MUTED)),
            Span::styled(
                format!("{} ({:.0}km {})", b.code, dist, bearing_sector_tr(brg)),
                Style::default().fg(TELETEXT_YELLOW),
            ),
        ]));
        lines.push(Line::from(Span::styled(
            format!("            {}", b.name),
            Style::default().fg(FG_SECONDARY),
        )));
    }

    if let Some((m, dist)) = nearest_metar {
        let w_txt = match (m.wind_dir, m.wind_kts) {
            (Some(d), Some(s)) => format!("{:03}deg/{}kt", d, s),
            _ => "Sakin".to_string(),
        };
        lines.push(Line::from(vec![
            Span::styled("METAR     : ", Style::default().fg(FG_MUTED)),
            Span::styled(
                format!("{} [{}] {} ({:.0}km)", m.icao, m.flight_cat, w_txt, dist),
                Style::default().fg(TELETEXT_GREEN),
            ),
        ]));
    }

    let cs_key = track.callsign.trim().to_uppercase();
    if let Some(sched) = state.flight_schedule_cache.get(&cs_key) {
        lines.push(Line::from(vec![
            Span::styled("ROTA      : ", Style::default().fg(FG_MUTED)),
            Span::styled(
                format!(
                    "{} -> {}",
                    sched.origin_code.as_deref().unwrap_or("???"),
                    sched.dest_code.as_deref().unwrap_or("???")
                ),
                Style::default().fg(TELETEXT_CYAN),
            ),
        ]));
    }

    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "[K/Esc] Cikis | [Tab] Sonraki Hedef | [T] Optik",
        Style::default().fg(FG_MUTED),
    )));

    let blk = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(BORDER_ACTIVE))
        .title(" [ KOKPIT TELEMETRI ] ")
        .style(Style::default().bg(BG_PANEL));
    let p = Paragraph::new(lines).block(blk).wrap(Wrap { trim: true });
    frame.render_widget(p, area);
}

fn render_center_pfd(frame: &mut Frame, area: Rect, track: &TargetTrack) {
    let hdg = track.heading_deg.unwrap_or(0.0).rem_euclid(360.0);
    let spd = track.speed_kts.unwrap_or(0.0);
    let alt_ft = track.geo.alt_m.map(|m| m * 3.28084).unwrap_or(0.0);
    let vsi = track.vertical_rate_fpm.unwrap_or(0.0);
    // Dikey hıza göre gerçekçi pitch açısı tahmini (-18..+18 deg)
    let pitch_deg = (vsi / 220.0).clamp(-18.0, 18.0);

    let blk = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(TELETEXT_CYAN))
        .title(format!(
            " [ PFD // YAPAY UFUK — HDG {:03.0}deg {} | FL{:03} ] ",
            hdg,
            bearing_sector_tr(hdg),
            (alt_ft / 100.0).round() as i32
        ))
        .style(Style::default().bg(BG_PRIMARY));
    let inner = blk.inner(area);
    frame.render_widget(blk, area);
    if inner.width < 16 || inner.height < 8 {
        return;
    }

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2), // Pusula bandı
            Constraint::Min(6),    // Yapay Ufuk + Hız/İrtifa şeritleri
            Constraint::Length(2), // Alt durum şeridi
        ])
        .split(inner);

    // 1. Kayan Pusula Bandı
    let tape_w = rows[0].width as usize;
    let mut tape = String::with_capacity(tape_w);
    let center = tape_w / 2;
    for col in 0..tape_w {
        let delta_deg = (col as isize - center as isize) * 3;
        let d = ((hdg as isize + delta_deg).rem_euclid(360)) as usize;
        let ch = match d {
            0..=2 | 358..=360 => 'N',
            88..=92 => 'E',
            178..=182 => 'S',
            268..=272 => 'W',
            x if x % 30 < 3 => '|',
            x if x % 10 < 3 => '.',
            _ => '-',
        };
        tape.push(ch);
    }
    let compass_lines = vec![
        Line::from(Span::styled(tape, Style::default().fg(TELETEXT_GREEN))),
        Line::from(Span::styled(
            format!("{:^width$}", format!("▼ {:03.0}°", hdg), width = tape_w),
            Style::default()
                .fg(TELETEXT_YELLOW)
                .add_modifier(Modifier::BOLD),
        )),
    ];
    frame.render_widget(Paragraph::new(compass_lines), rows[0]);

    // 2. Orta PFD: Sol Hız | Orta Braille Yapay Ufuk | Sağ İrtifa
    let mid_cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(10),
            Constraint::Min(10),
            Constraint::Length(11),
        ])
        .split(rows[1]);

    // Sol Hız Şeridi
    let spd_lines = vec![
        Line::from(Span::styled("  GS kt", Style::default().fg(FG_MUTED))),
        Line::from(Span::styled(format!(" {:>5.0} ", spd + 40.0), Style::default().fg(FG_SECONDARY))),
        Line::from(Span::styled(format!(" {:>5.0} ", spd + 20.0), Style::default().fg(FG_SECONDARY))),
        Line::from(Span::styled(
            format!(">{:>5.0}<", spd),
            Style::default()
                .fg(TELETEXT_BLACK)
                .bg(TELETEXT_CYAN)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(format!(" {:>5.0} ", (spd - 20.0).max(0.0)), Style::default().fg(FG_SECONDARY))),
        Line::from(Span::styled(format!(" {:>5.0} ", (spd - 40.0).max(0.0)), Style::default().fg(FG_SECONDARY))),
    ];
    frame.render_widget(Paragraph::new(spd_lines), mid_cols[0]);

    // Orta Braille Yapay Ufuk
    let canvas = Canvas::default()
        .marker(Marker::Braille)
        .x_bounds([-100.0, 100.0])
        .y_bounds([-60.0, 60.0])
        .paint(move |ctx| {
            let hy = -pitch_deg * 2.2;
            // Ufuk çizgisi
            ctx.draw(&CanvasLine {
                x1: -95.0,
                y1: hy,
                x2: 95.0,
                y2: hy,
                color: TELETEXT_GREEN,
            });
            // Pitch merdiveni (+10, +20, -10, -20)
            for &deg in &[-20.0f64, -10.0, 10.0, 20.0] {
                let y = hy + deg * 2.2;
                if (-55.0..=55.0).contains(&y) {
                    let half = if deg.abs() > 15.0 { 38.0 } else { 24.0 };
                    let col = if deg > 0.0 { TELETEXT_CYAN } else { TELETEXT_YELLOW };
                    ctx.draw(&CanvasLine { x1: -half, y1: y, x2: -8.0, y2: y, color: col });
                    ctx.draw(&CanvasLine { x1: 8.0, y1: y, x2: half, y2: y, color: col });
                }
            }
            // Merkez uçak kanat nişangâhı
            ctx.draw(&CanvasLine { x1: -26.0, y1: 0.0, x2: -8.0, y2: 0.0, color: TELETEXT_YELLOW });
            ctx.draw(&CanvasLine { x1: 8.0, y1: 0.0, x2: 26.0, y2: 0.0, color: TELETEXT_YELLOW });
            ctx.draw(&CanvasLine { x1: -8.0, y1: 0.0, x2: -8.0, y2: -5.0, color: TELETEXT_YELLOW });
            ctx.draw(&CanvasLine { x1: 8.0, y1: 0.0, x2: 8.0, y2: -5.0, color: TELETEXT_YELLOW });
            ctx.draw(&Circle { x: 0.0, y: 0.0, radius: 2.5, color: TELETEXT_RED });
        });
    frame.render_widget(canvas, mid_cols[1]);

    // Sağ İrtifa Şeridi
    let alt_lines = vec![
        Line::from(Span::styled("  ALT ft", Style::default().fg(FG_MUTED))),
        Line::from(Span::styled(format!(" {:>6.0}", alt_ft + 1000.0), Style::default().fg(FG_SECONDARY))),
        Line::from(Span::styled(format!(" {:>6.0}", alt_ft + 500.0), Style::default().fg(FG_SECONDARY))),
        Line::from(Span::styled(
            format!(">{:>6.0}<", alt_ft),
            Style::default()
                .fg(TELETEXT_BLACK)
                .bg(TELETEXT_YELLOW)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(format!(" {:>6.0}", (alt_ft - 500.0).max(0.0)), Style::default().fg(FG_SECONDARY))),
        Line::from(Span::styled(format!("VSI{:>+5.0}", vsi), Style::default().fg(if vsi >= 0.0 { TELETEXT_GREEN } else { TELETEXT_RED }))),
    ];
    frame.render_widget(Paragraph::new(alt_lines), mid_cols[2]);

    // 3. Alt durum satırı
    let foot = Paragraph::new(Line::from(vec![
        Span::styled("  PITCH: ", Style::default().fg(FG_MUTED)),
        Span::styled(format!("{:+.1}deg  ", pitch_deg), Style::default().fg(TELETEXT_GREEN)),
        Span::styled("DURUM: ", Style::default().fg(FG_MUTED)),
        Span::styled(
            if vsi > 300.0 {
                "TIRMANIS"
            } else if vsi < -300.0 {
                "ALCALIS"
            } else {
                "DUZ UCUS"
            },
            Style::default().fg(TELETEXT_YELLOW).add_modifier(Modifier::BOLD),
        ),
    ]));
    frame.render_widget(foot, rows[2]);
}

fn render_right_tcas(frame: &mut Frame, area: Rect, state: &mut AppState, own: &TargetTrack) {
    let now = chrono::Utc::now();
    let (own_lat, own_lon) = own.extrapolated_pos(now);
    let own_hdg = own.heading_deg.unwrap_or(0.0).rem_euclid(360.0);
    let own_alt_ft = own.geo.alt_m.map(|m| m * 3.28084).unwrap_or(0.0);
    const TCAS_RANGE_NM: f64 = 50.0;

    state.ensure_air_indices();
    let mut tcas_hits: Vec<(usize, String, f64, f64, i32, bool)> = Vec::new();
    for (sorted_pos, &buf_idx) in state.cached_air_indices.iter().enumerate() {
        let Some(t) = state.air_targets.get(buf_idx) else {
            continue;
        };
        if t.id == own.id {
            continue;
        }
        let (tlat, tlon) = t.extrapolated_pos(now);
        let d_nm = haversine_nm(own_lat, own_lon, tlat, tlon);
        if d_nm <= TCAS_RANGE_NM {
            let brg = initial_bearing_deg(own_lat, own_lon, tlat, tlon);
            let rel_brg = (brg - own_hdg).rem_euclid(360.0);
            let t_alt_ft = t.geo.alt_m.map(|m| m * 3.28084).unwrap_or(0.0);
            let diff_fl = ((t_alt_ft - own_alt_ft) / 100.0).round() as i32;
            tcas_hits.push((sorted_pos, t.callsign.clone(), d_nm, rel_brg, diff_fl, t.is_military));
        }
    }
    tcas_hits.sort_by(|a, b| a.2.total_cmp(&b.2));

    let blk = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(BORDER_DIM))
        .title(format!(" [ TCAS 50NM TRACK-UP ({}) ] ", tcas_hits.len()))
        .style(Style::default().bg(BG_PANEL));
    let inner = blk.inner(area);
    frame.render_widget(blk, area);
    if inner.width < 12 || inner.height < 8 {
        return;
    }

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(58), Constraint::Percentage(42)])
        .split(inner);

    let plot_pts: Vec<(f64, f64, bool, bool)> = tcas_hits
        .iter()
        .take(24)
        .map(|&(_, _, d_nm, rel_brg, diff_fl, mil)| {
            let rad = rel_brg.to_radians();
            let r = (d_nm / TCAS_RANGE_NM) * 48.0;
            let x = r * rad.sin();
            let y = r * rad.cos();
            let threat = d_nm < 10.0 && diff_fl.abs() <= 15;
            (x, y, mil, threat)
        })
        .collect();

    let scope = Canvas::default()
        .marker(Marker::Braille)
        .x_bounds([-55.0, 55.0])
        .y_bounds([-55.0, 55.0])
        .paint(move |ctx| {
            ctx.draw(&Circle { x: 0.0, y: 0.0, radius: 48.0, color: BORDER_DIM });
            ctx.draw(&Circle { x: 0.0, y: 0.0, radius: 24.0, color: BORDER_DIM });
            ctx.draw(&CanvasLine { x1: 0.0, y1: -48.0, x2: 0.0, y2: 48.0, color: BORDER_DIM });
            ctx.draw(&CanvasLine { x1: -48.0, y1: 0.0, x2: 48.0, y2: 0.0, color: BORDER_DIM });
            // Kendi uçağımız (merkez)
            ctx.draw(&Circle { x: 0.0, y: 0.0, radius: 3.0, color: TELETEXT_YELLOW });
            for &(x, y, mil, threat) in &plot_pts {
                let col = if threat {
                    TELETEXT_RED
                } else if mil {
                    TELETEXT_YELLOW
                } else {
                    TELETEXT_CYAN
                };
                ctx.draw(&Circle { x, y, radius: if threat { 3.5 } else { 2.0 }, color: col });
            }
        });
    frame.render_widget(scope, rows[0]);

    // Alt tıklanabilir TCAS temas listesi
    let mut list_lines = Vec::new();
    let max_rows = rows[1].height as usize;
    for (i, (sorted_pos, cs, d_nm, rel_brg, diff_fl, mil)) in
        tcas_hits.iter().take(max_rows).enumerate()
    {
        let threat = *d_nm < 10.0 && diff_fl.abs() <= 15;
        let col = if threat {
            TELETEXT_RED
        } else if *mil {
            TELETEXT_YELLOW
        } else {
            TELETEXT_CYAN
        };
        list_lines.push(Line::from(Span::styled(
            format!("{:<8} {:>4.1}NM {:03.0}° {:>+4}FL", cs.chars().take(8).collect::<String>(), d_nm, rel_brg, diff_fl),
            Style::default().fg(col),
        )));
        state.hit_tester.register(
            Rect {
                x: rows[1].x,
                y: rows[1].y.saturating_add(i as u16),
                width: rows[1].width,
                height: 1,
            },
            HitTarget::MapTarget(20, *sorted_pos),
        );
    }
    if list_lines.is_empty() {
        list_lines.push(Line::from(Span::styled(
            "50 NM icinde yakin trafik yok.",
            Style::default().fg(FG_MUTED),
        )));
    }
    frame.render_widget(Paragraph::new(list_lines), rows[1]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use argus_core::config::AppConfig;
    use argus_core::types::GeoPoint;
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;

    #[test]
    fn test_cockpit_renders_wide_and_narrow_without_panic() {
        let mut st = AppState::new(AppConfig::default());
        st.upsert_target(TargetTrack {
            id: "AE9999".to_string(),
            callsign: "VIPER01".to_string(),
            domain: Domain::Air,
            geo: GeoPoint::new(37.05, 35.40, Some(9144.0)),
            alt_geom: None,
            speed_kts: Some(480.0),
            heading_deg: Some(135.0),
            vertical_rate_fpm: Some(1800.0),
            squawk: Some("1200".to_string()),
            is_military: true,
            operator_country: Some("TR".to_string()),
            operator_branch: Some("TAF".to_string()),
            airframe_or_vessel_class: Some("F16".to_string()),
            origin: None,
            destination: None,
            vessel_type: None,
            info: String::new(),
            last_seen: chrono::Utc::now(),
        });
        st.selected_target_id = Some("AE9999".to_string());

        for (w, h) in [(120u16, 36u16), (30, 10)] {
            let backend = TestBackend::new(w, h);
            let mut terminal = Terminal::new(backend).expect("test terminal");
            terminal
                .draw(|f| render_cockpit_view(f, f.area(), &mut st))
                .expect("cockpit draw");
        }
    }
}
