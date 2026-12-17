use crate::geo::{haversine_km, initial_bearing_deg};
use crate::state::AppState;
use crate::types::{AarPair, AlertItem, FusionCluster, ReconWindow, TargetTrack, ThreatSeverity};
use chrono::Utc;
use std::collections::HashMap;

const EARTH_RADIUS_KM: f64 = 6371.0088;

fn midpoint_lon(lon1: f64, lon2: f64) -> f64 {
    let diff = (lon2 - lon1 + 540.0).rem_euclid(360.0) - 180.0;
    ((lon1 + diff * 0.5) + 180.0).rem_euclid(360.0) - 180.0
}

fn is_tanker_aircraft(t: &TargetTrack) -> bool {
    let cs = t.callsign.to_uppercase();
    if ["LAGR", "NCHO", "GOLD", "QUID", "PACK", "ETHYL", "MMF"]
        .iter()
        .any(|p| cs.starts_with(p))
    {
        return true;
    }
    let cls = t
        .airframe_or_vessel_class
        .as_deref()
        .unwrap_or("")
        .to_uppercase();
    let info = t.info.to_uppercase();
    let combined = format!("{} {}", cls, info);
    if [
        "K35R",
        "KC135",
        "KC-135",
        "KC46",
        "KC-46",
        "KC10",
        "KC-10",
        "KC30",
        "KC-30",
        "IL78",
        "IL-78",
        "KC2",
        "KC-2",
        "MRTT",
        "STRATOTANKER",
        "TANKER",
    ]
    .iter()
    .any(|k| combined.contains(k))
    {
        return true;
    }
    t.is_military && combined.contains("A332")
}

pub(crate) fn is_sea_tanker(s: &TargetTrack) -> bool {
    let vt = s.vessel_type.as_deref().unwrap_or("").to_uppercase();
    let cls = s
        .airframe_or_vessel_class
        .as_deref()
        .unwrap_or("")
        .to_uppercase();
    let cs = s.callsign.to_uppercase();
    [vt.as_str(), cls.as_str(), cs.as_str()].iter().any(|txt| {
        txt.contains("TANKER")
            || txt.contains("PETROL")
            || txt.contains("OIL")
            || txt.contains("CHEM")
            || txt.contains("VLCC")
            || txt.contains("LNG")
            || txt.contains("LPG")
    })
}

fn merge_anomaly(map: &mut HashMap<String, String>, id: &str, tag: &str) {
    if let Some(existing) = map.get_mut(id) {
        if !existing.contains(tag) {
            existing.push_str(" + ");
            existing.push_str(tag);
        }
    } else {
        map.insert(id.to_string(), tag.to_string());
    }
}

fn classify_recon_sensor(sat_name: &str) -> Option<&'static str> {
    let u = sat_name.to_uppercase();
    if [
        "SENTINEL-1",
        "SENTINEL 1",
        "TERRASAR",
        "TANDEM",
        "COSMO-SKY",
        "RADARSAT",
        "ICEYE",
        "CAPELLA",
        "PAZ",
        "SAOCOM",
        "ALOS",
    ]
    .iter()
    .any(|k| u.contains(k))
    {
        return Some("SAR");
    }
    if [
        "COSMOS 2558",
        "COSMOS-2558",
        "YAOGAN",
        "NOSS",
        "MENTOR",
        "ORION",
        "INTRUDER",
        "LOTOS",
        "PION",
        "ELINT",
        "SIGINT",
        "INSPECTOR",
    ]
    .iter()
    .any(|k| u.contains(k))
    {
        return Some("SIGINT");
    }
    if [
        "GOKTURK",
        "LANDSAT",
        "SENTINEL-2",
        "SENTINEL 2",
        "TERRA",
        "AQUA",
        "SUOMI",
        "NOAA 20",
        "NOAA-20",
        "NOAA 21",
        "SPOT",
        "PLEIADES",
        "WORLDVIEW",
        "GEOEYE",
        "JILIN",
        "GAOFEN",
        "MAXAR",
        "SKYSAT",
    ]
    .iter()
    .any(|k| u.contains(k))
    {
        return Some("EO");
    }
    None
}

fn sat_elevation_deg(
    target_lat: f64,
    target_lon: f64,
    sat_lat: f64,
    sat_lon: f64,
    sat_alt_km: f64,
) -> f64 {
    let d_km = haversine_km(target_lat, target_lon, sat_lat, sat_lon);
    let gamma = (d_km / EARTH_RADIUS_KM).clamp(0.0, std::f64::consts::PI);
    let r_sat = EARTH_RADIUS_KM + sat_alt_km.max(100.0);
    let up = r_sat * gamma.cos() - EARTH_RADIUS_KM;
    let horiz = r_sat * gamma.sin();
    up.atan2(horiz).to_degrees()
}

/// K-4: Hava aracının geçmiş izinde dairesel devriye / yakıt ikmal yörüngesi (Orbit/CAP) tespiti
pub fn is_air_orbit_pattern(trail: &[(f64, f64)]) -> bool {
    if trail.len() < 6 {
        return false;
    }
    let mut prev_brg: Option<f64> = None;
    let mut signed_turn = 0.0f64;
    let mut origin: Option<(f64, f64)> = None;
    let mut max_span_km = 0.0f64;

    for w in trail.windows(2) {
        let (lon1, lat1) = w[0];
        let (lon2, lat2) = w[1];
        if !lat1.is_finite() || !lon1.is_finite() || !lat2.is_finite() || !lon2.is_finite() {
            continue;
        }
        let (olat, olon) = *origin.get_or_insert((lat1, lon1));
        max_span_km = max_span_km
            .max(haversine_km(olat, olon, lat1, lon1))
            .max(haversine_km(olat, olon, lat2, lon2));

        if haversine_km(lat1, lon1, lat2, lon2) < 0.8 {
            continue;
        }
        let brg = initial_bearing_deg(lat1, lon1, lat2, lon2);
        if let Some(pb) = prev_brg {
            let delta = (brg - pb + 540.0).rem_euclid(360.0) - 180.0;
            if delta.abs() < 135.0 {
                signed_turn += delta;
            }
        }
        prev_brg = Some(brg);
    }

    origin.is_some() && signed_turn.abs() >= 260.0 && max_span_km <= 180.0
}

