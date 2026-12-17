//! Faz 3: Yerel RTL-SDR / dump1090 / readsb / tar1090 (`aircraft.json`) Alıcı Desteği
//! Kullanıcı `config.toml` içinde `local_adsb_url = "http://127.0.0.1:8080/data/aircraft.json"`
//! (veya `ARGUS_LOCAL_ADSB_URL`) tanımlarsa yerel SDR anteninden gelen uçakları 0 gecikmeyle birleştirir.

use argus_core::types::{Domain, GeoPoint, TargetTrack};
use chrono::Utc;
use reqwest::Client;
use serde_json::Value;
use std::time::Duration;

pub async fn fetch_local_adsb_tracks(
    client: &Client,
    url: &str,
) -> anyhow::Result<Vec<TargetTrack>> {
    let resp = client
        .get(url)
        .timeout(Duration::from_secs(4))
        .send()
        .await?;
    if !resp.status().is_success() {
        anyhow::bail!("Local ADS-B HTTP {}", resp.status());
    }
    let raw = crate::read_text_limited(resp, 4 * 1024 * 1024).await?;
    Ok(parse_dump1090_aircraft_json(&raw))
}

pub fn parse_dump1090_aircraft_json(raw: &str) -> Vec<TargetTrack> {
    let Ok(v) = serde_json::from_str::<Value>(raw) else {
        return Vec::new();
    };
    let Some(arr) = v.get("aircraft").and_then(|a| a.as_array()) else {
        return Vec::new();
    };
    let now = Utc::now();
    let mut out = Vec::new();
    for ac in arr {
        let Some(hex) = ac.get("hex").and_then(|x| x.as_str()).map(|s| s.trim().to_uppercase()) else {
            continue;
        };
        if hex.is_empty() {
            continue;
        }
        let (Some(lat), Some(lon)) = (
            ac.get("lat").and_then(|x| x.as_f64()),
            ac.get("lon").and_then(|x| x.as_f64()),
        ) else {
            continue;
        };
        if !lat.is_finite()
            || !lon.is_finite()
            || !(-85.0..=85.0).contains(&lat)
            || !(-180.0..=180.0).contains(&lon)
        {
            continue;
        }
        let callsign = ac
            .get("flight")
            .and_then(|x| x.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| hex.clone());
        let alt_baro_ft = ac.get("alt_baro").and_then(|x| x.as_f64());
        let alt_geom_ft = ac.get("alt_geom").and_then(|x| x.as_f64());
        let alt_ft = alt_baro_ft.or(alt_geom_ft);
        let alt_m = alt_ft.map(|ft| ft * 0.3048);
        let alt_geom = alt_geom_ft.map(|ft| ft * 0.3048);
        let gs = ac.get("gs").and_then(|x| x.as_f64());
        let track_deg = ac.get("track").and_then(|x| x.as_f64());
        let vrate = ac
            .get("baro_rate")
            .and_then(|x| x.as_f64())
            .or_else(|| ac.get("geom_rate").and_then(|x| x.as_f64()));
        let squawk = ac
            .get("squawk")
            .and_then(|x| x.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let rssi = ac
            .get("rssi")
            .and_then(|x| x.as_f64())
            .map(|r| format!(" RSSI:{:.1}dBFS", r))
            .unwrap_or_default();
        let db_flags = ac.get("dbFlags").and_then(|x| x.as_u64()).unwrap_or(0);
        let is_mil = (db_flags & 1) != 0;

        out.push(TargetTrack {
            id: hex,
            callsign,
            domain: Domain::Air,
            geo: GeoPoint::new(lat, lon, alt_m),
            alt_geom,
            speed_kts: gs,
            heading_deg: track_deg,
            vertical_rate_fpm: vrate,
            squawk,
            is_military: is_mil,
            operator_country: None,
            operator_branch: if is_mil { Some("MIL-SDR".to_string()) } else { None },
            airframe_or_vessel_class: ac.get("t").and_then(|x| x.as_str()).map(|s| s.to_string()),
            origin: None,
            destination: None,
            vessel_type: None,
            info: format!("[LOCAL-SDR]{}", rssi),
            last_seen: now,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_dump1090_aircraft_json() {
        let sample = r#"{"now":1700000000,"aircraft":[
            {"hex":"4ba9c1","flight":"THY123 ","lat":41.05,"lon":28.95,"alt_baro":18000,"gs":385.2,"track":115.0,"baro_rate":1200,"squawk":"2314","rssi":-8.4,"t":"A321"},
            {"hex":"ae1234","flight":"RCH01","lat":37.01,"lon":35.42,"alt_baro":32000,"gs":440.0,"track":270.0,"dbFlags":1}
        ]}"#;
        let tracks = parse_dump1090_aircraft_json(sample);
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[0].callsign, "THY123");
        assert!(tracks[0].info.contains("[LOCAL-SDR]"));
        assert!(tracks[1].is_military);
    }
}
