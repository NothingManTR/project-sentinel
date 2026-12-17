//! Tactical Forensics & Kinematic Anomaly Engine:
//! - High-frequency `tar1090`-style `TargetTrailBuffer` (altitude + speed per sample)
//! - GPS Spoofing vs EW Jamming classification (`|alt_geom - alt_baro|`, Mach > 3.5, Spoof Circle clusters)
//! - Maritime Ship-to-Ship (STS) dark transfer detection (< 400 m & < 2 kts)
//! - Dead-reckoning `DarkDriftCone` combining last course/speed with ocean current vectors.

use crate::fusion::is_sea_tanker;
use crate::geo::{dest_point, haversine_km};
use crate::types::{
    DarkShipTrack, Domain, GnssGridCell, MarineGridSample, TargetTrack, ThreatSeverity,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};

const DEFAULT_TRAIL_CAPACITY: usize = 64;
const MAX_TRAIL_TARGETS: usize = 2000;
const MACH_1_MPS: f64 = 340.29;
const MAX_PLAUSIBLE_MACH: f64 = 3.5;
const BARO_GEOM_DIFF_THRESHOLD_M: f64 = 450.0;
const STS_MAX_DIST_M: f64 = 400.0;
const STS_MAX_SPEED_KTS: f64 = 2.0;

/// High-frequency `tar1090`-style trail sample carrying altitude and speed per fix.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrailSample {
    pub timestamp: DateTime<Utc>,
    pub lat: f64,
    pub lon: f64,
    pub alt_baro_m: Option<f64>,
    pub alt_geom_m: Option<f64>,
    pub speed_kts: Option<f64>,
    pub heading_deg: Option<f64>,
}

/// Bounded per-target ring buffer for high-frequency kinematic trails.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TargetTrailBuffer {
    pub capacity: usize,
    pub samples: VecDeque<TrailSample>,
}

impl Default for TargetTrailBuffer {
    fn default() -> Self {
        Self::new(DEFAULT_TRAIL_CAPACITY)
    }
}

impl TargetTrailBuffer {
    pub fn new(capacity: usize) -> Self {
        let cap = capacity.max(4);
        Self {
            capacity: cap,
            samples: VecDeque::with_capacity(cap.min(64)),
        }
    }

    pub fn push(&mut self, sample: TrailSample) {
        if !sample.lat.is_finite() || !sample.lon.is_finite() {
            return;
        }
        if let Some(last) = self.samples.back() {
            let same_pos = (last.lat - sample.lat).abs() < 1e-6
                && (last.lon - sample.lon).abs() < 1e-6
                && last.alt_baro_m == sample.alt_baro_m
                && last.alt_geom_m == sample.alt_geom_m;
            if same_pos && (sample.timestamp - last.timestamp).num_seconds().abs() < 2 {
                return;
            }
        }
        if self.samples.len() >= self.capacity {
            self.samples.pop_front();
        }
        self.samples.push_back(sample);
    }