/// K-4: Hava/Deniz iz anomalileri ve çoklu sensör füzyon kümelerini hesaplar
pub fn recompute_fusion_and_anomalies(state: &mut AppState) {
    let mut anomalies: HashMap<String, String> = HashMap::new();
    for (id, tag) in &state.track_anomalies {
        if tag.contains("AIS-SPOOF") && state.sea_targets.iter().any(|s| &s.id == id) {
            anomalies.insert(id.clone(), "AIS-SPOOF/KLON".to_string());
        }
    }

    for t in state.air_targets.iter() {
        if !t.is_military {
            continue;
        }
        let alt_ft = t.geo.alt_m.filter(|m| m.is_finite()).map(|m| m * 3.28084);
        if t.info.contains("[LOW-FAST]")
            || (alt_ft.is_some_and(|a| a > 0.0 && a < 3000.0)
                && t.speed_kts.is_some_and(|s| s.is_finite() && s > 350.0))
        {
            merge_anomaly(&mut anomalies, &t.id, "LOW-FAST");
        }
        if let Some(trail) = state.target_trails.get(&t.id) {
            if is_air_orbit_pattern(trail) {
                merge_anomaly(&mut anomalies, &t.id, "ORBIT / REFUEL-CAP");
            }
        }
    }

    for s in state.sea_targets.iter() {
        let spd = s.speed_kts.unwrap_or(0.0);
        if (0.2..=2.2).contains(&spd) {
            if let Some(trail) = state.target_trails.get(&s.id) {
                if trail.len() >= 4 {
                    merge_anomaly(&mut anomalies, &s.id, "LOITERING");
                }
            }
        } else if spd > 65.0 {
            merge_anomaly(&mut anomalies, &s.id, "AIS ANOMALI (>65kt)");
        }
    }

    let mut pending_alerts: Vec<(AlertItem, Option<(f64, f64)>)> = Vec::new();
    let mut signals: Vec<(f64, f64, &'static str, String)> = Vec::new();

    // 1) Tanker-Avci AAR (Havadan Yakit Ikmal Eslesmesi)
    let tankers: Vec<&TargetTrack> = state
        .air_targets
        .iter()
        .filter(|t| {
            let alt_ft = t.geo.alt_m.unwrap_or(0.0) * 3.28084;
            alt_ft >= 10000.0 && is_tanker_aircraft(t)
        })
        .collect();
    let receivers: Vec<&TargetTrack> = state
        .air_targets
        .iter()
        .filter(|t| {
            let alt_ft = t.geo.alt_m.unwrap_or(0.0) * 3.28084;
            t.is_military && alt_ft >= 10000.0 && !is_tanker_aircraft(t)
        })
        .collect();

    let mut aar_pairs: Vec<AarPair> = Vec::new();
    for tanker in &tankers {
        let t_alt_ft = tanker.geo.alt_m.unwrap_or(0.0) * 3.28084;
        for receiver in &receivers {
            if tanker.id == receiver.id || (tanker.geo.lat - receiver.geo.lat).abs() > 0.2 {
                continue;
            }
            let r_alt_ft = receiver.geo.alt_m.unwrap_or(0.0) * 3.28084;
            if (t_alt_ft - r_alt_ft).abs() > 1500.0 {
                continue;
            }
            let dist_km = haversine_km(
                tanker.geo.lat,
                tanker.geo.lon,
                receiver.geo.lat,
                receiver.geo.lon,
            );
            if dist_km <= 15.0 {
                let mid_lat = (tanker.geo.lat + receiver.geo.lat) * 0.5;
                let mid_lon = midpoint_lon(tanker.geo.lon, receiver.geo.lon);
                let mid_alt_ft = (t_alt_ft + r_alt_ft) * 0.5;
                let is_locked = dist_km <= 5.0 && (t_alt_ft - r_alt_ft).abs() <= 500.0;
                aar_pairs.push(AarPair {
                    tanker_id: tanker.id.clone(),
                    tanker_callsign: tanker.callsign.clone(),
                    receiver_id: receiver.id.clone(),
                    receiver_callsign: receiver.callsign.clone(),
                    lat: mid_lat,
                    lon: mid_lon,
                    alt_ft: mid_alt_ft,
                    dist_km,
                    is_locked,
                });
                merge_anomaly(&mut anomalies, &tanker.id, "AAR-IKMAL");
                merge_anomaly(&mut anomalies, &receiver.id, "AAR-IKMAL");
                pending_alerts.push((
                    AlertItem {
                        timestamp: Utc::now(),
                        domain: "HAVA-AAR".to_string(),
                        severity: ThreatSeverity::Warning,
                        message: format!(
                            "[AAR-IKMAL] {} <-> {} ({:.1} km, FL{:.0})",
                            tanker.callsign,
                            receiver.callsign,
                            dist_km,
                            mid_alt_ft / 100.0
                        ),
                        target_id: Some(format!("AAR:{}:{}", tanker.id, receiver.id)),
                    },
                    Some((mid_lat, mid_lon)),
                ));
            }
        }
    }
    aar_pairs.sort_by(|a, b| a.dist_km.total_cmp(&b.dist_km));
    aar_pairs.truncate(32);
    state.aar_pairs = aar_pairs;

    // 2a) Shadow-Fleet STS Transferi (<0.6 km & <=2.2 kt iki tanker)
    let slow_tankers: Vec<&TargetTrack> = state
        .sea_targets
        .iter()
        .filter(|s| s.speed_kts.is_some_and(|spd| spd <= 2.2) && is_sea_tanker(s))
        .collect();
    for i in 0..slow_tankers.len() {
        for j in (i + 1)..slow_tankers.len() {
            let a = slow_tankers[i];
            let b = slow_tankers[j];
            let dlon_raw = (a.geo.lon - b.geo.lon).abs();
            let dlon = dlon_raw.min(360.0 - dlon_raw);
            let lon_tol = 0.02 / a.geo.lat.to_radians().cos().abs().max(0.1);
            if (a.geo.lat - b.geo.lat).abs() > 0.02 || dlon > lon_tol {
                continue;
            }
            let d_km = haversine_km(a.geo.lat, a.geo.lon, b.geo.lat, b.geo.lon);
            if d_km < 0.6 {
                merge_anomaly(&mut anomalies, &a.id, "STS-TRANSFER");
                merge_anomaly(&mut anomalies, &b.id, "STS-TRANSFER");
                let mid_lat = (a.geo.lat + b.geo.lat) * 0.5;
                let mid_lon = midpoint_lon(a.geo.lon, b.geo.lon);
                let (id1, id2) = if a.id <= b.id {
                    (&a.id, &b.id)
                } else {
                    (&b.id, &a.id)
                };
                signals.push((
                    mid_lat,
                    mid_lon,
                    "STS-TRANSFER",
                    format!("{} <-> {}", a.callsign, b.callsign),
                ));
                pending_alerts.push((
                    AlertItem {
                        timestamp: Utc::now(),
                        domain: "DENIZ-STS".to_string(),
                        severity: ThreatSeverity::Warning,
                        message: format!(
                            "[STS-TRANSFER] {} <-> {} ({:.2} km, <=2.2kt)",
                            a.callsign, b.callsign, d_km
                        ),
                        target_id: Some(format!("STS:{}:{}", id1, id2)),
                    },
                    Some((mid_lat, mid_lon)),
                ));
            }
        }
    }

    state.track_anomalies = anomalies;

    // 3) MASINT Patlama Ayirt Edici (Sig deprem <= 3.5 km + FIRMS >=340K <=25km veya ACLED <=45km)
    for q in state.earthquakes.iter() {
        if q.depth_km > 0.0 && q.depth_km <= 3.5 {
            let fire_hit = state
                .firms_fires
                .iter()
                .filter(|f| f.brightness >= 340.0)
                .map(|f| (f.brightness, haversine_km(q.lat, q.lon, f.lat, f.lon)))
                .find(|&(_, d)| d <= 25.0);
            let acled_hit = state
                .acled_events
                .iter()
                .map(|a| (&a.event_type, haversine_km(q.lat, q.lon, a.lat, a.lon)))
                .find(|&(_, d)| d <= 45.0);

            if fire_hit.is_some() || acled_hit.is_some() {
                let mut reason_parts: Vec<String> = Vec::with_capacity(2);
                if let Some((br, d)) = fire_hit {
                    reason_parts.push(format!("FIRMS {:.0}K ({:.1}km)", br, d));
                }
                if let Some((etype, d)) = acled_hit {
                    reason_parts.push(format!("CATISMA {} ({:.1}km)", etype, d));
                }
                let reason = reason_parts.join(" + ");
                signals.push((
                    q.lat,
                    q.lon,
                    "MASINT",
                    format!("M{:.1} d={:.1}km {}", q.mag, q.depth_km, reason),
                ));
                pending_alerts.push((
                    AlertItem {
                        timestamp: Utc::now(),
                        domain: "MASINT-PATLAMA".to_string(),
                        severity: ThreatSeverity::Critical,
                        message: format!(
                            "[MASINT-PATLAMA] Sig Sismik M{:.1} (d={:.1}km) {} + {}",
                            q.mag, q.depth_km, q.place, reason
                        ),
                        target_id: Some(format!("MASINT:{}", q.id)),
                    },
                    Some((q.lat, q.lon)),
                ));
            }
        }
    }

    // Çoklu sensör coğrafi füzyon (160 km yarıçap içinde >= 2 bağımsız disiplin çakışması)
    for t in state.air_targets.iter() {
        if t.is_military {
            if let Some(tag) = state.track_anomalies.get(&t.id) {
                signals.push((t.geo.lat, t.geo.lon, "AIR-ORBIT", format!("{} {}", t.callsign, tag)));
            }
        }
    }
    for (jlat, jlon, _, lbl) in state.gps_jamming_zones.iter().take(40) {
        signals.push((*jlat, *jlon, "EW-JAM", lbl.clone()));
    }
    for q in state.earthquakes.iter() {
        if q.mag >= 4.5 {
            signals.push((q.lat, q.lon, "SISMIK", format!("M{:.1} {}", q.mag, q.place)));
        }
    }
    for f in state.firms_fires.iter().take(60) {
        if f.brightness >= 335.0 {
            signals.push((f.lat, f.lon, "TERMAL", format!("{:.0}K", f.brightness)));
        }
    }
    for a in state.acled_events.iter().take(40) {
        signals.push((a.lat, a.lon, "CATISMA", a.event_type.clone()));
    }
    signals.retain(|(lat, lon, _, _)| lat.is_finite() && lon.is_finite());

    let mut visited = vec![false; signals.len()];
    let mut clusters: Vec<FusionCluster> = Vec::new();

    for i in 0..signals.len() {
        if visited[i] {
            continue;
        }
        visited[i] = true;
        let (lat0, lon0, dom0, note0) = &signals[i];
        let mut doms = vec![dom0.to_string()];
        let mut notes = vec![note0.clone()];
        let mut sum_lat = *lat0;
        let mut sum_dlon = 0.0f64;
        let mut count = 1usize;

        for j in (i + 1)..signals.len() {
            if visited[j] {
                continue;
            }
            if haversine_km(*lat0, *lon0, signals[j].0, signals[j].1) <= 160.0 {
                visited[j] = true;
                sum_lat += signals[j].0;
                sum_dlon += (signals[j].1 - *lon0 + 540.0).rem_euclid(360.0) - 180.0;
                count += 1;
                let d_str = signals[j].2.to_string();
                if !doms.contains(&d_str) {
                    doms.push(d_str);
                }
                if notes.len() < 3 {
                    notes.push(signals[j].3.clone());
                }
            }
        }

        if doms.len() >= 2 {
            let avg_lon = ((*lon0 + sum_dlon / count as f64) + 180.0).rem_euclid(360.0) - 180.0;
            clusters.push(FusionCluster {
                lat: sum_lat / count as f64,
                lon: avg_lon,
                score: (doms.len() as u32) * 35 + (count as u32) * 5,
                summary: notes.join(" + "),
                domains: doms,
            });
        }
    }

    clusters.sort_by_key(|a| std::cmp::Reverse(a.score));
    clusters.truncate(16);

    // 4) SGP4 Recon Window (EO/SAR/SIGINT kesif uydulari + bulut ortusu filtresi, top 8)
    let (target_lat, target_lon, target_name) = state
        .selected_target_id
        .as_deref()
        .and_then(|sel_id| state.targets.iter().find(|t| t.id == sel_id))
        .map(|t| (t.geo.lat, t.geo.lon, t.callsign.clone()))
        .or_else(|| {
            clusters.first().map(|fc| {
                (
                    fc.lat,
                    fc.lon,
                    format!("FUZYON-KUME (Skor:{})", fc.score),
                )
            })
        })
        .unwrap_or_else(|| {
            (
                state.station_lat,
                state.station_lon,
                state.config.station.callsign.clone(),
            )
        });

    let clouds_pct: Option<u8> = state
        .weather_points
        .iter()
        .map(|w| (w.clouds_pct, haversine_km(target_lat, target_lon, w.lat, w.lon)))
        .filter(|&(_, d)| d <= 300.0)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(c, _)| c)
        .or_else(|| {
            let d_st = haversine_km(target_lat, target_lon, state.station_lat, state.station_lon);
            if d_st <= 300.0 || state.weather_points.is_empty() {
                state.station_weather.as_ref().map(|w| w.clouds_pct)
            } else {
                None
            }
        });
    let cloud_blocked = clouds_pct.is_some_and(|c| c > 60);

    let mut recon_windows: Vec<ReconWindow> = Vec::new();
    let near_station = haversine_km(target_lat, target_lon, state.station_lat, state.station_lon) <= 50.0;
    for sat in &state.satellites {
        let Some(sensor_type) = classify_recon_sensor(&sat.name) else {
            continue;
        };
        let mut best_el = f64::NEG_INFINITY;
        let mut aos_secs: Option<u64> = None;

        if sat.ground_track.is_empty() {
            let el = sat_elevation_deg(target_lat, target_lon, sat.lat, sat.lon, sat.alt_km);
            best_el = if near_station { el.max(sat.el_deg) } else { el };
            if best_el > 0.0 {
                aos_secs = Some(0);
            } else if near_station {
                aos_secs = Some(sat.next_pass_secs);
            }
        } else {
            for (k, &(pt_lon, pt_lat)) in sat.ground_track.iter().enumerate() {
                let el = sat_elevation_deg(target_lat, target_lon, pt_lat, pt_lon, sat.alt_km);
                if el > best_el {
                    best_el = el;
                }
                if el > 0.0 && aos_secs.is_none() {
                    aos_secs = Some((k as u64) * 300);
                }
            }
        }

        let final_aos = aos_secs.unwrap_or(if near_station && sat.next_pass_secs > 0 {
            sat.next_pass_secs
        } else {
            u64::MAX
        });

        recon_windows.push(ReconWindow {
            sat_name: sat.name.clone(),
            norad_id: sat.norad_id,
            sensor_type: sensor_type.to_string(),
            target_name: target_name.clone(),
            target_lat,
            target_lon,
            aos_secs: final_aos,
            max_el_deg: best_el.max(0.0),
            cloud_blocked,
        });
    }
    recon_windows.sort_by(|a, b| {
        let a_vis = if a.aos_secs < u64::MAX { 0u8 } else { 1u8 };
        let b_vis = if b.aos_secs < u64::MAX { 0u8 } else { 1u8 };
        a_vis
            .cmp(&b_vis)
            .then_with(|| a.aos_secs.cmp(&b.aos_secs))
            .then_with(|| b.max_el_deg.total_cmp(&a.max_el_deg))
    });
    for w in &mut recon_windows {
        if w.aos_secs == u64::MAX {
            w.aos_secs = 5400;
        }
    }
    recon_windows.truncate(8);
    state.recon_windows = recon_windows;

    // E-3: Yüksek skorlu K-4 füzyon kümeleri ve askeri anomali yörüngeleri için otomatik taktik alarmlar
    let anom_alerts: Vec<(AlertItem, Option<(f64, f64)>)> = state
        .track_anomalies
        .iter()
        .filter(|(_, tag)| tag.contains("ORBIT") || tag.contains("REFUEL") || tag.contains("LOW-FAST"))
        .map(|(tid, tag)| {
            let found = state.air_targets.iter().find(|t| &t.id == tid);
            let cs = found
                .map(|t| t.callsign.clone())
                .unwrap_or_else(|| tid.clone());
            let coords = found.map(|t| (t.geo.lat, t.geo.lon));
            let aid = format!("ANOM:{}", tid);
            (
                AlertItem {
                    timestamp: Utc::now(),
                    domain: "HAVA-ANOMALI".to_string(),
                    severity: ThreatSeverity::Warning,
                    message: format!("[ANOMALI] {} ({}): {}", cs, tid, tag),
                    target_id: Some(aid),
                },
                coords,
            )
        })
        .collect();

    for (item, coords) in anom_alerts {
        state.push_priority_alert(item, coords);
    }

    for fc in &clusters {
        if fc.score >= 70 {
            let sev = if fc.score >= 100 {
                ThreatSeverity::Critical
            } else {
                ThreatSeverity::Warning
            };
            let fid = format!("FUZ:{:.1}:{:.1}", fc.lat, fc.lon);
            let item = AlertItem {
                timestamp: Utc::now(),
                domain: "FUZYON".to_string(),
                severity: sev,
                message: format!(
                    "[FUZYON SKOR:{}] ({}) {}",
                    fc.score,
                    fc.domains.join("+"),
                    fc.summary
                ),
                target_id: Some(fid),
            };
            state.push_priority_alert(item, Some((fc.lat, fc.lon)));
        }
    }

    for (item, coords) in pending_alerts {
        state.push_priority_alert(item, coords);
    }

    state.fusion_clusters = clusters;

    // Faz 2: Taktik Çizim Tahtası (Whiteboard) Geofence İhlal Denetimi
    check_geofence_intrusions(state);
    // Gotham Terminal: Ontoloji Grafiği + CII + Pattern-of-Life + Playbooks senkronizasyonu
    sync_gotham_intelligence(state);

    // 5) DVR Zaman Çizelgesi Kaydı
    let mut dvr = std::mem::take(&mut state.dvr);
    dvr.record_if_due(state);
    state.dvr = dvr;
}

