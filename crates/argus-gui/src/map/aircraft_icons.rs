use argus_core::i18n::t;
use argus_core::types::TargetTrack;
use eframe::egui::{self, Color32, Mesh, Painter, Pos2, Shape, Stroke, Vec2};
use std::f32::consts::TAU;

/// Multi-class fixed-wing, rotorcraft, and UAV taxonomy for Sentinel Studio v4.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AircraftClass {
    AirlinerWide,
    AirlinerNarrow,
    BusinessJet,
    Fighter,
    TankerAwacs,
    CargoTransport,
    Helicopter,
    DroneUav,
    LightProp,
}

impl AircraftClass {
    pub const fn all() -> [AircraftClass; 9] {
        [
            AircraftClass::AirlinerWide,
            AircraftClass::AirlinerNarrow,
            AircraftClass::BusinessJet,
            AircraftClass::Fighter,
            AircraftClass::TankerAwacs,
            AircraftClass::CargoTransport,
            AircraftClass::Helicopter,
            AircraftClass::DroneUav,
            AircraftClass::LightProp,
        ]
    }

    #[inline]
    pub const fn bit(self) -> u16 {
        1u16 << (self as u16)
    }

    pub const fn label_tr(self) -> &'static str {
        match self {
            AircraftClass::AirlinerWide => "Geniş Gövde",
            AircraftClass::AirlinerNarrow => "Dar Gövde",
            AircraftClass::BusinessJet => "İş Jeti",
            AircraftClass::Fighter => "Savaş Uçağı",
            AircraftClass::TankerAwacs => "Tanker / AWACS",
            AircraftClass::CargoTransport => "Kargo / Nakliye",
            AircraftClass::Helicopter => "Helikopter",
            AircraftClass::DroneUav => "İHA / SİHA",
            AircraftClass::LightProp => "Hafif Pervaneli",
        }
    }

    pub const fn label_en(self) -> &'static str {
        match self {
            AircraftClass::AirlinerWide => "Wide-body Airliner",
            AircraftClass::AirlinerNarrow => "Narrow-body Jet",
            AircraftClass::BusinessJet => "Business Jet",
            AircraftClass::Fighter => "Fighter",
            AircraftClass::TankerAwacs => "Tanker / AWACS",
            AircraftClass::CargoTransport => "Cargo / Transport",
            AircraftClass::Helicopter => "Helicopter",
            AircraftClass::DroneUav => "UAV / Drone",
            AircraftClass::LightProp => "Light Prop",
        }
    }

    #[inline]
    pub fn label(self) -> &'static str {
        t(self.label_tr(), self.label_en())
    }
}

/// Multi-class maritime vessel taxonomy for Sentinel Studio v4.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VesselClass {
    NavalWarship,
    Tanker,
    CargoContainer,
    PassengerFerry,
    SmallCraft,
}

impl VesselClass {
    pub const fn all() -> [VesselClass; 5] {
        [
            VesselClass::NavalWarship,
            VesselClass::Tanker,
            VesselClass::CargoContainer,
            VesselClass::PassengerFerry,
            VesselClass::SmallCraft,
        ]
    }

    #[inline]
    pub const fn bit(self) -> u8 {
        1u8 << (self as u8)
    }

    pub const fn label_tr(self) -> &'static str {
        match self {
            VesselClass::NavalWarship => "Savaş / Sahil Güvenlik",
            VesselClass::Tanker => "Tanker",
            VesselClass::CargoContainer => "Kargo / Konteyner",
            VesselClass::PassengerFerry => "Yolcu / Feribot",
            VesselClass::SmallCraft => "Küçük Tekne / Balıkçı",
        }
    }

    pub const fn label_en(self) -> &'static str {
        match self {
            VesselClass::NavalWarship => "Naval / Coast Guard",
            VesselClass::Tanker => "Tanker",
            VesselClass::CargoContainer => "Cargo / Container",
            VesselClass::PassengerFerry => "Passenger / Ferry",
            VesselClass::SmallCraft => "Small Craft / Fishing",
        }
    }

    #[inline]
    pub fn label(self) -> &'static str {
        t(self.label_tr(), self.label_en())
    }
}

fn contains_token_or_prefix(haystack: &str, patterns: &[&str]) -> bool {
    patterns.iter().any(|pat| haystack.contains(pat))
}

fn contains_word(haystack: &str, words: &[&str]) -> bool {
    haystack
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '/')
        .filter(|tok| !tok.is_empty())
        .any(|tok| words.iter().any(|w| tok == *w || tok.starts_with(w)))
}

fn exact_word(haystack: &str, words: &[&str]) -> bool {
    haystack
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '/')
        .filter(|tok| !tok.is_empty())
        .any(|tok| words.contains(&tok))
}

#[inline]
fn build_upper_stack<'a>(buf: &'a mut [u8; 256], parts: &[&str]) -> &'a str {
    let mut pos = 0usize;
    for &part in parts {
        if part.is_empty() {
            continue;
        }
        if pos > 0 && pos < buf.len() {
            buf[pos] = b' ';
            pos += 1;
        }
        for &b in part.as_bytes() {
            if pos >= buf.len() {
                break;
            }
            buf[pos] = b.to_ascii_uppercase();
            pos += 1;
        }
    }
    while pos > 0 && std::str::from_utf8(&buf[..pos]).is_err() {
        pos -= 1;
    }
    std::str::from_utf8(&buf[..pos]).unwrap_or("")
}

/// Classifies an air `TargetTrack` into one of 9 visual aircraft classes.
pub fn classify_aircraft(tr: &TargetTrack) -> AircraftClass {
    classify_aircraft_fields(
        &tr.callsign,
        tr.airframe_or_vessel_class.as_deref().unwrap_or(""),
        tr.operator_branch.as_deref().unwrap_or(""),
        &tr.info,
        tr.is_military,
        tr.geo.alt_m,
        tr.speed_kts,
    )
}

