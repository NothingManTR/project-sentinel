//! Saf Rust TrueType (.ttf) Taktik Simge Font Ureticisi (`ArgusTactical.ttf`)
//!
//! Kod Noktasi Araligi: U+F2000 .. U+F204E (Supplementary Private Use Area-A)
//! JetBrainsMono Nerd Font ile 0 cakisma, UPEM = 1000, advanceWidth = 600 (1.00x hucre uyumu).

use std::collections::BTreeMap;
use std::f64::consts::PI;
use std::fs;
use std::path::PathBuf;

const UPEM: u16 = 1000;
const ADVANCE_W: u16 = 600;
const ASCENDER: i16 = 850;
const DESCENDER: i16 = -150;
const CENTER_X: f64 = 300.0;
const CENTER_Y: f64 = 365.0;
/// Nerd Font ikon boyutlariyla esit gorsel hacim icin olcek (9pt Ghostty'de maksimum netlik)
const GLYPH_SCALE: f64 = 1.35;

#[derive(Clone, Debug)]
struct GlyphSpec {
    codepoint: u32,
    contours: Vec<Vec<(i16, i16)>>,
}

/// Y-yukari koordinat sisteminde isaretli alan (2*A). Negatif = Saat Yonu (CW, dolu), Pozitif = CCW (delik).
fn signed_area2(pts: &[(f64, f64)]) -> f64 {
    let n = pts.len();
    if n < 3 {
        return 0.0;
    }
    let mut sum = 0.0;
    for i in 0..n {
        let (x1, y1) = pts[i];
        let (x2, y2) = pts[(i + 1) % n];
        sum += x1 * y2 - x2 * y1;
    }
    sum
}

fn orient_cw(mut pts: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    if signed_area2(&pts) > 0.0 {
        pts.reverse();
    }
    pts
}

fn orient_ccw(mut pts: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    if signed_area2(&pts) < 0.0 {
        pts.reverse();
    }
    pts
}

/// Konturu orijin (0,0) etrafinda saat yonunde `deg` derece dondurur ve hucre merkezine tasir.
fn transform_contour(pts: &[(f64, f64)], clockwise_deg: f64, hole: bool) -> Vec<(i16, i16)> {
    let rad = clockwise_deg.to_radians();
    let cos = rad.cos();
    let sin = rad.sin();
    let rotated: Vec<(f64, f64)> = pts
        .iter()
        .map(|&(x, y)| {
            // Saat yonunde dondurme (0 deg = Kuzey/+Y, 90 deg = Dogu/+X) + olcekleme
            let rx = (x * cos + y * sin) * GLYPH_SCALE;
            let ry = (-x * sin + y * cos) * GLYPH_SCALE;
            (CENTER_X + rx, CENTER_Y + ry)
        })
        .collect();
    let oriented = if hole {
        orient_ccw(rotated)
    } else {
        orient_cw(rotated)
    };
    oriented
        .into_iter()
        .map(|(x, y)| (x.round() as i16, y.round() as i16))
        .collect()
}

fn regular_polygon(cx: f64, cy: f64, r: f64, sides: usize, start_deg: f64) -> Vec<(f64, f64)> {
    (0..sides)
        .map(|i| {
            let ang = (start_deg + (i as f64) * 360.0 / (sides as f64)).to_radians();
            (cx + r * ang.sin(), cy + r * ang.cos())
        })
        .collect()
}

fn star_polygon(cx: f64, cy: f64, r_outer: f64, r_inner: f64, points: usize) -> Vec<(f64, f64)> {
    let mut out = Vec::with_capacity(points * 2);
    for i in 0..(points * 2) {
        let r = if i % 2 == 0 { r_outer } else { r_inner };
        let ang = (i as f64) * PI / (points as f64);
        out.push((cx + r * ang.sin(), cy + r * ang.cos()));
    }
    out
}

fn mirror_x_polygon(half_right: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut pts = Vec::with_capacity(half_right.len() * 2);
    for &(x, y) in half_right {
        pts.push((x, y));
    }
    for &(x, y) in half_right.iter().rev() {
        if x.abs() > 1e-6 {
            pts.push((-x, y));
        }
    }
    pts
}

fn add_8dir_glyphs(
    glyphs: &mut Vec<GlyphSpec>,
    base_cp: u32,
    outer_north: &[(f64, f64)],
    holes_north: &[Vec<(f64, f64)>],
) {
    for octant in 0..8u32 {
        let deg = (octant as f64) * 45.0;
        let mut contours = vec![transform_contour(outer_north, deg, false)];
        for h in holes_north {
            contours.push(transform_contour(h, deg, true));
        }
        glyphs.push(GlyphSpec {
            codepoint: base_cp + octant,
            contours,
        });
    }
}

