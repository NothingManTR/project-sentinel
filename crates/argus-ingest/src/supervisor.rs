//! SENTINEL v2 Akıllı Feed Supervisor & Devre Kesici (Circuit Breaker)
//! Arka plan veri toplayıcıları için duraklatma (Pause/Resume), zorunlu yenileme (RefreshNow),
//! ardışık hata üstel geri çekilme (30s -> 60s -> 180s -> 300s) ve temiz kapatma sağlar.

use argus_core::state::AppState;
use parking_lot::RwLock;
use std::sync::Arc;
use std::time::Duration;
use tokio::time::sleep;

/// Verilen kaynak duraklatıldıysa veya devre kesici (circuit breaker) açıksa atlanmasını bildirir.
pub fn feed_is_ready(state: &Arc<RwLock<AppState>>, feed_name: &str) -> bool {
    !state.write().should_skip_feed(feed_name)
}

/// Akıllı bekleme: uzun uyku süresi boyunca kullanıcı `RefreshNow` isterse 1 saniye içinde uyanır.
pub async fn supervised_sleep(
    state: &Arc<RwLock<AppState>>,
    feed_name: &str,
    total: Duration,
) {
    let mut remaining = total;
    let slice = Duration::from_secs(1);
    while !remaining.is_zero() {
        let step = remaining.min(slice);
        sleep(step).await;
        remaining = remaining.saturating_sub(step);
        if state.read().refresh_requested_feeds.contains(feed_name) {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use argus_core::config::AppConfig;

    #[test]
    fn test_circuit_breaker_pause_and_refresh_override() {
        let state = Arc::new(RwLock::new(AppState::new(AppConfig::default())));
        assert!(feed_is_ready(&state, "TestFeed"));

        // 3 consecutive errors open the circuit breaker
        {
            let mut st = state.write();
            st.record_feed_err("TestFeed", "err 1", 100);
            st.record_feed_err("TestFeed", "err 2", 100);
            st.record_feed_err("TestFeed", "err 3", 100);
        }
        assert!(!feed_is_ready(&state, "TestFeed"));

        // Manual RefreshNow overrides the open circuit breaker immediately
        state
            .write()
            .refresh_requested_feeds
            .insert("TestFeed".to_string());
        assert!(feed_is_ready(&state, "TestFeed"));

        // Pause halts execution until resumed
        state.write().paused_feeds.insert("TestFeed".to_string());
        assert!(!feed_is_ready(&state, "TestFeed"));
        state.write().paused_feeds.remove("TestFeed");
        assert!(feed_is_ready(&state, "TestFeed"));
    }
}