/// Zero-allocation field-level aircraft classifier (shared by live tracks and DVR snapshots).
pub fn classify_aircraft_fields(
    callsign: &str,
    cls: &str,
    branch: &str,
    info: &str,
    is_military: bool,
    alt_m_opt: Option<f64>,
    speed_kts_opt: Option<f64>,
) -> AircraftClass {
    let mut buf = [0u8; 256];
    let upper = build_upper_stack(&mut buf, &[cls, branch, callsign, info]);

    // 1. Drone / UAV
    if contains_token_or_prefix(
        upper,
        &[
            "AKINCI",
            "AKSUNGUR",
            "KIZILELMA",
            "REAPER",
            "PREDATOR",
            "BAYRAKTAR",
            "WING LOONG",
            "GLOBAL HAWK",
        ],
    ) || contains_word(
        upper,
        &[
            "MQ-9", "MQ-1", "RQ-4", "TB-2", "TB-3", "ANKA", "HERON", "HAROP", "FORTE", "SHAHED",
            "ORLAN",
        ],
    ) || exact_word(
        upper,
        &["MQ9", "MQ1", "RQ4", "TB2", "TB3", "UAV", "UAS", "RPAS", "DRONE"],
    ) {
        return AircraftClass::DroneUav;
    }

    // 2. Helicopter / Tiltrotor
    if contains_token_or_prefix(upper, &["ROTORCRAFT", "HELICOPTER"])
        || contains_word(
            upper,
            &[
                "UH60", "UH-60", "EC45", "EC35", "EC145", "EC135", "H135", "H145", "H160", "H175",
                "H225", "B407", "B412", "B429", "B206", "B505", "AW139", "AW109", "AW169", "AW189",
                "CH47", "CH-47", "CH53", "CH-53", "AH64", "AH-64", "V-22", "MI-8", "MI17", "MI24",
                "MI28", "KA52", "T129", "ATAK", "AS350", "AS332", "NH90", "HELI",
            ],
        )
        || exact_word(
            upper,
            &["H60", "S70", "R44", "R22", "R66", "S76", "S92", "V22", "MI8"],
        )
    {
        return AircraftClass::Helicopter;
    }

    // 3. Tanker / AWACS / Maritime Patrol / SIGINT heavy
    if contains_token_or_prefix(
        upper,
        &[
            "AWACS",
            "TANKER",
            "STRATOTANKER",
            "POSEIDON",
            "WEDGETAIL",
            "EXTENDER",
        ],
    ) || contains_word(
        upper,
        &[
            "KC135", "KC-135", "KC46", "KC-46", "KC10", "KC-10", "KC30", "MRTT", "E-3", "E737",
            "E-7", "E-6", "E-2", "P-8", "RC135", "RC-135", "R135", "SENTRY", "PEGASUS",
        ],
    ) || exact_word(
        upper,
        &[
            "K35R", "K35E", "E3TF", "E3CF", "E3A", "E3", "E7A", "E7", "E6B", "E6", "E2C", "E2D",
            "E2", "E4", "P8A", "P8", "EP3", "U2", "U-2",
        ],
    ) {
        return AircraftClass::TankerAwacs;
    }

    // 4. Fighter / Tactical Trainer / Attack
    if contains_token_or_prefix(
        upper,
        &["TYPHOON", "RAFALE", "GRIPEN", "HURJET", "FIGHTER"],
    ) || contains_word(
        upper,
        &[
            "F-16", "F-15", "F-18", "FA-18", "F/A-18", "F-22", "F-35", "EF2000", "EF2K", "EUFI",
            "RAFA", "SU27", "SU30", "SU34", "SU35", "SU57", "SU-27", "SU-30", "SU-34", "SU-35",
            "MIG", "T-38", "M346", "M-346", "JAS39", "MIRAGE", "M2000", "A-10", "KAAN", "L159",
        ],
    ) || exact_word(
        upper,
        &[
            "F16", "F16C", "F16D", "F15", "F15C", "F15E", "F18", "FA18", "F18E", "F18F", "F22",
            "F35", "F35A", "F35B", "F35C", "F4", "F-4", "F5", "F-5", "T38", "A10", "L39", "SU3",
            "J10", "J16", "J20",
        ],
    ) {
        return AircraftClass::Fighter;
    }

    // 5. Cargo / Military Transport
    if contains_token_or_prefix(upper, &["GLOBEMASTER", "HERCULES", "FREIGHTER"])
        || contains_word(
            upper,
            &[
                "C-17", "C-130", "C130", "C30J", "C295", "CN35", "C27J", "A400", "A40M", "IL76",
                "IL-76", "AN12", "AN22", "AN26", "AN124", "AN225", "C-5", "C-2", "KC390", "C390",
                "Y-20", "ATLAS",
            ],
        )
        || exact_word(
            upper,
            &["C17", "C17A", "C5M", "C5", "C2", "C160", "Y20", "CARGO", "TRANSPORT"],
        )
    {
        return AircraftClass::CargoTransport;
    }

    // 6. Business Jet
    if contains_token_or_prefix(
        upper,
        &[
            "GULFSTREAM",
            "CITATION",
            "LEARJET",
            "CHALLENGER",
            "PHENOM",
            "BIZJET",
        ],
    ) || contains_word(
        upper,
        &[
            "GLF2", "GLF3", "GLF4", "GLF5", "GLF6", "G650", "G550", "G500", "G600", "G700", "G450",
            "G280", "C56X", "C560", "C525", "C510", "C680", "C68A", "C700", "C750", "C25A", "C25B",
            "C25C", "CL60", "CL30", "CL35", "GL7T", "GLEX", "BD70", "F2TH", "F900", "FA7X", "FA8X",
            "FA50", "PC24", "E55P", "E50P", "E545", "E550", "H25B", "HA4T", "BE40", "PRM1", "HDJT",
            "SF50", "FALCON", "LJ35", "LJ45", "LJ60", "LJ75",
        ],
    ) || exact_word(upper, &["GLF", "LJ"])
    {
        return AircraftClass::BusinessJet;
    }

    // 7. Wide-body Airliner
    if contains_token_or_prefix(upper, &["WIDEBODY"])
        || contains_word(
            upper,
            &[
                "B77", "B74", "A35", "A38", "B78", "B76", "A33", "A34", "A30", "MD11", "DC10",
                "777-", "747-", "787-", "767-",
            ],
        )
    {
        return AircraftClass::AirlinerWide;
    }

    // 8. Narrow-body Airliner
    if contains_word(
        upper,
        &[
            "B73", "A32", "A31", "A20N", "A21N", "A19N", "B38M", "B39M", "B75", "B71", "BCS1",
            "BCS3", "A220", "E190", "E195", "E170", "E175", "E290", "E295", "CRJ", "AT72", "AT76",
            "DH8D", "Q400", "MD8", "MD9", "SU95", "C919", "737-", "757-",
        ],
    ) {
        return AircraftClass::AirlinerNarrow;
    }

    // 9. Light Prop / GA
    if contains_token_or_prefix(
        upper,
        &["CESSNA", "PIPER", "CIRRUS", "DIAMOND", "BEECH", "PILATUS"],
    ) || contains_word(
        upper,
        &[
            "C172", "C152", "C150", "C170", "C182", "C206", "C208", "PA28", "PA32", "PA34", "PA44",
            "PA46", "P28A", "P28R", "SR20", "SR22", "DA40", "DA42", "DA20", "DA62", "BE36",
            "BE33", "BE35", "BE58", "BE20", "B350", "PC12", "TBM", "M20P", "M20J", "M20T", "RV6",
            "RV7", "RV8", "RV10",
        ],
    ) || exact_word(upper, &["M20"])
    {
        return AircraftClass::LightProp;
    }

    // Smart kinematic fallback by military flag + altitude + speed
    let alt_m = alt_m_opt.unwrap_or(9_000.0);
    let spd_kts = speed_kts_opt.unwrap_or(380.0);

    if is_military {
        if alt_m <= 1_500.0 && spd_kts <= 135.0 {
            AircraftClass::Helicopter
        } else if spd_kts >= 430.0 {
            AircraftClass::Fighter
        } else if spd_kts <= 190.0 && alt_m >= 3_500.0 {
            AircraftClass::DroneUav
        } else if alt_m >= 9_000.0 && spd_kts >= 360.0 {
            AircraftClass::TankerAwacs
        } else if spd_kts >= 220.0 {
            AircraftClass::CargoTransport
        } else {
            AircraftClass::DroneUav
        }
    } else if spd_kts <= 105.0 && alt_m <= 1_200.0 {
        AircraftClass::Helicopter
    } else if spd_kts <= 190.0 && alt_m <= 4_600.0 {
        AircraftClass::LightProp
    } else if alt_m >= 11_800.0 && spd_kts >= 430.0 {
        AircraftClass::BusinessJet
    } else if alt_m >= 9_800.0 && spd_kts >= 460.0 {
        AircraftClass::AirlinerWide
    } else {
        AircraftClass::AirlinerNarrow
    }
}

/// Classifies a sea `TargetTrack` into one of 5 maritime vessel classes.
pub fn classify_vessel(tr: &TargetTrack) -> VesselClass {
    classify_vessel_fields(
        &tr.callsign,
        tr.airframe_or_vessel_class.as_deref().unwrap_or(""),
        tr.vessel_type.as_deref().unwrap_or(""),
        tr.operator_branch.as_deref().unwrap_or(""),
        &tr.info,
        tr.is_military,
    )
}