/// Gotham Terminal: Canlı telemetriyi Taktik Ontoloji Grafiği, CII, PoL ve Playbook motoruna işler.
pub fn sync_gotham_intelligence(state: &mut AppState) {
    use crate::ontology::{EntityKind, LinkKind};
    let now = Utc::now();

    // 1. Çoklu-Alan CII (32 Ülke İstikrarsızlık Endeksi)
    state.cii_rankings = crate::cii::compute_cii_rankings(state);

    // 2. Askeri üsleri, AAR çiftlerini, Yaptırım eşleşmelerini ve öncelikli hedefleri Ontolojiye aktar
    let mil_air: Vec<TargetTrack> = state
        .air_targets
        .iter()
        .filter(|t| t.is_military || state.sanctions_matches.contains_key(&t.id))
        .take(120)
        .cloned()
        .collect();
    let mil_sea: Vec<TargetTrack> = state
        .sea_targets
        .iter()
        .filter(|t| t.is_military || state.sanctions_matches.contains_key(&t.id))
        .take(80)
        .cloned()
        .collect();

    for t in mil_air.iter().chain(mil_sea.iter()) {
        let (prefix, kind) = if t.domain == crate::types::Domain::Air {
            ("air:", EntityKind::Aircraft)
        } else {
            ("sea:", EntityKind::Vessel)
        };
        let nid = format!("{}{}", prefix, t.id);
        let sub = format!(
            "{} | {}",
            t.airframe_or_vessel_class.as_deref().unwrap_or("-"),
            t.operator_country.as_deref().unwrap_or("-")
        );
        state.ontology.upsert_node(
            &nid,
            kind,
            &t.callsign,
            sub,
            Some((t.geo.lat, t.geo.lon)),
            t.is_military || state.sanctions_matches.contains_key(&t.id),
            if kind == EntityKind::Aircraft { "ADS-B" } else { "AIS" },
            0.9,
        );

        // Yakın askeri üs bağlantısı (< 60 km)
        if kind == EntityKind::Aircraft {
            for base in &state.military_bases {
                if haversine_km(base.lat, base.lon, t.geo.lat, t.geo.lon) <= 60.0 {
                    let bid = format!("base:{}", base.code);
                    state.ontology.upsert_node(
                        &bid,
                        EntityKind::MilitaryBase,
                        &base.name,
                        format!("{} ({})", base.kind, base.operator),
                        Some((base.lat, base.lon)),
                        true,
                        "BaseCatalog",
                        1.0,
                    );
                    state.ontology.upsert_link(
                        &nid,
                        &bid,
                        LinkKind::DepartedNearBase,
                        format!("{} yakininda sorti", base.code),
                        "Fusion",
                        0.85,
                    );
                    break;
                }
            }
        }
    }

    // AAR Tanker-Avcı bağlantıları
    let aars = state.aar_pairs.clone();
    for pair in &aars {
        let tid = format!("air:{}", pair.tanker_id);
        let rid = format!("air:{}", pair.receiver_id);
        state.ontology.upsert_link(
            &tid,
            &rid,
            LinkKind::AarPairedWith,
            format!("{} <-> {} ({:.1}km)", pair.tanker_callsign, pair.receiver_callsign, pair.dist_km),
            "AAR-Fusion",
            0.92,
        );
    }

    // Yaptırım (OpenSanctions / OFAC) bağlantıları
    let sanc_list: Vec<_> = state.sanctions_matches.values().cloned().collect();
    for sm in &sanc_list {
        let sid = format!("sanc:{}", sm.sanction_id);
        state.ontology.upsert_node(
            &sid,
            EntityKind::SanctionedEntity,
            &sm.entity_name,
            format!("{} | {}", sm.program, sm.match_reason),
            None,
            true,
            &sm.program,
            0.96,
        );
        let tid_air = format!("air:{}", sm.target_id);
        let tid_sea = format!("sea:{}", sm.target_id);
        if state.ontology.nodes.contains_key(&tid_sea) {
            state.ontology.upsert_link(
                &tid_sea,
                &sid,
                LinkKind::SanctionedMatch,
                sm.match_reason.clone(),
                &sm.program,
                0.96,
            );
        } else if state.ontology.nodes.contains_key(&tid_air) {
            state.ontology.upsert_link(
                &tid_air,
                &sid,
                LinkKind::SanctionedMatch,
                sm.match_reason.clone(),
                &sm.program,
                0.96,
            );
        }
    }

    // 3. Pattern-of-Life (Üs Sorti Z-Score + Co-Traveler Konvoy)
    let base_tuples: Vec<(String, String, f64, f64)> = state
        .military_bases
        .iter()
        .map(|b| (b.code.clone(), b.name.clone(), b.lat, b.lon))
        .collect();
    let mil_air_refs: Vec<&TargetTrack> = mil_air.iter().collect();
    let surges = state.pol_state.evaluate_base_surges(&base_tuples, &mil_air_refs, now);
    for (code, name, cnt, mean, z) in surges {
        let key = (format!("POL:{}", code), "SURGE".to_string());
        let cooled = state
            .playbook_cooldown
            .get(&key)
            .is_some_and(|t| now.signed_duration_since(*t).num_seconds() < 900);
        if !cooled {
            state.playbook_cooldown.insert(key, now);
            state.push_priority_alert(
                AlertItem {
                    timestamp: now,
                    domain: "PoL".to_string(),
                    severity: ThreatSeverity::Warning,
                    message: format!(
                        "PoL SORTI SICRAMASI [{}]: {} askeri ucak (norm {:.1}, Z={:.1})",
                        name, cnt, mean, z
                    ),
                    target_id: Some(format!("BASE:{}", code)),
                },
                None,
            );
        }
    }

    let mut all_mil_refs: Vec<&TargetTrack> = Vec::with_capacity(mil_air.len() + mil_sea.len());
    all_mil_refs.extend(mil_air.iter());
    all_mil_refs.extend(mil_sea.iter());
    let cotravs = state.pol_state.evaluate_cotravelers(&all_mil_refs, now);
    for cp in &cotravs {
        let pfx = if cp.domain == crate::types::Domain::Air { "air:" } else { "sea:" };
        state.ontology.upsert_link(
            format!("{}{}", pfx, cp.id_a),
            format!("{}{}", pfx, cp.id_b),
            LinkKind::CoTravelerWith,
            format!("Konvoy/Eslik ({:.1}km, {}x)", cp.dist_km, cp.streak),
            "PoL-CoTraveler",
            0.88,
        );
    }

    // 4. AIP Playbook Kural Motoru
    let sanctioned_ids: std::collections::HashSet<String> =
        state.sanctions_matches.keys().cloned().collect();
    let rules = state.playbooks.clone();
    let mut pb_hits: Vec<(String, TargetTrack, Vec<String>)> = Vec::new();
    for rule in &rules {
        for t in mil_air.iter().chain(mil_sea.iter()) {
            if crate::playbooks::match_playbook_rule(rule, t, &sanctioned_ids) {
                let key = (rule.name.clone(), t.id.clone());
                let cooled = state
                    .playbook_cooldown
                    .get(&key)
                    .is_some_and(|ts| now.signed_duration_since(*ts).num_seconds() < 600);
                if !cooled {
                    state.playbook_cooldown.insert(key, now);
                    pb_hits.push((rule.name.clone(), t.clone(), rule.actions.clone()));
                }
            }
        }
    }
    for (rname, track, actions) in pb_hits {
        let msg = format!(
            "PLAYBOOK [{}]: {} ({}) @ {:.2}N,{:.2}E",
            rname, track.callsign, track.id, track.geo.lat, track.geo.lon
        );
        if actions.iter().any(|a| a == "add_to_case") {
            state
                .active_case
                .add_evidence("PLAYBOOK", Some(track.id.clone()), msg.clone());
        }
        if actions.iter().any(|a| a == "flash_alert") {
            state.push_priority_alert(
                AlertItem {
                    timestamp: now,
                    domain: "PLAYBOOK".to_string(),
                    severity: ThreatSeverity::Critical,
                    message: msg,
                    target_id: Some(track.id.clone()),
                },
                Some((track.geo.lat, track.geo.lon)),
            );
        }
    }

    if state.graph_center_id.is_none() {
        state.graph_center_id = state.ontology.top_connected_node_id();
    }

    // 5. SENTINEL v3 Karar Motorları: Termal Eskalasyon Kümeleme, Çoklu-Alan Yakınsama,
    //    6-Akışlı Global Temporal Baseline & Sweep Delta
    sync_sentinel_v3_engines(state, now);
}

