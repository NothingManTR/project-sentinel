//! Sentinel v3 — İki Yönlü Telegram & Discord Ops Botu (Crucix `lib/alerts` esinli)
//! - Giden uyarılar: FLASH (Kırmızı) / PRIORITY (Sarı) / ROUTINE (Mavi) Discord Rich Embed + Telegram
//! - Gelen komutlar (Yalnızca yetkili `telegram_chat_id` beyaz listesiyle!):
//!   `/status`, `/brief`, `/delta`, `/cii`, `/alerts`, `/query <dsl>`, `/mute [Xh|Xm]`, `/unmute`, `/help`

use crate::read_text_limited;
use argus_core::analyst::run_analyst_query;
use argus_core::config::NotificationsConfig;
use argus_core::delta::AlertTier;
use argus_core::state::AppState;
use chrono::{Duration as ChronoDuration, Utc};
use parking_lot::RwLock;
use reqwest::Client;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;

pub fn discord_tier_color(tier: AlertTier) -> u32 {
    match tier {
        AlertTier::Flash => 0xEF4444,    // Red
        AlertTier::Priority => 0xF59E0B, // Amber
        AlertTier::Routine => 0x3B82F6,  // Blue
    }
}

pub fn build_discord_embed_payload(tier: AlertTier, title: &str, body: &str) -> Value {
    json!({
        "embeds": [{
            "title": format!("[{}] {}", tier.as_str(), title),
            "description": body.chars().take(1900).collect::<String>(),
            "color": discord_tier_color(tier),
            "footer": { "text": "Project Sentinel v3 // ORACLE Ops Bridge" },
            "timestamp": Utc::now().to_rfc3339()
        }]
    })
}

/// Kademeli uyarıyı yapılandırılmış Discord Webhook ve/veya Telegram sohbetine gönderir.
pub async fn dispatch_tiered_alert(
    cfg: &NotificationsConfig,
    tier: AlertTier,
    title: &str,
    body: &str,
) {
    let client = Client::builder()
        .timeout(Duration::from_secs(8))
        .user_agent("ProjectSentinel/3.0")
        .build()
        .unwrap_or_default();

    // 1. Discord Rich Embed Webhook
    if let Some(ref durl) = cfg.discord_webhook_url {
        let payload = build_discord_embed_payload(tier, title, body);
        let _ = client.post(durl).json(&payload).send().await;
    }

    // 2. Telegram Outbound Alert
    if let (Some(ref token), Some(ref chat_id)) = (&cfg.telegram_bot_token, &cfg.telegram_chat_id) {
        let url = format!("https://api.telegram.org/bot{}/sendMessage", token);
        let msg = format!("[SENTINEL // {}]\n{}\n\n{}", tier.as_str(), title, body);
        let payload = json!({
            "chat_id": chat_id,
            "text": msg.chars().take(3800).collect::<String>(),
            "disable_web_page_preview": true
        });
        let _ = client.post(&url).json(&payload).send().await;
    }
}

fn parse_mute_duration_secs(arg: &str) -> i64 {
    let s = arg.trim().to_lowercase();
    if let Some(h) = s.strip_suffix('h') {
        if let Ok(v) = h.parse::<i64>() {
            return (v.clamp(1, 72)) * 3600;
        }
    }
    if let Some(m) = s.strip_suffix('m') {
        if let Ok(v) = m.parse::<i64>() {
            return (v.clamp(1, 1440)) * 60;
        }
    }
    3600 // varsayılan 1 saat
}