fn build_tactical_glyphs() -> Vec<GlyphSpec> {
    let mut glyphs = Vec::new();

    // 1. U+F2000..F2007: Muharip Jet (F-16 / F-35 / Delta Kanat — 8 Yon)
    let fighter = mirror_x_polygon(&[
        (0.0, 290.0),
        (36.0, 145.0),
        (58.0, 85.0),
        (268.0, -78.0),
        (260.0, -135.0),
        (68.0, -112.0),
        (142.0, -242.0),
        (120.0, -272.0),
        (42.0, -218.0),
        (24.0, -262.0),
        (0.0, -248.0),
    ]);
    add_8dir_glyphs(&mut glyphs, 0xF2000, &fighter, &[]);

    // 2. U+F2008..F200F: ISR / IHA / AWACS (Global Hawk / Reaper / Bayraktar — 8 Yon)
    let isr_uav = mirror_x_polygon(&[
        (0.0, 275.0),
        (34.0, 190.0),
        (30.0, 62.0),
        (288.0, 24.0),
        (288.0, -30.0),
        (32.0, -18.0),
        (24.0, -185.0),
        (118.0, -262.0),
        (96.0, -285.0),
        (0.0, -225.0),
    ]);
    add_8dir_glyphs(&mut glyphs, 0xF2008, &isr_uav, &[]);

    // 3. U+F2010..F2017: Tanker / Agir Askeri Kargo (C-17 / A400M / KC-135 — 8 Yon)
    let tanker_cargo = mirror_x_polygon(&[
        (0.0, 278.0),
        (54.0, 215.0),
        (62.0, 100.0),
        (278.0, 32.0),
        (272.0, -58.0),
        (64.0, -45.0),
        (54.0, -175.0),
        (158.0, -238.0),
        (152.0, -280.0),
        (0.0, -252.0),
    ]);
    add_8dir_glyphs(&mut glyphs, 0xF2010, &tanker_cargo, &[]);

    // 4. U+F2018..F201F: Genis Govde Yolcu (B777 / B787 / A350 — 8 Yon)
    let wide_body = mirror_x_polygon(&[
        (0.0, 286.0),
        (48.0, 200.0),
        (52.0, 86.0),
        (282.0, -45.0),
        (268.0, -112.0),
        (52.0, -32.0),
        (44.0, -168.0),
        (146.0, -242.0),
        (134.0, -278.0),
        (0.0, -236.0),
    ]);
    add_8dir_glyphs(&mut glyphs, 0xF2018, &wide_body, &[]);

    // 5. U+F2020..F2027: Dar Govde Yolcu (A320 / B737 — 8 Yon)
    let narrow_body = mirror_x_polygon(&[
        (0.0, 244.0),
        (36.0, 168.0),
        (38.0, 66.0),
        (232.0, -36.0),
        (220.0, -88.0),
        (38.0, -24.0),
        (32.0, -142.0),
        (114.0, -206.0),
        (104.0, -236.0),
        (0.0, -198.0),
    ]);
    add_8dir_glyphs(&mut glyphs, 0xF2020, &narrow_body, &[]);

    // 6. U+F2028..F202F: Hafif Ucak / Is Jeti (GA / Bizjet — 8 Yon)
    let light_biz = mirror_x_polygon(&[
        (0.0, 210.0),
        (30.0, 130.0),
        (32.0, 62.0),
        (210.0, 32.0),
        (210.0, -22.0),
        (30.0, -16.0),
        (24.0, -128.0),
        (96.0, -168.0),
        (92.0, -200.0),
        (0.0, -182.0),
    ]);
    add_8dir_glyphs(&mut glyphs, 0xF2028, &light_biz, &[]);

    // 7. U+F2030..F2037: Savas Gemisi (Destroyer / Firkateyn — 8 Yon)
    let warship = mirror_x_polygon(&[
        (0.0, 286.0),
        (82.0, 96.0),
        (92.0, -110.0),
        (76.0, -258.0),
        (0.0, -258.0),
    ]);
    let warship_bridge_hole = vec![(0.0, 72.0), (40.0, -32.0), (0.0, -118.0), (-40.0, -32.0)];
    add_8dir_glyphs(&mut glyphs, 0xF2030, &warship, &[warship_bridge_hole]);

    // 8. U+F2038..F203F: Ticari Gemi / Tanker (Merchant — 8 Yon)
    let merchant = mirror_x_polygon(&[
        (0.0, 250.0),
        (118.0, 148.0),
        (134.0, 30.0),
        (134.0, -218.0),
        (104.0, -246.0),
        (0.0, -246.0),
    ]);
    add_8dir_glyphs(&mut glyphs, 0xF2038, &merchant, &[]);

    // 9. U+F2040: Helikopter (4 Palli Capraz Rotor + Govde + Kuyruk)
    let heli_rotor1 = vec![
        (-250.0, 210.0),
        (-205.0, 255.0),
        (250.0, -200.0),
        (205.0, -245.0),
    ];
    let heli_rotor2 = vec![
        (205.0, 255.0),
        (250.0, 210.0),
        (-205.0, -245.0),
        (-250.0, -200.0),
    ];
    let heli_body = mirror_x_polygon(&[
        (0.0, 155.0),
        (78.0, 95.0),
        (74.0, -45.0),
        (28.0, -105.0),
        (24.0, -238.0),
        (92.0, -238.0),
        (92.0, -276.0),
        (0.0, -276.0),
    ]);
    glyphs.push(GlyphSpec {
        codepoint: 0xF2040,
        contours: vec![
            transform_contour(&heli_rotor1, 0.0, false),
            transform_contour(&heli_rotor2, 0.0, false),
            transform_contour(&heli_body, 0.0, false),
        ],
    });

    // 10. U+F2041: Uydu (Merkez Modul + Cift Gunes Paneli)
    let sat_bus = regular_polygon(0.0, 0.0, 88.0, 4, 45.0);
    let sat_left_wing = vec![
        (-275.0, 125.0),
        (-108.0, 125.0),
        (-108.0, -125.0),
        (-275.0, -125.0),
    ];
    let sat_right_wing = vec![
        (108.0, 125.0),
        (275.0, 125.0),
        (275.0, -125.0),
        (108.0, -125.0),
    ];
    glyphs.push(GlyphSpec {
        codepoint: 0xF2041,
        contours: vec![
            transform_contour(&sat_bus, 0.0, false),
            transform_contour(&sat_left_wing, 0.0, false),
            transform_contour(&sat_right_wing, 0.0, false),
        ],
    });

    // 11. U+F2042: Askeri Us (Besgen Taktik Kalkan + Ic Yildiz Deligi)
    let shield_outer = vec![
        (0.0, 278.0),
        (238.0, 178.0),
        (218.0, -78.0),
        (0.0, -275.0),
        (-218.0, -78.0),
        (-238.0, 178.0),
    ];
    let shield_star_hole = star_polygon(0.0, 12.0, 122.0, 52.0, 5);
    glyphs.push(GlyphSpec {
        codepoint: 0xF2042,
        contours: vec![
            transform_contour(&shield_outer, 0.0, false),
            transform_contour(&shield_star_hole, 0.0, true),
        ],
    });

    // 12. U+F2043: Roket Firlatma Rampasi
    let rocket = mirror_x_polygon(&[
        (0.0, 290.0),
        (82.0, 168.0),
        (88.0, -72.0),
        (195.0, -205.0),
        (175.0, -245.0),
        (76.0, -178.0),
        (56.0, -238.0),
        (0.0, -205.0),
    ]);
    let rocket_window = regular_polygon(0.0, 60.0, 38.0, 8, 0.0);
    glyphs.push(GlyphSpec {
        codepoint: 0xF2043,
        contours: vec![
            transform_contour(&rocket, 0.0, false),
            transform_contour(&rocket_window, 0.0, true),
        ],
    });

    // 13. U+F2044: SDR / Radar Istasyonu (Yayin Kulesi + Ust Cember)
    let tower = mirror_x_polygon(&[
        (0.0, 135.0),
        (165.0, -265.0),
        (98.0, -265.0),
        (56.0, -148.0),
        (0.0, -148.0),
    ]);
    let tower_hole = vec![(0.0, 42.0), (42.0, -95.0), (-42.0, -95.0)];
    let dish_top = regular_polygon(0.0, 200.0, 82.0, 10, 0.0);
    glyphs.push(GlyphSpec {
        codepoint: 0xF2044,
        contours: vec![
            transform_contour(&tower, 0.0, false),
            transform_contour(&tower_hole, 0.0, true),
            transform_contour(&dish_top, 0.0, false),
        ],
    });

    // 14. U+F2045: Stratosferik Balon (SondeHub)
    let balloon_body = mirror_x_polygon(&[
        (0.0, 282.0),
        (138.0, 250.0),
        (205.0, 138.0),
        (175.0, 5.0),
        (72.0, -112.0),
        (0.0, -112.0),
    ]);
    let balloon_payload = vec![
        (-62.0, -172.0),
        (62.0, -172.0),
        (62.0, -270.0),
        (-62.0, -270.0),
    ];
    glyphs.push(GlyphSpec {
        codepoint: 0xF2045,
        contours: vec![
            transform_contour(&balloon_body, 0.0, false),
            transform_contour(&balloon_payload, 0.0, false),
        ],
    });

    // 15. U+F2046: APRS / OGN Izleyici (Taktik Elmas + Merkez Nokta)
    let aprs_outer = regular_polygon(0.0, 0.0, 240.0, 4, 0.0);
    let aprs_hole = regular_polygon(0.0, 0.0, 145.0, 4, 0.0);
    let aprs_core = regular_polygon(0.0, 0.0, 68.0, 4, 0.0);
    glyphs.push(GlyphSpec {
        codepoint: 0xF2046,
        contours: vec![
            transform_contour(&aprs_outer, 0.0, false),
            transform_contour(&aprs_hole, 0.0, true),
            transform_contour(&aprs_core, 0.0, false),
        ],
    });

    // 16. U+F2047: Deprem (Sismik Dalga Tepesi)
    let quake_wave = vec![
        (-280.0, 25.0),
        (-168.0, 25.0),
        (-96.0, 258.0),
        (0.0, -125.0),
        (96.0, 195.0),
        (168.0, 25.0),
        (280.0, 25.0),
        (280.0, -42.0),
        (132.0, -42.0),
        (82.0, 72.0),
        (0.0, -258.0),
        (-86.0, 118.0),
        (-136.0, -42.0),
        (-280.0, -42.0),
    ];
    glyphs.push(GlyphSpec {
        codepoint: 0xF2047,
        contours: vec![transform_contour(&quake_wave, 0.0, false)],
    });

    // 17. U+F2048: Termal / Yangin (NASA FIRMS Alev Silueti)
    let flame_outer = vec![
        (18.0, 286.0),
        (158.0, 118.0),
        (225.0, -32.0),
        (178.0, -192.0),
        (0.0, -275.0),
        (-178.0, -192.0),
        (-225.0, -25.0),
        (-140.0, 138.0),
        (-62.0, 58.0),
    ];
    let flame_inner = vec![
        (0.0, 55.0),
        (78.0, -82.0),
        (0.0, -195.0),
        (-78.0, -82.0),
    ];
    glyphs.push(GlyphSpec {
        codepoint: 0xF2048,
        contours: vec![
            transform_contour(&flame_outer, 0.0, false),
            transform_contour(&flame_inner, 0.0, true),
        ],
    });

    // 18. U+F2049: Catisma / Patlama (ACLED / GDELT 8-Kose Yildiz)
    let burst = star_polygon(0.0, 0.0, 282.0, 112.0, 8);
    glyphs.push(GlyphSpec {
        codepoint: 0xF2049,
        contours: vec![transform_contour(&burst, 0.0, false)],
    });

    // 19. U+F204A: Radyasyon (Safecast Yonca — Merkez + 3 Sektor)
    let mut rad_contours = vec![transform_contour(&regular_polygon(0.0, 0.0, 62.0, 10, 0.0), 0.0, false)];
    for &start in &[0.0f64, 120.0, 240.0] {
        let mut wedge = Vec::new();
        for step in 0..=4 {
            let a = (start + (step as f64) * 15.0 - 30.0).to_radians();
            wedge.push((272.0 * a.sin(), 272.0 * a.cos()));
        }
        for step in (0..=4).rev() {
            let a = (start + (step as f64) * 15.0 - 30.0).to_radians();
            wedge.push((96.0 * a.sin(), 96.0 * a.cos()));
        }
        rad_contours.push(transform_contour(&wedge, 0.0, false));
    }
    glyphs.push(GlyphSpec {
        codepoint: 0xF204A,
        contours: rad_contours,
    });

    // 20. U+F204B: NAVAREA / ASAM Tehlike Ucgeni
    let warn_tri = vec![(0.0, 275.0), (268.0, -238.0), (-268.0, -238.0)];
    let warn_bar = vec![(-32.0, 112.0), (32.0, 112.0), (24.0, -68.0), (-24.0, -68.0)];
    let warn_dot = vec![(-32.0, -118.0), (32.0, -118.0), (32.0, -182.0), (-32.0, -182.0)];
    glyphs.push(GlyphSpec {
        codepoint: 0xF204B,
        contours: vec![
            transform_contour(&warn_tri, 0.0, false),
            transform_contour(&warn_bar, 0.0, true),
            transform_contour(&warn_dot, 0.0, true),
        ],
    });

    // 21. U+F204C: GDACS / EONET Afet (Altigen Halka + Ic Cekirdek)
    let haz_outer = regular_polygon(0.0, 0.0, 272.0, 6, 30.0);
    let haz_hole = regular_polygon(0.0, 0.0, 175.0, 6, 30.0);
    let haz_core = regular_polygon(0.0, 0.0, 92.0, 6, 0.0);
    glyphs.push(GlyphSpec {
        codepoint: 0xF204C,
        contours: vec![
            transform_contour(&haz_outer, 0.0, false),
            transform_contour(&haz_hole, 0.0, true),
            transform_contour(&haz_core, 0.0, false),
        ],
    });

    // 22. U+F204D: Dark Ship (AIS Hayalet — Ici Bos Savas Gemisi Konturu)
    let dark_outer = mirror_x_polygon(&[
        (0.0, 282.0),
        (115.0, 96.0),
        (120.0, -240.0),
        (0.0, -240.0),
    ]);
    let dark_inner = mirror_x_polygon(&[
        (0.0, 175.0),
        (60.0, 65.0),
        (64.0, -185.0),
        (0.0, -185.0),
    ]);
    glyphs.push(GlyphSpec {
        codepoint: 0xF204D,
        contours: vec![
            transform_contour(&dark_outer, 0.0, false),
            transform_contour(&dark_inner, 0.0, true),
        ],
    });

    // 23. U+F204E: METAR / Meteoroloji Istasyonu (Ruzgar Gulu)
    let metar_outer = regular_polygon(0.0, -80.0, 118.0, 10, 0.0);
    let metar_hole = regular_polygon(0.0, -80.0, 56.0, 10, 0.0);
    let metar_staff = vec![
        (-22.0, 20.0),
        (-22.0, 278.0),
        (178.0, 278.0),
        (178.0, 224.0),
        (28.0, 224.0),
        (28.0, 172.0),
        (128.0, 172.0),
        (128.0, 122.0),
        (28.0, 122.0),
        (28.0, 20.0),
    ];
    glyphs.push(GlyphSpec {
        codepoint: 0xF204E,
        contours: vec![
            transform_contour(&metar_outer, 0.0, false),
            transform_contour(&metar_hole, 0.0, true),
            transform_contour(&metar_staff, 0.0, false),
        ],
    });

    glyphs
}