/// Sentinel v3 çekirdek karar motorlarını (Thermal Escalation, Convergence Engine,
/// 6-Stream Temporal Baseline ve Sweep Delta) tek geçişte günceller.
pub fn sync_sentinel_v3_engines(state: &mut AppState, now: chrono::DateTime<Utc>) {
    use crate::correlation::{compute_convergence_cards, SignalEvidence};
    use crate::delta::{
        compute_sweep_delta, semantic_content_hash, DeltaThresholds, SweepSnapshot,
    };
    use crate::pol::TemporalStreamKind;
    use crate::thermal_escalation::compute_thermal_clusters;

    // A) Termal Eskalasyon Kümeleme (FIRMS + ACLED + Stratejik Altyapı/Üsler/Overpass POI)
    let fires: Vec<crate::types::FirmsFire> = state.firms_fires.iter().cloned().collect();
    let acled: Vec<crate::types::AcledEvent> = state.acled_events.iter().cloned().collect();
    let mut strategic_pts: Vec<(String, String, f64, f64)> = Vec::new();
    for b in &state.military_bases {
        strategic_pts.push((b.name.clone(), "BASE".to_string(), b.lat, b.lon));
    }
    for inf in &state.infra_sites {
        strategic_pts.push((inf.name.clone(), inf.kind.clone(), inf.lat, inf.lon));
    }
    for poi in &state.tactical_pois {
        strategic_pts.push((poi.name.clone(), poi.category.clone(), poi.lat, poi.lon));
    }
    state.thermal_clusters = compute_thermal_clusters(&fires, &acled, &strategic_pts, 16);

    // B) Çoklu-Katman Yakınsama / Korelasyon Motoru (Convergence Engine)
    let mut signals: Vec<SignalEvidence> = Vec::new();
    for t in state.air_targets.iter().filter(|a| a.is_military).take(120) {
        signals.push(SignalEvidence {
            domain: "MIL-AIR".to_string(),
            label: format!("{} ({})", t.callsign, t.airframe_or_vessel_class.as_deref().unwrap_or("MIL")),
            weight: 0.72,
            lat: Some(t.geo.lat),
            lon: Some(t.geo.lon),
            country_code: t.operator_country.as_ref().and_then(|c| country_name_to_iso2(c)),
            entity_key: Some(t.callsign.clone()),
        });
    }
    for t in state.sea_targets.iter().filter(|s| s.is_military).take(60) {
        signals.push(SignalEvidence {
            domain: "NAVAL".to_string(),
            label: t.callsign.clone(),
            weight: 0.75,
            lat: Some(t.geo.lat),
            lon: Some(t.geo.lon),
            country_code: t.operator_country.as_ref().and_then(|c| country_name_to_iso2(c)),
            entity_key: Some(t.callsign.clone()),
        });
    }
    for tc in &state.thermal_clusters {
        if tc.strategic_high {
            signals.push(SignalEvidence {
                domain: "THERMAL".to_string(),
                label: format!("{} ({}x, {:.0}MW)", tc.region_label, tc.observation_count, tc.total_frp_mw),
                weight: if tc.z_score >= 2.0 { 0.95 } else { 0.78 },
                lat: Some(tc.lat),
                lon: Some(tc.lon),
                country_code: None,
                entity_key: None,
            });
        }
    }
    for (lat, lon, _rad, lbl) in &state.gps_jamming_zones {
        signals.push(SignalEvidence {
            domain: "GNSS-JAM".to_string(),
            label: lbl.clone(),
            weight: 0.82,
            lat: Some(*lat),
            lon: Some(*lon),
            country_code: None,
            entity_key: None,
        });
    }
    for ev in &acled {
        signals.push(SignalEvidence {
            domain: "CONFLICT".to_string(),
            label: format!("{} ({})", ev.location, ev.event_type),
            weight: if ev.fatalities > 0 { 0.92 } else { 0.72 },
            lat: Some(ev.lat),
            lon: Some(ev.lon),
            country_code: country_name_to_iso2(&ev.country),
            entity_key: None,
        });
    }
    for tg in state.telegram_posts.iter().take(60) {
        if tg.lat.is_some() || tg.country_code.is_some() {
            signals.push(SignalEvidence {
                domain: "TELEGRAM".to_string(),
                label: format!("@{}: {}", tg.channel, tg.headline.chars().take(48).collect::<String>()),
                weight: if tg.is_breaking { 0.88 } else { 0.55 },
                lat: tg.lat,
                lon: tg.lon,
                country_code: tg.country_code.clone(),
                entity_key: None,
            });
        }
    }
    state.convergence_cards =
        compute_convergence_cards(&signals, &state.convergence_cards, 150.0, 48, 12);

    // C) 6-Akışlı Global Temporal Baseline Anomali Tespiti
    let mil_air_cnt = state.air_targets.iter().filter(|a| a.is_military).count() as f64;
    let sea_cnt = state.sea_targets.len() as f64;
    let ais_gap_cnt = state
        .track_anomalies
        .values()
        .filter(|v| v.contains("AIS") || v.contains("DARK") || v.contains("STS"))
        .count() as f64;
    let fire_cnt = state.firms_fires.len() as f64;
    let news_cnt = state.news.len() as f64;
    let tg_urgent_cnt = state.telegram_posts.iter().filter(|p| p.is_breaking).count() as f64;

    let _ = state.pol_state.evaluate_temporal_anomalies(
        &[
            (TemporalStreamKind::MilitaryFlights, "GLOBAL".to_string(), mil_air_cnt),
            (TemporalStreamKind::Vessels, "GLOBAL".to_string(), sea_cnt),
            (TemporalStreamKind::AisGaps, "GLOBAL".to_string(), ais_gap_cnt),
            (TemporalStreamKind::SatelliteFires, "GLOBAL".to_string(), fire_cnt),
            (TemporalStreamKind::NewsVelocity, "GLOBAL".to_string(), news_cnt),
            (TemporalStreamKind::TelegramBursts, "GLOBAL".to_string(), tg_urgent_cnt),
        ],
        now,
    );

    // D) Sweep Delta & Eskalasyon Motoru (en az 120 saniyede bir yeni delta değerlendirmesi)
    let should_sweep = state
        .last_sweep_snapshot
        .as_ref()
        .is_none_or(|prev| now.timestamp().saturating_sub(prev.ts_utc) >= 120);

    if should_sweep {
        let mut snap = SweepSnapshot {
            ts_utc: now.timestamp(),
            ..Default::default()
        };
        if let Some(top_cii) = state.cii_rankings.first() {
            snap.numeric_metrics.insert("top_cii".to_string(), top_cii.score as f64);
        }
        for q in &state.macro_quotes {
            let key = match q.symbol.as_str() {
                "^VIX" => Some("vix"),
                "BZ=F" => Some("brent"),
                "CL=F" => Some("wti"),
                "NG=F" => Some("natgas"),
                "GC=F" => Some("gold"),
                "SI=F" => Some("silver"),
                "BTC-USD" => Some("btc"),
                _ => None,
            };
            if let Some(k) = key {
                snap.numeric_metrics.insert(k.to_string(), q.price);
            }
        }
        snap.count_metrics.insert("mil_air".to_string(), mil_air_cnt as i64);
        snap.count_metrics.insert("vessels".to_string(), sea_cnt as i64);
        snap.count_metrics.insert("thermal_total".to_string(), fire_cnt as i64);
        snap.count_metrics.insert("acled_events".to_string(), acled.len() as i64);
        let fatalities: i64 = acled.iter().map(|e| e.fatalities as i64).sum();
        snap.count_metrics.insert("acled_fatalities".to_string(), fatalities);
        snap.count_metrics.insert("urgent_telegram".to_string(), tg_urgent_cnt as i64);
        snap.count_metrics.insert("news_count".to_string(), news_cnt as i64);
        snap.count_metrics.insert("gnss_cells".to_string(), state.gnss_grid.len() as i64);
        let sources_ok = state
            .feed_health
            .values()
            .filter(|fh| matches!(fh.status, crate::types::FeedStatus::Ok))
            .count() as i64;
        snap.count_metrics.insert("sources_ok".to_string(), sources_ok);

        for p in state.telegram_posts.iter().filter(|p| p.is_breaking).take(25) {
            snap.urgent_items
                .push((p.id.clone(), format!("@{}: {}", p.channel, p.headline)));
        }

        if let Some(ref prev) = state.last_sweep_snapshot {
            let report = compute_sweep_delta(
                &snap,
                prev,
                &DeltaThresholds::default(),
                &state.delta_seen_hashes,
            );
            for (id, body) in &snap.urgent_items {
                if !id.is_empty() {
                    state.delta_seen_hashes.insert(format!("id:{}", id));
                }
                state
                    .delta_seen_hashes
                    .insert(format!("sem:{}", semantic_content_hash(body)));
            }
            if state.delta_seen_hashes.len() > 2048 {
                state.delta_seen_hashes.clear();
            }
            state.latest_delta = Some(report.clone());
            if state.delta_history.len() >= 24 {
                state.delta_history.pop_front();
            }
            state.delta_history.push_back(report);
        }
        state.last_sweep_snapshot = Some(snap);
    }
}

