//! S-6: Reverse Beacon Network (RBN) Canlı HF Kısa Dalga Radyo Yayılım Akışı
//! %100 Ücretsiz, Sıfır Anahtar (`telnet.reversebeacon.net:7000`)

use argus_core::state::AppState;
use argus_core::types::HfPropagationSpot;
use chrono::Utc;
use parking_lot::RwLock;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::time::{sleep, timeout, Duration};

pub async fn run_rbn_hf_propagation(state: Arc<RwLock<AppState>>) {
    let addr = "telnet.reversebeacon.net:7000";
    loop {
        let conn = timeout(Duration::from_secs(12), TcpStream::connect(addr)).await;
        match conn {
            Ok(Ok(stream)) => {
                let (reader, mut writer) = stream.into_split();
                // Salt-okunur dinleyici girişi
                if !matches!(
                    timeout(Duration::from_secs(10), writer.write_all(b"N0CALL\r\n")).await,
                    Ok(Ok(()))
                ) {
                    state
                        .write()
                        .record_feed_err("RBN HF Propagation", "TCP giris hatasi", 0);
                    sleep(Duration::from_secs(30)).await;
                    continue;
                }
                {
                    let mut st = state.write();
                    let cnt = st.hf_prop_spots.len();
                    st.record_feed_ok("RBN HF Propagation", 0, cnt);
                }

                let mut buf_reader = BufReader::new(reader);
                let mut raw_line = Vec::with_capacity(256);
                let mut seen = 0usize;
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
                            if let Some(spot) = parse_rbn_spot(line) {
                                seen += 1;
                                let mut st = state.write();
                                st.hf_prop_spots.push(spot);
                                if seen.is_multiple_of(15) {
                                    st.total_events_received += 1;
                                    let cnt = st.hf_prop_spots.len();
                                    st.record_feed_ok("RBN HF Propagation", 0, cnt);
                                }
                            }
                        }
                        Ok(Err(e)) => {
                            state
                                .write()
                                .record_feed_err("RBN HF Propagation", format!("TCP okuma: {}", e), 0);
                            break;
                        }
                        Err(_) => break,
                    }
                }
            }
            Ok(Err(e)) => {
                state
                    .write()
                    .record_feed_err("RBN HF Propagation", format!("TCP: {}", e), 0);
            }
            Err(_) => {
                state
                    .write()
                    .record_feed_err("RBN HF Propagation", "TCP zaman asimi", 0);
            }
        }
        sleep(Duration::from_secs(30)).await;
    }
}

/// Örnek RBN DX spot satırı:
/// `DX de HA6PX-#:   14025.0  TA1ABC       CW    18 dB  26 WPM  CQ      1234Z`
pub fn parse_rbn_spot(line: &str) -> Option<HfPropagationSpot> {
    let after_de = line.strip_prefix("DX de ")?;
    let (spotter_raw, rest) = after_de.split_once(':')?;
    let spotter = spotter_raw.trim().to_string();
    if spotter.is_empty() {
        return None;
    }
    let parts: Vec<&str> = rest.split_whitespace().collect();
    if parts.len() < 4 {
        return None;
    }
    let freq_khz: f64 = parts[0].parse().ok()?;
    if !freq_khz.is_finite() || freq_khz <= 0.0 {
        return None;
    }
    let dx_call = parts[1].to_string();
    let mode = parts[2].to_string();

    let mut snr_db = 0i32;
    let mut wpm = 0u16;
    for w in parts.windows(2) {
        if w[1].eq_ignore_ascii_case("dB") {
            if let Ok(v) = w[0].parse::<i32>() {
                snr_db = v;
            }
        } else if w[1].eq_ignore_ascii_case("WPM") {
            if let Ok(v) = w[0].parse::<u16>() {
                wpm = v;
            }
        }
    }

    Some(HfPropagationSpot {
        timestamp: Utc::now(),
        spotter,
        dx_call,
        freq_khz,
        band: freq_to_band(freq_khz).to_string(),
        snr_db,
        wpm,
        mode,
    })
}

fn freq_to_band(khz: f64) -> &'static str {
    if khz < 2200.0 {
        "160m"
    } else if khz < 4200.0 {
        "80m"
    } else if khz < 6000.0 {
        "60m"
    } else if khz < 8000.0 {
        "40m"
    } else if khz < 11000.0 {
        "30m"
    } else if khz < 15000.0 {
        "20m"
    } else if khz < 19000.0 {
        "17m"
    } else if khz < 22000.0 {
        "15m"
    } else if khz < 26000.0 {
        "12m"
    } else if khz < 30000.0 {
        "10m"
    } else {
        "VHF"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_rbn_spot_line() {
        let line = "DX de HA6PX-#:   14025.0  TA1ABC       CW    18 dB  26 WPM  CQ      1234Z";
        let spot = parse_rbn_spot(line).expect("rbn spot");
        assert_eq!(spot.spotter, "HA6PX-#");
        assert_eq!(spot.dx_call, "TA1ABC");
        assert_eq!(spot.band, "20m");
        assert_eq!(spot.snr_db, 18);
        assert_eq!(spot.wpm, 26);

        // Uzun spotter çağrı kodunda `:` ile frekans bitişik gelebilir
        let compact = "DX de VE3NEA-1#:7025.5  LZ1AA  CW  12 dB  22 WPM  CQ  1235Z";
        let spot2 = parse_rbn_spot(compact).expect("compact rbn spot");
        assert_eq!(spot2.spotter, "VE3NEA-1#");
        assert_eq!(spot2.dx_call, "LZ1AA");
        assert_eq!(spot2.band, "40m");
    }
}