/// Zero-allocation field-level vessel classifier (shared by live tracks and DVR snapshots).
pub fn classify_vessel_fields(
    callsign: &str,
    cls: &str,
    vtype: &str,
    branch: &str,
    info: &str,
    is_military: bool,
) -> VesselClass {
    let mut buf = [0u8; 256];
    let upper = build_upper_stack(&mut buf, &[cls, vtype, branch, callsign, info]);

    if is_military
        || contains_token_or_prefix(
            upper,
            &[
                "NAVAL",
                "WARSHIP",
                "FRIGATE",
                "DESTROYER",
                "CORVETTE",
                "CRUISER",
                "CARRIER",
                "SUBMARINE",
                "COAST GUARD",
                "COASTGUARD",
                "SAHIL GUVENLIK",
                "PATROL",
                "MILITARY",
                "LAW ENF",
            ],
        )
        || exact_word(upper, &["TCG", "USS", "HMS", "FGS", "OPV", "LPD", "LHD"])
    {
        return VesselClass::NavalWarship;
    }

    if contains_token_or_prefix(
        upper,
        &[
            "TANKER",
            "VLCC",
            "ULCC",
            "AFRAMAX",
            "SUEZMAX",
            "CRUDE",
            "CHEMICAL",
            "BITUMEN",
            "PRODUCT",
        ],
    ) || exact_word(upper, &["OIL", "LNG", "LPG"])
    {
        return VesselClass::Tanker;
    }

    if contains_token_or_prefix(
        upper,
        &[
            "CARGO",
            "CONTAINER",
            "BULK",
            "BULKER",
            "FREIGHT",
            "FEEDER",
            "REEFER",
            "HEAVY LIFT",
        ],
    ) {
        return VesselClass::CargoContainer;
    }

    if contains_token_or_prefix(
        upper,
        &[
            "PASSENGER",
            "FERRY",
            "RO-RO",
            "RORO",
            "ROPAX",
            "CRUISE",
            "LINER",
            "CATAMARAN",
            "VAPUR",
        ],
    ) {
        return VesselClass::PassengerFerry;
    }

    VesselClass::SmallCraft
}

#[inline]
fn heading_basis(heading_deg: Option<f64>) -> (Vec2, Vec2) {
    let deg = heading_deg.filter(|h| h.is_finite()).unwrap_or(0.0) as f32;
    let rad = deg.to_radians();
    let fwd = Vec2::new(rad.sin(), -rad.cos());
    let right = Vec2::new(-fwd.y, fwd.x);
    (fwd, right)
}

#[inline]
fn model_pt(
    origin: Pos2,
    fwd: Vec2,
    right: Vec2,
    scale: f32,
    foreshorten_y: f32,
    x: f32,
    y: f32,
) -> Pos2 {
    Pos2::new(
        origin.x + (right.x * x + fwd.x * y) * scale,
        origin.y + (right.y * x + fwd.y * y) * scale * foreshorten_y,
    )
}

#[inline]
fn scale_color(c: Color32, factor: f32) -> Color32 {
    let r = ((c.r() as f32) * factor).clamp(0.0, 255.0) as u8;
    let g = ((c.g() as f32) * factor).clamp(0.0, 255.0) as u8;
    let b = ((c.b() as f32) * factor).clamp(0.0, 255.0) as u8;
    Color32::from_rgba_unmultiplied(r, g, b, c.a())
}

#[inline]
fn highlight_color(c: Color32, amount: f32) -> Color32 {
    let t = amount.clamp(0.0, 1.0);
    let r = (c.r() as f32 + (255.0 - c.r() as f32) * t).clamp(0.0, 255.0) as u8;
    let g = (c.g() as f32 + (255.0 - c.g() as f32) * t).clamp(0.0, 255.0) as u8;
    let b = (c.b() as f32 + (255.0 - c.b() as f32) * t).clamp(0.0, 255.0) as u8;
    Color32::from_rgba_unmultiplied(r, g, b, c.a())
}

#[inline]
fn with_alpha(c: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
}

const OUTLINE_DARK: Color32 = Color32::from_rgb(6, 9, 15);

fn draw_convex_fan(painter: &Painter, pts: &[Pos2], fill: Color32) {
    if pts.len() < 3 {
        return;
    }
    let mut mesh = Mesh::default();
    for &p in pts {
        mesh.colored_vertex(p, fill);
    }
    for i in 1..(pts.len() as u32 - 1) {
        mesh.add_triangle(0, i, i + 1);
    }
    painter.add(Shape::mesh(mesh));
}

fn draw_selection_brackets(painter: &Painter, center: Pos2, radius: f32, color: Color32) {
    let halo = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 150);
    painter.circle_stroke(center, radius, Stroke::new(1.1, with_alpha(color, 70)));
    let b = radius * 0.96;
    let leg = radius * 0.36;
    let bstroke = Stroke::new(1.5, halo);
    for (sx, sy) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let corner = Pos2::new(center.x + sx * b, center.y + sy * b);
        painter.line_segment([corner, Pos2::new(corner.x - sx * leg, corner.y)], bstroke);
        painter.line_segment([corner, Pos2::new(corner.x, corner.y - sy * leg)], bstroke);
    }
}

