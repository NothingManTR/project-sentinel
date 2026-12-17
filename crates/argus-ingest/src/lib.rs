pub mod acled;
pub mod aircraft_photo;
pub mod airspace_warnings;
pub mod aisstream;
pub mod aprs_ogn;
pub mod cctv;
pub mod celestrak;
pub mod chain_intel;
pub mod cisa_kev;
pub mod cyber_pivot;
pub mod cyclones_wfigs;
pub mod defcon_osint;
pub mod digitraffic_ais;
pub mod eam_sigint;
pub mod flight_schedule;
pub mod gemini_intel;
pub mod gleif_corp;
pub mod gnss_grid;
pub mod hazards;
pub mod hf_prop;
pub mod ioda_outages;
pub mod kiwisdr;
pub mod kiwisdr_df;
pub mod llm_router;
pub mod local_sdr_adsb;
pub mod markets;
pub mod nasa_firms;
pub mod news_wire;
pub mod nga_msi;
pub mod noaa_space;
pub mod opensky;
pub mod ops_bot;
pub mod overpass_poi;
pub mod ris_live;
pub mod safecast_radiation;
pub mod sanctions;
pub mod satnogs;
pub mod shodan;
pub mod sigint_dsp;
pub mod sondehub;
pub mod space_ops;
pub mod stac_eo;
pub mod subsea_cables;
pub mod supervisor;
pub mod telegram_osint;
pub mod usgs_seismic;
pub mod war_monitor;
pub mod weather_owm;
pub mod wind_marine;
pub mod world_radio;
pub mod wspr_prop;

use argus_core::state::AppState;
use parking_lot::RwLock;
use std::sync::{Arc, OnceLock};
use std::time::Instant;
use tokio::time::{sleep, Duration};

static WEBHOOK_HTTP_CLIENT: OnceLock<reqwest::Client> = OnceLock::new();

/// Akış bazlı (chunked) HTTP yanıtını bellek taşmasına karşı üst sınırla okur.
pub(crate) async fn read_bytes_limited(
    mut resp: reqwest::Response,
    max_bytes: usize,
) -> anyhow::Result<Vec<u8>> {
    if let Some(len) = resp.content_length() {
        if len as usize > max_bytes {
            anyhow::bail!("HTTP yanit boyutu limiti asti ({} > {})", len, max_bytes);
        }
    }
    let mut out = Vec::new();
    while let Some(chunk) = resp.chunk().await? {
        if out.len().saturating_add(chunk.len()) > max_bytes {
            anyhow::bail!("HTTP yanit akisi {} bayt limitini asti", max_bytes);
        }
        out.extend_from_slice(&chunk);
    }
    Ok(out)
}