fn push_u16(buf: &mut Vec<u8>, v: u16) {
    buf.extend_from_slice(&v.to_be_bytes());
}
fn push_i16(buf: &mut Vec<u8>, v: i16) {
    buf.extend_from_slice(&v.to_be_bytes());
}
fn push_u32(buf: &mut Vec<u8>, v: u32) {
    buf.extend_from_slice(&v.to_be_bytes());
}

fn pad4(buf: &mut Vec<u8>) {
    while !buf.len().is_multiple_of(4) {
        buf.push(0);
    }
}

fn table_checksum(data: &[u8]) -> u32 {
    let mut sum = 0u32;
    for chunk in data.chunks(4) {
        let mut b = [0u8; 4];
        b[..chunk.len()].copy_from_slice(chunk);
        sum = sum.wrapping_add(u32::from_be_bytes(b));
    }
    sum
}

/// Tek bir basit TrueType `glyf` kaydini kodlar (tumu on-curve, 16-bit signed delta).
fn encode_simple_glyph(contours: &[Vec<(i16, i16)>]) -> (Vec<u8>, (i16, i16, i16, i16), usize) {
    if contours.is_empty() {
        return (Vec::new(), (0, 0, 0, 0), 0);
    }
    let mut xmin = i16::MAX;
    let mut ymin = i16::MAX;
    let mut xmax = i16::MIN;
    let mut ymax = i16::MIN;
    let mut total_pts = 0usize;
    let mut end_pts = Vec::with_capacity(contours.len());
    for c in contours {
        if c.is_empty() {
            continue;
        }
        for &(x, y) in c {
            xmin = xmin.min(x);
            ymin = ymin.min(y);
            xmax = xmax.max(x);
            ymax = ymax.max(y);
        }
        total_pts += c.len();
        end_pts.push((total_pts - 1) as u16);
    }
    if end_pts.is_empty() {
        return (Vec::new(), (0, 0, 0, 0), 0);
    }

    let mut out = Vec::new();
    push_i16(&mut out, end_pts.len() as i16);
    push_i16(&mut out, xmin);
    push_i16(&mut out, ymin);
    push_i16(&mut out, xmax);
    push_i16(&mut out, ymax);
    for ep in end_pts {
        push_u16(&mut out, ep);
    }
    push_u16(&mut out, 0); // instructionLength = 0
    out.extend(std::iter::repeat_n(0x01u8, total_pts)); // ON_CURVE_POINT, 16-bit deltas
    let mut prev_x = 0i16;
    for c in contours {
        for &(x, _) in c {
            push_i16(&mut out, x.wrapping_sub(prev_x));
            prev_x = x;
        }
    }
    let mut prev_y = 0i16;
    for c in contours {
        for &(_, y) in c {
            push_i16(&mut out, y.wrapping_sub(prev_y));
            prev_y = y;
        }
    }
    pad4(&mut out);
    (out, (xmin, ymin, xmax, ymax), total_pts)
}

