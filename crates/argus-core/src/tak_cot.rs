//! ATAK Cursor-on-Target (CoT 2.0) XML & GeoJSON Tactical Export Helpers.

use crate::types::{AlertItem, Domain, TargetTrack, ThreatSeverity};
use chrono::{Duration, Utc};
use quick_xml::events::{BytesDecl, BytesEnd, BytesStart, BytesText, Event};
use quick_xml::Writer;
use std::io::Cursor;

fn cot_type_for_target(track: &TargetTrack) -> &'static str {
    match (track.domain, track.is_military) {
        (Domain::Air, true) => "a-u-A-M",
        (Domain::Air, false) => "a-n-A-C",
        (Domain::Sea, true) => "a-u-S-C",
        (Domain::Sea, false) => "a-n-S-X",
        (Domain::Space, _) => "a-n-P",
        (Domain::Conflict, _) => "a-h-G",
        (Domain::Cyber, _) | (Domain::Geo, _) | (Domain::News, _) => "b-m-p-s-p-loc",
    }
}

fn cot_type_for_alert(sev: ThreatSeverity) -> &'static str {
    match sev {
        ThreatSeverity::Emergency | ThreatSeverity::Critical => "b-a-o-tbl",
        ThreatSeverity::Warning => "b-a-o-can",
        ThreatSeverity::Advisory | ThreatSeverity::Low => "b-m-p-s-p-loc",
    }
}

fn write_text_elem<W: std::io::Write>(
    writer: &mut Writer<W>,
    tag: &str,
    text: &str,
) -> quick_xml::Result<()> {
    writer.write_event(Event::Start(BytesStart::new(tag)))?;
    writer.write_event(Event::Text(BytesText::new(text)))?;
    writer.write_event(Event::End(BytesEnd::new(tag)))?;
    Ok(())
}

/// Serializes a `TargetTrack` into standard ATAK Cursor-on-Target (CoT v2.0) XML.
pub fn target_to_cot_xml(track: &TargetTrack, stale_minutes: i64) -> String {
    let now = track.last_seen;
    let stale = now + Duration::minutes(stale_minutes.max(1));
    let time_str = now.format("%Y-%m-%dT%H:%M:%SZ").to_string();
    let stale_str = stale.format("%Y-%m-%dT%H:%M:%SZ").to_string();
    let lat_str = format!("{:.6}", track.geo.lat);
    let lon_str = format!("{:.6}", track.geo.lon);
    let hae_str = format!(
        "{:.1}",
        track.alt_geom.or(track.geo.alt_m).unwrap_or(0.0)
    );
    let course_str = format!("{:.1}", track.heading_deg.unwrap_or(0.0));
    let speed_mps_str = format!("{:.2}", track.speed_kts.unwrap_or(0.0) * 0.514_444);
    let uid = format!("ARGUS-{}", track.id);
    let cot_type = cot_type_for_target(track);

    let mut writer = Writer::new(Cursor::new(Vec::new()));
    let _ = writer.write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), None)));

    let mut ev = BytesStart::new("event");
    ev.push_attribute(("version", "2.0"));
    ev.push_attribute(("uid", uid.as_str()));
    ev.push_attribute(("type", cot_type));
    ev.push_attribute(("how", "m-g"));
    ev.push_attribute(("time", time_str.as_str()));
    ev.push_attribute(("start", time_str.as_str()));
    ev.push_attribute(("stale", stale_str.as_str()));
    let _ = writer.write_event(Event::Start(ev));

    let mut pt = BytesStart::new("point");
    pt.push_attribute(("lat", lat_str.as_str()));
    pt.push_attribute(("lon", lon_str.as_str()));
    pt.push_attribute(("hae", hae_str.as_str()));
    pt.push_attribute(("ce", "9999999.0"));
    pt.push_attribute(("le", "9999999.0"));
    let _ = writer.write_event(Event::Empty(pt));

    let _ = writer.write_event(Event::Start(BytesStart::new("detail")));

    let mut contact = BytesStart::new("contact");
    let cs = if track.callsign.trim().is_empty() {
        track.id.as_str()
    } else {
        track.callsign.as_str()
    };
    contact.push_attribute(("callsign", cs));
    let _ = writer.write_event(Event::Empty(contact));

    let mut trk = BytesStart::new("track");
    trk.push_attribute(("course", course_str.as_str()));
    trk.push_attribute(("speed", speed_mps_str.as_str()));
    let _ = writer.write_event(Event::Empty(trk));

    let remarks = format!(
        "ARGUS-OSINT domain={:?} mil={} class={} info={}",
        track.domain,
        track.is_military,
        track.airframe_or_vessel_class.as_deref().unwrap_or("-"),
        track.info
    );
    let _ = write_text_elem(&mut writer, "remarks", &remarks);

    let _ = writer.write_event(Event::End(BytesEnd::new("detail")));
    let _ = writer.write_event(Event::End(BytesEnd::new("event")));

    String::from_utf8(writer.into_inner().into_inner()).unwrap_or_default()
}

