//! S-3: APRS-IS & Open Glider Network (OGN) Canlı TCP Akışı
//! Kara araçları, arama-kurtarma (SAR), amatör telsiz istasyonları, planörler, helikopterler ve FLARM/FANET İHA'ları.
//! %100 Ücretsiz, Sıfır Anahtar (salt-okunur `user N0CALL pass -1` protokolü).

use argus_core::state::AppState;
use argus_core::types::AprsTrack;
use chrono::Utc;
use parking_lot::RwLock;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::time::{sleep, timeout, Duration};

pub async fn run_aprs_ogn_stream(
    host_port: &'static str,
    source_tag: &'static str,
    feed_name: &'static str,
    state: Arc<RwLock<AppState>>,
) {
    loop {
        let (c_lat, c_lon) = {
            let st = state.read();
            (st.station_lat, st.station_lon)
        };

        let conn = timeout(Duration::from_secs(10), TcpStream::connect(host_port)).await;
        match conn {
            Ok(Ok(stream)) => {
                let (reader, mut writer) = stream.into_split();
                // Bölgesel 1500 km yarıçap filtresi (hafif bant genişliği)
                let login = format!(
                    "user N0CALL pass -1 vers ProjectSentinel 1.0 filter r/{:.2}/{:.2}/1500\r\n",
                    c_lat, c_lon
                );
                if !matches!(
                    timeout(Duration::from_secs(10), writer.write_all(login.as_bytes())).await,
                    Ok(Ok(()))
                ) {
                    state
                        .write()
                        .record_feed_err(feed_name, "TCP giris hatasi", 0);
                    sleep(Duration::from_secs(20)).await;
                    continue;
                }
                {
                    let mut st = state.write();
                    let cnt = st.aprs_tracks.iter().filter(|t| t.source == source_tag).count();
                    st.record_feed_ok(feed_name, 0, cnt);
                }

                let mut buf_reader = BufReader::new(reader);
                let mut raw_line = Vec::with_capacity(256);
                let mut pkt_count = 0usize;
                loop {
                    raw_line.clear();
                    match timeout(
                        Duration::from_secs(45),
                        (&mut buf_reader).take(4096).read_until(b'\n', &mut raw_line),
                    )
                    .await
                    {
                        Ok(Ok(0)) => break,
                        Ok(Ok(_)) => {
                            let line = String::from_utf8_lossy(&raw_line);
                            let line = line.trim_end_matches(&['\r', '\n'][..]);
                            if let Some(track) = parse_aprs_line(line, source_tag) {
                                pkt_count += 1;
                                let mut st = state.write();
                                let cs = track.callsign.clone();
                                st.aprs_tracks.upsert_by(track, |existing| existing.callsign == cs);
                                if pkt_count.is_multiple_of(15) {
                                    st.total_events_received += 15;
                                    let n = st.aprs_tracks.iter().filter(|t| t.source == source_tag).count();
                                    st.record_feed_ok(feed_name, 0, n);
                                }
                            }
                        }
                        Ok(Err(_)) => break,
                        Err(_) => {
                            // Keepalive
                            if !matches!(
                                timeout(Duration::from_secs(10), writer.write_all(b"# keepalive\r\n")).await,
                                Ok(Ok(()))
                            ) {
                                break;
                            }
                        }
                    }
                }
            }
            Ok(Err(e)) => {
                state
                    .write()
                    .record_feed_err(feed_name, format!("TCP: {}", e), 0);
            }
            Err(_) => {
                state
                    .write()
                    .record_feed_err(feed_name, "TCP zaman asimi", 0);
            }
        }
        sleep(Duration::from_secs(25)).await;
    }
}

/// Standart APRS-IS / OGN TNC2 paketinden konum, sembol, hız, yön ve irtifa çıkarır
/// Örnek: `FLR3E1234>APRS,qAS,LTFM:/123456h4105.25N/02902.50E'120/065/A=004500 id053E1234`
pub fn parse_aprs_line(line: &str, source_tag: &str) -> Option<AprsTrack> {
    if line.is_empty() || line.starts_with('#') {
        return None;
    }
    let (header, body) = line.split_once(':')?;
    let callsign = header.split('>').next()?.trim();
    if callsign.is_empty() || callsign.len() > 16 {
        return None;
    }

    // Konum başlangıcını bul (!, =, /, @) — UTF-8 sınır güvenliği için .get() kullanılır
    let first = body.as_bytes().first().copied()?;
    let pos_slice = match first {
        b'!' | b'=' => body.get(1..)?,
        b'/' | b'@' => body.get(8..)?,
        _ => return None,
    };

    // Uncompressed APRS format: DDMM.mmN/DDDMM.mmE<sym> (en az 19 ASCII bayt)
    let lat_str = pos_slice.get(0..8)?;
    let sym_table = *pos_slice.as_bytes().get(8)? as char;
    let lon_str = pos_slice.get(9..18)?;
    let sym_code = *pos_slice.as_bytes().get(18)? as char;

    let lat = parse_aprs_lat(lat_str)?;
    let lon = parse_aprs_lon(lon_str)?;
    if lat == 0.0 && lon == 0.0 {
        return None;
    }
    let rest = pos_slice.get(19..)?;

    // Opsiyonel CSE/SPD (örn. `120/065`)
    let mut heading_deg = None;
    let mut speed_kts = None;
    if rest.as_bytes().get(3) == Some(&b'/') {
        if let (Some(h_s), Some(s_s)) = (rest.get(0..3), rest.get(4..7)) {
            if let (Ok(hdg), Ok(spd)) = (h_s.parse::<f64>(), s_s.parse::<f64>()) {
                if (0.0..=360.0).contains(&hdg) && (0.0..1200.0).contains(&spd) {
                    heading_deg = Some(hdg);
                    speed_kts = Some(spd);
                }
            }
        }
    }

    // Opsiyonel İrtifa `/A=004500` (feet -> metre)
    let alt_m = rest.find("/A=").and_then(|idx| {
        let s = rest.get(idx + 3..idx + 9)?;
        let ft: f64 = s.parse().ok()?;
        if !ft.is_finite() || !(-1500.0..=200_000.0).contains(&ft) {
            return None;
        }
        Some(ft * 0.3048)
    });

    let kind = classify_aprs_kind(source_tag, sym_table, sym_code, rest);
    let comment = rest
        .chars()
        .filter(|c| !c.is_control())
        .take(64)
        .collect::<String>()
        .trim()
        .to_string();

    Some(AprsTrack {
        callsign: callsign.to_string(),
        source: source_tag.to_string(),
        kind: kind.to_string(),
        lat,
        lon,
        alt_m,
        speed_kts,
        heading_deg,
        comment,
        last_seen: Utc::now(),
    })
}