fn build_ttf(glyphs: &[GlyphSpec]) -> Vec<u8> {
    // Glyph 0 = .notdef (bos cerceve), Glyph 1 = space (U+0020), Glyph 2.. = taktik glifler
    let notdef_outer = vec![(80, -60), (80, 760), (520, 760), (520, -60)];
    let notdef_inner = vec![(140, 0), (460, 0), (460, 700), (140, 700)];
    let mut all_contours: Vec<Vec<Vec<(i16, i16)>>> = Vec::with_capacity(glyphs.len() + 2);
    all_contours.push(vec![notdef_outer, notdef_inner]); // gid 0
    all_contours.push(Vec::new()); // gid 1 = space (0x0020)
    for g in glyphs {
        all_contours.push(g.contours.clone());
    }

    let num_glyphs = all_contours.len() as u16;
    let mut glyf = Vec::new();
    let mut loca_offsets: Vec<u32> = Vec::with_capacity(all_contours.len() + 1);
    let mut hmtx = Vec::new();
    let mut g_xmin = i16::MAX;
    let mut g_ymin = i16::MAX;
    let mut g_xmax = i16::MIN;
    let mut g_ymax = i16::MIN;
    let mut max_points = 0u16;
    let mut max_contours = 0u16;

    for contours in &all_contours {
        loca_offsets.push(glyf.len() as u32);
        let (raw, (x0, y0, x1, y1), pts) = encode_simple_glyph(contours);
        if !raw.is_empty() {
            g_xmin = g_xmin.min(x0);
            g_ymin = g_ymin.min(y0);
            g_xmax = g_xmax.max(x1);
            g_ymax = g_ymax.max(y1);
            max_points = max_points.max(pts as u16);
            max_contours = max_contours.max(contours.len() as u16);
            glyf.extend_from_slice(&raw);
            push_u16(&mut hmtx, ADVANCE_W);
            push_i16(&mut hmtx, x0);
        } else {
            push_u16(&mut hmtx, ADVANCE_W);
            push_i16(&mut hmtx, 0);
        }
    }
    loca_offsets.push(glyf.len() as u32);

    let mut loca = Vec::with_capacity(loca_offsets.len() * 4);
    for off in &loca_offsets {
        push_u32(&mut loca, *off);
    }

    // cmap: Platform 0 Enc 4 (Format 12), Platform 3 Enc 1 (Format 4), Platform 3 Enc 10 (Format 12)
    let mut fmt4 = Vec::new();
    push_u16(&mut fmt4, 4); // format
    let fmt4_len_pos = fmt4.len();
    push_u16(&mut fmt4, 0); // length placeholder
    push_u16(&mut fmt4, 0); // language
    let seg_count: u16 = 2; // 0x0020 + 0xFFFF
    push_u16(&mut fmt4, seg_count * 2);
    push_u16(&mut fmt4, 4); // searchRange = 2 * 2^floor(log2(2))
    push_u16(&mut fmt4, 1); // entrySelector = log2(2)
    push_u16(&mut fmt4, 0); // rangeShift = segCountX2 - searchRange
    push_u16(&mut fmt4, 0x0020);
    push_u16(&mut fmt4, 0xFFFF);
    push_u16(&mut fmt4, 0); // reservedPad
    push_u16(&mut fmt4, 0x0020);
    push_u16(&mut fmt4, 0xFFFF);
    push_i16(&mut fmt4, 1i16.wrapping_sub(0x0020)); // idDelta for space -> gid 1
    push_i16(&mut fmt4, 1); // idDelta for 0xFFFF -> 0
    push_u16(&mut fmt4, 0);
    push_u16(&mut fmt4, 0);
    let fmt4_len = fmt4.len() as u16;
    fmt4[fmt4_len_pos..fmt4_len_pos + 2].copy_from_slice(&fmt4_len.to_be_bytes());

    let mut fmt12_groups: Vec<(u32, u32, u32)> = vec![(0x0020, 0x0020, 1)];
    if !glyphs.is_empty() {
        let mut sorted: Vec<(u32, u32)> = glyphs
            .iter()
            .enumerate()
            .map(|(i, g)| (g.codepoint, (i + 2) as u32))
            .collect();
        sorted.sort_by_key(|&(cp, _)| cp);
        let mut start_cp = sorted[0].0;
        let mut end_cp = sorted[0].0;
        let mut start_gid = sorted[0].1;
        for &(cp, gid) in &sorted[1..] {
            if cp == end_cp + 1 && gid == start_gid + (cp - start_cp) {
                end_cp = cp;
            } else {
                fmt12_groups.push((start_cp, end_cp, start_gid));
                start_cp = cp;
                end_cp = cp;
                start_gid = gid;
            }
        }
        fmt12_groups.push((start_cp, end_cp, start_gid));
    }

    let mut fmt12 = Vec::new();
    push_u16(&mut fmt12, 12);
    push_u16(&mut fmt12, 0);
    push_u32(&mut fmt12, (16 + fmt12_groups.len() * 12) as u32);
    push_u32(&mut fmt12, 0);
    push_u32(&mut fmt12, fmt12_groups.len() as u32);
    for (s, e, g) in fmt12_groups {
        push_u32(&mut fmt12, s);
        push_u32(&mut fmt12, e);
        push_u32(&mut fmt12, g);
    }

    let mut cmap = Vec::new();
    push_u16(&mut cmap, 0); // version
    push_u16(&mut cmap, 3); // numTables
    let off_fmt4 = 4 + 3 * 8;
    let off_fmt12 = off_fmt4 + fmt4.len();
    // Encoding records MUST be sorted by (platformID, encodingID)
    push_u16(&mut cmap, 0);
    push_u16(&mut cmap, 4);
    push_u32(&mut cmap, off_fmt12 as u32);
    push_u16(&mut cmap, 3);
    push_u16(&mut cmap, 1);
    push_u32(&mut cmap, off_fmt4 as u32);
    push_u16(&mut cmap, 3);
    push_u16(&mut cmap, 10);
    push_u32(&mut cmap, off_fmt12 as u32);
    cmap.extend_from_slice(&fmt4);
    cmap.extend_from_slice(&fmt12);

    // head (54 bytes)
    let mut head = Vec::with_capacity(54);
    push_u32(&mut head, 0x0001_0000); // major/minor
    push_u32(&mut head, 0x0001_0000); // fontRevision
    push_u32(&mut head, 0); // checkSumAdjustment placeholder
    push_u32(&mut head, 0x5F0F_3CF5); // magicNumber
    push_u16(&mut head, 0x000B); // flags
    push_u16(&mut head, UPEM);
    head.extend_from_slice(&[0u8; 16]); // created & modified
    push_i16(&mut head, g_xmin);
    push_i16(&mut head, g_ymin);
    push_i16(&mut head, g_xmax);
    push_i16(&mut head, g_ymax);
    push_u16(&mut head, 0); // macStyle
    push_u16(&mut head, 8); // lowestRecPPEM
    push_i16(&mut head, 2); // fontDirectionHint
    push_i16(&mut head, 1); // indexToLocFormat = 1 (32-bit)
    push_i16(&mut head, 0); // glyphDataFormat

    // hhea (36 bytes)
    let mut hhea = Vec::with_capacity(36);
    push_u32(&mut hhea, 0x0001_0000);
    push_i16(&mut hhea, ASCENDER);
    push_i16(&mut hhea, DESCENDER);
    push_i16(&mut hhea, 0); // lineGap
    push_u16(&mut hhea, ADVANCE_W);
    push_i16(&mut hhea, g_xmin);
    push_i16(&mut hhea, (ADVANCE_W as i16) - g_xmax);
    push_i16(&mut hhea, g_xmax);
    push_i16(&mut hhea, 1); // caretSlopeRise
    push_i16(&mut hhea, 0); // caretSlopeRun
    push_i16(&mut hhea, 0); // caretOffset
    head_zeros(&mut hhea, 8);
    push_i16(&mut hhea, 0); // metricDataFormat
    push_u16(&mut hhea, num_glyphs); // numberOfHMetrics

    // maxp (32 bytes, version 1.0)
    let mut maxp = Vec::with_capacity(32);
    push_u32(&mut maxp, 0x0001_0000);
    push_u16(&mut maxp, num_glyphs);
    push_u16(&mut maxp, max_points);
    push_u16(&mut maxp, max_contours);
    head_zeros(&mut maxp, 22);

    // OS/2 (96 bytes, version 4)
    let mut os2 = Vec::with_capacity(96);
    push_u16(&mut os2, 4); // version
    push_i16(&mut os2, ADVANCE_W as i16); // xAvgCharWidth
    push_u16(&mut os2, 400); // usWeightClass (Regular)
    push_u16(&mut os2, 5); // usWidthClass (Medium)
    push_u16(&mut os2, 0); // fsType
    push_i16(&mut os2, 650);
    push_i16(&mut os2, 600);
    push_i16(&mut os2, 0);
    push_i16(&mut os2, 75);
    push_i16(&mut os2, 650);
    push_i16(&mut os2, 600);
    push_i16(&mut os2, 0);
    push_i16(&mut os2, 350);
    push_i16(&mut os2, 50);
    push_i16(&mut os2, 300);
    push_i16(&mut os2, 0); // sFamilyClass
    os2.extend_from_slice(&[2, 0, 5, 9, 0, 0, 0, 0, 0, 0]); // panose (monospaced = 9)
    push_u32(&mut os2, 0x0000_0001); // ulUnicodeRange1 (Basic Latin)
    push_u32(&mut os2, 1 << 25); // ulUnicodeRange2 bit 57 (Private Use Area)
    push_u32(&mut os2, 1 << 26); // ulUnicodeRange3 bit 90 (Supplementary PUA-A)
    push_u32(&mut os2, 0); // ulUnicodeRange4
    os2.extend_from_slice(b"ARGS"); // achVendID
    push_u16(&mut os2, 0x0040); // fsSelection = REGULAR
    push_u16(&mut os2, 0x0020); // usFirstCharIndex
    push_u16(&mut os2, 0xFFFF); // usLastCharIndex
    push_i16(&mut os2, ASCENDER);
    push_i16(&mut os2, DESCENDER);
    push_i16(&mut os2, 0);
    push_u16(&mut os2, ASCENDER as u16);
    push_u16(&mut os2, (-DESCENDER) as u16);
    push_u32(&mut os2, 0x0000_0001); // ulCodePageRange1
    push_u32(&mut os2, 0);
    push_i16(&mut os2, 520); // sxHeight
    push_i16(&mut os2, 720); // sCapHeight
    push_u16(&mut os2, 0); // usDefaultChar
    push_u16(&mut os2, 0x0020); // usBreakChar
    push_u16(&mut os2, 1); // usMaxContext

    // name table (Platform 3, Encoding 1, Language 0x0409, UTF-16BE)
    let name_entries: &[(u16, &str)] = &[
        (0, "Project Sentinel Argus OSINT Tactical Icons"),
        (1, "ArgusTactical"),
        (2, "Regular"),
        (3, "ArgusTactical-Regular-1.0"),
        (4, "ArgusTactical Regular"),
        (5, "Version 1.000"),
        (6, "ArgusTactical-Regular"),
    ];
    let mut name = Vec::new();
    let mut str_blob = Vec::new();
    push_u16(&mut name, 0); // format
    push_u16(&mut name, name_entries.len() as u16);
    let storage_off = 6 + name_entries.len() * 12;
    push_u16(&mut name, storage_off as u16);
    for &(nid, s) in name_entries {
        let start = str_blob.len() as u16;
        for u in s.encode_utf16() {
            push_u16(&mut str_blob, u);
        }
        let len = (str_blob.len() as u16) - start;
        push_u16(&mut name, 3); // Windows
        push_u16(&mut name, 1); // Unicode BMP
        push_u16(&mut name, 0x0409); // en-US
        push_u16(&mut name, nid);
        push_u16(&mut name, len);
        push_u16(&mut name, start);
    }
    name.extend_from_slice(&str_blob);

    // post (32 bytes, version 3.0 = no glyph names)
    let mut post = Vec::with_capacity(32);
    push_u32(&mut post, 0x0003_0000);
    push_u32(&mut post, 0); // italicAngle
    push_i16(&mut post, -100); // underlinePosition
    push_i16(&mut post, 50); // underlineThickness
    push_u32(&mut post, 1); // isFixedPitch = true
    head_zeros(&mut post, 16);

    // Tablolari alfabetik siraya koy (OpenType zorunlulugu)
    let mut tables: BTreeMap<&[u8; 4], Vec<u8>> = BTreeMap::new();
    tables.insert(b"OS/2", os2);
    tables.insert(b"cmap", cmap);
    tables.insert(b"glyf", glyf);
    tables.insert(b"head", head);
    tables.insert(b"hhea", hhea);
    tables.insert(b"hmtx", hmtx);
    tables.insert(b"loca", loca);
    tables.insert(b"maxp", maxp);
    tables.insert(b"name", name);
    tables.insert(b"post", post);

    let num_tables = tables.len() as u16;
    let mut entry_selector = 0u16;
    let mut pow2 = 1u16;
    while pow2 * 2 <= num_tables {
        pow2 *= 2;
        entry_selector += 1;
    }
    let search_range = pow2 * 16;
    let range_shift = num_tables * 16 - search_range;

    let mut out = Vec::new();
    push_u32(&mut out, 0x0001_0000); // sfntVersion (TrueType)
    push_u16(&mut out, num_tables);
    push_u16(&mut out, search_range);
    push_u16(&mut out, entry_selector);
    push_u16(&mut out, range_shift);

    let dir_end = 12 + (num_tables as usize) * 16;
    let mut next_offset = dir_end;
    let mut head_offset_in_file = 0usize;

    let mut ordered: Vec<(&[u8; 4], Vec<u8>, usize)> = Vec::new();
    for (tag, data) in tables {
        if tag == b"head" {
            head_offset_in_file = next_offset;
        }
        let len = data.len();
        let mut padded = data;
        pad4(&mut padded);
        let csum = table_checksum(&padded);
        out.extend_from_slice(tag);
        push_u32(&mut out, csum);
        push_u32(&mut out, next_offset as u32);
        push_u32(&mut out, len as u32);
        next_offset += padded.len();
        ordered.push((tag, padded, len));
    }

    for (_, padded, _) in ordered {
        out.extend_from_slice(&padded);
    }

    // head.checkSumAdjustment guncelle
    let total_csum = table_checksum(&out);
    let adj = 0xB1B0_AFBAu32.wrapping_sub(total_csum);
    out[head_offset_in_file + 8..head_offset_in_file + 12].copy_from_slice(&adj.to_be_bytes());
    out
}