/// Serializes an `AlertItem` + coordinates into standard ATAK Cursor-on-Target (CoT v2.0) XML.
pub fn alert_to_cot_xml(alert: &AlertItem, lat: f64, lon: f64, stale_minutes: i64) -> String {
    let now = alert.timestamp;
    let stale = now + Duration::minutes(stale_minutes.max(1));
    let time_str = now.format("%Y-%m-%dT%H:%M:%SZ").to_string();
    let stale_str = stale.format("%Y-%m-%dT%H:%M:%SZ").to_string();
    let lat_str = format!("{:.6}", lat);
    let lon_str = format!("{:.6}", lon);
    let uid = format!(
        "ARGUS-ALERT-{}-{}",
        alert.target_id.as_deref().unwrap_or("GEN"),
        Utc::now().timestamp_millis()
    );
    let cot_type = cot_type_for_alert(alert.severity);

    let mut writer = Writer::new(Cursor::new(Vec::new()));
    let _ = writer.write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), None)));

    let mut ev = BytesStart::new("event");
    ev.push_attribute(("version", "2.0"));
    ev.push_attribute(("uid", uid.as_str()));
    ev.push_attribute(("type", cot_type));
    ev.push_attribute(("how", "m-g"));
    ev.push_attribute(("time", time_str.as_str()));
    ev.push_attribute(("start", time_str.as_str()));
    ev.push_attribute(("stale", stale_str.as_str()));
    let _ = writer.write_event(Event::Start(ev));

    let mut pt = BytesStart::new("point");
    pt.push_attribute(("lat", lat_str.as_str()));
    pt.push_attribute(("lon", lon_str.as_str()));
    pt.push_attribute(("hae", "0.0"));
    pt.push_attribute(("ce", "9999999.0"));
    pt.push_attribute(("le", "9999999.0"));
    let _ = writer.write_event(Event::Empty(pt));

    let _ = writer.write_event(Event::Start(BytesStart::new("detail")));
    let mut contact = BytesStart::new("contact");
    contact.push_attribute(("callsign", alert.domain.as_str()));
    let _ = writer.write_event(Event::Empty(contact));

    let remarks = format!("[{:?}] {}", alert.severity, alert.message);
    let _ = write_text_elem(&mut writer, "remarks", &remarks);

    let _ = writer.write_event(Event::End(BytesEnd::new("detail")));
    let _ = writer.write_event(Event::End(BytesEnd::new("event")));

    String::from_utf8(writer.into_inner().into_inner()).unwrap_or_default()
}

/// Exports a slice of `TargetTrack`s as a valid GeoJSON `FeatureCollection` string.
pub fn targets_to_geojson(targets: &[TargetTrack]) -> String {
    let features: Vec<serde_json::Value> = targets
        .iter()
        .filter(|t| t.geo.lat.is_finite() && t.geo.lon.is_finite())
        .map(|t| {
            let mut coords = vec![serde_json::json!(t.geo.lon), serde_json::json!(t.geo.lat)];
            if let Some(alt) = t.alt_geom.or(t.geo.alt_m).filter(|a| a.is_finite()) {
                coords.push(serde_json::json!(alt));
            }
            serde_json::json!({
                "type": "Feature",
                "id": t.id,
                "geometry": {
                    "type": "Point",
                    "coordinates": coords,
                },
                "properties": {
                    "id": t.id,
                    "callsign": t.callsign,
                    "domain": format!("{:?}", t.domain),
                    "is_military": t.is_military,
                    "speed_kts": t.speed_kts,
                    "heading_deg": t.heading_deg,
                    "alt_baro_m": t.geo.alt_m,
                    "alt_geom_m": t.alt_geom,
                    "squawk": t.squawk,
                    "class": t.airframe_or_vessel_class,
                    "vessel_type": t.vessel_type,
                    "last_seen": t.last_seen.to_rfc3339(),
                }
            })
        })
        .collect();

    serde_json::to_string_pretty(&serde_json::json!({
        "type": "FeatureCollection",
        "features": features,
    }))
    .unwrap_or_else(|_| "{\"type\":\"FeatureCollection\",\"features\":[]}".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::GeoPoint;

    #[test]
    fn test_cot_xml_and_geojson_export() {
        let track = TargetTrack {
            id: "AE0411".into(),
            callsign: "FORTE11".into(),
            domain: Domain::Air,
            geo: GeoPoint::new(43.1, 32.5, Some(16000.0)),
            alt_geom: Some(16020.0),
            speed_kts: Some(320.0),
            heading_deg: Some(90.0),
            vertical_rate_fpm: None,
            squawk: None,
            is_military: true,
            operator_country: Some("USA".into()),
            operator_branch: Some("USAF".into()),
            airframe_or_vessel_class: Some("RQ-4B".into()),
            origin: None,
            destination: None,
            vessel_type: None,
            info: "Black Sea ISR".into(),
            last_seen: Utc::now(),
        };

        let xml = target_to_cot_xml(&track, 10);
        assert!(xml.contains("<event version=\"2.0\""));
        assert!(xml.contains("uid=\"ARGUS-AE0411\""));
        assert!(xml.contains("type=\"a-u-A-M\""));
        assert!(xml.contains("how=\"m-g\""));
        assert!(xml.contains("callsign=\"FORTE11\""));

        let alert = AlertItem {
            timestamp: Utc::now(),
            domain: "HAVA".into(),
            severity: ThreatSeverity::Critical,
            message: "Test <Alert> & CoT".into(),
            target_id: Some("AE0411".into()),
        };
        let alert_xml = alert_to_cot_xml(&alert, 41.0, 29.0, 15);
        assert!(alert_xml.contains("<event version=\"2.0\""));
        assert!(alert_xml.contains("how=\"m-g\""));
        assert!(alert_xml.contains("&lt;Alert&gt; &amp; CoT"));

        let gj = targets_to_geojson(&[track]);
        let parsed: serde_json::Value = serde_json::from_str(&gj).unwrap();
        assert_eq!(parsed["type"], "FeatureCollection");
        assert_eq!(parsed["features"][0]["properties"]["callsign"], "FORTE11");
    }
}