fn parse_aprs_lat(s: &str) -> Option<f64> {
    let hemi = s.as_bytes().get(7).copied()? as char;
    if hemi != 'N' && hemi != 'S' {
        return None;
    }
    let deg: f64 = s.get(0..2)?.parse().ok()?;
    let min: f64 = s.get(2..7)?.parse().ok()?;
    if !(0.0..=90.0).contains(&deg) || !(0.0..60.0).contains(&min) {
        return None;
    }
    let val = deg + min / 60.0;
    if !val.is_finite() || val > 90.0 {
        return None;
    }
    Some(if hemi == 'S' { -val } else { val })
}

fn parse_aprs_lon(s: &str) -> Option<f64> {
    let hemi = s.as_bytes().get(8).copied()? as char;
    if hemi != 'E' && hemi != 'W' {
        return None;
    }
    let deg: f64 = s.get(0..3)?.parse().ok()?;
    let min: f64 = s.get(3..8)?.parse().ok()?;
    if !(0.0..=180.0).contains(&deg) || !(0.0..60.0).contains(&min) {
        return None;
    }
    let val = deg + min / 60.0;
    if !val.is_finite() || val > 180.0 {
        return None;
    }
    Some(if hemi == 'W' { -val } else { val })
}

fn classify_aprs_kind(source: &str, _table: char, code: char, comment: &str) -> &'static str {
    if source == "OGN" {
        return match code {
            'g' | '\'' | '^' => "IHA/FLARM",
            'X' => "HELI/OGN",
            'O' => "BALON/OGN",
            _ => "HAVA/OGN",
        };
    }
    let up = comment.to_uppercase();
    if up.contains("SAR") || up.contains("EMERG") || up.contains("RESCUE") || code == '+' {
        return "SAR/ACIL";
    }
    match code {
        '>' | 'k' | 'u' | 'v' | 'j' => "ARAC",
        '\'' | '^' | 'X' => "HAVA",
        's' | 'Y' => "DENIZ",
        '_' => "METEO",
        'O' => "BALON",
        _ => "ISTASYON",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_aprs_and_ogn_packets() {
        let ogn = "FLR3E1234>APRS,qAS,LTFM:/123456h4106.00N/02903.00E'120/065/A=004500 id053E1234";
        let t = parse_aprs_line(ogn, "OGN").expect("OGN packet");
        assert_eq!(t.callsign, "FLR3E1234");
        assert_eq!(t.kind, "IHA/FLARM");
        assert!((t.lat - 41.1).abs() < 1e-4);
        assert!((t.lon - 29.05).abs() < 1e-4);
        assert_eq!(t.heading_deg, Some(120.0));
        assert_eq!(t.speed_kts, Some(65.0));
        assert!(t.alt_m.unwrap() > 1300.0 && t.alt_m.unwrap() < 1400.0);

        let car = "TA1XYZ-9>APDR16,TCPIP*:!4059.40N/02858.20E>090/032 Mobile SAR Unit";
        let t2 = parse_aprs_line(car, "APRS").expect("APRS car");
        assert_eq!(t2.kind, "SAR/ACIL");
        assert_eq!(t2.speed_kts, Some(32.0));

        // Cok-baytli UTF-8 iceren bozuk/sikistirilmis paketler asla panic atmamali
        assert!(parse_aprs_line("TA2ABC>APRS:!4100.00°N/02900.00°E test", "APRS").is_none());
        assert!(parse_aprs_line("TA2ABC>APRS:/12345°h4100.00N/02900.00E>", "APRS").is_none());
        assert!(parse_aprs_line("TA2ABC>APRS:!4100.00N/02900.00ğ>12°/034", "APRS").is_none());
    }
}