/// Gelen Telegram komutunu güvenlik kapısından geçirip işler.
/// `incoming_chat_id != authorized_chat_id` ise kesinlikle `None` döner (yetkisiz erişim reddi).
pub fn handle_bot_command(
    state: &Arc<RwLock<AppState>>,
    incoming_chat_id: &str,
    authorized_chat_id: &str,
    text: &str,
) -> Option<String> {
    if incoming_chat_id.trim() != authorized_chat_id.trim() || authorized_chat_id.trim().is_empty() {
        return None;
    }
    let trimmed = text.trim();
    if !trimmed.starts_with('/') {
        return None;
    }
    let mut parts = trimmed.splitn(2, char::is_whitespace);
    let raw_cmd = parts.next().unwrap_or("");
    let cmd = raw_cmd.split('@').next().unwrap_or(raw_cmd).to_lowercase();
    let arg = parts.next().unwrap_or("").trim();

    use argus_core::i18n::t;

    let reply = match cmd.as_str() {
        "/status" => {
            let st = state.read();
            let ok_feeds = st
                .feed_health
                .values()
                .filter(|f| matches!(f.status, argus_core::types::FeedStatus::Ok))
                .count();
            let total_feeds = st.feed_health.len();
            let muted = st
                .ops_bot_muted_until
                .filter(|m| *m > Utc::now())
                .map(|m| m.format("%H:%M UTC").to_string())
                .unwrap_or_else(|| t("ACIK", "ACTIVE").to_string());
            format!(
                "SENTINEL v3 STATUS\nStation: {} ({:.2}N, {:.2}E)\nFeeds: {}/{} OK\nAir: {} (Mil: {}) | Sea: {} | Sat: {}\nTelegram: {} | Markets: {} | Convergence: {}\nAlerts: {}",
                st.config.station.name,
                st.station_lat,
                st.station_lon,
                ok_feeds,
                total_feeds,
                st.air_targets.len(),
                st.air_targets.iter().filter(|a| a.is_military).count(),
                st.sea_targets.len(),
                st.satellites.len(),
                st.telegram_posts.len(),
                st.macro_quotes.len(),
                st.convergence_cards.len(),
                muted,
            )
        }
        "/brief" => {
            let st = state.read();
            let mut out = String::from("SENTINEL v3 TACTICAL BRIEF\n");
            if let Some(ref d) = st.latest_delta {
                out.push_str(&format!(
                    "Velocity: {} {} [{}] | Esc: {} | New Urgent: {}\n",
                    d.velocity.arrow(),
                    d.velocity.label(),
                    d.tier.as_str(),
                    d.escalated.len(),
                    d.new_urgent_signals.len()
                ));
            }
            if !st.convergence_cards.is_empty() {
                out.push_str("\nTop Convergence:\n");
                for c in st.convergence_cards.iter().take(3) {
                    out.push_str(&format!(
                        "- [{}] {} {} (score {})\n",
                        c.score,
                        c.trend.symbol(),
                        c.title,
                        c.score
                    ));
                }
            }
            if !st.macro_quotes.is_empty() {
                out.push_str("\nMacro Radar:\n");
                for q in st
                    .macro_quotes
                    .iter()
                    .filter(|q| matches!(q.symbol.as_str(), "BZ=F" | "GC=F" | "^VIX" | "BTC-USD"))
                {
                    out.push_str(&format!("- {}: {:.2} ({:+.2}%)\n", q.name, q.price, q.change_pct));
                }
            }
            if !st.cii_rankings.is_empty() {
                out.push_str("\nTop CII Risk:\n");
                for c in st.cii_rankings.iter().take(4) {
                    out.push_str(&format!("- {} ({}): {}/100\n", c.name, c.iso2, c.score));
                }
            }
            out
        }
        "/delta" => {
            let st = state.read();
            if let Some(ref d) = st.latest_delta {
                let mut out = format!(
                    "SWEEP DELTA [{} {} | {}]\n",
                    d.velocity.arrow(),
                    d.velocity.label(),
                    d.tier.as_str()
                );
                for ch in d.escalated.iter().take(6) {
                    out.push_str(&format!(
                        "+ {}: {:.1} -> {:.1} ({:+.1}%) [{}]\n",
                        ch.label, ch.from_val, ch.to_val, ch.pct_change, ch.severity.as_str()
                    ));
                }
                for ch in d.deescalated.iter().take(4) {
                    out.push_str(&format!(
                        "- {}: {:.1} -> {:.1} ({:+.1}%)\n",
                        ch.label, ch.from_val, ch.to_val, ch.pct_change
                    ));
                }
                if !d.new_urgent_signals.is_empty() {
                    out.push_str("\nNew Urgent OSINT:\n");
                    for s in d.new_urgent_signals.iter().take(4) {
                        out.push_str(&format!("* {}\n", s.chars().take(120).collect::<String>()));
                    }
                }
                out
            } else {
                t(
                    "Henuz Sweep Delta hesaplanmadi (ilk 2 dk dongusu bekleniyor).",
                    "Sweep Delta not yet computed (waiting for initial 2-min cycle).",
                )
                .to_string()
            }
        }
        "/cii" => {
            let limit = arg.parse::<usize>().unwrap_or(8).clamp(1, 20);
            let st = state.read();
            let mut out = String::from("CII COUNTRY INSTABILITY RANKING\n");
            for c in st.cii_rankings.iter().take(limit) {
                out.push_str(&format!(
                    "- {} ({}): {}/100 [{}]\n",
                    c.name,
                    c.iso2,
                    c.score,
                    c.band.label()
                ));
            }
            out
        }
        "/alerts" => {
            let st = state.read();
            let mut out = String::from("RECENT ALERTS\n");
            for a in st.alerts.iter().rev().take(8) {
                out.push_str(&format!(
                    "[{}][{}] {}\n",
                    a.timestamp.format("%H:%M"),
                    a.domain,
                    a.message.chars().take(110).collect::<String>()
                ));
            }
            out
        }
        "/query" => {
            if arg.is_empty() {
                "Usage: /query <analyst DSL> (e.g. /query alt>40000 mil | /query count:flights)".to_string()
            } else {
                let mut st = state.write();
                let res = run_analyst_query(&mut st, arg);
                let mut out = format!("QUERY: {}\n{}\n", arg, res.headline);
                for line in res.lines.iter().take(8) {
                    out.push_str(&format!("- {}\n", line));
                }
                out
            }
        }
        "/mute" => {
            let secs = parse_mute_duration_secs(arg);
            let until = Utc::now() + ChronoDuration::seconds(secs);
            state.write().ops_bot_muted_until = Some(until);
            format!(
                "{} {}",
                t("Bildirimler susturuldu ->", "Alerts muted until"),
                until.format("%Y-%m-%d %H:%M UTC")
            )
        }
        "/unmute" => {
            state.write().ops_bot_muted_until = None;
            t("Bildirimler yeniden aktif.", "Alerts resumed.").to_string()
        }
        "/help" | "/start" => {
            "PROJECT SENTINEL v3 OPS BOT\n/status - System & feed health\n/brief - Tactical SITREP + Macro + Convergence\n/delta - Sweep escalation changes\n/cii [N] - Top N Country Instability scores\n/alerts - Recent critical alerts\n/query <dsl> - Run Analyst DSL query\n/mute [2h|30m] - Mute outbound alerts\n/unmute - Resume alerts".to_string()
        }
        _ => return None,
    };

    Some(reply)
}

