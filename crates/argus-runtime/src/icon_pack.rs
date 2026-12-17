//! Merkezi TUI Harita Simge Paketi Cozumleyicisi
//!
//! 4 mod destekler (`P` tusu / ust cubuk `[Simge:...]` dugmesi):
//! 1. `Classic`       — Saf ASCII (`+ ^ * @ # % &`)
//! 2. `NerdFont`      — Hazir JetBrainsMono Nerd Font ikonlari (0 ek kurulum)
//! 3. `ArgusTactical` — Kendi ozel 8-yonlu vektor fontumuz (`ArgusTactical.ttf`, U+F2000..U+F204E)
//! 4. `Custom`        — Kullanicinin duzenleyebilecegi `~/.config/argus-osint/icons.toml`

use argus_core::types::{MapIconPack, TargetTrack};
use parking_lot::RwLock;
use ratatui::style::Color;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::fs;
use std::path::PathBuf;
use std::sync::OnceLock;

use argus_core::theme::{
    FG_PRIMARY, TELETEXT_CYAN, TELETEXT_GREEN, TELETEXT_RED, TELETEXT_YELLOW,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AirClass {
    Fighter,
    IsrUav,
    TankerCargo,
    Helicopter,
    WideBody,
    NarrowBody,
    LightBiz,
    MilGeneric,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeaClass {
    Warship,
    Merchant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapIconKind {
    Satellite,
    MilBaseAir,
    MilBaseNaval,
    MilBaseMissile,
    RocketPad,
    SdrNode,
    Balloon,
    AprsTrack,
    OgnGlider,
    Earthquake,
    Fire,
    Conflict,
    Radiation,
    MaritimeWarn,
    NaturalHazard,
    Metar,
    DarkShip,
}

/// 8-yonlu ArgusTactical.ttf kod noktalari (0=K, 1=KD, 2=D, 3=GD, 4=G, 5=GB, 6=B, 7=KB)
const TAC_FIGHTER: [&str; 8] = [
    "\u{F2000}", "\u{F2001}", "\u{F2002}", "\u{F2003}",
    "\u{F2004}", "\u{F2005}", "\u{F2006}", "\u{F2007}",
];
const TAC_ISR: [&str; 8] = [
    "\u{F2008}", "\u{F2009}", "\u{F200A}", "\u{F200B}",
    "\u{F200C}", "\u{F200D}", "\u{F200E}", "\u{F200F}",
];
const TAC_TANKER: [&str; 8] = [
    "\u{F2010}", "\u{F2011}", "\u{F2012}", "\u{F2013}",
    "\u{F2014}", "\u{F2015}", "\u{F2016}", "\u{F2017}",
];
const TAC_WIDE: [&str; 8] = [
    "\u{F2018}", "\u{F2019}", "\u{F201A}", "\u{F201B}",
    "\u{F201C}", "\u{F201D}", "\u{F201E}", "\u{F201F}",
];
const TAC_NARROW: [&str; 8] = [
    "\u{F2020}", "\u{F2021}", "\u{F2022}", "\u{F2023}",
    "\u{F2024}", "\u{F2025}", "\u{F2026}", "\u{F2027}",
];
const TAC_LIGHT: [&str; 8] = [
    "\u{F2028}", "\u{F2029}", "\u{F202A}", "\u{F202B}",
    "\u{F202C}", "\u{F202D}", "\u{F202E}", "\u{F202F}",
];
const TAC_WARSHIP: [&str; 8] = [
    "\u{F2030}", "\u{F2031}", "\u{F2032}", "\u{F2033}",
    "\u{F2034}", "\u{F2035}", "\u{F2036}", "\u{F2037}",
];
const TAC_MERCHANT: [&str; 8] = [
    "\u{F2038}", "\u{F2039}", "\u{F203A}", "\u{F203B}",
    "\u{F203C}", "\u{F203D}", "\u{F203E}", "\u{F203F}",
];

/// `~/.config/argus-osint/icons.toml` kullanici simge paketi yapisi
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CustomIconConfig {
    #[serde(default)]
    pub air: CustomAirIcons,
    #[serde(default)]
    pub sea: CustomSeaIcons,
    #[serde(default)]
    pub layers: CustomLayerIcons,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CustomAirIcons {
    pub fighter: Option<String>,
    pub isr_uav: Option<String>,
    pub tanker_cargo: Option<String>,
    pub helicopter: Option<String>,
    pub wide_body: Option<String>,
    pub narrow_body: Option<String>,
    pub light_biz: Option<String>,
    pub mil_generic: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CustomSeaIcons {
    pub warship: Option<String>,
    pub merchant: Option<String>,
    pub dark_ship: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CustomLayerIcons {
    pub satellite: Option<String>,
    pub mil_base_air: Option<String>,
    pub mil_base_naval: Option<String>,
    pub mil_base_missile: Option<String>,
    pub rocket_pad: Option<String>,
    pub sdr_node: Option<String>,
    pub balloon: Option<String>,
    pub aprs_track: Option<String>,
    pub ogn_glider: Option<String>,
    pub earthquake: Option<String>,
    pub fire: Option<String>,
    pub conflict: Option<String>,
    pub radiation: Option<String>,
    pub maritime_warn: Option<String>,
    pub natural_hazard: Option<String>,
    pub metar: Option<String>,
}

static CUSTOM_CACHE: OnceLock<RwLock<CustomIconConfig>> = OnceLock::new();

pub fn custom_icons_path() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        if !xdg.trim().is_empty() {
            return PathBuf::from(xdg).join("argus-osint").join("icons.toml");
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home)
            .join(".config")
            .join("argus-osint")
            .join("icons.toml");
    }
    PathBuf::from("icons.toml")
}

pub fn tactical_font_installed() -> bool {
    if let Ok(home) = std::env::var("HOME") {
        let user_font = PathBuf::from(home)
            .join(".local/share/fonts/ArgusTactical.ttf");
        if user_font.exists() {
            return true;
        }
    }
    PathBuf::from("/usr/local/share/fonts/ArgusTactical.ttf").exists()
        || PathBuf::from("/usr/share/fonts/TTF/ArgusTactical.ttf").exists()
}

fn default_custom_template() -> &'static str {
    r#"# Project Sentinel — Kullanici Ozel Harita Simge Paketi
# Herhangi bir alani bos birakirsaniz veya yorum satiri yaparsaniz
# otomatik olarak hazir Nerd Font / ArgusTactical varsayilanina doner.
# Degisiklik yaptiktan sonra uygulama icinde P tusuyla OZEL moda gecmeniz yeterlidir.

[air]
fighter      = "\uF0FB"       # fa-jet_fighter (veya "\U000F2000" 8-yonlu taktik)
isr_uav      = "\U000F01E2"   # md-drone
tanker_cargo = "\U000F05D4"   # md-airplane_takeoff
helicopter   = "\uEDFD"       # fa-helicopter
wide_body    = "\U000F001D"   # md-airplane
narrow_body  = "\uF072"       # fa-plane
light_biz    = "\U000F18F0"   # md-navigation_variant
mil_generic  = "\uF0FB"

[sea]
warship      = "\uF21A"       # fa-ship
merchant     = "\U000F0213"   # md-ferry
dark_ship    = "\U000F1AEF"   # md-sail_boat_sink (veya "\U000F204D" ArgusTactical)

[layers]
satellite        = "\U000F0471"  # md-satellite_variant
mil_base_air     = "\U000F113B"  # md-shield_star
mil_base_naval   = "\uF13D"      # fa-anchor
mil_base_missile = "\U000F14DE"  # md-rocket_launch
rocket_pad       = "\U000F14DE"  # md-rocket_launch
sdr_node         = "\U000F043B"  # md-radio_tower
balloon          = "\U000F001C"  # md-airballoon
aprs_track       = "\U000F0437"  # md-radar
ogn_glider       = "\U000F0437"  # md-radar
earthquake       = "\U000F0430"  # md-pulse
fire             = "\U000F0238"  # md-fire
conflict         = "\U000F0691"  # md-bomb
radiation        = "\U000F043C"  # md-radioactive
maritime_warn    = "\U000F0026"  # md-alert
natural_hazard   = "\U000F0029"  # md-alert_octagon
metar            = "\U000F15FA"  # md-windsock
"#
}

/// Dosya yoksa ornek sablonu olusturur ve bellek onbellegini diskten yeniler.
pub fn ensure_and_reload_custom_icons() -> (PathBuf, bool) {
    let path = custom_icons_path();
    let mut created = false;
    if !path.exists() {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if fs::write(&path, default_custom_template()).is_ok() {
            created = true;
        }
    }
    let parsed = fs::read_to_string(&path)
        .ok()
        .and_then(|raw| toml::from_str::<CustomIconConfig>(&raw).ok())
        .unwrap_or_default();
    let lock = CUSTOM_CACHE.get_or_init(|| RwLock::new(CustomIconConfig::default()));
    *lock.write() = parsed;
    (path, created)
}

fn custom_cache() -> &'static RwLock<CustomIconConfig> {
    CUSTOM_CACHE.get_or_init(|| {
        let path = custom_icons_path();
        let parsed = fs::read_to_string(&path)
            .ok()
            .and_then(|raw| toml::from_str::<CustomIconConfig>(&raw).ok())
            .unwrap_or_default();
        RwLock::new(parsed)
    })
}

/// 0..360 derece pusula yonunu 8 sekizgene (0=K, 1=KD, 2=D, 3=GD, 4=G, 5=GB, 6=B, 7=KB) cevirir.
pub fn heading_to_octant(heading_deg: Option<f64>) -> usize {
    let h = heading_deg
        .filter(|v| v.is_finite())
        .unwrap_or(0.0)
        .rem_euclid(360.0);
    (((h + 22.5) / 45.0).floor() as usize) % 8
}

fn contains_any(haystack: &str, needles: &[&str]) -> bool {
    needles.iter().any(|n| haystack.contains(n))
}

fn contains_exact(haystack: &str, patterns: &[&str]) -> bool {
    let bytes = haystack.as_bytes();
    patterns.iter().any(|pat| {
        let mut start = 0;
        while let Some(pos) = haystack[start..].find(pat) {
            let abs = start + pos;
            let left_ok = abs == 0 || !bytes[abs - 1].is_ascii_alphanumeric();
            let right_idx = abs + pat.len();
            let right_ok = right_idx >= bytes.len() || !bytes[right_idx].is_ascii_digit();
            if left_ok && right_ok {
                return true;
            }
            start = haystack[abs..]
                .chars()
                .next()
                .map_or(bytes.len(), |c| abs + c.len_utf8());
        }
        false
    })
}

pub fn classify_air_class(track: &TargetTrack) -> AirClass {
    let cls = track
        .airframe_or_vessel_class
        .as_deref()
        .unwrap_or("")
        .to_uppercase();
    let branch = track
        .operator_branch
        .as_deref()
        .unwrap_or("")
        .to_uppercase();
    let info = track.info.to_uppercase();
    let combined = format!("{} {} {}", cls, branch, info);

    if contains_exact(
        &combined,
        &[
            "RQ4", "RQ-4", "MQ9", "MQ-9", "MQ1", "E3", "E-3", "E4", "E-4", "E6", "E8",
            "RC135", "RC-135", "P8", "P-8", "U2", "B52", "B-52", "B1B",
        ],
    ) || contains_any(
        &combined,
        &[
            "RIVET", "AWACS", "GLOBAL HAWK", "REAPER", "BAYRAKTAR", "ANKA", "AKINCI",
        ],
    ) {
        return AirClass::IsrUav;
    }

    if contains_any(
        &combined,
        &[
            "H60", "UH60", "S70", "S76", "S92", "EC35", "EC45", "EC55", "EC75",
            "H135", "H145", "H160", "H175", "H225", "AS3", "AS5", "AW1", "A109",
            "A139", "A169", "A189", "BELL", "B06", "B407", "B412", "B429", "R22",
            "R44", "R66", "CH47", "AH64", "NH90", "LYNX", "EH10", "MI8", "MI17",
            "T129", "V22", "HELI", "BLACKHAWK", "BLACK HAWK", "SEAHAWK",
        ],
    ) {
        return AirClass::Helicopter;
    }

    if contains_exact(
        &combined,
        &[
            "KC135", "KC-135", "KC46", "KC-46", "KC10", "KC30", "C17", "C-17", "C5",
            "C-5", "C130", "C-130", "C30J", "A400", "IL76", "AN12", "AN26", "C295",
            "CN35", "C27J",
        ],
    ) || contains_any(&combined, &["MRTT", "TANKER"])
    {
        return AirClass::TankerCargo;
    }

    if contains_exact(
        &combined,
        &[
            "F16", "F-16", "F15", "F-15", "F18", "F-18", "F22", "F35", "F-35",
            "EF20", "EUFI", "SU27", "SU30", "SU35", "T38", "T-38", "M346", "L39",
            "TEX2", "FA-50", "T45",
        ],
    ) || contains_any(&combined, &["RAFAL", "MIG", "GRIP", "HAWK"])
    {
        return AirClass::Fighter;
    }

    if contains_any(
        &combined,
        &[
            "B74", "A38", "B77", "B78", "A35", "A33", "A34", "B76", "MD11", "DC10",
        ],
    ) {
        return AirClass::WideBody;
    }

    if contains_any(
        &combined,
        &[
            "ATR", "AT4", "AT7", "DH8", "PC12", "PC21", "PC24", "BE2", "BE3", "BE9",
            "B350", "C15", "C172", "C182", "C206", "C208", "C25", "C510", "C525",
            "C56", "C68", "C75", "SR20", "SR22", "PA28", "PA34", "PA46", "DA40",
            "DA42", "DA62", "GLF", "G280", "G550", "G650", "CL30", "CL35", "CL60",
            "LJ", "FA50", "FA7X", "FA8X", "E50P", "E55P", "HDJT", "SF50",
        ],
    ) {
        return AirClass::LightBiz;
    }

    if track.is_military {
        return AirClass::MilGeneric;
    }

    AirClass::NarrowBody
}

pub fn air_class_color(class: AirClass) -> Color {
    match class {
        AirClass::Fighter => TELETEXT_RED,
        AirClass::IsrUav => TELETEXT_YELLOW,
        AirClass::TankerCargo | AirClass::MilGeneric => Color::Rgb(210, 132, 82),
        AirClass::Helicopter => TELETEXT_GREEN,
        AirClass::WideBody | AirClass::NarrowBody => TELETEXT_CYAN,
        AirClass::LightBiz => FG_PRIMARY,
    }
}

pub fn classify_sea_class(track: &TargetTrack) -> SeaClass {
    let is_warship = track.is_military
        || track.callsign.starts_with("TCG")
        || track.callsign.starts_with("USS")
        || track.callsign.starts_with("HMS")
        || track
            .vessel_type
            .as_deref()
            .map(|v| {
                let u = v.to_uppercase();
                u.contains("MILITARY") || u.contains("WARSHIP") || u.contains("NAVAL")
            })
            .unwrap_or(false);
    if is_warship {
        SeaClass::Warship
    } else {
        SeaClass::Merchant
    }
}

fn nerd_air_glyph(class: AirClass) -> &'static str {
    match class {
        AirClass::Fighter | AirClass::MilGeneric => "\u{F0FB}",    // fa-jet_fighter
        AirClass::IsrUav => "\u{F01E2}",                           // md-drone
        AirClass::TankerCargo => "\u{F05D4}",                      // md-airplane_takeoff
        AirClass::Helicopter => "\u{EDFD}",                        // fa-helicopter
        AirClass::WideBody => "\u{F001D}",                         // md-airplane
        AirClass::NarrowBody => "\u{F072}",                        // fa-plane
        AirClass::LightBiz => "\u{F18F0}",                         // md-navigation_variant
    }
}

fn tactical_air_glyph(class: AirClass, heading_deg: Option<f64>) -> &'static str {
    let oct = heading_to_octant(heading_deg);
    match class {
        AirClass::Fighter | AirClass::MilGeneric => TAC_FIGHTER[oct],
        AirClass::IsrUav => TAC_ISR[oct],
        AirClass::TankerCargo => TAC_TANKER[oct],
        AirClass::Helicopter => "\u{F2040}",
        AirClass::WideBody => TAC_WIDE[oct],
        AirClass::NarrowBody => TAC_NARROW[oct],
        AirClass::LightBiz => TAC_LIGHT[oct],
    }
}