fn map_poly(
    origin: Pos2,
    fwd: Vec2,
    right: Vec2,
    scale: f32,
    foreshorten_y: f32,
    coords: &[(f32, f32)],
) -> Vec<Pos2> {
    coords
        .iter()
        .map(|&(x, y)| model_pt(origin, fwd, right, scale, foreshorten_y, x, y))
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn draw_aircraft_geometry(
    painter: &Painter,
    origin: Pos2,
    scale: f32,
    fwd: Vec2,
    right: Vec2,
    foreshorten_y: f32,
    class: AircraftClass,
    fill: Color32,
    wing_fill: Color32,
    outline_col: Color32,
    outline_w: f32,
    draw_details: bool,
) {
    let stroke_only = outline_w > 0.0;
    let draw_part = |coords: &[(f32, f32)], part_fill: Color32| {
        let pts = map_poly(origin, fwd, right, scale, foreshorten_y, coords);
        if stroke_only {
            painter.add(Shape::closed_line(pts.clone(), Stroke::new(outline_w, outline_col)));
        }
        draw_convex_fan(painter, &pts, part_fill);
    };
    let pt = |x: f32, y: f32| model_pt(origin, fwd, right, scale, foreshorten_y, x, y);

    match class {
        AircraftClass::Fighter => {
            // Cropped delta wings
            draw_part(
                &[(0.10, 0.24), (0.90, -0.34), (0.90, -0.50), (0.14, -0.48)],
                wing_fill,
            );
            draw_part(
                &[(-0.10, 0.24), (-0.90, -0.34), (-0.90, -0.50), (-0.14, -0.48)],
                wing_fill,
            );
            // Twin canted stabilizers
            draw_part(
                &[(0.11, -0.56), (0.46, -0.84), (0.40, -0.96), (0.10, -0.82)],
                wing_fill,
            );
            draw_part(
                &[(-0.11, -0.56), (-0.46, -0.84), (-0.40, -0.96), (-0.10, -0.82)],
                wing_fill,
            );
            // Needle fuselage + LERX strakes
            draw_part(
                &[
                    (0.0, 1.06),
                    (0.11, 0.44),
                    (0.18, 0.16),
                    (0.12, -0.82),
                    (-0.12, -0.82),
                    (-0.18, 0.16),
                    (-0.11, 0.44),
                ],
                fill,
            );
            if draw_details {
                let ab_col = Color32::from_rgb(249, 115, 22);
                let ab_w = (scale * 0.10).clamp(1.0, 2.0);
                painter.line_segment([pt(0.055, -0.82), pt(0.055, -1.04)], Stroke::new(ab_w, ab_col));
                painter.line_segment([pt(-0.055, -0.82), pt(-0.055, -1.04)], Stroke::new(ab_w, ab_col));
                // Canopy ridge
                painter.line_segment(
                    [pt(0.0, 0.78), pt(0.0, 0.36)],
                    Stroke::new((scale * 0.08).clamp(1.0, 1.8), highlight_color(fill, 0.58)),
                );
                // Dorsal spine
                painter.line_segment(
                    [pt(0.0, 0.26), pt(0.0, -0.74)],
                    Stroke::new((scale * 0.07).clamp(0.9, 1.5), highlight_color(fill, 0.42)),
                );
            }
        }
        AircraftClass::TankerAwacs => {
            // Wide swept wings
            draw_part(
                &[(0.12, 0.24), (0.98, -0.22), (0.92, -0.37), (0.12, -0.10)],
                wing_fill,
            );
            draw_part(
                &[(-0.12, 0.24), (-0.98, -0.22), (-0.92, -0.37), (-0.12, -0.10)],
                wing_fill,
            );
            // Swept tailplane
            draw_part(
                &[(0.09, -0.58), (0.44, -0.84), (0.40, -0.94), (0.08, -0.78)],
                wing_fill,
            );
            draw_part(
                &[(-0.09, -0.58), (-0.44, -0.84), (-0.40, -0.94), (-0.08, -0.78)],
                wing_fill,
            );
            // Fuselage
            draw_part(
                &[
                    (0.0, 1.00),
                    (0.13, 0.56),
                    (0.13, -0.60),
                    (0.08, -0.82),
                    (-0.08, -0.82),
                    (-0.13, -0.60),
                    (-0.13, 0.56),
                ],
                fill,
            );
            if draw_details {
                // 4 wing engines
                let pod_col = scale_color(fill, 0.72);
                let pod_w = (scale * 0.11).clamp(1.1, 2.2);
                for ex in [-0.66_f32, -0.40, 0.40, 0.66] {
                    let ey = if ex.abs() > 0.5 { -0.02 } else { 0.10 };
                    painter.line_segment([pt(ex, ey + 0.10), pt(ex, ey - 0.10)], Stroke::new(pod_w, pod_col));
                }
                // Refueling boom tick
                painter.line_segment(
                    [pt(0.0, -0.82), pt(0.0, -1.12)],
                    Stroke::new((scale * 0.08).clamp(1.0, 1.7), highlight_color(fill, 0.45)),
                );
                // Dorsal rotodome radar disc
                let dome_c = pt(0.0, -0.14);
                let dome_r = (scale * 0.25).max(2.2);
                painter.circle_filled(dome_c, dome_r, scale_color(fill, 0.55));
                painter.circle_stroke(dome_c, dome_r, Stroke::new(1.0, OUTLINE_DARK));
                painter.line_segment(
                    [pt(-0.19, -0.14), pt(0.19, -0.14)],
                    Stroke::new((scale * 0.09).clamp(1.0, 1.8), highlight_color(fill, 0.65)),
                );
            }
        }
        AircraftClass::CargoTransport => {
            // High broad-chord swept wings
            draw_part(
                &[(0.18, 0.34), (1.02, -0.12), (0.96, -0.34), (0.18, -0.06)],
                wing_fill,
            );
            draw_part(
                &[(-0.18, 0.34), (-1.02, -0.12), (-0.96, -0.34), (-0.18, -0.06)],
                wing_fill,
            );
            // High T-tail bar across rear
            draw_part(
                &[(0.0, -0.76), (0.48, -0.82), (0.44, -0.96), (-0.44, -0.96), (-0.48, -0.82)],
                wing_fill,
            );
            // Broad cargo fuselage
            draw_part(
                &[
                    (0.0, 0.96),
                    (0.18, 0.62),
                    (0.19, -0.52),
                    (0.11, -0.86),
                    (-0.11, -0.86),
                    (-0.19, -0.52),
                    (-0.18, 0.62),
                ],
                fill,
            );
            if draw_details {
                // 4 prominent underwing engine nacelles
                let pod_col = scale_color(fill, 0.68);
                let pod_w = (scale * 0.14).clamp(1.3, 2.6);
                for (ex, ey) in [(-0.70, 0.10), (-0.42, 0.24), (0.42, 0.24), (0.70, 0.10)] {
                    painter.line_segment([pt(ex, ey + 0.12), pt(ex, ey - 0.10)], Stroke::new(pod_w, pod_col));
                }
                painter.line_segment(
                    [pt(0.0, 0.72), pt(0.0, -0.72)],
                    Stroke::new((scale * 0.09).clamp(1.0, 1.8), highlight_color(fill, 0.45)),
                );
            }
        }
        AircraftClass::Helicopter => {
            // Tail boom + horizontal stab
            draw_part(
                &[(0.04, -0.14), (0.03, -0.88), (-0.03, -0.88), (-0.04, -0.14)],
                wing_fill,
            );
            draw_part(
                &[(0.22, -0.58), (0.22, -0.68), (-0.22, -0.68), (-0.22, -0.58)],
                wing_fill,
            );
            // Teardrop cabin
            draw_part(
                &[
                    (0.0, 0.62),
                    (0.20, 0.38),
                    (0.22, 0.06),
                    (0.14, -0.18),
                    (0.0, -0.26),
                    (-0.14, -0.18),
                    (-0.22, 0.06),
                    (-0.20, 0.38),
                ],
                fill,
            );
            if draw_details {
                let hub = pt(0.0, 0.12);
                let rotor_r = (scale * 0.76).max(4.0);
                // Translucent rotor disc halo
                painter.circle_filled(hub, rotor_r, with_alpha(fill, 26));
                painter.circle_stroke(hub, rotor_r, Stroke::new(0.9, with_alpha(fill, 75)));
                // 4-blade X rotor
                let blade_stroke = Stroke::new((scale * 0.11).clamp(1.1, 2.0), highlight_color(fill, 0.52));
                painter.line_segment([pt(-0.54, 0.66), pt(0.54, -0.42)], blade_stroke);
                painter.line_segment([pt(0.54, 0.66), pt(-0.54, -0.42)], blade_stroke);
                // Tail rotor tick
                painter.line_segment([pt(0.0, -0.82), pt(0.24, -0.82)], Stroke::new(1.2, highlight_color(fill, 0.48)));
                painter.circle_filled(hub, (scale * 0.11).clamp(1.2, 2.4), OUTLINE_DARK);
                painter.circle_filled(hub, (scale * 0.07).clamp(0.9, 1.6), highlight_color(fill, 0.65));
            }
        }
        AircraftClass::DroneUav => {
            // Ultra-high-aspect glider wing
            draw_part(
                &[
                    (0.08, 0.10),
                    (1.14, 0.01),
                    (1.12, -0.10),
                    (0.08, -0.04),
                    (-0.08, -0.04),
                    (-1.12, -0.10),
                    (-1.14, 0.01),
                    (-0.08, 0.10),
                ],
                wing_fill,
            );
            // V-tail
            draw_part(
                &[(0.05, -0.58), (0.34, -0.88), (0.28, -0.95), (0.0, -0.68)],
                wing_fill,
            );
            draw_part(
                &[(-0.05, -0.58), (-0.34, -0.88), (-0.28, -0.95), (0.0, -0.68)],
                wing_fill,
            );
            // Slender fuselage + bulbous sensor nose
            draw_part(
                &[
                    (0.0, 0.84),
                    (0.11, 0.56),
                    (0.07, 0.24),
                    (0.06, -0.70),
                    (-0.06, -0.70),
                    (-0.07, 0.24),
                    (-0.11, 0.56),
                ],
                fill,
            );
            if draw_details {
                painter.line_segment(
                    [pt(0.0, 0.72), pt(0.0, -0.60)],
                    Stroke::new((scale * 0.07).clamp(0.9, 1.4), highlight_color(fill, 0.52)),
                );
            }
        }
        AircraftClass::BusinessJet => {
            // Moderate swept wings
            draw_part(
                &[(0.09, 0.18), (0.84, -0.18), (0.79, -0.32), (0.09, -0.06)],
                wing_fill,
            );
            draw_part(
                &[(-0.09, 0.18), (-0.84, -0.18), (-0.79, -0.32), (-0.09, -0.06)],
                wing_fill,
            );
            // Rear pod engines
            draw_part(&[(0.09, -0.40), (0.21, -0.44), (0.21, -0.66), (0.09, -0.66)], scale_color(fill, 0.78));
            draw_part(&[(-0.09, -0.40), (-0.21, -0.44), (-0.21, -0.66), (-0.09, -0.66)], scale_color(fill, 0.78));
            // Crisp T-tail
            draw_part(
                &[(0.0, -0.76), (0.38, -0.84), (0.34, -0.95), (-0.34, -0.95), (-0.38, -0.84)],
                wing_fill,
            );
            // Sleek needle fuselage
            draw_part(
                &[
                    (0.0, 1.02),
                    (0.10, 0.44),
                    (0.09, -0.76),
                    (0.0, -0.86),
                    (-0.09, -0.76),
                    (-0.10, 0.44),
                ],
                fill,
            );
            if draw_details {
                painter.line_segment(
                    [pt(0.0, 0.80), pt(0.0, -0.74)],
                    Stroke::new((scale * 0.075).clamp(0.9, 1.6), highlight_color(fill, 0.50)),
                );
            }
        }
        AircraftClass::AirlinerWide => {
            // Large swept wings
            draw_part(
                &[(0.15, 0.30), (1.04, -0.22), (0.98, -0.38), (0.15, -0.12)],
                wing_fill,
            );
            draw_part(
                &[(-0.15, 0.30), (-1.04, -0.22), (-0.98, -0.38), (-0.15, -0.12)],
                wing_fill,
            );
            // Wide horizontal tailplane
            draw_part(
                &[(0.10, -0.58), (0.48, -0.84), (0.44, -0.96), (0.08, -0.80)],
                wing_fill,
            );
            draw_part(
                &[(-0.10, -0.58), (-0.48, -0.84), (-0.44, -0.96), (-0.08, -0.80)],
                wing_fill,
            );
            // Thick widebody fuselage
            draw_part(
                &[
                    (0.0, 1.02),
                    (0.16, 0.56),
                    (0.15, -0.66),
                    (0.0, -0.88),
                    (-0.15, -0.66),
                    (-0.16, 0.56),
                ],
                fill,
            );
            if draw_details {
                let pod_col = scale_color(fill, 0.72);
                let pod_w = (scale * 0.13).clamp(1.2, 2.5);
                for ex in [-0.46_f32, 0.46] {
                    painter.line_segment([pt(ex, 0.18), pt(ex, -0.06)], Stroke::new(pod_w, pod_col));
                }
                painter.line_segment(
                    [pt(0.0, 0.80), pt(0.0, -0.76)],
                    Stroke::new((scale * 0.085).clamp(1.0, 1.8), highlight_color(fill, 0.50)),
                );
            }
        }
        AircraftClass::AirlinerNarrow => {
            // Swept commercial wings
            draw_part(
                &[(0.11, 0.24), (0.90, -0.18), (0.85, -0.32), (0.11, -0.08)],
                wing_fill,
            );
            draw_part(
                &[(-0.11, 0.24), (-0.90, -0.18), (-0.85, -0.32), (-0.11, -0.08)],
                wing_fill,
            );
            // Tailplane
            draw_part(
                &[(0.08, -0.58), (0.38, -0.80), (0.34, -0.91), (0.07, -0.78)],
                wing_fill,
            );
            draw_part(
                &[(-0.08, -0.58), (-0.38, -0.80), (-0.34, -0.91), (-0.07, -0.78)],
                wing_fill,
            );
            // Fuselage
            draw_part(
                &[
                    (0.0, 0.98),
                    (0.11, 0.48),
                    (0.10, -0.66),
                    (0.0, -0.84),
                    (-0.10, -0.66),
                    (-0.11, 0.48),
                ],
                fill,
            );
            if draw_details {
                let pod_col = scale_color(fill, 0.72);
                let pod_w = (scale * 0.10).clamp(1.0, 2.0);
                for ex in [-0.36_f32, 0.36] {
                    painter.line_segment([pt(ex, 0.12), pt(ex, -0.06)], Stroke::new(pod_w, pod_col));
                }
                painter.line_segment(
                    [pt(0.0, 0.76), pt(0.0, -0.72)],
                    Stroke::new((scale * 0.075).clamp(0.9, 1.6), highlight_color(fill, 0.48)),
                );
            }
        }
        AircraftClass::LightProp => {
            // Straight unswept high-lift wing
            draw_part(
                &[(0.90, 0.24), (0.90, 0.02), (-0.90, 0.02), (-0.90, 0.24)],
                wing_fill,
            );
            // Straight tailplane
            draw_part(
                &[(0.36, -0.62), (0.34, -0.78), (-0.34, -0.78), (-0.36, -0.62)],
                wing_fill,
            );
            // Compact fuselage
            draw_part(
                &[
                    (0.0, 0.78),
                    (0.11, 0.38),
                    (0.09, -0.20),
                    (0.06, -0.78),
                    (-0.06, -0.78),
                    (-0.09, -0.20),
                    (-0.11, 0.38),
                ],
                fill,
            );
            if draw_details {
                // Propeller nose bar + spinner
                let prop_col = highlight_color(fill, 0.62);
                painter.line_segment(
                    [pt(-0.28, 0.85), pt(0.28, 0.85)],
                    Stroke::new((scale * 0.10).clamp(1.1, 2.0), prop_col),
                );
                painter.circle_filled(pt(0.0, 0.85), (scale * 0.08).clamp(1.0, 1.8), prop_col);
                painter.line_segment(
                    [pt(0.0, 0.62), pt(0.0, -0.68)],
                    Stroke::new((scale * 0.07).clamp(0.9, 1.4), highlight_color(fill, 0.42)),
                );
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_vessel_geometry(
    painter: &Painter,
    origin: Pos2,
    scale: f32,
    fwd: Vec2,
    right: Vec2,
    foreshorten_y: f32,
    class: VesselClass,
    fill: Color32,
    outline_col: Color32,
    outline_w: f32,
    draw_details: bool,
    bridge_offset: Vec2,
) {
    let draw_part = |coords: &[(f32, f32)], part_fill: Color32| {
        let pts = map_poly(origin, fwd, right, scale, foreshorten_y, coords);
        if outline_w > 0.0 {
            painter.add(Shape::closed_line(pts.clone(), Stroke::new(outline_w, outline_col)));
        }
        draw_convex_fan(painter, &pts, part_fill);
    };
    let pt = |x: f32, y: f32| model_pt(origin, fwd, right, scale, foreshorten_y, x, y);
    let deck_hi = highlight_color(fill, 0.36);
    let block_col = highlight_color(fill, 0.48);
    let block_dark = scale_color(fill, 0.58);

    match class {
        VesselClass::NavalWarship => {
            draw_part(
                &[
                    (0.0, 1.08),
                    (0.30, 0.36),
                    (0.32, -0.48),
                    (0.24, -0.94),
                    (-0.24, -0.94),
                    (-0.32, -0.48),
                    (-0.30, 0.36),
                ],
                fill,
            );
            if draw_details {
                // Raised stealth superstructure
                let super_coords = [(0.17, 0.24), (0.17, -0.22), (-0.17, -0.22), (-0.17, 0.24)];
                if bridge_offset != Vec2::ZERO {
                    let base = map_poly(origin, fwd, right, scale, foreshorten_y, &super_coords);
                    draw_convex_fan(painter, &base, block_dark);
                }
                let shifted_origin = origin + bridge_offset;
                let roof = map_poly(shifted_origin, fwd, right, scale, foreshorten_y, &super_coords);
                painter.add(Shape::closed_line(roof.clone(), Stroke::new(0.9, OUTLINE_DARK)));
                draw_convex_fan(painter, &roof, block_col);
                // Foredeck turret + aft helipad marking
                painter.circle_filled(pt(0.0, 0.58), (scale * 0.11).clamp(1.1, 2.2), deck_hi);
                painter.line_segment([pt(-0.14, -0.66), pt(0.14, -0.66)], Stroke::new(1.0, deck_hi));
                painter.line_segment([pt(0.0, -0.54), pt(0.0, -0.78)], Stroke::new(1.0, deck_hi));
            }
        }
        VesselClass::Tanker => {
            draw_part(
                &[
                    (0.0, 1.02),
                    (0.42, 0.66),
                    (0.46, -0.78),
                    (0.36, -0.96),
                    (-0.36, -0.96),
                    (-0.46, -0.78),
                    (-0.42, 0.66),
                ],
                fill,
            );
            if draw_details {
                // Longitudinal pipeline spine + manifolds
                painter.line_segment(
                    [pt(0.0, 0.70), pt(0.0, -0.46)],
                    Stroke::new((scale * 0.08).clamp(0.9, 1.6), deck_hi),
                );
                painter.line_segment([pt(-0.24, 0.16), pt(0.24, 0.16)], Stroke::new(1.0, deck_hi));
                painter.line_segment([pt(-0.24, -0.20), pt(0.24, -0.20)], Stroke::new(1.0, deck_hi));
                // Aft bridge house
                let bridge = [(0.30, -0.58), (0.30, -0.80), (-0.30, -0.80), (-0.30, -0.58)];
                if bridge_offset != Vec2::ZERO {
                    let base = map_poly(origin, fwd, right, scale, foreshorten_y, &bridge);
                    draw_convex_fan(painter, &base, block_dark);
                }
                let roof = map_poly(origin + bridge_offset, fwd, right, scale, foreshorten_y, &bridge);
                painter.add(Shape::closed_line(roof.clone(), Stroke::new(0.9, OUTLINE_DARK)));
                draw_convex_fan(painter, &roof, block_col);
            }
        }
        VesselClass::CargoContainer => {
            draw_part(
                &[
                    (0.0, 1.02),
                    (0.42, 0.54),
                    (0.42, -0.84),
                    (0.34, -0.96),
                    (-0.34, -0.96),
                    (-0.42, -0.84),
                    (-0.42, 0.54),
                ],
                fill,
            );
            if draw_details {
                // 3 container bay blocks
                let bay_col_a = highlight_color(fill, 0.25);
                let bay_col_b = scale_color(fill, 0.78);
                for (idx, (y0, y1)) in [(0.44, 0.18), (0.12, -0.14), (-0.20, -0.46)].iter().enumerate() {
                    let bay = [(0.26, *y0), (0.26, *y1), (-0.26, *y1), (-0.26, *y0)];
                    let pts = map_poly(origin, fwd, right, scale, foreshorten_y, &bay);
                    draw_convex_fan(painter, &pts, if idx % 2 == 0 { bay_col_a } else { bay_col_b });
                    painter.add(Shape::closed_line(pts, Stroke::new(0.7, OUTLINE_DARK)));
                }
                let bridge = [(0.30, -0.60), (0.30, -0.82), (-0.30, -0.82), (-0.30, -0.60)];
                if bridge_offset != Vec2::ZERO {
                    let base = map_poly(origin, fwd, right, scale, foreshorten_y, &bridge);
                    draw_convex_fan(painter, &base, block_dark);
                }
                let roof = map_poly(origin + bridge_offset, fwd, right, scale, foreshorten_y, &bridge);
                painter.add(Shape::closed_line(roof.clone(), Stroke::new(0.9, OUTLINE_DARK)));
                draw_convex_fan(painter, &roof, block_col);
            }
        }
        VesselClass::PassengerFerry => {
            draw_part(
                &[
                    (0.0, 1.00),
                    (0.44, 0.42),
                    (0.44, -0.82),
                    (0.36, -0.94),
                    (-0.36, -0.94),
                    (-0.44, -0.82),
                    (-0.44, 0.42),
                ],
                fill,
            );
            if draw_details {
                let deck = [(0.30, 0.48), (0.28, -0.72), (-0.28, -0.72), (-0.30, 0.48)];
                if bridge_offset != Vec2::ZERO {
                    let base = map_poly(origin, fwd, right, scale, foreshorten_y, &deck);
                    draw_convex_fan(painter, &base, block_dark);
                }
                let roof = map_poly(origin + bridge_offset, fwd, right, scale, foreshorten_y, &deck);
                painter.add(Shape::closed_line(roof.clone(), Stroke::new(0.9, OUTLINE_DARK)));
                draw_convex_fan(painter, &roof, block_col);
            }
        }
        VesselClass::SmallCraft => {
            draw_part(
                &[
                    (0.0, 0.88),
                    (0.38, 0.20),
                    (0.32, -0.72),
                    (-0.32, -0.72),
                    (-0.38, 0.20),
                ],
                fill,
            );
            if draw_details {
                let cabin = [(0.17, 0.20), (0.17, -0.18), (-0.17, -0.18), (-0.17, 0.20)];
                let roof = map_poly(origin + bridge_offset, fwd, right, scale, foreshorten_y, &cabin);
                draw_convex_fan(painter, &roof, block_col);
            }
        }
    }
}

/// Renders a multi-layered shaded 2D silhouette for the given `AircraftClass`.
pub fn draw_aircraft_2d(
    painter: &egui::Painter,
    center: Pos2,
    size: f32,
    heading_deg: Option<f64>,
    class: AircraftClass,
    color: Color32,
    selected: bool,
) {
    let s = size.max(4.5);
    if selected {
        draw_selection_brackets(painter, center, s * 1.45, color);
    }

    let (fwd, right) = heading_basis(heading_deg);
    let outline_w = (s * 0.14).clamp(1.6, 2.5);
    let shadow_off = Vec2::new((s * 0.09).clamp(0.8, 1.8), (s * 0.13).clamp(1.1, 2.4));

    // Soft drop shadow
    draw_aircraft_geometry(
        painter,
        center + shadow_off,
        s,
        fwd,
        right,
        1.0,
        class,
        Color32::from_rgba_unmultiplied(3, 5, 9, 88),
        Color32::from_rgba_unmultiplied(3, 5, 9, 88),
        OUTLINE_DARK,
        0.0,
        false,
    );

    // Crisp #06090F contrast outline + shaded primary hull/wing layers + metallic dorsal highlight
    let fuselage_col = highlight_color(color, 0.12);
    let wing_col = scale_color(color, 0.88);
    draw_aircraft_geometry(
        painter,
        center,
        s,
        fwd,
        right,
        1.0,
        class,
        fuselage_col,
        wing_col,
        OUTLINE_DARK,
        outline_w,
        true,
    );
}

/// Renders a distinct 2D ship silhouette for the given `VesselClass`.
pub fn draw_vessel_2d(
    painter: &egui::Painter,
    center: Pos2,
    size: f32,
    heading_deg: Option<f64>,
    class: VesselClass,
    color: Color32,
    selected: bool,
) {
    let s = size.max(4.0);
    if selected {
        draw_selection_brackets(painter, center, s * 1.45, color);
    }

    let (fwd, right) = heading_basis(heading_deg);
    let outline_w = (s * 0.14).clamp(1.5, 2.4);
    let shadow_off = Vec2::new((s * 0.08).clamp(0.7, 1.6), (s * 0.12).clamp(1.0, 2.1));

    draw_vessel_geometry(
        painter,
        center + shadow_off,
        s,
        fwd,
        right,
        1.0,
        class,
        Color32::from_rgba_unmultiplied(3, 5, 9, 82),
        OUTLINE_DARK,
        0.0,
        false,
        Vec2::ZERO,
    );

    draw_vessel_geometry(
        painter,
        center,
        s,
        fwd,
        right,
        1.0,
        class,
        color,
        OUTLINE_DARK,
        outline_w,
        true,
        Vec2::ZERO,
    );
}

/// Renders a true pseudo-3D extruded aircraft model on the globe with ground shadow,
/// fading vertical altitude stem, dark extruded underside, sun-lit top surface, and dorsal ridge.
#[allow(clippy::too_many_arguments)]
pub fn draw_aircraft_3d(
    painter: &egui::Painter,
    ground_pos: Pos2,
    air_pos: Pos2,
    size: f32,
    heading_deg: Option<f64>,
    cos_c: f32,
    sun_light: f32,
    class: AircraftClass,
    color: Color32,
    selected: bool,
) {
    let s = size.max(4.5);
    let foreshorten = cos_c.clamp(0.42, 1.0);
    let light_gain = (0.72 + 0.38 * sun_light.clamp(0.0, 1.0)).clamp(0.60, 1.15);
    let (fwd, right) = heading_basis(heading_deg);

    // 1. Soft dark ground shadow ellipse at ground_pos (alpha=75)
    let shadow_rx = s * 0.58;
    let shadow_ry = s * 0.36 * foreshorten;
    let steps = 14_usize;
    let shadow_pts: Vec<Pos2> = (0..steps)
        .map(|i| {
            let a = (i as f32 / steps as f32) * TAU;
            let lx = a.cos() * shadow_rx;
            let ly = a.sin() * shadow_ry;
            Pos2::new(
                ground_pos.x + right.x * lx + fwd.x * ly,
                ground_pos.y + (right.y * lx + fwd.y * ly) * foreshorten,
            )
        })
        .collect();
    draw_convex_fan(painter, &shadow_pts, Color32::from_rgba_unmultiplied(4, 7, 12, 75));

    // 2. Delicate dashed/fading vertical altitude stem from ground_pos to air_pos
    let stem_vec = air_pos - ground_pos;
    let stem_len = stem_vec.length();
    if stem_len > 2.5 {
        painter.circle_filled(ground_pos, 1.4, with_alpha(color, 110));
        let segments = ((stem_len / 5.5).round() as usize).clamp(3, 10);
        for i in 0..segments {
            let t0 = (i as f32) / (segments as f32);
            let t1 = ((i as f32) + 0.58) / (segments as f32);
            let p0 = ground_pos + stem_vec * t0;
            let p1 = ground_pos + stem_vec * t1.min(1.0);
            let alpha = (38.0 + 96.0 * t1).clamp(36.0, 140.0) as u8;
            painter.line_segment([p0, p1], Stroke::new(1.0, with_alpha(color, alpha)));
        }
    }

    if selected {
        draw_selection_brackets(painter, air_pos, s * 1.48, color);
    }

    // 3. Extruded 3D dark underside body polygon offset down-left by (-1.5, 2.2)
    let extrude_scale = (s / 13.0).clamp(0.75, 1.35);
    let underside_offset = Vec2::new(-1.5 * extrude_scale, 2.2 * extrude_scale);
    let underside_col = scale_color(color, 0.34);
    let outline_w = (s * 0.14).clamp(1.6, 2.5);
    draw_aircraft_geometry(
        painter,
        air_pos + underside_offset,
        s,
        fwd,
        right,
        foreshorten,
        class,
        underside_col,
        scale_color(underside_col, 0.85),
        OUTLINE_DARK,
        outline_w * 0.85,
        false,
    );

    // 4. Sun-lit top surface + dorsal specular spine
    let lit_fuselage = highlight_color(scale_color(color, light_gain), 0.16);
    let lit_wing = scale_color(color, light_gain * 0.90);
    draw_aircraft_geometry(
        painter,
        air_pos,
        s,
        fwd,
        right,
        foreshorten,
        class,
        lit_fuselage,
        lit_wing,
        OUTLINE_DARK,
        outline_w,
        true,
    );
}

/// Renders a true pseudo-3D extruded maritime vessel with V-shaped sea wake and raised bridge.
#[allow(clippy::too_many_arguments)]
pub fn draw_vessel_3d(
    painter: &Painter,
    pos: Pos2,
    size: f32,
    heading_deg: Option<f64>,
    cos_c: f32,
    sun_light: f32,
    class: VesselClass,
    color: Color32,
    selected: bool,
) {
    let s = size.max(4.0);
    let foreshorten = cos_c.clamp(0.42, 1.0);
    let light_gain = (0.72 + 0.38 * sun_light.clamp(0.0, 1.0)).clamp(0.60, 1.15);
    let (fwd, right) = heading_basis(heading_deg);

    // V-shaped sea wake trailing behind stern
    let stern = model_pt(pos, fwd, right, s, foreshorten, 0.0, -0.92);
    let wake_l = model_pt(pos, fwd, right, s, foreshorten, -0.62, -1.95);
    let wake_r = model_pt(pos, fwd, right, s, foreshorten, 0.62, -1.95);
    let wake_col = Color32::from_rgba_unmultiplied(165, 225, 250, 82);
    painter.line_segment([stern, wake_l], Stroke::new(1.1, wake_col));
    painter.line_segment([stern, wake_r], Stroke::new(1.1, wake_col));

    if selected {
        draw_selection_brackets(painter, pos, s * 1.48, color);
    }

    // Extruded dark hull underside
    let extrude_scale = (s / 13.0).clamp(0.75, 1.35);
    let hull_off = Vec2::new(-1.3 * extrude_scale, 1.9 * extrude_scale);
    let outline_w = (s * 0.14).clamp(1.5, 2.4);
    draw_vessel_geometry(
        painter,
        pos + hull_off,
        s,
        fwd,
        right,
        foreshorten,
        class,
        scale_color(color, 0.32),
        OUTLINE_DARK,
        outline_w * 0.85,
        false,
        Vec2::ZERO,
    );

    // Lit deck + raised 3D bridge block
    let bridge_lift = Vec2::new(0.8 * extrude_scale, -1.6 * extrude_scale);
    draw_vessel_geometry(
        painter,
        pos,
        s,
        fwd,
        right,
        foreshorten,
        class,
        scale_color(color, light_gain),
        OUTLINE_DARK,
        outline_w,
        true,
        bridge_lift,
    );
}

/// Renders a 3D orbital spacecraft with nadir ground-track cone, shaded hexagonal bus,
/// and dual gridded cyan solar arrays.
pub fn draw_satellite_3d(
    painter: &egui::Painter,
    nadir_pos: Pos2,
    sat_pos: Pos2,
    size: f32,
    orbit_angle_rad: f32,
    color: Color32,
    selected: bool,
) {
    let s = size.max(5.0);

    // 1. Faint nadir ground-track cone + surface footprint
    let foot_r = (s * 0.85).clamp(4.0, 14.0);
    let steps = 16_usize;
    let foot_pts: Vec<Pos2> = (0..steps)
        .map(|i| {
            let a = (i as f32 / steps as f32) * TAU;
            Pos2::new(
                nadir_pos.x + a.cos() * foot_r,
                nadir_pos.y + a.sin() * foot_r * 0.58,
            )
        })
        .collect();
    draw_convex_fan(painter, &foot_pts, with_alpha(color, 26));
    painter.add(Shape::closed_line(foot_pts, Stroke::new(0.9, with_alpha(color, 80))));

    let cone_col = with_alpha(color, 52);
    painter.line_segment(
        [sat_pos, Pos2::new(nadir_pos.x - foot_r, nadir_pos.y)],
        Stroke::new(0.9, cone_col),
    );
    painter.line_segment(
        [sat_pos, Pos2::new(nadir_pos.x + foot_r, nadir_pos.y)],
        Stroke::new(0.9, cone_col),
    );
    painter.line_segment([sat_pos, nadir_pos], Stroke::new(1.0, with_alpha(color, 90)));

    if selected {
        draw_selection_brackets(painter, sat_pos, s * 1.55, color);
    }

    // 2. Dual gridded cyan solar arrays perpendicular to orbit vector
    let dir = Vec2::new(orbit_angle_rad.cos(), orbit_angle_rad.sin());
    let wing_ax = Vec2::new(-dir.y, dir.x);
    let panel_fill = Color32::from_rgb(14, 165, 233);
    let panel_dark = Color32::from_rgb(7, 89, 133);
    let grid_col = Color32::from_rgba_unmultiplied(186, 230, 253, 150);

    for sign in [-1.0_f32, 1.0_f32] {
        let inner = s * 0.34 * sign;
        let outer = s * 1.18 * sign;
        let half_w = s * 0.25;

        let p0 = sat_pos + wing_ax * inner + dir * half_w;
        let p1 = sat_pos + wing_ax * outer + dir * half_w;
        let p2 = sat_pos + wing_ax * outer - dir * half_w;
        let p3 = sat_pos + wing_ax * inner - dir * half_w;

        // Strut
        painter.line_segment(
            [sat_pos, sat_pos + wing_ax * (inner * 1.05)],
            Stroke::new(1.5, OUTLINE_DARK),
        );
        // Extruded dark panel edge
        let off = Vec2::new(-0.8, 1.4);
        draw_convex_fan(painter, &[p0 + off, p1 + off, p2 + off, p3 + off], panel_dark);
        // Lit solar array face
        let quad = vec![p0, p1, p2, p3];
        draw_convex_fan(painter, &quad, panel_fill);
        painter.add(Shape::closed_line(quad, Stroke::new(1.1, OUTLINE_DARK)));

        // Solar cell grid lines
        let mid_top = sat_pos + wing_ax * ((inner + outer) * 0.5) + dir * half_w;
        let mid_bot = sat_pos + wing_ax * ((inner + outer) * 0.5) - dir * half_w;
        painter.line_segment([mid_top, mid_bot], Stroke::new(0.8, grid_col));
        let mid_in = sat_pos + wing_ax * inner;
        let mid_out = sat_pos + wing_ax * outer;
        painter.line_segment([mid_in, mid_out], Stroke::new(0.8, grid_col));
    }

    // 3. 3D shaded hexagonal spacecraft bus
    let bus_r = (s * 0.34).max(2.6);
    let hex_pts = |c: Pos2| -> Vec<Pos2> {
        (0..6)
            .map(|i| {
                let a = (i as f32 / 6.0) * TAU + 0.35;
                Pos2::new(c.x + a.cos() * bus_r, c.y + a.sin() * bus_r * 0.78)
            })
            .collect()
    };
    let bus_base = hex_pts(sat_pos + Vec2::new(-0.8, 2.0));
    painter.add(Shape::closed_line(bus_base.clone(), Stroke::new(1.3, OUTLINE_DARK)));
    draw_convex_fan(painter, &bus_base, scale_color(color, 0.38));

    let bus_top = hex_pts(sat_pos);
    painter.add(Shape::closed_line(bus_top.clone(), Stroke::new(1.2, OUTLINE_DARK)));
    draw_convex_fan(painter, &bus_top, highlight_color(color, 0.25));
    painter.circle_filled(sat_pos, (bus_r * 0.34).max(1.2), Color32::from_rgb(245, 158, 11));
}

#[cfg(test)]
mod tests {
    use super::*;
    use argus_core::types::{Domain, GeoPoint};
    use chrono::Utc;

    fn make_track(
        domain: Domain,
        callsign: &str,
        cls: Option<&str>,
        info: &str,
        is_military: bool,
        alt_m: Option<f64>,
        speed_kts: Option<f64>,
    ) -> TargetTrack {
        TargetTrack {
            id: format!("id-{}", callsign),
            callsign: callsign.to_string(),
            domain,
            geo: GeoPoint::new(39.0, 32.0, alt_m),
            alt_geom: None,
            speed_kts,
            heading_deg: Some(45.0),
            vertical_rate_fpm: None,
            squawk: None,
            is_military,
            operator_country: None,
            operator_branch: None,
            airframe_or_vessel_class: cls.map(str::to_string),
            origin: None,
            destination: None,
            vessel_type: None,
            info: info.to_string(),
            last_seen: Utc::now(),
        }
    }

    #[test]
    fn test_aircraft_class_bitmasks_unique() {
        let mut combined = 0u16;
        for cls in AircraftClass::all() {
            let b = cls.bit();
            assert_eq!(b.count_ones(), 1);
            assert_eq!(combined & b, 0, "duplicate bitmask for {:?}", cls);
            combined |= b;
            assert!(!cls.label_tr().is_empty());
            assert!(!cls.label_en().is_empty());
        }
        assert_eq!(combined, (1u16 << 9) - 1);
    }

    #[test]
    fn test_vessel_class_bitmasks_unique() {
        let mut combined = 0u8;
        for cls in VesselClass::all() {
            let b = cls.bit();
            assert_eq!(b.count_ones(), 1);
            assert_eq!(combined & b, 0, "duplicate bitmask for {:?}", cls);
            combined |= b;
            assert!(!cls.label_tr().is_empty());
            assert!(!cls.label_en().is_empty());
        }
        assert_eq!(combined, (1u8 << 5) - 1);
    }

    #[test]
    fn test_classify_all_nine_aircraft_classes() {
        let wide = make_track(Domain::Air, "THY11", Some("B77W"), "Boeing 777-300ER", false, Some(10500.0), Some(490.0));
        assert_eq!(classify_aircraft(&wide), AircraftClass::AirlinerWide);

        let narrow = make_track(Domain::Air, "THY204", Some("A20N"), "Airbus A320neo", false, Some(9800.0), Some(440.0));
        assert_eq!(classify_aircraft(&narrow), AircraftClass::AirlinerNarrow);

        let biz = make_track(Domain::Air, "N650GS", Some("G650"), "Gulfstream G650", false, Some(13200.0), Some(485.0));
        assert_eq!(classify_aircraft(&biz), AircraftClass::BusinessJet);

        let fighter = make_track(Domain::Air, "VIPER11", Some("F16"), "USAF F-16C", true, Some(7500.0), Some(560.0));
        assert_eq!(classify_aircraft(&fighter), AircraftClass::Fighter);

        let tanker = make_track(Domain::Air, "NATO01", Some("E3TF"), "Boeing E-3A Sentry", true, Some(9200.0), Some(410.0));
        assert_eq!(classify_aircraft(&tanker), AircraftClass::TankerAwacs);

        let cargo = make_track(Domain::Air, "RCH442", Some("C17"), "C-17 Globemaster III", true, Some(9500.0), Some(430.0));
        assert_eq!(classify_aircraft(&cargo), AircraftClass::CargoTransport);

        let heli = make_track(Domain::Air, "DUSTOFF", Some("H60"), "Sikorsky UH-60", true, Some(450.0), Some(110.0));
        assert_eq!(classify_aircraft(&heli), AircraftClass::Helicopter);

        let low_slow_heli = make_track(Domain::Air, "MEDEVAC", None, "Emergency medical", false, Some(300.0), Some(75.0));
        assert_eq!(classify_aircraft(&low_slow_heli), AircraftClass::Helicopter);

        let uav = make_track(Domain::Air, "FORTE10", Some("RQ4"), "Global Hawk UAV", true, Some(16500.0), Some(310.0));
        assert_eq!(classify_aircraft(&uav), AircraftClass::DroneUav);

        let prop = make_track(Domain::Air, "TC-FLY", Some("C172"), "Cessna 172 Skyhawk", false, Some(1400.0), Some(115.0));
        assert_eq!(classify_aircraft(&prop), AircraftClass::LightProp);

        // Regression: short military codes like Y20/F16 must not substring-match callsigns like THY204 or AF160
        let thy_narrow = make_track(Domain::Air, "THY204", None, "Turkish Airlines", false, Some(10200.0), Some(440.0));
        assert_eq!(classify_aircraft(&thy_narrow), AircraftClass::AirlinerNarrow);
        let af_airliner = make_track(Domain::Air, "AF160", Some("B772"), "Air France", false, Some(10800.0), Some(485.0));
        assert_eq!(classify_aircraft(&af_airliner), AircraftClass::AirlinerWide);
    }

    #[test]
    fn test_classify_all_five_vessel_classes() {
        let naval = make_track(Domain::Sea, "TCG-ANADOLU", Some("LHD"), "Turkish Navy Warship", true, None, Some(18.0));
        assert_eq!(classify_vessel(&naval), VesselClass::NavalWarship);

        let tanker = make_track(Domain::Sea, "AEGEAN STAR", Some("Crude Oil Tanker"), "VLCC", false, None, Some(12.0));
        assert_eq!(classify_vessel(&tanker), VesselClass::Tanker);

        let cargo = make_track(Domain::Sea, "MSC DIANA", Some("Container Ship"), "Cargo", false, None, Some(16.0));
        assert_eq!(classify_vessel(&cargo), VesselClass::CargoContainer);

        let ferry = make_track(Domain::Sea, "IDO MARMARA", Some("Passenger Ferry"), "Ro-Ro", false, None, Some(22.0));
        assert_eq!(classify_vessel(&ferry), VesselClass::PassengerFerry);

        let small = make_track(Domain::Sea, "KAPTAN-2", Some("Fishing Trawler"), "Small vessel", false, None, Some(6.5));
        assert_eq!(classify_vessel(&small), VesselClass::SmallCraft);
    }
}