/// Yapılandırılmışsa iki yönlü Telegram Bot polling + otomatik kademeli Sweep Delta/Convergence bildiriciyi başlatır.
pub fn start_ops_bot_worker(state: Arc<RwLock<AppState>>, cfg: NotificationsConfig) {
    let has_tg = cfg.telegram_bot_token.is_some() && cfg.telegram_chat_id.is_some();
    let has_dc = cfg.discord_webhook_url.is_some();
    if !has_tg && !has_dc {
        return;
    }

    {
        let mut st = state.write();
        st.ops_bot_status = match (has_tg, has_dc) {
            (true, true) => "TG 2-WAY + DISCORD".to_string(),
            (true, false) => "TG 2-WAY ACTIVE".to_string(),
            (false, true) => "DISCORD EMBEDS".to_string(),
            _ => "STANDBY".to_string(),
        };
    }

    // 1. Gelen Telegram Komut Döngüsü (Long-polling, 5s aralık)
    if let (Some(token), Some(auth_chat_id)) =
        (cfg.telegram_bot_token.clone(), cfg.telegram_chat_id.clone())
    {
        let st = Arc::clone(&state);
        tokio::spawn(async move {
            let client = Client::builder()
                .timeout(Duration::from_secs(15))
                .user_agent("ProjectSentinel/3.0")
                .build()
                .unwrap_or_default();
            let mut offset: i64 = 0;

            loop {
                let url = format!(
                    "https://api.telegram.org/bot{}/getUpdates?timeout=5&offset={}",
                    token, offset
                );
                if let Ok(resp) = client.get(&url).send().await {
                    if resp.status().is_success() {
                        if let Ok(txt) = read_text_limited(resp, 256_000).await {
                            if let Ok(val) = serde_json::from_str::<Value>(&txt) {
                                if let Some(arr) = val.get("result").and_then(|r| r.as_array()) {
                                    for upd in arr {
                                        if let Some(uid) = upd.get("update_id").and_then(|v| v.as_i64()) {
                                            offset = offset.max(uid + 1);
                                        }
                                        let Some(msg) = upd.get("message") else { continue };
                                        let chat_id = msg
                                            .get("chat")
                                            .and_then(|c| c.get("id"))
                                            .map(|v| match v {
                                                Value::String(s) => s.clone(),
                                                Value::Number(n) => n.to_string(),
                                                _ => String::new(),
                                            })
                                            .unwrap_or_default();
                                        let text = msg
                                            .get("text")
                                            .and_then(|t| t.as_str())
                                            .unwrap_or("");
                                        if let Some(reply) =
                                            handle_bot_command(&st, &chat_id, &auth_chat_id, text)
                                        {
                                            let send_url = format!(
                                                "https://api.telegram.org/bot{}/sendMessage",
                                                token
                                            );
                                            let _ = client
                                                .post(&send_url)
                                                .json(&json!({
                                                    "chat_id": auth_chat_id,
                                                    "text": reply.chars().take(3800).collect::<String>(),
                                                    "disable_web_page_preview": true
                                                }))
                                                .send()
                                                .await;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                tokio::time::sleep(Duration::from_secs(5)).await;
            }
        });
    }

    // 2. Giden Kademeli Sweep Delta & Yüksek Yakınsama (Convergence) Uyarı Göndericisi
    {
        let st = Arc::clone(&state);
        tokio::spawn(async move {
            let mut last_sent_delta_ts: i64 = 0;
            loop {
                tokio::time::sleep(Duration::from_secs(60)).await;
                let pending: Option<(AlertTier, String, String)> = {
                    let lock = st.read();
                    let is_muted = lock
                        .ops_bot_muted_until
                        .is_some_and(|until| until > Utc::now());
                    if is_muted {
                        None
                    } else if let Some(ref d) = lock.latest_delta {
                        let ts = d.computed_at.timestamp();
                        if ts > last_sent_delta_ts && d.tier >= AlertTier::Priority {
                            last_sent_delta_ts = ts;
                            let title = format!(
                                "Sweep Delta: {} {} ({} escalated)",
                                d.velocity.arrow(),
                                d.velocity.label(),
                                d.escalated.len()
                            );
                            let mut body = String::new();
                            for ch in d.escalated.iter().take(5) {
                                body.push_str(&format!(
                                    "• {}: {:.1} -> {:.1} ({:+.1}%)\n",
                                    ch.label, ch.from_val, ch.to_val, ch.pct_change
                                ));
                            }
                            for u in d.new_urgent_signals.iter().take(3) {
                                body.push_str(&format!("• URGENT: {}\n", u));
                            }
                            Some((d.tier, title, body))
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                };
                if let Some((tier, title, body)) = pending {
                    dispatch_tiered_alert(&cfg, tier, &title, &body).await;
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use argus_core::config::AppConfig;

    #[test]
    fn test_bot_security_gate_mute_and_query_commands() {
        let state = Arc::new(RwLock::new(AppState::new(AppConfig::default())));
        // Yetkisiz chat_id kesinlikle reddedilmeli
        assert!(handle_bot_command(&state, "999999", "123456", "/status").is_none());

        // Yetkili /status ve /query çalışmalı
        let st_reply = handle_bot_command(&state, "123456", "123456", "/status").expect("status");
        assert!(st_reply.contains("SENTINEL v3 STATUS"));

        let q_reply =
            handle_bot_command(&state, "123456", "123456", "/query count:flights").expect("query");
        assert!(q_reply.contains("QUERY: count:flights"));

        // /mute 2h ve /unmute
        let m_reply = handle_bot_command(&state, "123456", "123456", "/mute 2h").expect("mute");
        assert!(state.read().ops_bot_muted_until.is_some());
        assert!(!m_reply.is_empty());

        let _ = handle_bot_command(&state, "123456", "123456", "/unmute").expect("unmute");
        assert!(state.read().ops_bot_muted_until.is_none());

        // Discord embed renkleri
        assert_eq!(discord_tier_color(AlertTier::Flash), 0xEF4444);
        assert_eq!(discord_tier_color(AlertTier::Priority), 0xF59E0B);
        assert_eq!(discord_tier_color(AlertTier::Routine), 0x3B82F6);
    }
}