pub fn resolve_air_icon(pack: MapIconPack, track: &TargetTrack) -> (Cow<'static, str>, Color) {
    let class = classify_air_class(track);
    let col = air_class_color(class);
    let glyph = resolve_air_glyph(pack, class, track.heading_deg);
    (glyph, col)
}

pub fn resolve_air_glyph(
    pack: MapIconPack,
    class: AirClass,
    heading_deg: Option<f64>,
) -> Cow<'static, str> {
    match pack {
        MapIconPack::Classic => Cow::Borrowed("+"),
        MapIconPack::NerdFont => Cow::Borrowed(nerd_air_glyph(class)),
        MapIconPack::ArgusTactical => Cow::Borrowed(tactical_air_glyph(class, heading_deg)),
        MapIconPack::Custom => {
            let guard = custom_cache().read();
            let pick = match class {
                AirClass::Fighter => guard.air.fighter.as_deref(),
                AirClass::IsrUav => guard.air.isr_uav.as_deref(),
                AirClass::TankerCargo => guard.air.tanker_cargo.as_deref(),
                AirClass::Helicopter => guard.air.helicopter.as_deref(),
                AirClass::WideBody => guard.air.wide_body.as_deref(),
                AirClass::NarrowBody => guard.air.narrow_body.as_deref(),
                AirClass::LightBiz => guard.air.light_biz.as_deref(),
                AirClass::MilGeneric => guard.air.mil_generic.as_deref(),
            };
            if let Some(s) = pick.map(str::trim).filter(|s| !s.is_empty()) {
                Cow::Owned(s.to_string())
            } else {
                Cow::Borrowed(nerd_air_glyph(class))
            }
        }
    }
}