fn country_name_to_iso2(name: &str) -> Option<String> {
    let n = name.trim().to_uppercase();
    if n.len() == 2 && n.chars().all(|c| c.is_ascii_alphabetic()) {
        return Some(n);
    }
    let code = match n.as_str() {
        s if s.contains("TURK") || s.contains("TÜRKIYE") => "TR",
        s if s.contains("UKRAIN") => "UA",
        s if s.contains("RUSSI") => "RU",
        s if s.contains("ISRAEL") || s.contains("GAZA") || s.contains("PALEST") => "IL",
        s if s.contains("IRAN") => "IR",
        s if s.contains("SYRIA") => "SY",
        s if s.contains("IRAQ") => "IQ",
        s if s.contains("YEMEN") => "YE",
        s if s.contains("LEBANON") => "LB",
        s if s.contains("TAIWAN") => "TW",
        s if s.contains("CHINA") => "CN",
        s if s.contains("UNITED STATES") || s == "USA" => "US",
        s if s.contains("UNITED KINGDOM") || s == "UK" => "GB",
        s if s.contains("SUDAN") => "SD",
        s if s.contains("MYANMAR") => "MM",
        s if s.contains("GREECE") => "GR",
        s if s.contains("EGYPT") => "EG",
        s if s.contains("SAUDI") => "SA",
        s if s.contains("KOREA") => "KR",
        _ => return None,
    };
    Some(code.to_string())
}

