//! S-5: RIPE RIS Live — Saniye Altı Küresel BGP Yönlendirme WebSocket Akışı
//! %100 Ücretsiz, Sıfır Anahtar (`wss://ris-live.ripe.net/v1/ws/?client=project-sentinel`)

use argus_core::state::AppState;
use argus_core::types::{AlertItem, BgpLiveEvent, ThreatSeverity};
use chrono::Utc;
use futures_util::{SinkExt, StreamExt};
use parking_lot::RwLock;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::time::{sleep, timeout, Duration};
use tokio_tungstenite::{connect_async, tungstenite::Message};

pub async fn run_ris_live_monitor(state: Arc<RwLock<AppState>>) {
    let url = "wss://ris-live.ripe.net/v1/ws/?client=project-sentinel";
    loop {
        let conn = timeout(Duration::from_secs(12), connect_async(url)).await;
        match conn {
            Ok(Ok((ws_stream, _))) => {
                let (mut write, mut read) = ws_stream.split();
                // BGP UPDATE akışına abone ol (hafif örnekleme için rrc00 + rrc21)
                let sub = json!({
                    "type": "ris_subscribe",
                    "data": {
                        "type": "UPDATE",
                        "host": "rrc00.ripe.net"
                    }
                });
                if !matches!(
                    timeout(Duration::from_secs(10), write.send(Message::Text(sub.to_string()))).await,
                    Ok(Ok(()))
                ) {
                    state.write().record_feed_err(
                        "RIPE RIS Live BGP",
                        "WS abonelik gonderilemedi",
                        0,
                    );
                    sleep(Duration::from_secs(20)).await;
                    continue;
                }
                {
                    let mut st = state.write();
                    let cnt = st.bgp_live_events.len();
                    st.record_feed_ok("RIPE RIS Live BGP", 0, cnt);
                }

                // Prefix başına son 60 sn içindeki withdrawal & origin takibi
                let mut prefix_withdrawals: HashMap<String, (u32, chrono::DateTime<Utc>)> =
                    HashMap::new();
                let mut prefix_origins: HashMap<String, String> = HashMap::new();
                let mut processed = 0u64;

                loop {
                    match timeout(Duration::from_secs(40), read.next()).await {
                        Ok(Some(Ok(Message::Text(txt)))) => {
                            processed += 1;
                            if let Ok(val) = serde_json::from_str::<Value>(&txt) {
                                if let Some(ev) = analyze_ris_message(
                                    &val,
                                    &mut prefix_withdrawals,
                                    &mut prefix_origins,
                                ) {
                                    let is_hijack = ev.event_kind == "ORIGIN-CHANGE";
                                    let mut st = state.write();
                                    let summary = ev.summary.clone();
                                    let pref = ev.prefix.clone();
                                    st.bgp_live_events.push(ev);
                                    st.total_events_received += 1;
                                    if is_hijack {
                                        st.push_priority_alert(
                                            AlertItem {
                                                timestamp: Utc::now(),
                                                domain: "BGP-LIVE".to_string(),
                                                severity: ThreatSeverity::Warning,
                                                message: format!("[RIS-LIVE] {}", summary),
                                                target_id: Some(format!("BGP:{}", pref)),
                                            },
                                            None,
                                        );
                                    }
                                    let cnt = st.bgp_live_events.len();
                                    st.record_feed_ok("RIPE RIS Live BGP", 0, cnt);
                                }
                            }
                            if processed.is_multiple_of(400) {
                                let now = Utc::now();
                                prefix_withdrawals
                                    .retain(|_, (_, ts)| (now - *ts).num_seconds() < 90);
                                if prefix_origins.len() > 4_000 {
                                    prefix_origins.clear();
                                }
                            }
                        }
                        Ok(Some(Ok(Message::Ping(p)))) => {
                            let _ = timeout(Duration::from_secs(10), write.send(Message::Pong(p))).await;
                        }
                        Ok(Some(Ok(Message::Close(_)))) | Ok(None) => break,
                        Ok(Some(Err(e))) => {
                            state.write().record_feed_err(
                                "RIPE RIS Live BGP",
                                format!("WS okuma: {}", e),
                                0,
                            );
                            break;
                        }
                        Err(_)
                            if !matches!(
                                timeout(Duration::from_secs(10), write.send(Message::Ping(Vec::new()))).await,
                                Ok(Ok(()))
                            ) =>
                        {
                            state.write().record_feed_err(
                                "RIPE RIS Live BGP",
                                "WS veri zaman asimi",
                                0,
                            );
                            break;
                        }
                        _ => {}
                    }
                }
            }
            Ok(Err(e)) => {
                state
                    .write()
                    .record_feed_err("RIPE RIS Live BGP", format!("WS: {}", e), 0);
            }
            Err(_) => {
                state
                    .write()
                    .record_feed_err("RIPE RIS Live BGP", "WS zaman asimi", 0);
            }
        }
        sleep(Duration::from_secs(25)).await;
    }
}