pub fn resolve_sea_glyph(
    pack: MapIconPack,
    class: SeaClass,
    heading_deg: Option<f64>,
) -> Cow<'static, str> {
    match pack {
        MapIconPack::Classic => Cow::Borrowed("^"),
        MapIconPack::NerdFont => Cow::Borrowed(match class {
            SeaClass::Warship => "\u{F21A}",   // fa-ship
            SeaClass::Merchant => "\u{F0213}", // md-ferry
        }),
        MapIconPack::ArgusTactical => {
            let oct = heading_to_octant(heading_deg);
            Cow::Borrowed(match class {
                SeaClass::Warship => TAC_WARSHIP[oct],
                SeaClass::Merchant => TAC_MERCHANT[oct],
            })
        }
        MapIconPack::Custom => {
            let guard = custom_cache().read();
            let pick = match class {
                SeaClass::Warship => guard.sea.warship.as_deref(),
                SeaClass::Merchant => guard.sea.merchant.as_deref(),
            };
            if let Some(s) = pick.map(str::trim).filter(|s| !s.is_empty()) {
                Cow::Owned(s.to_string())
            } else {
                resolve_sea_glyph(MapIconPack::NerdFont, class, heading_deg)
            }
        }
    }
}

pub fn resolve_layer_glyph(pack: MapIconPack, kind: MapIconKind) -> Cow<'static, str> {
    let classic = || match kind {
        MapIconKind::Satellite => "*",
        MapIconKind::MilBaseAir | MapIconKind::MilBaseNaval | MapIconKind::MilBaseMissile => "◇",
        MapIconKind::RocketPad => "△",
        MapIconKind::SdrNode => "&",
        MapIconKind::Balloon => "o",
        MapIconKind::AprsTrack | MapIconKind::OgnGlider => "·",
        MapIconKind::Earthquake => "@",
        MapIconKind::Fire => "#",
        MapIconKind::Conflict => "✶",
        MapIconKind::Radiation => "%",
        MapIconKind::MaritimeWarn => "!",
        MapIconKind::NaturalHazard => "¤",
        MapIconKind::Metar => "",
        MapIconKind::DarkShip => "?",
    };
    let nerd = || match kind {
        MapIconKind::Satellite => "\u{F0471}",      // md-satellite_variant
        MapIconKind::MilBaseAir => "\u{F113B}",     // md-shield_star
        MapIconKind::MilBaseNaval => "\u{F13D}",    // fa-anchor
        MapIconKind::MilBaseMissile => "\u{F14DE}", // md-rocket_launch
        MapIconKind::RocketPad => "\u{F14DE}",      // md-rocket_launch
        MapIconKind::SdrNode => "\u{F043B}",        // md-radio_tower
        MapIconKind::Balloon => "\u{F001C}",        // md-airballoon
        MapIconKind::AprsTrack | MapIconKind::OgnGlider => "\u{F0437}", // md-radar
        MapIconKind::Earthquake => "\u{F0430}",     // md-pulse
        MapIconKind::Fire => "\u{F0238}",           // md-fire
        MapIconKind::Conflict => "\u{F0691}",       // md-bomb
        MapIconKind::Radiation => "\u{F043C}",      // md-radioactive
        MapIconKind::MaritimeWarn => "\u{F0026}",   // md-alert
        MapIconKind::NaturalHazard => "\u{F0029}",  // md-alert_octagon
        MapIconKind::Metar => "\u{F15FA}",          // md-windsock
        MapIconKind::DarkShip => "\u{F1AEF}",       // md-sail_boat_sink
    };
    let tactical = || match kind {
        MapIconKind::Satellite => "\u{F2041}",
        MapIconKind::MilBaseAir | MapIconKind::MilBaseNaval | MapIconKind::MilBaseMissile => {
            "\u{F2042}"
        }
        MapIconKind::RocketPad => "\u{F2043}",
        MapIconKind::SdrNode => "\u{F2044}",
        MapIconKind::Balloon => "\u{F2045}",
        MapIconKind::AprsTrack | MapIconKind::OgnGlider => "\u{F2046}",
        MapIconKind::Earthquake => "\u{F2047}",
        MapIconKind::Fire => "\u{F2048}",
        MapIconKind::Conflict => "\u{F2049}",
        MapIconKind::Radiation => "\u{F204A}",
        MapIconKind::MaritimeWarn => "\u{F204B}",
        MapIconKind::NaturalHazard => "\u{F204C}",
        MapIconKind::DarkShip => "\u{F204D}",
        MapIconKind::Metar => "\u{F204E}",
    };

    match pack {
        MapIconPack::Classic => Cow::Borrowed(classic()),
        MapIconPack::NerdFont => Cow::Borrowed(nerd()),
        MapIconPack::ArgusTactical => Cow::Borrowed(tactical()),
        MapIconPack::Custom => {
            let guard = custom_cache().read();
            let pick = match kind {
                MapIconKind::Satellite => guard.layers.satellite.as_deref(),
                MapIconKind::MilBaseAir => guard.layers.mil_base_air.as_deref(),
                MapIconKind::MilBaseNaval => guard.layers.mil_base_naval.as_deref(),
                MapIconKind::MilBaseMissile => guard.layers.mil_base_missile.as_deref(),
                MapIconKind::RocketPad => guard.layers.rocket_pad.as_deref(),
                MapIconKind::SdrNode => guard.layers.sdr_node.as_deref(),
                MapIconKind::Balloon => guard.layers.balloon.as_deref(),
                MapIconKind::AprsTrack => guard.layers.aprs_track.as_deref(),
                MapIconKind::OgnGlider => guard.layers.ogn_glider.as_deref(),
                MapIconKind::Earthquake => guard.layers.earthquake.as_deref(),
                MapIconKind::Fire => guard.layers.fire.as_deref(),
                MapIconKind::Conflict => guard.layers.conflict.as_deref(),
                MapIconKind::Radiation => guard.layers.radiation.as_deref(),
                MapIconKind::MaritimeWarn => guard.layers.maritime_warn.as_deref(),
                MapIconKind::NaturalHazard => guard.layers.natural_hazard.as_deref(),
                MapIconKind::Metar => guard.layers.metar.as_deref(),
                MapIconKind::DarkShip => guard.sea.dark_ship.as_deref(),
            };
            if let Some(s) = pick.map(str::trim).filter(|s| !s.is_empty()) {
                Cow::Owned(s.to_string())
            } else {
                Cow::Borrowed(nerd())
            }
        }
    }
}