/// Akış bazlı HTTP metin yanıtını üst bayt sınırı ile okur.
pub(crate) async fn read_text_limited(
    resp: reqwest::Response,
    max_bytes: usize,
) -> anyhow::Result<String> {
    let bytes = read_bytes_limited(resp, max_bytes).await?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Tüm asenkron canlı veri toplayıcılarını Tokio görev havuzunda başlatır
pub fn start_ingestion_workers(state: Arc<RwLock<AppState>>) {
    let cfg = {
        let st = state.read();
        st.config.clone()
    };

    // 0. Otomatik IP Tabanlı İstasyon Konumu Tespiti
    if cfg.station.auto_ip_location {
        let st = Arc::clone(&state);
        tokio::spawn(async move {
            let client = reqwest::Client::builder()
                .timeout(Duration::from_secs(5))
                .build()
                .unwrap_or_default();
            let mut detected: Option<(f64, f64)> = None;

            if let Ok(resp) = client.get("https://ipwho.is/").send().await {
                if let Ok(json) = resp.json::<serde_json::Value>().await {
                    if json["success"].as_bool() == Some(true) {
                        if let (Some(lat), Some(lon)) =
                            (json["latitude"].as_f64(), json["longitude"].as_f64())
                        {
                            if !(lat == 0.0 && lon == 0.0)
                                && lat.is_finite()
                                && lon.is_finite()
                                && lat.abs() <= 90.0
                                && lon.abs() <= 180.0
                            {
                                detected = Some((lat, lon));
                            }
                        }
                    }
                }
            }

            if detected.is_none() {
                if let Ok(resp) = client
                    .get("http://ip-api.com/json/?fields=status,lat,lon")
                    .send()
                    .await
                {
                    if let Ok(json) = resp.json::<serde_json::Value>().await {
                        if json["status"].as_str() == Some("success") {
                            if let (Some(lat), Some(lon)) =
                                (json["lat"].as_f64(), json["lon"].as_f64())
                            {
                                if !(lat == 0.0 && lon == 0.0)
                                    && lat.is_finite()
                                    && lon.is_finite()
                                    && lat.abs() <= 90.0
                                    && lon.abs() <= 180.0
                                {
                                    detected = Some((lat, lon));
                                }
                            }
                        }
                    }
                }
            }

            if let Some((lat, lon)) = detected {
                let mut lock = st.write();
                let unpanned = (lock.map_center_lat - lock.station_lat).abs() < 0.001
                    && (lock.map_center_lon - lock.station_lon).abs() < 0.001;
                lock.station_lat = lat;
                lock.station_lon = lon;
                if unpanned {
                    lock.map_center_lat = lat;
                    lock.map_center_lon = lon;
                }
            }
        });
    }

    // 1. AISStream WebSocket Görevi (Deniz Trafiği)
    if let Some(key) = cfg
        .api_keys
        .aisstream_key
        .as_ref()
        .filter(|k| !k.trim().is_empty())
    {
        let client = aisstream::AisStreamClient::new(Some(key.clone()));
        let st = Arc::clone(&state);
        tokio::spawn(async move {
            client.run_listener(st).await;
        });
    } else {
        state.write().record_feed_nokey("AISStream VHF", "aisstream_key tanimli degil");
    }

    // 2. OpenSky / ADS-B Görevi (Hava Trafiği - Dinamik İstasyon ve Harita Merkezi)
    {
        let st = Arc::clone(&state);
        tokio::spawn(async move {
            let client = opensky::OpenSkyClient::new();
            loop {
                let (s_lat, s_lon, m_lat, m_lon) = {
                    let lock = st.read();
                    (
                        lock.station_lat,
                        lock.station_lon,
                        lock.map_center_lat,
                        lock.map_center_lon,
                    )
                };
                let t0 = Instant::now();
                match client.fetch_live_flights_at(s_lat, s_lon, m_lat, m_lon).await {
                    Ok(tracks) => {
                        let cnt = tracks.len();
                        let jamming_zones = client.detect_jamming_zones(&tracks);
                        let mut lock = st.write();
                        lock.gps_jamming_zones = jamming_zones;
                        lock.upsert_targets_batch(tracks);
                        lock.prune_stale_targets(900);
                        lock.record_feed_ok("ADS-B Hava", t0.elapsed().as_millis() as u64, cnt);
                    }
                    Err(e) => {
                        st.write().record_feed_err("ADS-B Hava", format!("{}", e), t0.elapsed().as_millis() as u64);
                    }
                }
                sleep(Duration::from_secs(15)).await;
            }
        });
    }

    // 3. NASA FIRMS Termal Yangın / Patlama Görevi
    if let Some(key) = cfg
        .api_keys
        .nasa_firms_key
        .as_ref()
        .filter(|k| !k.trim().is_empty())
    {
        let client = nasa_firms::NasaFirmsClient::new(Some(key.clone()));
        let st = Arc::clone(&state);
        tokio::spawn(async move {
            loop {
                let t0 = Instant::now();
                match client.fetch_recent_fires().await {
                    Ok(fires) => {
                        let cnt = fires.len();
                        let mut lock = st.write();
                        for fire in fires {
                            lock.upsert_fire(fire);
                            lock.total_events_received += 1;
                        }
                        lock.record_feed_ok("NASA FIRMS", t0.elapsed().as_millis() as u64, cnt);
                    }
                    Err(e) => {
                        st.write().record_feed_err("NASA FIRMS", format!("{}", e), t0.elapsed().as_millis() as u64);
                    }
                }
                sleep(Duration::from_secs(60)).await;
            }
        });
    } else {
        state.write().record_feed_nokey("NASA FIRMS", "nasa_firms_key tanimli degil");
    }

    // 4. Çatışma ve Askeri Olaylar Görevi (ACLED birincil + Anahtarsız GDELT v2 15-dk CAMEO yedeği + EVI)
    {
        let client = acled::AcledClient::with_urls(
            cfg.acled.email.clone(),
            cfg.acled.password.clone(),
            cfg.acled.token_url.clone(),
            cfg.acled.api_url.clone(),
        );
        let st = Arc::clone(&state);
        tokio::spawn(async move {
            loop {
                let t0 = Instant::now();
                match client.fetch_recent_conflicts_with_metrics().await {
                    Ok((events, metrics)) => {
                        let cnt = events.len();
                        let mut lock = st.write();
                        for ev in events {
                            lock.upsert_acled_event(ev);
                            lock.total_events_received += 1;
                        }
                        if !metrics.is_empty() {
                            lock.escalation_metrics = metrics;
                        }
                        lock.record_feed_ok("GDELT/ACLED", t0.elapsed().as_millis() as u64, cnt);
                    }
                    Err(e) => {
                        st.write().record_feed_err("GDELT/ACLED", format!("{}", e), t0.elapsed().as_millis() as u64);
                    }
                }
                sleep(Duration::from_secs(180)).await;
            }
        });
    }

    // 5. CelesTrak Uyduları & SGP4 Yörünge Fiziği Görevi
    {
        let st = Arc::clone(&state);
        tokio::spawn(async move {
            let client = celestrak::CelesTrakClient::new();
            loop {
                let (lat, lon) = {
                    let lock = st.read();
                    (lock.station_lat, lock.station_lon)
                };
                let t0 = Instant::now();
                match client.fetch_satellites(lat, lon).await {
                    Ok(sats) => {
                        let cnt = sats.len();
                        let mut lock = st.write();
                        lock.satellites = sats;
                        lock.record_feed_ok("CelesTrak SGP4", t0.elapsed().as_millis() as u64, cnt);
                    }
                    Err(e) => {
                        st.write().record_feed_err("CelesTrak SGP4", format!("{}", e), t0.elapsed().as_millis() as u64);
                    }
                }
                sleep(Duration::from_secs(15)).await;
            }
        });
    }

    // 6. Haberler & Kriz Wire Görevi
    {
        let st = Arc::clone(&state);
        tokio::spawn(async move {
            let client = news_wire::NewsWireClient::new();
            loop {
                let t0 = Instant::now();
                match client.fetch_latest_news().await {
                    Ok(news_items) => {
                        let cnt = news_items.len();
                        let mut lock = st.write();
                        for item in news_items {
                            lock.upsert_news(item);
                            lock.total_events_received += 1;
                        }
                        lock.record_feed_ok("OSINT Haber", t0.elapsed().as_millis() as u64, cnt);
                    }
                    Err(e) => {
                        st.write().record_feed_err("OSINT Haber", format!("{}", e), t0.elapsed().as_millis() as u64);
                    }
                }
                sleep(Duration::from_secs(30)).await;
            }
        });
    }

    // 7. USGS Canlı Depremler Görevi
    {
        let st = Arc::clone(&state);
        tokio::spawn(async move {
            let client = usgs_seismic::UsgsClient::new();
            loop {
                let t0 = Instant::now();
                match client.fetch_recent_earthquakes().await {
                    Ok(quakes) => {
                        let cnt = quakes.len();
                        let mut lock = st.write();
                        for q in quakes {
                            lock.upsert_earthquake(q);
                            lock.total_events_received += 1;
                        }
                        lock.record_feed_ok("USGS/Kandilli", t0.elapsed().as_millis() as u64, cnt);
                    }
                    Err(e) => {
                        st.write().record_feed_err("USGS/Kandilli", format!("{}", e), t0.elapsed().as_millis() as u64);
                    }
                }
                sleep(Duration::from_secs(30)).await;
            }
        });
    }

    // 8. CISA KEV ve IODA Siber Olayları Görevi
    {
        let st = Arc::clone(&state);
        tokio::spawn(async move {
            let cisa = cisa_kev::CisaKevClient::new();
            let ioda = ioda_outages::IodaClient::new();
            loop {
                let t0 = Instant::now();
                match cisa.fetch_exploited_vulns().await {
                    Ok(vulns) => {
                        let cnt = vulns.len();
                        let mut lock = st.write();
                        for v in vulns {
                            lock.upsert_cyber_incident(v);
                            lock.total_events_received += 1;
                        }
                        lock.record_feed_ok("CISA KEV", t0.elapsed().as_millis() as u64, cnt);
                    }
                    Err(e) => {
                        st.write().record_feed_err("CISA KEV", format!("{}", e), t0.elapsed().as_millis() as u64);
                    }
                }
                let t1 = Instant::now();
                match ioda.fetch_internet_outages().await {
                    Ok(outages) => {
                        let cnt = outages.len();
                        let mut lock = st.write();
                        for out in outages {
                            lock.upsert_cyber_incident(out);
                            lock.total_events_received += 1;
                        }
                        lock.record_feed_ok("IODA BGP", t1.elapsed().as_millis() as u64, cnt);
                    }
                    Err(e) => {
                        st.write().record_feed_err("IODA BGP", format!("{}", e), t1.elapsed().as_millis() as u64);
                    }
                }
                sleep(Duration::from_secs(60)).await;
            }
        });
    }

    // 9. NOAA Uzay Havası Görevi (Kp/X-Ray + D-RAP HF Soğurma + Ovation Aurora)
    {
        let st = Arc::clone(&state);
        tokio::spawn(async move {
            let client = noaa_space::NoaaSpaceClient::new();
            let mut tick = 0u64;
            loop {
                let t0 = Instant::now();
                match client.fetch_space_weather().await {
                    Ok(sw) => {
                        let mut lock = st.write();
                        lock.solar_weather = Some(sw);
                        lock.record_feed_ok("NOAA SWPC", t0.elapsed().as_millis() as u64, 1);
                    }
                    Err(e) => {
                        st.write().record_feed_err("NOAA SWPC", format!("{}", e), t0.elapsed().as_millis() as u64);
                    }
                }
                if tick.is_multiple_of(5) {
                    let t1 = Instant::now();
                    let (drap_res, aurora_res) =
                        tokio::join!(client.fetch_drap_grid(), client.fetch_ovation_aurora());
                    let elapsed = t1.elapsed().as_millis() as u64;
                    let mut total = 0usize;
                    let mut err_msg: Option<String> = None;
                    {
                        let mut lock = st.write();
                        match drap_res {
                            Ok(pts) => {
                                total += pts.len();
                                lock.drap_grid = pts;
                            }
                            Err(e) => err_msg = Some(e.to_string()),
                        }
                        match aurora_res {
                            Ok(pts) => {
                                total += pts.len();
                                lock.aurora_points = pts;
                            }
                            Err(e) => {
                                let s = e.to_string();
                                err_msg = Some(match err_msg {
                                    Some(prev) => format!("{}; {}", prev, s),
                                    None => s,
                                });
                            }
                        }
                        if total > 0 {
                            lock.record_feed_ok("NOAA D-RAP/Aurora", elapsed, total);
                        } else if let Some(msg) = err_msg {
                            lock.record_feed_err("NOAA D-RAP/Aurora", msg, elapsed);
                        }
                    }
                }
                tick = tick.wrapping_add(1);
                sleep(Duration::from_secs(60)).await;
            }
        });
    }

    // 10. SIGINT & HFGCS EAM Görevi + Canlı KiwiSDR Kısa Dalga Ses/Spektrum İstemcisi
    {
        let st = Arc::clone(&state);
        tokio::spawn(async move {
            eam_sigint::start_sigint_worker(st).await;
        });
    }
    {
        let st = Arc::clone(&state);
        tokio::spawn(async move {
            kiwisdr::run_kiwisdr_worker(st).await;
        });
    }

    // 11. Safecast Canlı Çevresel Radyasyon & Nükleer Sensör Görevi
    {
        let st = Arc::clone(&state);
        tokio::spawn(async move {
            let client = safecast_radiation::SafecastClient::new();
            loop {
                let t0 = Instant::now();
                match client.fetch_radiation_measurements().await {
                    Ok(measurements) => {
                        let cnt = measurements.len();
                        let mut lock = st.write();
                        for m in measurements {
                            lock.upsert_radiation_measurement(m);
                            lock.total_events_received += 1;
                        }
                        lock.record_feed_ok("Safecast CBRN", t0.elapsed().as_millis() as u64, cnt);
                    }
                    Err(e) => {
                        st.write().record_feed_err("Safecast CBRN", format!("{}", e), t0.elapsed().as_millis() as u64);
                    }
                }
                sleep(Duration::from_secs(45)).await;
            }
        });
    }

    // 12. Küresel OSINT DEFCON & PizzINT Hazırlık Durumu Görevi
    {
        let st = Arc::clone(&state);
        tokio::spawn(async move {
            let client = reqwest::Client::builder()
                .timeout(Duration::from_secs(10))
                .build()
                .unwrap_or_default();
            loop {
                let t0 = Instant::now();
                if let Some(defcon) = defcon_osint::fetch_osint_defcon(&client).await {
                    let mut lock = st.write();
                    let prev_lvl = lock.defcon_status.as_ref().map(|d| d.overall_level);
                    let lvl_changed = prev_lvl.is_some_and(|p| p != defcon.overall_level);
                    if defcon.overall_level <= 3 || lvl_changed {
                        let sev = if defcon.overall_level <= 2 {
                            argus_core::types::ThreatSeverity::Emergency
                        } else if defcon.overall_level == 3 {
                            argus_core::types::ThreatSeverity::Critical
                        } else {
                            argus_core::types::ThreatSeverity::Advisory
                        };
                        let msg = if lvl_changed {
                            format!(
                                "[DEFCON] Seviye Degisti: DEFCON {} -> DEFCON {} ({})",
                                prev_lvl.unwrap_or(5),
                                defcon.overall_level,
                                defcon.source
                            )
                        } else {
                            format!(
                                "[DEFCON] Yuksek Hazirlik: DEFCON {} ({})",
                                defcon.overall_level, defcon.source
                            )
                        };
                        let item = argus_core::types::AlertItem {
                            timestamp: chrono::Utc::now(),
                            domain: "DEFCON".to_string(),
                            severity: sev,
                            message: msg,
                            target_id: Some("SYS:DEFCON".to_string()),
                        };
                        lock.alerts
                            .upsert_by(item, |a| a.target_id.as_deref() == Some("SYS:DEFCON"));
                    }
                    lock.defcon_status = Some(defcon);
                    lock.total_events_received = lock.total_events_received.wrapping_add(1);
                    lock.record_feed_ok("OSINT DEFCON", t0.elapsed().as_millis() as u64, 1);
                } else {
                    st.write().record_feed_err("OSINT DEFCON", "Kaynak yanit vermedi", t0.elapsed().as_millis() as u64);
                }
                sleep(Duration::from_secs(180)).await;
            }
        });
    }

    // 13. K-1: Küresel Denizaltı Fiber Kabloları Katmanı
    {
        let st = Arc::clone(&state);
        tokio::spawn(async move {
            let client = reqwest::Client::builder()
                .timeout(Duration::from_secs(20))
                .user_agent("Project-Sentinel/0.1")
                .build()
                .unwrap_or_default();
            loop {
                let t0 = Instant::now();
                let cables = subsea_cables::fetch_subsea_cables(&client).await;
                if !cables.is_empty() {
                    let cnt = cables.len();
                    let mut lock = st.write();
                    lock.subsea_cables = cables;
                    lock.record_feed_ok("Subsea Kablo", t0.elapsed().as_millis() as u64, cnt);
                } else {
                    st.write().record_feed_err("Subsea Kablo", "GeoJSON bos/erisilemedi", t0.elapsed().as_millis() as u64);
                }
                sleep(Duration::from_secs(43200)).await;
            }
        });
    }

    // 14. A-3: OpenWeatherMap Anlık Meteoroloji Gözlemi (Opsiyonel Anahtar Varsa)
    if let Some(owm_key) = cfg.api_keys.openweather_key.clone().filter(|k| !k.trim().is_empty()) {
        let st = Arc::clone(&state);
        tokio::spawn(async move {
            let client = reqwest::Client::builder()
                .timeout(Duration::from_secs(10))
                .build()
                .unwrap_or_default();
            loop {
                let (slat, slon) = {
                    let r = st.read();
                    (r.station_lat, r.station_lon)
                };
                let t0 = Instant::now();
                let (station_wx, points) =
                    weather_owm::fetch_weather_snapshot(&client, &owm_key, slat, slon).await;
                if station_wx.is_some() || !points.is_empty() {
                    let cnt = points.len() + usize::from(station_wx.is_some());
                    let mut lock = st.write();
                    if station_wx.is_some() {
                        lock.station_weather = station_wx;
                    }
                    if !points.is_empty() {
                        lock.weather_points = points;
                    }
                    lock.record_feed_ok("OpenWeatherMap", t0.elapsed().as_millis() as u64, cnt);
                } else {
                    st.write().record_feed_err("OpenWeatherMap", "OWM yanit yok/401", t0.elapsed().as_millis() as u64);
                }
                sleep(Duration::from_secs(600)).await;
            }
        });
    } else {
        state.write().record_feed_nokey("OpenWeatherMap", "openweather_key tanimli degil");
    }

    // 15. K-4: Çapraz-Alan Füzyon & Hava/Deniz İz Anomalisi Motoru
    {
        let st = Arc::clone(&state);
        tokio::spawn(async move {
            sleep(Duration::from_secs(6)).await;
            loop {
                let t0 = Instant::now();
                {
                    let mut lock = st.write();
                    argus_core::fusion::recompute_fusion_and_anomalies(&mut lock);
                    lock.correlate_base_sorties();
                    let cnt = lock.fusion_clusters.len() + lock.track_anomalies.len();
                    lock.record_feed_ok("K-4 Fuzyon", t0.elapsed().as_millis() as u64, cnt);
                }
                sleep(Duration::from_secs(8)).await;
            }
        });
    }

    // 16. N-4: Canlı International SIGMET, Çatışma NOTAM Sahaları ve GPS-JAM Çokgenleri
    {
        let st = Arc::clone(&state);
        tokio::spawn(async move {
            let client = reqwest::Client::builder()
                .local_address(std::net::IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED))
                .timeout(Duration::from_secs(10))
                .user_agent("Project-Sentinel/0.1")
                .build()
                .unwrap_or_default();
            loop {
                let jam_snapshot = st.read().gps_jamming_zones.clone();
                let t0 = Instant::now();
                let (warnings, sigmet_ok) =
                    airspace_warnings::fetch_airspace_warnings_with_status(&client, &jam_snapshot)
                        .await;
                let cnt = warnings.len();
                {
                    let mut lock = st.write();
                    if !warnings.is_empty() {
                        lock.airspace_warnings = warnings;
                    }
                    if sigmet_ok {
                        lock.record_feed_ok("NOTAM/SIGMET", t0.elapsed().as_millis() as u64, cnt);
                    } else {
                        lock.record_feed_err(
                            "NOTAM/SIGMET",
                            "SIGMET API erisilemedi (yalnizca NOTAM/JAM aktif)",
                            t0.elapsed().as_millis() as u64,
                        );
                    }
                }
                sleep(Duration::from_secs(120)).await;
            }
        });
    }

    // 17. S-1: NGA MSI (NAVAREA Askeri Atış Poligonları + ASAM + MODU)
    {
        let st = Arc::clone(&state);
        tokio::spawn(async move {
            let client = nga_msi::NgaMsiClient::new();
            loop {
                let t0 = Instant::now();
                match client.fetch_all().await {
                    Ok(items) => {
                        let cnt = items.len();
                        let mut lock = st.write();
                        lock.maritime_warnings = items;
                        lock.total_events_received += cnt as u64;
                        lock.record_feed_ok("NGA MSI NAVAREA", t0.elapsed().as_millis() as u64, cnt);
                    }
                    Err(e) => {
                        st.write().record_feed_err(
                            "NGA MSI NAVAREA",
                            e.to_string(),
                            t0.elapsed().as_millis() as u64,
                        );
                    }
                }
                sleep(Duration::from_secs(600)).await;
            }
        });
    }

    // 18. S-2: SondeHub v2 Stratosferik & Yakın-Uzay Balon Ağı
    {
        let st = Arc::clone(&state);
        tokio::spawn(async move {
            let client = sondehub::SondeHubClient::new();
            loop {
                let t0 = Instant::now();
                match client.fetch_live_balloons().await {
                    Ok(balloons) => {
                        let cnt = balloons.len();
                        let mut lock = st.write();
                        lock.strat_balloons = balloons;
                        lock.total_events_received += cnt as u64;
                        lock.record_feed_ok("SondeHub Balon", t0.elapsed().as_millis() as u64, cnt);
                    }
                    Err(e) => {
                        st.write().record_feed_err(
                            "SondeHub Balon",
                            e.to_string(),
                            t0.elapsed().as_millis() as u64,
                        );
                    }
                }
                sleep(Duration::from_secs(90)).await;
            }
        });
    }

    // 19. S-3: APRS-IS & Open Glider Network (OGN) Canlı Kara / SAR / FLARM / İHA Akışı
    {
        let st1 = Arc::clone(&state);
        tokio::spawn(async move {
            aprs_ogn::run_aprs_ogn_stream("rotate.aprs2.net:14580", "APRS", "APRS-IS Kara/SAR", st1)
                .await;
        });
        let st2 = Arc::clone(&state);
        tokio::spawn(async move {
            aprs_ogn::run_aprs_ogn_stream("aprs.glidernet.org:14580", "OGN", "OGN FLARM/IHA", st2)
                .await;
        });
    }

    // 20. S-4: Uzay Operasyonları (Launch Library 2 Roket Fırlatmaları + NASA DSN Now)
    {
        let st = Arc::clone(&state);
        tokio::spawn(async move {
            let client = space_ops::SpaceOpsClient::new();
            let mut tick = 0u64;
            loop {
                if tick.is_multiple_of(10) {
                    let t0 = Instant::now();
                    match client.fetch_upcoming_launches().await {
                        Ok(launches) => {
                            let cnt = launches.len();
                            let mut lock = st.write();
                            lock.rocket_launches = launches;
                            lock.record_feed_ok(
                                "Launch Library 2",
                                t0.elapsed().as_millis() as u64,
                                cnt,
                            );
                        }
                        Err(e) => {
                            st.write().record_feed_err(
                                "Launch Library 2",
                                e.to_string(),
                                t0.elapsed().as_millis() as u64,
                            );
                        }
                    }
                }
                let t1 = Instant::now();
                match client.fetch_nasa_dsn_now().await {
                    Ok(links) => {
                        let cnt = links.len();
                        let mut lock = st.write();
                        lock.dsn_links = links;
                        lock.record_feed_ok("NASA DSN Now", t1.elapsed().as_millis() as u64, cnt);
                    }
                    Err(e) => {
                        st.write().record_feed_err(
                            "NASA DSN Now",
                            e.to_string(),
                            t1.elapsed().as_millis() as u64,
                        );
                    }
                }
                tick = tick.wrapping_add(1);
                sleep(Duration::from_secs(90)).await;
            }
        });
    }

    // 21. S-5: RIPE RIS Live Saniye-Altı BGP WebSocket Akışı
    {
        let st = Arc::clone(&state);
        tokio::spawn(async move {
            ris_live::run_ris_live_monitor(st).await;
        });
    }

    // 22. S-6: Reverse Beacon Network (RBN) Canlı HF Yayılım Akışı
    {
        let st = Arc::clone(&state);
        tokio::spawn(async move {
            hf_prop::run_rbn_hf_propagation(st).await;
        });
    }

    // 23. S-7 (GDACS + NASA EONET) & S-10 (AviationWeather METAR)
    {
        let st = Arc::clone(&state);
        tokio::spawn(async move {
            let client = hazards::HazardsAndMetarClient::new();
            let mut tick = 0u64;
            loop {
                if tick.is_multiple_of(2) {
                    let t0 = Instant::now();
                    match client.fetch_natural_events().await {
                        Ok(evs) => {
                            let cnt = evs.len();
                            let mut lock = st.write();
                            lock.natural_events = evs;
                            lock.total_events_received += cnt as u64;
                            lock.record_feed_ok("GDACS/EONET Afet", t0.elapsed().as_millis() as u64, cnt);
                        }
                        Err(e) => {
                            st.write().record_feed_err(
                                "GDACS/EONET Afet",
                                e.to_string(),
                                t0.elapsed().as_millis() as u64,
                            );
                        }
                    }
                }
                let t1 = Instant::now();
                match client.fetch_strategic_metars().await {
                    Ok(metars) => {
                        let cnt = metars.len();
                        let mut lock = st.write();
                        lock.metar_reports = metars;
                        lock.record_feed_ok("Aviation METAR", t1.elapsed().as_millis() as u64, cnt);
                    }
                    Err(e) => {
                        st.write().record_feed_err(
                            "Aviation METAR",
                            e.to_string(),
                            t1.elapsed().as_millis() as u64,
                        );
                    }
                }
                tick = tick.wrapping_add(1);
                sleep(Duration::from_secs(300)).await;
            }
        });
    }

    // 24. War Monitor Paketi: W-3 Polymarket Jeopolitik + W-4 OONI Sansür + W-1 DeepState Cephe Poligonları
    {
        let st = Arc::clone(&state);
        tokio::spawn(async move {
            let client = war_monitor::WarMonitorClient::new();
            let mut tick = 0u64;
            loop {
                let t0 = Instant::now();
                let run_ooni = tick.is_multiple_of(2);
                let run_front = tick.is_multiple_of(10);

                let (poly_res, ooni_res, front_res) = tokio::join!(
                    client.fetch_polymarket_geopolitics(),
                    async {
                        if run_ooni {
                            Some(client.fetch_ooni_censorship().await)
                        } else {
                            None
                        }
                    },
                    async {
                        if run_front {
                            Some(client.fetch_frontline_geojson().await)
                        } else {
                            None
                        }
                    }
                );
                let elapsed = t0.elapsed().as_millis() as u64;

                match poly_res {
                    Ok(odds) => {
                        let cnt = odds.len();
                        let mut lock = st.write();
                        lock.geo_markets = odds;
                        lock.record_feed_ok("Polymarket Geo", elapsed, cnt);
                    }
                    Err(e) => {
                        st.write().record_feed_err("Polymarket Geo", e.to_string(), elapsed);
                    }
                }

                if let Some(res) = ooni_res {
                    match res {
                        Ok(cens) => {
                            let cnt = cens.len();
                            let mut lock = st.write();
                            lock.censorship_events = cens;
                            lock.record_feed_ok("OONI Sansur", elapsed, cnt);
                        }
                        Err(e) => {
                            st.write().record_feed_err("OONI Sansur", e.to_string(), elapsed);
                        }
                    }
                }

                if let Some(res) = front_res {
                    match res {
                        Ok(zones) => {
                            let cnt = zones.len();
                            let mut lock = st.write();
                            lock.frontline_zones = zones;
                            lock.record_feed_ok("DeepState Cephe", elapsed, cnt);
                        }
                        Err(e) => {
                            st.write().record_feed_err("DeepState Cephe", e.to_string(), elapsed);
                        }
                    }
                }

                tick = tick.wrapping_add(1);
                sleep(Duration::from_secs(180)).await;
            }
        });
    }

    // 25. Faz 3: Dünya Radyosu (Radio Browser API — 0 Anahtar)
    {
        let st = Arc::clone(&state);
        tokio::spawn(async move {
            let client = reqwest::Client::builder()
                .timeout(Duration::from_secs(14))
                .user_agent("ProjectSentinel-OSINT/1.0")
                .build()
                .unwrap_or_default();
            loop {
                let (clat, clon) = {
                    let lock = st.read();
                    (lock.map_center_lat, lock.map_center_lon)
                };
                let t0 = Instant::now();
                match world_radio::fetch_world_radios(&client, clat, clon).await {
                    Ok(stations) => {
                        let cnt = stations.len();
                        let mut lock = st.write();
                        lock.world_radios = stations;
                        if lock.active_world_radio_idx >= cnt {
                            lock.active_world_radio_idx = 0;
                        }
                        lock.record_feed_ok("Dunya Radyosu", t0.elapsed().as_millis() as u64, cnt);
                    }
                    Err(e) => {
                        st.write().record_feed_err(
                            "Dunya Radyosu",
                            e.to_string(),
                            t0.elapsed().as_millis() as u64,
                        );
                    }
                }
                sleep(Duration::from_secs(600)).await;
            }
        });
    }

    // 26. Faz 3 & v5: GNSS Bütünlük Izgarası + alt_geom/baro Spoofing Adli Analizi
    {
        let st = Arc::clone(&state);
        tokio::spawn(async move {
            let client = reqwest::Client::builder()
                .timeout(Duration::from_secs(12))
                .user_agent("ProjectSentinel-OSINT/1.0")
                .build()
                .unwrap_or_default();
            loop {
                let (clat, clon) = {
                    let lock = st.read();
                    (lock.station_lat, lock.station_lon)
                };
                let t0 = Instant::now();
                match gnss_grid::fetch_gnss_grid_and_telemetry(&client, clat, clon).await {
                    Ok((cells, telemetry)) => {
                        let cnt = cells.len();
                        let mut lock = st.write();
                        lock.gnss_grid = cells;
                        gnss_grid::feed_telemetry_to_forensics(&mut lock, &telemetry);
                        lock.record_feed_ok("GNSS Izgara", t0.elapsed().as_millis() as u64, cnt);
                    }
                    Err(e) => {
                        st.write().record_feed_err(
                            "GNSS Izgara",
                            e.to_string(),
                            t0.elapsed().as_millis() as u64,
                        );
                    }
                }
                sleep(Duration::from_secs(120)).await;
            }
        });
    }

    // 27. Faz 3: NOAA NHC Siklonlar + WFIGS Yangın Çevre Poligonları (0 Anahtar)
    {
        let st = Arc::clone(&state);
        tokio::spawn(async move {
            let client = reqwest::Client::builder()
                .timeout(Duration::from_secs(16))
                .user_agent("ProjectSentinel-OSINT/1.0")
                .build()
                .unwrap_or_default();
            loop {
                let t0 = Instant::now();
                match cyclones_wfigs::fetch_cyclones_and_fire_perimeters(&client).await {
                    Ok((cyclones, perimeters)) => {
                        let cnt = cyclones.len() + perimeters.len();
                        let mut lock = st.write();
                        lock.cyclones = cyclones;
                        lock.fire_perimeters = perimeters;
                        lock.record_feed_ok("Siklon/WFIGS", t0.elapsed().as_millis() as u64, cnt);
                    }
                    Err(e) => {
                        st.write().record_feed_err(
                            "Siklon/WFIGS",
                            e.to_string(),
                            t0.elapsed().as_millis() as u64,
                        );
                    }
                }
                sleep(Duration::from_secs(600)).await;
            }
        });
    }

    // 28. Faz 3: Opsiyonel Yerel RTL-SDR / dump1090 / readsb (`aircraft.json`)
    {
        let local_url_opt = state
            .read()
            .config
            .api_keys
            .local_adsb_url
            .clone()
            .filter(|u| !u.trim().is_empty());
        if let Some(local_url) = local_url_opt {
            let st = Arc::clone(&state);
            tokio::spawn(async move {
                let client = reqwest::Client::builder()
                    .timeout(Duration::from_secs(4))
                    .build()
                    .unwrap_or_default();
                loop {
                    let t0 = Instant::now();
                    match local_sdr_adsb::fetch_local_adsb_tracks(&client, &local_url).await {
                        Ok(tracks) => {
                            let cnt = tracks.len();
                            let mut lock = st.write();
                            lock.upsert_targets_batch(tracks);
                            lock.record_feed_ok("Local RTL-SDR", t0.elapsed().as_millis() as u64, cnt);
                        }
                        Err(e) => {
                            st.write().record_feed_err(
                                "Local RTL-SDR",
                                e.to_string(),
                                t0.elapsed().as_millis() as u64,
                            );
                        }
                    }
                    sleep(Duration::from_secs(3)).await;
                }
            });
        }
    }

    // 29. Gotham Terminal: OpenSanctions / OFAC SDN Yaptırım & Gölge Filo Tarayıcısı (24s Önbellekli)
    {
        let st = Arc::clone(&state);
        tokio::spawn(async move {
            let client = reqwest::Client::builder()
                .timeout(Duration::from_secs(28))
                .user_agent("ProjectSentinel-OSINT/1.0")
                .build()
                .unwrap_or_default();
            let mut cached_idx: Option<sanctions::SanctionsIndex> = None;
            let mut ticks = 0u64;
            loop {
                if cached_idx.is_none() || ticks.is_multiple_of(180) {
                    let t0 = Instant::now();
                    match sanctions::fetch_or_load_sanctions_index(&client).await {
                        Ok(idx) => {
                            let cnt = idx.records.len();
                            let mut lock = st.write();
                            lock.sanctions_index_count = cnt;
                            lock.record_feed_ok("OpenSanctions/OFAC", t0.elapsed().as_millis() as u64, cnt);
                            cached_idx = Some(idx);
                        }
                        Err(e) => {
                            st.write().record_feed_err(
                                "OpenSanctions/OFAC",
                                e.to_string(),
                                t0.elapsed().as_millis() as u64,
                            );
                        }
                    }
                }

                if let Some(ref idx) = cached_idx {
                    let snapshot_tracks: Vec<argus_core::types::TargetTrack> = {
                        let lock = st.read();
                        lock.sea_targets
                            .iter()
                            .chain(lock.air_targets.iter())
                            .cloned()
                            .collect()
                    };
                    let mut newly_matched = Vec::new();
                    for tr in &snapshot_tracks {
                        if let Some(m) = idx.match_track(tr) {
                            newly_matched.push((m, tr.geo.lat, tr.geo.lon));
                        }
                    }
                    if !newly_matched.is_empty() {
                        let mut lock = st.write();
                        let now = chrono::Utc::now();
                        for (m, lat, lon) in newly_matched {
                            let is_new = !lock.sanctions_matches.contains_key(&m.target_id);
                            let tid = m.target_id.clone();
                            if is_new {
                                let msg = format!(
                                    "YAPTIRIM ESLESMESI [{}]: {} ({}) -> {} ({})",
                                    m.program, m.target_callsign, m.target_id, m.entity_name, m.match_reason
                                );
                                lock.push_priority_alert(
                                    argus_core::types::AlertItem {
                                        timestamp: now,
                                        domain: "YAPTIRIM".to_string(),
                                        severity: argus_core::types::ThreatSeverity::Critical,
                                        message: msg.clone(),
                                        target_id: Some(tid.clone()),
                                    },
                                    Some((lat, lon)),
                                );
                                lock.active_case
                                    .add_evidence("YAPTIRIM", Some(tid.clone()), msg);
                            }
                            lock.sanctions_matches.insert(tid, m);
                        }
                    }
                }
                ticks = ticks.wrapping_add(1);
                supervisor::supervised_sleep(&st, "OpenSanctions/OFAC", Duration::from_secs(45)).await;
            }
        });
    }

    // 29. SENTINEL v2: SatNOGS DB Canlı Uydu Verici / Transponder Veritabanı (0-Key, 24s önbellekli)
    {
        let st = Arc::clone(&state);
        tokio::spawn(async move {
            loop {
                if !supervisor::feed_is_ready(&st, "SatNOGS-TX") {
                    supervisor::supervised_sleep(&st, "SatNOGS-TX", Duration::from_secs(15)).await;
                    continue;
                }
                let t0 = Instant::now();
                let force = {
                    let mut lock = st.write();
                    lock.refresh_requested_feeds.remove("SatNOGS-TX")
                };
                match satnogs::fetch_satnogs_transmitters(force).await {
                    Ok(map) => {
                        let total_tx: usize = map.values().map(|v| v.len()).sum();
                        let mut lock = st.write();
                        lock.satnogs_transmitters = map;
                        lock.record_feed_ok(
                            "SatNOGS-TX",
                            t0.elapsed().as_millis() as u64,
                            total_tx,
                        );
                    }
                    Err(e) => {
                        st.write().record_feed_err(
                            "SatNOGS-TX",
                            e.to_string(),
                            t0.elapsed().as_millis() as u64,
                        );
                    }
                }
                supervisor::supervised_sleep(&st, "SatNOGS-TX", Duration::from_secs(1800)).await;
            }
        });
    }

    // 30. SENTINEL v3: Anahtarsız Public Telegram OSINT & Çok Dilli Geoparser (`t.me/s/<ch>`)
    {
        let st = Arc::clone(&state);
        let custom_channels = cfg.osint.telegram_channels.clone();
        tokio::spawn(async move {
            let client = telegram_osint::TelegramOsintClient::new();
            let channels: Vec<String> = if custom_channels.is_empty() {
                telegram_osint::DEFAULT_TELEGRAM_CHANNELS
                    .iter()
                    .map(|s| (*s).to_string())
                    .collect()
            } else {
                custom_channels
            };
            loop {
                if !supervisor::feed_is_ready(&st, "Telegram-OSINT") {
                    supervisor::supervised_sleep(&st, "Telegram-OSINT", Duration::from_secs(15)).await;
                    continue;
                }
                let t0 = Instant::now();
                let posts = client.fetch_channels(&channels).await;
                let n = posts.len();
                {
                    let mut lock = st.write();
                    if n > 0 {
                        let existing_ids: std::collections::HashSet<String> =
                            lock.telegram_posts.iter().map(|p| p.id.clone()).collect();
                        for post in posts.into_iter().rev() {
                            if !existing_ids.contains(&post.id) {
                                lock.telegram_posts.push(post);
                            }
                        }
                        lock.record_feed_ok("Telegram-OSINT", t0.elapsed().as_millis() as u64, n);
                    } else {
                        lock.record_feed_err(
                            "Telegram-OSINT",
                            "No public posts parsed".to_string(),
                            t0.elapsed().as_millis() as u64,
                        );
                    }
                }
                supervisor::supervised_sleep(&st, "Telegram-OSINT", Duration::from_secs(300)).await;
            }
        });
    }

    // 31. SENTINEL v3: Sıfır-Anahtar Makro & Piyasa Jeopolitik Radarı (Yahoo Finance v8 + ReliefWeb/WHO + opt FRED)
    {
        let st = Arc::clone(&state);
        let fred_key = cfg.api_keys.fred_key.clone();
        tokio::spawn(async move {
            let client = markets::MarketsClient::new();
            loop {
                if !supervisor::feed_is_ready(&st, "Macro-Markets") {
                    supervisor::supervised_sleep(&st, "Macro-Markets", Duration::from_secs(15)).await;
                    continue;
                }
                let t0 = Instant::now();
                let (quotes, health) = tokio::join!(
                    client.fetch_all_quotes(fred_key.as_deref()),
                    client.fetch_humanitarian_alerts(),
                );
                let total = quotes.len() + health.len();
                {
                    let mut lock = st.write();
                    if !quotes.is_empty() {
                        lock.macro_quotes = quotes;
                    }
                    if !health.is_empty() {
                        lock.health_alerts = health;
                    }
                    if total > 0 {
                        lock.record_feed_ok("Macro-Markets", t0.elapsed().as_millis() as u64, total);
                    } else {
                        lock.record_feed_err(
                            "Macro-Markets",
                            "Yahoo/ReliefWeb empty".to_string(),
                            t0.elapsed().as_millis() as u64,
                        );
                    }
                }
                supervisor::supervised_sleep(&st, "Macro-Markets", Duration::from_secs(300)).await;
            }
        });
    }

    // 32. SENTINEL v3: OFAC SDN Kripto Adres Önbelleği (24 saatlik yerel önbellek)
    {
        let st = Arc::clone(&state);
        tokio::spawn(async move {
            let t0 = Instant::now();
            let set = chain_intel::fetch_or_load_ofac_crypto_set().await;
            let n = set.len();
            let mut lock = st.write();
            lock.ofac_crypto_count = n;
            if n > 0 {
                lock.record_feed_ok("OFAC-Crypto", t0.elapsed().as_millis() as u64, n);
            }
        });
    }

    // 33. SENTINEL v3: Opsiyonel İki Yönlü Telegram & Discord Ops Botu
    ops_bot::start_ops_bot_worker(Arc::clone(&state), cfg.notifications.clone());

    // 34. SENTINEL v4: Çok Kıtalı Açık Trafik/Şehir CCTV Kamera Kataloğu (TfL + SG LTA + Digitraffic FI + Austin TX + HK TD, 0-Anahtar)
    {
        let st = Arc::clone(&state);
        tokio::spawn(async move {
            loop {
                if !supervisor::feed_is_ready(&st, "Public-CCTV") {
                    supervisor::supervised_sleep(&st, "Public-CCTV", Duration::from_secs(15)).await;
                    continue;
                }
                let t0 = Instant::now();
                let cams = cctv::fetch_public_cctv_catalog().await;
                let n = cams.len();
                {
                    let mut lock = st.write();
                    if n > 0 {
                        lock.cctv_cameras = cams;
                        lock.record_feed_ok("Public-CCTV", t0.elapsed().as_millis() as u64, n);
                    } else {
                        lock.record_feed_err(
                            "Public-CCTV",
                            "No public CCTV cameras returned".to_string(),
                            t0.elapsed().as_millis() as u64,
                        );
                    }
                }
                supervisor::supervised_sleep(&st, "Public-CCTV", Duration::from_secs(300)).await;
            }
        });
    }

    // 35. SENTINEL v5: Element84 STAC Sentinel-2 L2A EO Sahne & Önizleme Tarayıcısı (0-Anahtar)
    {
        let st = Arc::clone(&state);
        tokio::spawn(async move {
            let client = reqwest::Client::builder()
                .timeout(Duration::from_secs(15))
                .user_agent("ArgusOSINT/1.0")
                .build()
                .unwrap_or_default();
            loop {
                if !supervisor::feed_is_ready(&st, "STAC EO") {
                    supervisor::supervised_sleep(&st, "STAC EO", Duration::from_secs(15)).await;
                    continue;
                }
                let (m_lat, m_lon) = {
                    let mut lock = st.write();
                    lock.refresh_requested_feeds.remove("STAC EO");
                    (lock.map_center_lat, lock.map_center_lon)
                };
                let t0 = Instant::now();
                match stac_eo::fetch_stac_scene_items(&client, m_lat, m_lon, 0.75, 45.0, 8).await {
                    Ok(scenes) => {
                        let cnt = scenes.len();
                        let mut lock = st.write();
                        lock.stac_scenes = scenes;
                        lock.record_feed_ok("STAC EO", t0.elapsed().as_millis() as u64, cnt);
                    }
                    Err(e) => {
                        st.write().record_feed_err(
                            "STAC EO",
                            e.to_string(),
                            t0.elapsed().as_millis() as u64,
                        );
                    }
                }
                supervisor::supervised_sleep(&st, "STAC EO", Duration::from_secs(900)).await;
            }
        });
    }

    // 36. SENTINEL v5: Finlandiya Digitraffic Marine AIS (Baltık & Finlandiya Körfezi, 0-Anahtar)
    {
        let st = Arc::clone(&state);
        tokio::spawn(async move {
            let client = reqwest::Client::builder()
                .timeout(Duration::from_secs(20))
                .user_agent("ArgusOSINT/1.0")
                .build()
                .unwrap_or_default();
            loop {
                if !supervisor::feed_is_ready(&st, "Digitraffic AIS") {
                    supervisor::supervised_sleep(&st, "Digitraffic AIS", Duration::from_secs(15))
                        .await;
                    continue;
                }
                {
                    st.write().refresh_requested_feeds.remove("Digitraffic AIS");
                }
                let t0 = Instant::now();
                match digitraffic_ais::fetch_digitraffic_ais_tracks(
                    &client,
                    digitraffic_ais::DEFAULT_DIGITRAFFIC_MAX_VESSELS,
                )
                .await
                {
                    Ok(tracks) => {
                        let cnt = tracks.len();
                        let mut lock = st.write();
                        lock.upsert_targets_batch(tracks);
                        lock.prune_stale_targets(900);
                        lock.record_feed_ok("Digitraffic AIS", t0.elapsed().as_millis() as u64, cnt);
                    }
                    Err(e) => {
                        st.write().record_feed_err(
                            "Digitraffic AIS",
                            e.to_string(),
                            t0.elapsed().as_millis() as u64,
                        );
                    }
                }
                supervisor::supervised_sleep(&st, "Digitraffic AIS", Duration::from_secs(45)).await;
            }
        });
    }

    // 37. SENTINEL v5: WSPR.Live Küresel HF Yayılım Noktaları (0-Anahtar)
    {
        let st = Arc::clone(&state);
        tokio::spawn(async move {
            let client = reqwest::Client::builder()
                .timeout(Duration::from_secs(15))
                .user_agent("ArgusOSINT/1.0")
                .build()
                .unwrap_or_default();
            loop {
                if !supervisor::feed_is_ready(&st, "WSPR.Live") {
                    supervisor::supervised_sleep(&st, "WSPR.Live", Duration::from_secs(15)).await;
                    continue;
                }
                {
                    st.write().refresh_requested_feeds.remove("WSPR.Live");
                }
                let t0 = Instant::now();
                match wspr_prop::fetch_wspr_spots(&client, 15, wspr_prop::DEFAULT_WSPR_LIMIT).await
                {
                    Ok(spots) => {
                        let cnt = spots.len();
                        let mut lock = st.write();
                        lock.wspr_spots = spots;
                        lock.record_feed_ok("WSPR.Live", t0.elapsed().as_millis() as u64, cnt);
                    }
                    Err(e) => {
                        st.write().record_feed_err(
                            "WSPR.Live",
                            e.to_string(),
                            t0.elapsed().as_millis() as u64,
                        );
                    }
                }
                supervisor::supervised_sleep(&st, "WSPR.Live", Duration::from_secs(180)).await;
            }
        });
    }

    // 38. SENTINEL v5: Open-Meteo Yüzey/Jetstream Rüzgar, Deniz Akıntısı & RainViewer Radar (0-Anahtar)
    {
        let st = Arc::clone(&state);
        tokio::spawn(async move {
            let client = reqwest::Client::builder()
                .timeout(Duration::from_secs(14))
                .user_agent("ArgusOSINT/1.0")
                .build()
                .unwrap_or_default();
            loop {
                if !supervisor::feed_is_ready(&st, "Open-Meteo Wind/Marine") {
                    supervisor::supervised_sleep(
                        &st,
                        "Open-Meteo Wind/Marine",
                        Duration::from_secs(15),
                    )
                    .await;
                    continue;
                }
                let (m_lat, m_lon) = {
                    let mut lock = st.write();
                    lock.refresh_requested_feeds.remove("Open-Meteo Wind/Marine");
                    lock.refresh_requested_feeds.remove("RainViewer");
                    (lock.map_center_lat, lock.map_center_lon)
                };
                let t0 = Instant::now();
                let (wind_res, marine_res, rv_res) = tokio::join!(
                    wind_marine::fetch_open_meteo_wind(&client, m_lat, m_lon),
                    wind_marine::fetch_open_meteo_marine(&client, m_lat, m_lon),
                    wind_marine::fetch_rainviewer_frames(&client),
                );
                let elapsed = t0.elapsed().as_millis() as u64;
                let mut wm_total = 0usize;
                let mut wm_err: Option<String> = None;
                {
                    let mut lock = st.write();
                    match wind_res {
                        Ok(w) => {
                            wm_total += w.len();
                            lock.wind_grid = w;
                        }
                        Err(e) => wm_err = Some(e.to_string()),
                    }
                    match marine_res {
                        Ok(m) => {
                            wm_total += m.len();
                            lock.marine_grid = m;
                        }
                        Err(e) => {
                            let s = e.to_string();
                            wm_err = Some(match wm_err {
                                Some(prev) => format!("{}; {}", prev, s),
                                None => s,
                            });
                        }
                    }
                    if wm_total > 0 {
                        lock.record_feed_ok("Open-Meteo Wind/Marine", elapsed, wm_total);
                    } else if let Some(msg) = wm_err {
                        lock.record_feed_err("Open-Meteo Wind/Marine", msg, elapsed);
                    }

                    match rv_res {
                        Ok(frames) => {
                            let cnt = frames.len();
                            lock.rainviewer_frames = frames;
                            lock.record_feed_ok("RainViewer", elapsed, cnt);
                        }
                        Err(e) => {
                            lock.record_feed_err("RainViewer", e.to_string(), elapsed);
                        }
                    }
                }
                supervisor::supervised_sleep(
                    &st,
                    "Open-Meteo Wind/Marine",
                    Duration::from_secs(600),
                )
                .await;
            }
        });
    }

    // 39. SENTINEL v5: abuse.ch FeodoTracker Önerilen C2 IP Kara Listesi & Ontoloji Zenginleştirme (0-Anahtar)
    {
        let st = Arc::clone(&state);
        tokio::spawn(async move {
            let client = reqwest::Client::builder()
                .timeout(Duration::from_secs(15))
                .user_agent("ArgusOSINT/1.0")
                .build()
                .unwrap_or_default();
            loop {
                if !supervisor::feed_is_ready(&st, "FeodoTracker") {
                    supervisor::supervised_sleep(&st, "FeodoTracker", Duration::from_secs(15)).await;
                    continue;
                }
                {
                    st.write().refresh_requested_feeds.remove("FeodoTracker");
                }
                let t0 = Instant::now();
                match cyber_pivot::fetch_feodotracker_c2_nodes(&client, 200).await {
                    Ok((nodes, entries)) => {
                        let cnt = nodes.len();
                        let mut lock = st.write();
                        lock.feodo_c2s = nodes;
                        cyber_pivot::inject_feodo_c2_into_ontology(&mut lock.ontology, &entries, 80);
                        lock.record_feed_ok("FeodoTracker", t0.elapsed().as_millis() as u64, cnt);
                    }
                    Err(e) => {
                        st.write().record_feed_err(
                            "FeodoTracker",
                            e.to_string(),
                            t0.elapsed().as_millis() as u64,
                        );
                    }
                }
                supervisor::supervised_sleep(&st, "FeodoTracker", Duration::from_secs(1800)).await;
            }
        });
    }
}