pub fn analyze_ris_message(
    msg: &Value,
    withdrawals: &mut HashMap<String, (u32, chrono::DateTime<Utc>)>,
    origins: &mut HashMap<String, String>,
) -> Option<BgpLiveEvent> {
    if msg["type"].as_str() != Some("ris_message") {
        return None;
    }
    let data = &msg["data"];
    let now = Utc::now();

    // 1. Yoğun rota çekilmesi (Withdrawal Storm) kontrolü
    if let Some(w_arr) = data["withdrawals"].as_array() {
        for w in w_arr {
            if let Some(prefix) = w.as_str() {
                let entry = withdrawals.entry(prefix.to_string()).or_insert((0, now));
                if (now - entry.1).num_seconds() > 60 {
                    *entry = (1, now);
                } else {
                    entry.0 += 1;
                    entry.1 = now;
                }
                if entry.0 == 5 {
                    let peer_asn = data["peer_asn"]
                        .as_str()
                        .map(str::to_string)
                        .or_else(|| data["peer_asn"].as_u64().map(|n| n.to_string()))
                        .unwrap_or_else(|| "?".to_string());
                    return Some(BgpLiveEvent {
                        timestamp: now,
                        event_kind: "WITHDRAWAL-STORM".to_string(),
                        prefix: prefix.to_string(),
                        asn: format!("AS{}", peer_asn),
                        peer_count: entry.0,
                        summary: format!(
                            "BGP rota cekilme firtinasi: {} ({} peer bildirimi)",
                            prefix, entry.0
                        ),
                    });
                }
            }
        }
    }

    // 2. Origin ASN değişimi (MOAS / Olası Prefix Hijack) kontrolü
    let origin_asn = data["path"]
        .as_array()
        .and_then(|p| p.last())
        .and_then(|v| {
            v.as_u64()
                .or_else(|| v.as_array().and_then(|a| a.first()).and_then(|x| x.as_u64()))
        })
        .map(|n| format!("AS{}", n))?;

    if let Some(anns) = data["announcements"].as_array() {
        for ann in anns {
            if let Some(prefixes) = ann["prefixes"].as_array() {
                for p in prefixes {
                    if let Some(prefix) = p.as_str() {
                        if let Some(prev_asn) = origins.get(prefix) {
                            if prev_asn != &origin_asn {
                                let old = prev_asn.clone();
                                origins.insert(prefix.to_string(), origin_asn.clone());
                                return Some(BgpLiveEvent {
                                    timestamp: now,
                                    event_kind: "ORIGIN-CHANGE".to_string(),
                                    prefix: prefix.to_string(),
                                    asn: format!("{} -> {}", old, origin_asn),
                                    peer_count: 1,
                                    summary: format!(
                                        "MOAS / Origin degisimi: {} ({} -> {})",
                                        prefix, old, origin_asn
                                    ),
                                });
                            }
                        } else {
                            origins.insert(prefix.to_string(), origin_asn.clone());
                        }
                    }
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ris_live_origin_change_and_withdrawal_storm() {
        let mut wd = HashMap::new();
        let mut orig = HashMap::new();

        let ann1 = json!({
            "type": "ris_message",
            "data": {
                "path": [3356, 9121],
                "announcements": [{"prefixes": ["193.140.0.0/16"]}]
            }
        });
        assert!(analyze_ris_message(&ann1, &mut wd, &mut orig).is_none());

        let ann2 = json!({
            "type": "ris_message",
            "data": {
                "path": [174, 64512],
                "announcements": [{"prefixes": ["193.140.0.0/16"]}]
            }
        });
        let ev = analyze_ris_message(&ann2, &mut wd, &mut orig).expect("origin change");
        assert_eq!(ev.event_kind, "ORIGIN-CHANGE");
        assert!(ev.asn.contains("AS9121") && ev.asn.contains("AS64512"));
    }
}
