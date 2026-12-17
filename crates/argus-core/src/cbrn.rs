//! CBRN / Blast Overpressure & Gaussian Downwind Plume Simulator.
//! Supports preset yields/releases, geodesic blast rings (20/5/1 psi + 3rd-degree thermal),
//! wind-rotated Gaussian plume polygon, and `TacticalPoi` impact matching.

use crate::geo::{dest_point, haversine_km};
use crate::i18n::t;
use crate::types::TacticalPoi;
use crate::whiteboard::point_in_polygon;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CbrnAgentPreset {
    Jdam500Kg,
    Depot50Ton,
    TacticalNuke15Kt,
    ChemRadLeak,
}

impl CbrnAgentPreset {
    pub fn all() -> &'static [Self] {
        &[
            Self::Jdam500Kg,
            Self::Depot50Ton,
            Self::TacticalNuke15Kt,
            Self::ChemRadLeak,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Jdam500Kg => t("500 kg JDAM / Mühimmat", "500 kg JDAM / Munition"),
            Self::Depot50Ton => t("50 Ton Mühimmat Deposu", "50 Ton Munition Depot"),
            Self::TacticalNuke15Kt => t("15 kt Taktik Nükleer", "15 kt Tactical Nuke"),
            Self::ChemRadLeak => t("Kimyasal / Radyolojik Sızıntı", "Chem / Rad Plume Release"),
        }
    }

    pub fn yield_kt(self) -> f64 {
        match self {
            Self::Jdam500Kg => 0.0005,
            Self::Depot50Ton => 0.05,
            Self::TacticalNuke15Kt => 15.0,
            Self::ChemRadLeak => 0.002,
        }
    }
}

/// Geodesic ring for blast overpressure or thermal fluence hazard.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CbrnRing {
    pub label: String,
    pub overpressure_psi: Option<f64>,
    pub radius_km: f64,
    pub color_hint: String,
    /// Closed geodesic circle polygon `(lon, lat)`.
    pub polygon: Vec<(f64, f64)>,
}

/// Complete CBRN / Blast simulation state including blast rings, wind-rotated plume, and impacted POIs.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CbrnSimulation {
    pub id: String,
    pub name: String,
    pub lat: f64,
    pub lon: f64,
    pub preset: CbrnAgentPreset,
    /// Wind speed in knots (surface 10m).
    pub wind_speed_kts: f64,
    /// Meteorological wind direction in degrees (direction wind blows FROM; plume extends +180°).
    pub wind_dir_deg: f64,
    pub created_at: DateTime<Utc>,
    pub rings: Vec<CbrnRing>,
    /// Closed downwind Gaussian plume polygon `(lon, lat)`.
    pub plume_polygon: Vec<(f64, f64)>,
    pub affected_pois: Vec<TacticalPoi>,
}

impl CbrnSimulation {
    /// Recomputes rings, Gaussian downwind plume, and affected POIs after parameter edits.
    pub fn recompute(&mut self, pois: &[TacticalPoi]) {
        self.rings = compute_blast_rings(self.lat, self.lon, self.preset);
        self.plume_polygon = compute_gaussian_plume(
            self.lat,
            self.lon,
            self.preset,
            self.wind_speed_kts,
            self.wind_dir_deg,
        );
        self.affected_pois = match_affected_pois(&self.rings, &self.plume_polygon, pois);
    }
}

/// Generates a geodesic circle polygon `(lon, lat)` centered at `(lat, lon)`.
pub fn geodesic_ring_polygon(lat: f64, lon: f64, radius_km: f64, segments: usize) -> Vec<(f64, f64)> {
    let n = segments.max(18);
    let r = radius_km.max(0.01);
    let mut poly = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let az = (i as f64) * 360.0 / (n as f64);
        let (plat, plon) = dest_point(lat, lon, az, r);
        poly.push((plon, plat));
    }
    poly
}