    pub fn latest(&self) -> Option<&TrailSample> {
        self.samples.back()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SpoofKind {
    BaroGeomMismatch,
    ImpossibleVelocity,
    SpoofCircleCluster,
    EwJammingDegradation,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpoofingIncident {
    pub id: String,
    pub kind: SpoofKind,
    pub target_ids: Vec<String>,
    pub callsigns: Vec<String>,
    pub lat: f64,
    pub lon: f64,
    pub severity: ThreatSeverity,
    pub delta_alt_m: Option<f64>,
    pub implied_speed_mach: Option<f64>,
    pub summary: String,
    pub detected_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StsTransferEvent {
    pub id: String,
    pub vessel_a_id: String,
    pub vessel_a_callsign: String,
    pub vessel_b_id: String,
    pub vessel_b_callsign: String,
    pub lat: f64,
    pub lon: f64,
    pub distance_m: f64,
    pub speed_a_kts: f64,
    pub speed_b_kts: f64,
    pub detected_at: DateTime<Utc>,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DarkDriftCone {
    pub target_id: String,
    pub callsign: String,
    pub last_lat: f64,
    pub last_lon: f64,
    pub predicted_lat: f64,
    pub predicted_lon: f64,
    /// Closed uncertainty cone polygon `(lon, lat)`.
    pub cone_polygon: Vec<(f64, f64)>,
    pub elapsed_mins: f64,
    pub effective_course_deg: f64,
    pub effective_speed_kts: f64,
}

/// Consolidated forensics state stored inside `AppState`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ForensicsState {
    pub trails: HashMap<String, TargetTrailBuffer>,
    pub spoofing_incidents: Vec<SpoofingIncident>,
    pub sts_events: Vec<StsTransferEvent>,
    pub dark_drift_cones: Vec<DarkDriftCone>,
}

impl ForensicsState {
    /// Pushes a single track sample into the compact trail buffer and enforces capacity bounds.
    pub fn record_track_sample(&mut self, track: &TargetTrack) {
        if !track.geo.lat.is_finite() || !track.geo.lon.is_finite() {
            return;
        }
        if !self.trails.contains_key(&track.id) && self.trails.len() >= MAX_TRAIL_TARGETS {
            if let Some(evict_id) = self
                .trails
                .iter()
                .min_by_key(|(_, buf)| buf.latest().map(|s| s.timestamp))
                .map(|(id, _)| id.clone())
            {
                self.trails.remove(&evict_id);
            }
        }
        let buf = self.trails.entry(track.id.clone()).or_default();
        buf.push(TrailSample {
            timestamp: track.last_seen,
            lat: track.geo.lat,
            lon: track.geo.lon,
            alt_baro_m: track.geo.alt_m,
            alt_geom_m: track.alt_geom,
            speed_kts: track.speed_kts,
            heading_deg: track.heading_deg,
        });
    }

    /// Runs full kinematic GPS spoofing vs EW jamming, STS tanker proximity,
    /// and dead-reckoning ocean-current drift cone analysis.
    pub fn analyze(
        &mut self,
        tracks: &[TargetTrack],
        gnss_grid: &[GnssGridCell],
        dark_ships: &[DarkShipTrack],
        marine_grid: &[MarineGridSample],
    ) {
        let now = Utc::now();
        let mut incidents: Vec<SpoofingIncident> = Vec::new();
        let mut air_tracks: Vec<&TargetTrack> = Vec::new();
        let mut tankers: Vec<&TargetTrack> = Vec::new();

        for track in tracks {
            if !track.geo.lat.is_finite() || !track.geo.lon.is_finite() {
                continue;
            }
            self.record_track_sample(track);

            match track.domain {
                Domain::Air => {
                    air_tracks.push(track);
                    if let (Some(baro), Some(geom)) = (track.geo.alt_m, track.alt_geom) {
                        if baro.is_finite() && geom.is_finite() {
                            let diff = (geom - baro).abs();
                            if diff > BARO_GEOM_DIFF_THRESHOLD_M {
                                incidents.push(SpoofingIncident {
                                    id: format!("SPOOF-ALT-{}", track.id),
                                    kind: SpoofKind::BaroGeomMismatch,
                                    target_ids: vec![track.id.clone()],
                                    callsigns: vec![track.callsign.clone()],
                                    lat: track.geo.lat,
                                    lon: track.geo.lon,
                                    severity: ThreatSeverity::Critical,
                                    delta_alt_m: Some(diff),
                                    implied_speed_mach: None,
                                    summary: format!(
                                        "GPS Spoofing: {} |alt_geom - alt_baro| = {:.0} m",
                                        track.callsign, diff
                                    ),
                                    detected_at: now,
                                });
                            }
                        }
                    }

                    if let Some(buf) = self.trails.get(&track.id) {
                        if buf.samples.len() >= 2 {
                            let prev = &buf.samples[buf.samples.len() - 2];
                            let curr = &buf.samples[buf.samples.len() - 1];
                            let dt_secs = curr
                                .timestamp
                                .signed_duration_since(prev.timestamp)
                                .num_milliseconds() as f64
                                / 1000.0;
                            if (1.0..=600.0).contains(&dt_secs) {
                                let dist_m =
                                    haversine_km(prev.lat, prev.lon, curr.lat, curr.lon) * 1000.0;
                                let mach = (dist_m / dt_secs) / MACH_1_MPS;
                                if dist_m > 2000.0 && mach.is_finite() && mach > MAX_PLAUSIBLE_MACH
                                {
                                    incidents.push(SpoofingIncident {
                                        id: format!("SPOOF-MACH-{}", track.id),
                                        kind: SpoofKind::ImpossibleVelocity,
                                        target_ids: vec![track.id.clone()],
                                        callsigns: vec![track.callsign.clone()],
                                        lat: curr.lat,
                                        lon: curr.lon,
                                        severity: ThreatSeverity::Emergency,
                                        delta_alt_m: None,
                                        implied_speed_mach: Some(mach),
                                        summary: format!(
                                            "Kinematic Jump: {} implied Mach {:.1} ({:.1} km in {:.0}s)",
                                            track.callsign,
                                            mach,
                                            dist_m / 1000.0,
                                            dt_secs
                                        ),
                                        detected_at: now,
                                    });
                                }
                            }
                        }
                    }
                }
                Domain::Sea
                    if is_sea_tanker(track) && track.speed_kts.unwrap_or(99.0) < STS_MAX_SPEED_KTS =>
                {
                    tankers.push(track);
                }
                _ => {}
            }
        }

        // Multi-aircraft Spoof Circle clustering (>= 3 airborne tracks collapsed within 2.0 km)
        let mut visited = vec![false; air_tracks.len()];
        for i in 0..air_tracks.len() {
            if visited[i] {
                continue;
            }
            let a = air_tracks[i];
            if a.geo.alt_m.unwrap_or(0.0) < 300.0 || a.speed_kts.unwrap_or(0.0) < 40.0 {
                continue;
            }
            let mut cluster_ids = vec![a.id.clone()];
            let mut cluster_cs = vec![a.callsign.clone()];
            for j in (i + 1)..air_tracks.len() {
                if visited[j] {
                    continue;
                }
                let b = air_tracks[j];
                if b.geo.alt_m.unwrap_or(0.0) < 300.0 || b.speed_kts.unwrap_or(0.0) < 40.0 {
                    continue;
                }
                if haversine_km(a.geo.lat, a.geo.lon, b.geo.lat, b.geo.lon) <= 2.0 {
                    visited[j] = true;
                    cluster_ids.push(b.id.clone());
                    cluster_cs.push(b.callsign.clone());
                }
            }
            if cluster_ids.len() >= 3 {
                visited[i] = true;
                incidents.push(SpoofingIncident {
                    id: format!("SPOOF-CIRCLE-{:.2}-{:.2}", a.geo.lat, a.geo.lon),
                    kind: SpoofKind::SpoofCircleCluster,
                    target_ids: cluster_ids.clone(),
                    callsigns: cluster_cs.clone(),
                    lat: a.geo.lat,
                    lon: a.geo.lon,
                    severity: ThreatSeverity::Critical,
                    delta_alt_m: None,
                    implied_speed_mach: None,
                    summary: format!(
                        "Spoof Circle Cluster: {} airborne aircraft collapsed near ({:.3}, {:.3})",
                        cluster_ids.len(),
                        a.geo.lat,
                        a.geo.lon
                    ),
                    detected_at: now,
                });
            }
        }

        // EW Jamming differentiation: degraded GNSS cells without spoof-signature velocity/alt jumps
        for cell in gnss_grid {
            if cell.severity >= 2 && cell.degraded_pct >= 20.0 {
                let has_spoof_nearby = incidents.iter().any(|inc| {
                    matches!(
                        inc.kind,
                        SpoofKind::BaroGeomMismatch
                            | SpoofKind::ImpossibleVelocity
                            | SpoofKind::SpoofCircleCluster
                    ) && haversine_km(cell.lat, cell.lon, inc.lat, inc.lon) <= 150.0
                });
                if !has_spoof_nearby {
                    incidents.push(SpoofingIncident {
                        id: format!("EW-JAM-{:.1}-{:.1}", cell.lat, cell.lon),
                        kind: SpoofKind::EwJammingDegradation,
                        target_ids: Vec::new(),
                        callsigns: Vec::new(),
                        lat: cell.lat,
                        lon: cell.lon,
                        severity: ThreatSeverity::Warning,
                        delta_alt_m: None,
                        implied_speed_mach: None,
                        summary: format!(
                            "EW Jamming Zone: {:.0}% NIC/NACp degradation ({}/{})",
                            cell.degraded_pct, cell.degraded_aircraft, cell.total_aircraft
                        ),
                        detected_at: now,
                    });
                }
            }
        }
        incidents.truncate(200);
        self.spoofing_incidents = incidents;

        // Sea Tanker Ship-to-Ship (STS) transfer detection (< 400 m & < 2 kts)
        let mut sts_events = Vec::new();
        for i in 0..tankers.len() {
            for j in (i + 1)..tankers.len() {
                let a = tankers[i];
                let b = tankers[j];
                let dist_m = haversine_km(a.geo.lat, a.geo.lon, b.geo.lat, b.geo.lon) * 1000.0;
                if dist_m < STS_MAX_DIST_M {
                    let spd_a = a.speed_kts.unwrap_or(0.0);
                    let spd_b = b.speed_kts.unwrap_or(0.0);
                    sts_events.push(StsTransferEvent {
                        id: format!("STS-{}-{}", a.id, b.id),
                        vessel_a_id: a.id.clone(),
                        vessel_a_callsign: a.callsign.clone(),
                        vessel_b_id: b.id.clone(),
                        vessel_b_callsign: b.callsign.clone(),
                        lat: (a.geo.lat + b.geo.lat) * 0.5,
                        lon: (a.geo.lon + b.geo.lon) * 0.5,
                        distance_m: dist_m,
                        speed_a_kts: spd_a,
                        speed_b_kts: spd_b,
                        detected_at: now,
                        summary: format!(
                            "STS Transfer Suspect: {} & {} ({:.0}m apart, {:.1}/{:.1} kts)",
                            a.callsign, b.callsign, dist_m, spd_a, spd_b
                        ),
                    });
                }
            }
        }
        sts_events.truncate(100);
        self.sts_events = sts_events;

        // Dead-reckoning Dark Drift Cones with ocean current vector addition
        self.dark_drift_cones = dark_ships
            .iter()
            .take(100)
            .map(|ds| compute_dark_drift_cone(ds, marine_grid))
            .collect();
    }
}

/// Computes a dead-reckoning drift fan combining last vessel heading/speed and nearest ocean current vector.
pub fn compute_dark_drift_cone(
    ds: &DarkShipTrack,
    marine_grid: &[MarineGridSample],
) -> DarkDriftCone {
    let nearest_current = marine_grid
        .iter()
        .filter(|m| {
            m.lat.is_finite()
                && m.lon.is_finite()
                && m.current_speed_kts.is_finite()
                && m.current_dir_deg.is_finite()
        })
        .min_by(|a, b| {
            let da = haversine_km(ds.last_lat, ds.last_lon, a.lat, a.lon);
            let db = haversine_km(ds.last_lat, ds.last_lon, b.lat, b.lon);
            da.total_cmp(&db)
        });

    let cog_rad = ds.cog_deg.to_radians();
    let v_east = ds.sog_kts * cog_rad.sin();
    let v_north = ds.sog_kts * cog_rad.cos();

    let (c_east, c_north) = if let Some(cur) = nearest_current {
        let cur_rad = cur.current_dir_deg.to_radians();
        (
            cur.current_speed_kts * cur_rad.sin(),
            cur.current_speed_kts * cur_rad.cos(),
        )
    } else {
        (0.0, 0.0)
    };

    let net_east = v_east + c_east;
    let net_north = v_north + c_north;
    let effective_speed_kts = (net_east * net_east + net_north * net_north).sqrt();
    let effective_course_deg = net_east.atan2(net_north).to_degrees().rem_euclid(360.0);

    let elapsed_mins = (ds.silent_mins as f64).clamp(5.0, 240.0);
    let dist_km = effective_speed_kts * 1.852 * (elapsed_mins / 60.0);
    let (predicted_lat, predicted_lon) =
        dest_point(ds.last_lat, ds.last_lon, effective_course_deg, dist_km);

    let half_angle = 18.0;
    let arc_steps = 8usize;
    let mut cone_polygon = Vec::with_capacity(arc_steps + 3);
    cone_polygon.push((ds.last_lon, ds.last_lat));
    for i in 0..=arc_steps {
        let frac = (i as f64) / (arc_steps as f64);
        let az = (effective_course_deg - half_angle + 2.0 * half_angle * frac).rem_euclid(360.0);
        let (alat, alon) = dest_point(ds.last_lat, ds.last_lon, az, dist_km.max(0.2));
        cone_polygon.push((alon, alat));
    }
    cone_polygon.push((ds.last_lon, ds.last_lat));

    DarkDriftCone {
        target_id: ds.id.clone(),
        callsign: ds.callsign.clone(),
        last_lat: ds.last_lat,
        last_lon: ds.last_lon,
        predicted_lat,
        predicted_lon,
        cone_polygon,
        elapsed_mins,
        effective_course_deg,
        effective_speed_kts,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::GeoPoint;
    use chrono::Duration;

    fn mk_air(id: &str, lat: f64, lon: f64, baro_m: f64, geom_m: Option<f64>, ts: DateTime<Utc>) -> TargetTrack {
        TargetTrack {
            id: id.into(),
            callsign: id.into(),
            domain: Domain::Air,
            geo: GeoPoint::new(lat, lon, Some(baro_m)),
            alt_geom: geom_m,
            speed_kts: Some(420.0),
            heading_deg: Some(90.0),
            vertical_rate_fpm: None,
            squawk: None,
            is_military: false,
            operator_country: None,
            operator_branch: None,
            airframe_or_vessel_class: None,
            origin: None,
            destination: None,
            vessel_type: None,
            info: String::new(),
            last_seen: ts,
        }
    }

    #[test]
    fn test_spoofing_sts_and_drift_cone() {
        let mut f = ForensicsState::default();
        let t0 = Utc::now() - Duration::seconds(10);
        let t1 = Utc::now();

        // Seed previous sample for impossible Mach > 3.5 jump
        f.record_track_sample(&mk_air("JMP1", 41.0, 29.0, 10000.0, Some(10010.0), t0));

        let tanker_a = TargetTrack {
            id: "T1".into(),
            callsign: "SHADOW-A".into(),
            domain: Domain::Sea,
            geo: GeoPoint::new(36.0, 28.0, None),
            alt_geom: None,
            speed_kts: Some(0.8),
            heading_deg: Some(0.0),
            vertical_rate_fpm: None,
            squawk: None,
            is_military: false,
            operator_country: None,
            operator_branch: None,
            airframe_or_vessel_class: Some("Tanker".into()),
            origin: None,
            destination: None,
            vessel_type: Some("Crude Oil Tanker".into()),
            info: String::new(),
            last_seen: t1,
        };
        let mut tanker_b = tanker_a.clone();
        tanker_b.id = "T2".into();
        tanker_b.callsign = "SHADOW-B".into();
        tanker_b.geo = GeoPoint::new(36.001, 28.001, None); // ~142m

        let tracks = vec![
            // Baro vs geom discrepancy + impossible jump (~25 km in 10s -> ~Mach 7.3)
            mk_air("JMP1", 41.22, 29.0, 10000.0, Some(12500.0), t1),
            // Spoof circle cluster (3 aircraft collapsed at same coords)
            mk_air("CL1", 34.5, 33.5, 9000.0, Some(9010.0), t1),
            mk_air("CL2", 34.502, 33.502, 9100.0, Some(9105.0), t1),
            mk_air("CL3", 34.504, 33.504, 9200.0, Some(9210.0), t1),
            tanker_a,
            tanker_b,
        ];

        let dark = vec![DarkShipTrack {
            id: "DK1".into(),
            callsign: "GHOST TANKER".into(),
            last_lat: 35.0,
            last_lon: 25.0,
            dr_lat: 35.2,
            dr_lon: 25.0,
            sog_kts: 10.0,
            cog_deg: 0.0,
            silent_mins: 60,
            is_military: false,
            vessel_type: Some("Tanker".into()),
        }];
        let marine = vec![MarineGridSample {
            lat: 35.0,
            lon: 25.0,
            wave_height_m: 1.5,
            wave_dir_deg: 90.0,
            current_speed_kts: 2.0,
            current_dir_deg: 90.0,
        }];

        f.analyze(&tracks, &[], &dark, &marine);

        assert!(f.spoofing_incidents.iter().any(|i| i.kind == SpoofKind::BaroGeomMismatch));
        assert!(f.spoofing_incidents.iter().any(|i| i.kind == SpoofKind::ImpossibleVelocity));
        assert!(f.spoofing_incidents.iter().any(|i| i.kind == SpoofKind::SpoofCircleCluster));
        assert_eq!(f.sts_events.len(), 1);
        assert!(f.sts_events[0].distance_m < 400.0);
        assert_eq!(f.dark_drift_cones.len(), 1);
        assert!(f.dark_drift_cones[0].effective_course_deg > 5.0);
        assert!(f.dark_drift_cones[0].cone_polygon.len() >= 10);
    }
}
