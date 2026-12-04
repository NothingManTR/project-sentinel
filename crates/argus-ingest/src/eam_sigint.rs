use argus_core::state::AppState;
use argus_core::types::EamMessage;
use chrono::{DateTime, NaiveDateTime, Utc};
use parking_lot::RwLock;
use serde::Deserialize;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::time::sleep;

#[derive(Deserialize)]
struct EamWatchResponse {
    data: Option<Vec<EamWatchItem>>,
}

#[derive(Deserialize)]
struct EamWatchItem {
    #[serde(rename = "type", default)]
    msg_type: String,
    #[serde(default)]
    sender: String,
    #[serde(default)]
    time: String,
    #[serde(default)]
    message: String,
}

/// eam.watch üzerinden doğrulanmış gerçek HFGCS EAM mesajlarını çeker
async fn fetch_live_eams(
    client: &reqwest::Client,
    current_snr_db: f32,
) -> anyhow::Result<Vec<EamMessage>> {
    let url = "https://eam.watch/api/messages";
    let resp = client.get(url).send().await?;
    if !resp.status().is_success() {
        anyhow::bail!("eam.watch HTTP {}", resp.status());
    }

    let body = resp.json::<EamWatchResponse>().await?;

    let mut messages = Vec::new();

    if let Some(items) = body.data {
        for item in items {
            let content = item.message.trim().to_string();
            if content.is_empty() {
                continue;
            }

            let parsed_ts = NaiveDateTime::parse_from_str(item.time.trim(), "%Y-%m-%d %H:%M:%S")
                .map(|ndt| ndt.and_utc())
                .or_else(|_| DateTime::parse_from_rfc3339(item.time.trim()).map(|dt| dt.with_timezone(&Utc)));
            let timestamp = parsed_ts.unwrap_or_else(|_| Utc::now());

            let is_flash = item.msg_type.to_uppercase().contains("SKYKING")
                || content.to_uppercase().contains("SKYKING")
                || content.to_uppercase().contains("DO NOT ANSWER");

            let station = if item.sender.is_empty() {
                "HFGCS GLOBAL".to_string()
            } else {
                item.sender.to_uppercase()
            };

            let preamble = if is_flash {
                "SKYKING".to_string()
            } else if !item.msg_type.is_empty() {
                item.msg_type.to_uppercase()
            } else {
                station.clone()
            };

            let length_chars = content.chars().count();
            messages.push(EamMessage {
                timestamp,
                frequency_khz: 11175.0,
                mode: "USB".to_string(),
                preamble,
                length_chars,
                content,
                auth_station: station,
                raw_signal_snr_db: current_snr_db,
                is_flash_override: is_flash,
            });
        }
    }

    Ok(messages)
}

/// Gerçek HFGCS EAM API dinleyicisi (Sahte şelale üretimi kaldırıldı; şelale kiwisdr.rs gerçek DFT'den beslenir)
pub async fn start_sigint_worker(state: Arc<RwLock<AppState>>) {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(6))
        .user_agent("SentinelSIGINT/2.0")
        .build()
        .unwrap_or_default();

    loop {
        let current_snr = {
            let st = state.read();
            (st.sdr_rssi_dbm + 120.0).max(0.0)
        };
        let t0 = Instant::now();
        match fetch_live_eams(&client, current_snr).await {
            Ok(live_eams) => {
                let cnt = live_eams.len();
                let mut st = state.write();
                for msg in live_eams {
                    if !st.eam_messages.iter().any(|m| {
                        m.content == msg.content
                            && m.auth_station == msg.auth_station
                            && (m.timestamp - msg.timestamp).num_seconds().abs() < 120
                    }) {
                        st.eam_messages.push(msg);
                        st.total_events_received += 1;
                    }
                }
                st.record_feed_ok("HFGCS EAM", t0.elapsed().as_millis() as u64, cnt);
            }
            Err(e) => {
                state.write().record_feed_err(
                    "HFGCS EAM",
                    e.to_string(),
                    t0.elapsed().as_millis() as u64,
                );
            }
        }
        sleep(Duration::from_secs(30)).await;
    }
}