pub fn check_geofence_intrusions(state: &mut AppState) {
    struct GeofenceEntry {
        id: String,
        name: String,
        mil_only: bool,
        poly: Vec<(f64, f64)>,
    }
    struct GeofenceHit {
        alert: AlertItem,
        coords: (f64, f64),
        key: (String, String),
    }

    let fences: Vec<GeofenceEntry> = state
        .whiteboard
        .annotations
        .iter()
        .filter(|a| {
            a.kind == crate::whiteboard::AnnotationKind::Polygon
                && a.geofence_alert
                && a.points.len() >= 3
        })
        .map(|a| GeofenceEntry {
            id: a.id.clone(),
            name: a.name.clone(),
            mil_only: a.mil_only,
            poly: a.points.clone(),
        })
        .collect();
    if fences.is_empty() {
        return;
    }

    let now = Utc::now();
    let mut hits: Vec<GeofenceHit> = Vec::new();
    for t in state.air_targets.iter().chain(state.sea_targets.iter()) {
        if !t.geo.lat.is_finite() || !t.geo.lon.is_finite() {
            continue;
        }
        for fence in &fences {
            if fence.mil_only && !t.is_military {
                continue;
            }
            if crate::whiteboard::point_in_polygon(t.geo.lon, t.geo.lat, &fence.poly) {
                let key = (fence.id.clone(), t.id.clone());
                if let Some(&prev) = state.geofence_cooldown.get(&key) {
                    let secs = now.signed_duration_since(prev).num_seconds();
                    if (0..300).contains(&secs) {
                        continue;
                    }
                }
                let dom_tag = if t.domain == crate::types::Domain::Sea {
                    "GEMI"
                } else {
                    "UCAK"
                };
                hits.push(GeofenceHit {
                    alert: AlertItem {
                        timestamp: now,
                        domain: "GEOFENCE".to_string(),
                        severity: ThreatSeverity::Critical,
                        message: format!(
                            "[GEOFENCE:{}] {} {} bolgeye girdi ({:.2}N, {:.2}E)",
                            fence.name, dom_tag, t.callsign, t.geo.lat, t.geo.lon
                        ),
                        target_id: Some(format!("GF:{}:{}", fence.id, t.id)),
                    },
                    coords: (t.geo.lat, t.geo.lon),
                    key,
                });
            }
        }
    }

    for hit in hits {
        state.geofence_cooldown.insert(hit.key, now);
        state.push_priority_alert(hit.alert, Some(hit.coords));
    }
    if state.geofence_cooldown.len() > 2048 {
        state
            .geofence_cooldown
            .retain(|_, ts| now.signed_duration_since(*ts).num_seconds() < 600);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_air_orbit_detection() {
        // Gerçekçi dairesel tanker/AWACS yörüngesi (10 nokta, ~30 km yarıçap)
        let center_lat = 35.0;
        let center_lon = 33.0;
        let mut circle = Vec::new();
        for k in 0..10 {
            let ang = (k as f64) * std::f64::consts::TAU / 9.0;
            circle.push((center_lon + 0.32 * ang.cos(), center_lat + 0.28 * ang.sin()));
        }
        assert!(is_air_orbit_pattern(&circle));

        // Düz transit uçuş: yörünge sayılmamalı
        let straight = vec![
            (28.0, 41.0),
            (28.5, 41.1),
            (29.0, 41.2),
            (29.5, 41.3),
            (30.0, 41.4),
            (30.5, 41.5),
        ];
        assert!(!is_air_orbit_pattern(&straight));

        // Zikzak (sağa-sola salınım): imzalı toplam dönüş ~0 -> yörünge sayılmamalı
        let zigzag = vec![
            (28.0, 41.0),
            (28.1, 41.1),
            (28.2, 41.0),
            (28.3, 41.1),
            (28.4, 41.0),
            (28.5, 41.1),
            (28.6, 41.0),
        ];
        assert!(!is_air_orbit_pattern(&zigzag));
    }

    #[test]
    fn test_auto_alerts_on_conflict_and_fusion_cluster() {
        let mut st = AppState::new(crate::config::AppConfig::default());
        st.station_lat = 41.0;
        st.station_lon = 29.0;

        // Istasyon yakininda (<800 km) GDELT catisma olayi eklendiginde otomatik alarm uretilmeli
        st.upsert_acled_event(crate::types::AcledEvent {
            event_id: "GDELT-1".to_string(),
            event_date: "2026-11-18".to_string(),
            event_type: "Battles".to_string(),
            sub_event_type: "CAMEO 190".to_string(),
            actor1: "ALPHA".to_string(),
            actor2: Some("BETA".to_string()),
            location: "Marmara".to_string(),
            country: "Turkey".to_string(),
            lat: 40.5,
            lon: 29.2,
            fatalities: 1,
            notes: "Test catisma".to_string(),
        });
        assert!(
            st.alerts.iter().any(|a| a.domain == "CATISMA"),
            "Yakin/zayiatli GDELT olayi otomatik CATISMA alarmi uretmeli"
        );

        // Ayni 160km icinde >=2 bagimsiz disiplin (CATISMA + SISMIK) -> Fuzyon skoru >= 70 -> FUZYON alarmi
        st.upsert_earthquake(crate::types::Earthquake {
            id: "USGS-1".to_string(),
            place: "Marmara Test".to_string(),
            mag: 5.0,
            depth_km: 10.0,
            time: Utc::now(),
            lat: 40.6,
            lon: 29.3,
            url: String::new(),
        });
        recompute_fusion_and_anomalies(&mut st);
        assert!(
            !st.fusion_clusters.is_empty() && st.fusion_clusters[0].score >= 70,
            "En az >=70 skorlu fuzyon kumesi bekleniyordu"
        );
        assert!(
            st.alerts.iter().any(|a| a.domain == "FUZYON"),
            "Skor >=70 fuzyon kumesi otomatik FUZYON alarmi uretmeli"
        );
    }

    fn make_air(id: &str, cs: &str, lat: f64, lon: f64, alt_ft: f64, cls: Option<&str>, is_mil: bool) -> TargetTrack {
        TargetTrack {
            id: id.to_string(),
            callsign: cs.to_string(),
            domain: crate::types::Domain::Air,
            geo: crate::types::GeoPoint::new(lat, lon, Some(alt_ft * 0.3048)),
            alt_geom: None,
            speed_kts: Some(380.0),
            heading_deg: Some(90.0),
            vertical_rate_fpm: None,
            squawk: None,
            is_military: is_mil,
            operator_country: None,
            operator_branch: None,
            airframe_or_vessel_class: cls.map(str::to_string),
            origin: None,
            destination: None,
            vessel_type: None,
            info: String::new(),
            last_seen: Utc::now(),
        }
    }

    #[test]
    fn test_aar_tanker_pairing() {
        let mut st = AppState::new(crate::config::AppConfig::default());
        st.dvr.last_recorded_at = Some(Utc::now());
        st.upsert_target(make_air("TNK1", "LAGR11", 37.0, 35.0, 22000.0, Some("K35R"), true));
        st.upsert_target(make_air("FTR1", "VIPER1", 37.02, 35.02, 22200.0, Some("F16"), true));

        recompute_fusion_and_anomalies(&mut st);
        assert_eq!(st.aar_pairs.len(), 1);
        assert_eq!(st.aar_pairs[0].tanker_id, "TNK1");
        assert_eq!(st.aar_pairs[0].receiver_id, "FTR1");
        assert!(st.aar_pairs[0].is_locked);
        assert_eq!(st.track_anomalies.get("FTR1").map(String::as_str), Some("AAR-IKMAL"));
        assert!(st.alerts.iter().any(|a| a.message.contains("[AAR-IKMAL]")));
    }

    #[test]
    fn test_sts_transfer_correlation() {
        let mut st = AppState::new(crate::config::AppConfig::default());
        st.dvr.last_recorded_at = Some(Utc::now());

        let mut t1 = TargetTrack {
            id: "TANK1".to_string(),
            callsign: "SHADOW OIL 1".to_string(),
            domain: crate::types::Domain::Sea,
            geo: crate::types::GeoPoint::new(36.0, 28.0, Some(0.0)),
            alt_geom: None,
            speed_kts: Some(1.0),
            heading_deg: Some(0.0),
            vertical_rate_fpm: None,
            squawk: None,
            is_military: false,
            operator_country: None,
            operator_branch: None,
            airframe_or_vessel_class: None,
            origin: None,
            destination: None,
            vessel_type: Some("Tanker".to_string()),
            info: String::new(),
            last_seen: Utc::now(),
        };
        let mut t2 = t1.clone();
        t2.id = "TANK2".to_string();
        t2.callsign = "SHADOW OIL 2".to_string();
        t2.geo = crate::types::GeoPoint::new(36.002, 28.002, Some(0.0)); // ~0.28 km

        for k in 0..4 {
            t1.geo.lat = 36.0 + (k as f64) * 0.001;
            st.upsert_target(t1.clone());
        }
        st.upsert_target(t2);

        recompute_fusion_and_anomalies(&mut st);
        assert!(
            st.track_anomalies
                .get("TANK1")
                .is_some_and(|v| v.contains("STS-TRANSFER"))
        );
        assert!(st.alerts.iter().any(|a| a.message.contains("[STS-TRANSFER]")));
    }

    #[test]
    fn test_masint_explosion_and_recon_windows() {
        let mut st = AppState::new(crate::config::AppConfig::default());
        st.dvr.last_recorded_at = Some(Utc::now());
        st.station_lat = 41.0;
        st.station_lon = 29.0;

        st.upsert_earthquake(crate::types::Earthquake {
            id: "EQ-SHALLOW".to_string(),
            place: "Test Basin".to_string(),
            mag: 3.2,
            depth_km: 1.5,
            time: Utc::now(),
            lat: 35.0,
            lon: 35.0,
            url: String::new(),
        });
        st.upsert_fire(crate::types::FirmsFire {
            lat: 35.05,
            lon: 35.05,
            brightness: 360.0,
            confidence: "high".to_string(),
            acq_date: "2026-11-18".to_string(),
            acq_time: "1200".to_string(),
            satellite: "NOAA-20".to_string(),
        });

        st.satellites.push(crate::types::SatellitePass {
            norad_id: 39634,
            name: "SENTINEL-1A".to_string(),
            lat: 40.9,
            lon: 29.1,
            alt_km: 693.0,
            velocity_kms: 7.5,
            az_deg: 180.0,
            el_deg: 75.0,
            next_pass_secs: 0,
            pass_duration_secs: 580,
            ground_track: vec![(29.1, 40.9), (29.2, 41.2)],
        });
        st.satellites.push(crate::types::SatellitePass {
            norad_id: 56123,
            name: "STARLINK-6115".to_string(),
            lat: 41.0,
            lon: 29.0,
            alt_km: 550.0,
            velocity_kms: 7.5,
            az_deg: 90.0,
            el_deg: 80.0,
            next_pass_secs: 0,
            pass_duration_secs: 400,
            ground_track: vec![(29.0, 41.0)],
        });
        st.station_weather = Some(crate::types::WeatherPoint {
            name: "Station".to_string(),
            lat: 41.0,
            lon: 29.0,
            temp_c: 15.0,
            wind_kts: 10.0,
            wind_deg: 180.0,
            clouds_pct: 80,
            visibility_km: 10.0,
            condition: "Clouds".to_string(),
        });

        recompute_fusion_and_anomalies(&mut st);
        assert!(st.alerts.iter().any(|a| a.message.contains("[MASINT-PATLAMA]")));
        assert_eq!(st.recon_windows.len(), 1);
        assert_eq!(st.recon_windows[0].sensor_type, "SAR");
        assert!(st.recon_windows[0].cloud_blocked);
    }

    #[test]
    fn test_low_fast_anomaly_and_antimeridian_fusion_centroid() {
        let mut st = AppState::new(crate::config::AppConfig::default());
        st.dvr.last_recorded_at = Some(Utc::now());

        let mut lf = make_air("LF01", "STRIKE1", 36.0, 35.0, 1800.0, Some("F16"), true);
        lf.speed_kts = Some(460.0);
        lf.info = "[CENTCOM] FL18 [LOW-FAST]".to_string();
        st.upsert_target(lf);

        // Two independent signals straddling the antimeridian (+179.8 and -179.8)
        st.gps_jamming_zones
            .push((10.0, 179.8, 50.0, "PAC-JAM".to_string()));
        st.upsert_earthquake(crate::types::Earthquake {
            id: "PAC-EQ".to_string(),
            place: "Fiji".to_string(),
            mag: 5.5,
            depth_km: 15.0,
            time: Utc::now(),
            lat: 10.0,
            lon: -179.8,
            url: String::new(),
        });

        recompute_fusion_and_anomalies(&mut st);
        assert_eq!(
            st.track_anomalies.get("LF01").map(String::as_str),
            Some("LOW-FAST")
        );
        assert!(st
            .alerts
            .iter()
            .any(|a| a.domain == "HAVA-ANOMALI" && a.message.contains("LOW-FAST")));

        let pac = st
            .fusion_clusters
            .iter()
            .find(|c| c.domains.iter().any(|d| d == "EW-JAM"))
            .expect("antimeridian cluster");
        assert!(
            pac.lon.abs() > 179.0,
            "antimeridian centroid should stay near +-180, got {}",
            pac.lon
        );
    }
}