/// Computes standard 20 psi, 5 psi, 1 psi overpressure rings + 3rd Degree Thermal ring
/// using Glasstone-Dolan cube-root yield scaling (`R = R_1kt * Y^(1/3)`).
pub fn compute_blast_rings(lat: f64, lon: f64, preset: CbrnAgentPreset) -> Vec<CbrnRing> {
    let y = preset.yield_kt();
    let cbrt_y = y.cbrt();

    let (r_20psi, r_5psi, r_1psi, r_thermal) = match preset {
        CbrnAgentPreset::ChemRadLeak => (0.05, 0.12, 0.25, 0.18),
        CbrnAgentPreset::TacticalNuke15Kt => (
            0.45 * cbrt_y,
            1.05 * cbrt_y,
            2.45 * cbrt_y,
            1.22 * y.powf(0.41),
        ),
        CbrnAgentPreset::Depot50Ton | CbrnAgentPreset::Jdam500Kg => (
            0.45 * cbrt_y,
            1.00 * cbrt_y,
            2.40 * cbrt_y,
            0.70 * cbrt_y,
        ),
    };

    vec![
        CbrnRing {
            label: "20 psi".to_string(),
            overpressure_psi: Some(20.0),
            radius_km: r_20psi,
            color_hint: "#FF2A2A".to_string(),
            polygon: geodesic_ring_polygon(lat, lon, r_20psi, 36),
        },
        CbrnRing {
            label: "5 psi".to_string(),
            overpressure_psi: Some(5.0),
            radius_km: r_5psi,
            color_hint: "#FF7A00".to_string(),
            polygon: geodesic_ring_polygon(lat, lon, r_5psi, 36),
        },
        CbrnRing {
            label: "1 psi".to_string(),
            overpressure_psi: Some(1.0),
            radius_km: r_1psi,
            color_hint: "#FFD000".to_string(),
            polygon: geodesic_ring_polygon(lat, lon, r_1psi, 36),
        },
        CbrnRing {
            label: "3rd Degree Thermal".to_string(),
            overpressure_psi: None,
            radius_km: r_thermal,
            color_hint: "#FF44CC".to_string(),
            polygon: geodesic_ring_polygon(lat, lon, r_thermal, 36),
        },
    ]
}

/// Computes a wind-rotated Gaussian downwind hazard plume polygon `(lon, lat)`.
/// `wind_dir_deg` is meteorological FROM direction; plume elongates toward `(wind_dir_deg + 180) % 360`.
pub fn compute_gaussian_plume(
    lat: f64,
    lon: f64,
    preset: CbrnAgentPreset,
    wind_speed_kts: f64,
    wind_dir_deg: f64,
) -> Vec<(f64, f64)> {
    let safe_spd = if wind_speed_kts.is_finite() {
        wind_speed_kts.clamp(1.5, 120.0)
    } else {
        10.0
    };
    let safe_dir = if wind_dir_deg.is_finite() {
        wind_dir_deg
    } else {
        0.0
    };
    let downwind_deg = (safe_dir + 180.0).rem_euclid(360.0);

    let (base_length_km, spread_ratio) = match preset {
        CbrnAgentPreset::Jdam500Kg => (1.8, 0.22),
        CbrnAgentPreset::Depot50Ton => (6.5, 0.24),
        CbrnAgentPreset::TacticalNuke15Kt => (34.0, 0.22),
        CbrnAgentPreset::ChemRadLeak => (28.0, 0.26),
    };

    // Stronger wind stretches downwind reach and narrows crosswind lateral diffusion slightly.
    let wind_scale = (safe_spd / 10.0).sqrt().clamp(0.55, 2.4);
    let length_km = base_length_km * wind_scale;
    let width_scale = (10.0 / safe_spd).powf(0.25).clamp(0.6, 1.35);

    let steps = 16usize;
    let mut left_edge = Vec::with_capacity(steps + 1);
    let mut right_edge = Vec::with_capacity(steps + 1);

    // Start near source ground zero
    left_edge.push((lon, lat));

    for i in 1..steps {
        let f = (i as f64) / (steps as f64); // 0..1 along centerline
        let x_km = length_km * f;
        // Gaussian ground-contour half-width: expands as f^0.72 then tapers cleanly at tip (1 - f)^0.45
        let half_w_km = length_km
            * spread_ratio
            * width_scale
            * f.powf(0.72)
            * (1.0 - f).powf(0.45)
            * 1.45;

        let range_km = (x_km * x_km + half_w_km * half_w_km).sqrt();
        let offset_deg = half_w_km.atan2(x_km).to_degrees();

        let (l_lat, l_lon) = dest_point(lat, lon, (downwind_deg - offset_deg).rem_euclid(360.0), range_km);
        let (r_lat, r_lon) = dest_point(lat, lon, (downwind_deg + offset_deg).rem_euclid(360.0), range_km);
        left_edge.push((l_lon, l_lat));
        right_edge.push((r_lon, r_lat));
    }

    let (tip_lat, tip_lon) = dest_point(lat, lon, downwind_deg, length_km);
    left_edge.push((tip_lon, tip_lat));
    for pt in right_edge.into_iter().rev() {
        left_edge.push(pt);
    }
    left_edge.push((lon, lat));
    left_edge
}