fn head_zeros(buf: &mut Vec<u8>, count: usize) {
    buf.extend(std::iter::repeat_n(0u8, count));
}

fn main() -> anyhow::Result<()> {
    let glyphs = build_tactical_glyphs();
    let ttf_bytes = build_ttf(&glyphs);

    let out_path = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("assets/fonts/ArgusTactical.ttf"));
    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    fs::write(&out_path, &ttf_bytes)?;
    println!(
        "ArgusTactical.ttf olusturuldu: {} ({} byte, {} taktik glif, U+F2000..U+{:05X})",
        out_path.display(),
        ttf_bytes.len(),
        glyphs.len(),
        glyphs.last().map(|g| g.codepoint).unwrap_or(0xF2000)
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_argus_tactical_ttf_valid_structure_and_codepoints() {
        let glyphs = build_tactical_glyphs();
        assert_eq!(glyphs.len(), 79);
        assert_eq!(glyphs[0].codepoint, 0xF2000);
        assert_eq!(glyphs.last().unwrap().codepoint, 0xF204E);

        let bytes = build_ttf(&glyphs);
        assert!(bytes.len() > 4000);
        // sfntVersion = 0x00010000
        assert_eq!(&bytes[0..4], &[0x00, 0x01, 0x00, 0x00]);
        // Tum dosya checksum == 0xB1B0AFBA
        assert_eq!(table_checksum(&bytes), 0xB1B0_AFBA);
    }
}