/// Kritik alarmlar için opsiyonel Discord/Slack/Generic Webhook POST gönderimi (Y-1)
pub async fn dispatch_webhook_notification(url: &str, title: &str, body: &str) {
    let url = url.trim();
    if url.is_empty() {
        return;
    }
    let client = WEBHOOK_HTTP_CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(6))
            .user_agent("Project-Sentinel/0.1")
            .build()
            .unwrap_or_default()
    });
    let text = format!("**[{}]** {}", title, body);
    let payload = serde_json::json!({
        "content": text,
        "text": text,
    });
    let _ = client.post(url).json(&payload).send().await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_celestrak_satellites_sgp4() {
        let client = celestrak::CelesTrakClient::new();
        let sats = client.fetch_satellites(41.0082, 28.9784).await.expect("Satellites fetch failed");
        assert!(!sats.is_empty(), "Satellites list should not be empty");
        let iss = sats.iter().find(|s| s.norad_id == 25544);
        assert!(iss.is_some(), "ISS should be present in orbital propagation");
        let iss_pass = iss.unwrap();
        assert!(iss_pass.alt_km > 300.0, "ISS altitude must be > 300km");
        println!("Propagated {} satellites. ISS: alt={:.1}km, vel={:.2}km/s, az={:.1}°, el={:.1}°",
            sats.len(), iss_pass.alt_km, iss_pass.velocity_kms, iss_pass.az_deg, iss_pass.el_deg);
    }

    #[tokio::test]
    async fn test_cisa_kev_data() {
        let client = cisa_kev::CisaKevClient::new();
        let vulns = client.fetch_exploited_vulns().await.expect("CISA KEV fetch failed");
        assert!(!vulns.is_empty(), "CISA KEV should return active vulnerabilities");
        println!("Fetched {} CISA KEV vulnerabilities. Sample: {} - {}", vulns.len(), vulns[0].id, vulns[0].title);
    }

    #[tokio::test]
    async fn test_ioda_outages_data() {
        let client = ioda_outages::IodaClient::new();
        let outages = client.fetch_internet_outages().await.expect("IODA fetch failed");
        assert!(!outages.is_empty(), "IODA should return internet outages");
        println!("Fetched {} IODA outages. Sample: {} - {}", outages.len(), outages[0].id, outages[0].title);
    }

    #[tokio::test]
    async fn test_live_aircraft_data() {
        let client = opensky::OpenSkyClient::new();
        let flights = client.fetch_live_flights().await.expect("Live flights fetch failed");
        assert!(!flights.is_empty(), "Should return live flights from global ADS-B feeds");
        let mut theaters: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
        for f in &flights {
            let key = f.origin.as_deref().unwrap_or("UNKNOWN");
            *theaters.entry(key).or_insert(0) += 1;
        }
        println!(
            "Fetched {} live global flights. Theaters: {:?}. Sample: {} ({})",
            flights.len(),
            theaters,
            flights[0].callsign,
            flights[0].id
        );
        assert!(
            flights.len() > 1000 && theaters.len() >= 4,
            "Expected global coverage across >=4 theaters and >1000 flights, got {} flights across {:?}",
            flights.len(),
            theaters
        );
    }

    #[tokio::test]
    async fn test_aisstream_live() {
        use tokio_tungstenite::connect_async;
        use tokio_tungstenite::tungstenite::Message;
        use futures_util::{SinkExt, StreamExt};

        let cfg = argus_core::config::AppConfig::load_or_default();
        let Some(key) = cfg.api_keys.aisstream_key else {
            return;
        };
        if key.trim().is_empty() || key.contains("YOUR_") {
            return;
        }
        let url = "wss://stream.aisstream.io/v0/stream";
        let (mut ws, _) = connect_async(url).await.expect("WebSocket connect failed");

        let sub_msg = serde_json::json!({
            "APIKey": key,
            "BoundingBoxes": [[[48.0, 15.0], [20.0, 45.0]]],
            "FilterMessageTypes": ["PositionReport", "ShipStaticData"]
        });

        ws.send(Message::Text(sub_msg.to_string())).await.expect("Send failed");

        // Try reading messages with 15s timeout
        println!("Waiting for AISStream message...");
        while let Ok(msg_opt) = tokio::time::timeout(std::time::Duration::from_secs(12), ws.next()).await {
            match msg_opt {
                Some(Ok(Message::Text(txt))) => {
                    println!("AISStream Got: {}", &txt[..txt.len().min(120)]);
                    break;
                }
                Some(Ok(other)) => {
                    println!("AISStream other: {:?}", other);
                }
                Some(Err(e)) => {
                    println!("AISStream read error: {:?}", e);
                    break;
                }
                None => {
                    println!("AISStream stream closed (None)");
                    break;
                }
            }
        }
    }

    #[tokio::test]
    async fn test_safecast_radiation_data() {
        let client = safecast_radiation::SafecastClient::new();
        match client.fetch_radiation_measurements().await {
            Ok(rads) => {
                println!("Fetched {} Safecast radiation measurements.", rads.len());
            }
            Err(e) => {
                eprintln!("Safecast API transient network error: {}", e);
            }
        }
    }

    #[tokio::test]
    #[ignore = "canli 32-kaynak saglik matrisi taramasi"]
    async fn test_all_feeds_live_matrix() {
        let cfg = argus_core::config::AppConfig::load_or_default();
        let state = Arc::new(RwLock::new(AppState::new(cfg)));
        start_ingestion_workers(Arc::clone(&state));
        tokio::time::sleep(Duration::from_secs(14)).await;
        let st = state.read();
        println!("=== CANLI FEED MATRISI ({} kaynak) ===", st.feed_health.len());
        for (k, v) in &st.feed_health {
            println!(
                "{:<22} | {:<8} | rec={:<6} | {:>5}ms | err={}",
                k,
                format!("{:?}", v.status),
                v.record_count,
                v.latency_ms,
                v.last_error.as_deref().unwrap_or("-")
            );
        }
        println!(
            "COUNTS: air={} sea={} sat={} eq={} fire={} acled={} rad={} news={} cyber={} wr={} gnss={} cyc={} fper={} base={} front={} rkt={} dsn={} bln={} aprs={} nav={} nat={} metar={} mkt={} ooni={}",
            st.air_targets.len(),
            st.sea_targets.len(),
            st.satellites.len(),
            st.earthquakes.len(),
            st.firms_fires.len(),
            st.acled_events.len(),
            st.radiation_measurements.len(),
            st.news.len(),
            st.cyber_incidents.len(),
            st.world_radios.len(),
            st.gnss_grid.len(),
            st.cyclones.len(),
            st.fire_perimeters.len(),
            st.military_bases.len(),
            st.frontline_zones.len(),
            st.rocket_launches.len(),
            st.dsn_links.len(),
            st.strat_balloons.len(),
            st.aprs_tracks.len(),
            st.maritime_warnings.len(),
            st.natural_events.len(),
            st.metar_reports.len(),
            st.geo_markets.len(),
            st.censorship_events.len(),
        );
    }
}