/// Returns all `TacticalPoi` entries falling within any CBRN blast ring or downwind Gaussian plume.
pub fn match_affected_pois(
    rings: &[CbrnRing],
    plume_polygon: &[(f64, f64)],
    pois: &[TacticalPoi],
) -> Vec<TacticalPoi> {
    let center = plume_polygon.first().copied();
    let max_ring_km = rings.iter().map(|r| r.radius_km).fold(0.0f64, f64::max);

    pois.iter()
        .filter(|poi| {
            let in_ring_dist = center
                .map(|(clon, clat)| haversine_km(clat, clon, poi.lat, poi.lon) <= max_ring_km)
                .unwrap_or(false);
            let in_ring_poly = rings
                .iter()
                .any(|r| point_in_polygon(poi.lon, poi.lat, &r.polygon));
            let in_plume = point_in_polygon(poi.lon, poi.lat, plume_polygon);
            in_ring_dist || in_ring_poly || in_plume
        })
        .cloned()
        .collect()
}

/// Runs a complete CBRN simulation from ground-zero coordinates, preset, wind, and POI list.
#[allow(clippy::too_many_arguments)]
pub fn simulate_cbrn(
    id: impl Into<String>,
    name: impl Into<String>,
    lat: f64,
    lon: f64,
    preset: CbrnAgentPreset,
    wind_speed_kts: f64,
    wind_dir_deg: f64,
    pois: &[TacticalPoi],
) -> CbrnSimulation {
    let mut sim = CbrnSimulation {
        id: id.into(),
        name: name.into(),
        lat,
        lon,
        preset,
        wind_speed_kts,
        wind_dir_deg,
        created_at: Utc::now(),
        rings: Vec::new(),
        plume_polygon: Vec::new(),
        affected_pois: Vec::new(),
    };
    sim.recompute(pois);
    sim
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cbrn_rings_plume_and_poi_matching() {
        // Wind blowing FROM 270° (West) -> plume should extend East (~90°)
        let (east_lat, east_lon) = dest_point(41.0, 29.0, 90.0, 12.0);
        let (west_lat, west_lon) = dest_point(41.0, 29.0, 270.0, 12.0);
        let pois = vec![
            TacticalPoi {
                id: "POI-IN".into(),
                name: "Downwind Power Grid".into(),
                category: "POWER".into(),
                lat: east_lat,
                lon: east_lon,
                tags_summary: "substation".into(),
            },
            TacticalPoi {
                id: "POI-OUT".into(),
                name: "Upwind Port".into(),
                category: "PORT".into(),
                lat: west_lat,
                lon: west_lon,
                tags_summary: "port".into(),
            },
        ];

        let sim = simulate_cbrn(
            "SIM-1",
            "Bosphorus CBRN Drill",
            41.0,
            29.0,
            CbrnAgentPreset::TacticalNuke15Kt,
            18.0,
            270.0,
            &pois,
        );

        assert_eq!(sim.rings.len(), 4);
        assert!(sim.rings[0].label.contains("20 psi"));
        assert!(sim.rings[1].label.contains("5 psi"));
        assert!(sim.rings[2].label.contains("1 psi"));
        assert!(sim.rings[3].label.contains("3rd Degree Thermal"));
        assert!(sim.rings[0].radius_km < sim.rings[1].radius_km);
        assert!(sim.rings[1].radius_km < sim.rings[2].radius_km);

        // Downwind POI is inside plume; upwind POI at 12 km is outside 15kt blast (~5.9 km) and plume
        assert_eq!(sim.affected_pois.len(), 1);
        assert_eq!(sim.affected_pois[0].id, "POI-IN");
    }
}