/// Alt durum cubugu icin aktif simge paketi lejanti
pub fn bottom_legend(pack: MapIconPack, show_sdr: bool) -> String {
    let sdr_sym = resolve_layer_glyph(pack, MapIconKind::SdrNode);
    let sdr_part = if show_sdr {
        format!(" [{}]SDR", sdr_sym)
    } else {
        String::new()
    };
    if pack == MapIconPack::Classic {
        return format!(
            "[+]Hava [^]Deniz [*]Uydu [@]Deprem [#]Termal{}",
            sdr_part
        );
    }
    let jet = resolve_air_glyph(pack, AirClass::Fighter, Some(45.0));
    let isr = resolve_air_glyph(pack, AirClass::IsrUav, Some(0.0));
    let heli = resolve_air_glyph(pack, AirClass::Helicopter, Some(0.0));
    let air = resolve_air_glyph(pack, AirClass::WideBody, Some(90.0));
    let sea = resolve_sea_glyph(pack, SeaClass::Warship, Some(90.0));
    let sat = resolve_layer_glyph(pack, MapIconKind::Satellite);
    let base = resolve_layer_glyph(pack, MapIconKind::MilBaseAir);
    let quake = resolve_layer_glyph(pack, MapIconKind::Earthquake);
    let fire = resolve_layer_glyph(pack, MapIconKind::Fire);
    format!(
        "[{}]Jet [{}]ISR [{}]Heli [{}]Yolcu [{}]Gemi [{}]Uydu [{}]Us [{}]Dep [{}]Alev{}",
        jet, isr, heli, air, sea, sat, base, quake, fire, sdr_part
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use argus_core::types::{Domain, GeoPoint};
    use chrono::Utc;

    fn mock_air(cls: &str, mil: bool, hdg: f64) -> TargetTrack {
        TargetTrack {
            id: "abc123".to_string(),
            callsign: "TEST".to_string(),
            domain: Domain::Air,
            geo: GeoPoint::new(40.0, 29.0, Some(10000.0)),
            alt_geom: None,
            speed_kts: Some(450.0),
            heading_deg: Some(hdg),
            vertical_rate_fpm: None,
            squawk: None,
            is_military: mil,
            operator_country: None,
            operator_branch: None,
            airframe_or_vessel_class: Some(cls.to_string()),
            origin: None,
            destination: None,
            vessel_type: None,
            info: String::new(),
            last_seen: Utc::now(),
        }
    }

    #[test]
    fn test_heading_to_octant_all_8_sectors() {
        assert_eq!(heading_to_octant(Some(0.0)), 0);
        assert_eq!(heading_to_octant(Some(355.0)), 0);
        assert_eq!(heading_to_octant(Some(45.0)), 1);
        assert_eq!(heading_to_octant(Some(90.0)), 2);
        assert_eq!(heading_to_octant(Some(135.0)), 3);
        assert_eq!(heading_to_octant(Some(180.0)), 4);
        assert_eq!(heading_to_octant(Some(225.0)), 5);
        assert_eq!(heading_to_octant(Some(270.0)), 6);
        assert_eq!(heading_to_octant(Some(315.0)), 7);
    }

    #[test]
    fn test_air_classification_and_pack_resolution() {
        let f16_e = mock_air("F16", true, 90.0);
        let rq4 = mock_air("RQ-4B Global Hawk", true, 0.0);
        let c17 = mock_air("C17", true, 180.0);
        let uh60 = mock_air("UH60", true, 45.0);
        let b789 = mock_air("B789", false, 270.0);
        let c172 = mock_air("C172", false, 180.0);
        let a321 = mock_air("A321", false, 135.0);

        assert_eq!(classify_air_class(&f16_e), AirClass::Fighter);
        assert_eq!(classify_air_class(&rq4), AirClass::IsrUav);
        assert_eq!(classify_air_class(&c17), AirClass::TankerCargo);
        assert_eq!(classify_air_class(&uh60), AirClass::Helicopter);
        assert_eq!(classify_air_class(&b789), AirClass::WideBody);
        assert_eq!(classify_air_class(&c172), AirClass::LightBiz);
        assert_eq!(classify_air_class(&a321), AirClass::NarrowBody);

        // Tactical 8-yonlu glifler
        assert_eq!(resolve_air_icon(MapIconPack::ArgusTactical, &f16_e).0, "\u{F2002}");
        assert_eq!(resolve_air_icon(MapIconPack::ArgusTactical, &b789).0, "\u{F201E}");
        assert_eq!(resolve_air_icon(MapIconPack::ArgusTactical, &a321).0, "\u{F2023}");
        assert_eq!(resolve_air_icon(MapIconPack::ArgusTactical, &uh60).0, "\u{F2040}");

        // Nerd Font hazir glifler
        assert_eq!(resolve_air_icon(MapIconPack::NerdFont, &f16_e).0, "\u{F0FB}");
        assert_eq!(resolve_air_icon(MapIconPack::NerdFont, &rq4).0, "\u{F01E2}");
        assert_eq!(resolve_air_icon(MapIconPack::NerdFont, &uh60).0, "\u{EDFD}");

        // Classic
        assert_eq!(resolve_air_icon(MapIconPack::Classic, &f16_e).0, "+");
    }

    #[test]
    fn test_custom_toml_template_parses_cleanly() {
        let parsed: CustomIconConfig =
            toml::from_str(default_custom_template()).expect("default icons.toml must parse");
        assert_eq!(parsed.air.fighter.as_deref(), Some("\u{F0FB}"));
        assert_eq!(parsed.layers.metar.as_deref(), Some("\u{F15FA}"));
        assert_eq!(parsed.sea.dark_ship.as_deref(), Some("\u{F1AEF}"));
    }

    #[test]
    fn test_black_hawk_classified_as_helicopter_not_fighter() {
        let bh = mock_air("Black Hawk", true, 45.0);
        assert_eq!(classify_air_class(&bh), AirClass::Helicopter);
    }
}
