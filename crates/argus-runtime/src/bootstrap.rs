use crate::audio::AudioManager;
use crate::{ipc_mcp, web_map};
use argus_core::config::AppConfig;
use argus_core::state::AppState;
use argus_core::types::Domain;
use parking_lot::RwLock;
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct BootOptions {
    pub config_path: PathBuf,
    pub lang_override: Option<String>,
}

impl Default for BootOptions {
    fn default() -> Self {
        Self {
            config_path: PathBuf::from("config.toml"),
            lang_override: None,
        }
    }
}

/// Paylaşılan uygulama denetleyicisi: TUI ve GUI aynı `AppState`, `AudioManager` ve `IntelligenceVault`
/// örneklerini bu denetleyici üzerinden yönetir.
#[derive(Clone)]
pub struct ArgusController {
    pub state: Arc<RwLock<AppState>>,
    pub audio: AudioManager,
    pub vault: Option<argus_vault::IntelligenceVault>,
}

impl ArgusController {
    pub fn new(
        state: Arc<RwLock<AppState>>,
        audio: AudioManager,
        vault: Option<argus_vault::IntelligenceVault>,
    ) -> Self {
        Self {
            state,
            audio,
            vault,
        }
    }

    /// Konfigürasyon, kayıtlı oturum, DVR, SQLite Vault, ses, ingest işçileri,
    /// yerel Web Harita sunucusu (:8090) ve MCP IPC soketini başlatır.
    /// Not: Aktif bir Tokio runtime bağlamında çağrılmalıdır.
    pub fn boot(opts: &BootOptions) -> Self {
        if let Some(ref lang_arg) = opts.lang_override {
            argus_core::set_active_lang(argus_core::UiLang::from_str_lossy(lang_arg));
        }

        let mut config = AppConfig::load_from_file(&opts.config_path)
            .unwrap_or_else(|_| AppConfig::load_or_default());
        if let Some(ref lang_arg) = opts.lang_override {
            config.ui.language = Some(lang_arg.clone());
        }

        let initial_muted = !config.audio.enabled;
        let audio_volume = config.audio.volume;

        let mut initial_state = AppState::new(config);
        let _ = initial_state.load_session();
        let _ = initial_state
            .dvr
            .load_recent_from_dir(std::path::Path::new("recordings"), 25);

        let vault = argus_vault::IntelligenceVault::open_default().ok();
        if let Some(ref v) = vault {
            v.prune_tracks_older_than_days(7);
            if let Ok(saved_cases) = v.load_all_cases_json() {
                let mut loaded_cases = Vec::new();
                for (_cid, _title, payload) in saved_cases {
                    if let Ok(c) = serde_json::from_str::<argus_core::tradecraft::AchCase>(&payload)
                    {
                        loaded_cases.push(c);
                    }
                }
                if !loaded_cases.is_empty() {
                    initial_state.ach_cases = loaded_cases;
                    initial_state.active_ach_case_idx = 0;
                }
            }
            if let Ok(Some(onto_json)) = v.load_ontology_json() {
                if let Ok(onto) =
                    serde_json::from_str::<argus_core::ontology::TacticalOntology>(&onto_json)
                {
                    if !onto.nodes.is_empty() {
                        initial_state.ontology = onto;
                    }
                }
            }
            if let Some(sea_rows) = initial_state
                .sea_targets
                .is_empty()
                .then(|| v.load_latest_tracks_by_domain("SEA", 120).ok())
                .flatten()
            {
                for s in sea_rows {
                    initial_state.sea_targets.push(argus_core::types::TargetTrack {
                        id: s.target_id,
                        callsign: s.callsign,
                        domain: Domain::Sea,
                        geo: argus_core::types::GeoPoint {
                            lat: s.lat,
                            lon: s.lon,
                            alt_m: s.alt_m,
                        },
                        alt_geom: None,
                        speed_kts: s.speed_kts,
                        heading_deg: s.heading_deg,
                        vertical_rate_fpm: None,
                        squawk: None,
                        is_military: s.is_military,
                        operator_country: None,
                        operator_branch: None,
                        airframe_or_vessel_class: Some(if s.is_military {
                            "Naval Vessel".into()
                        } else {
                            "AIS Vessel".into()
                        }),
                        origin: None,
                        destination: None,
                        vessel_type: Some(if s.is_military {
                            "Naval".into()
                        } else {
                            "AIS".into()
                        }),
                        info: chrono::DateTime::from_timestamp(s.ts_utc, 0)
                            .map(|dt| format!("Vault AIS {}", dt.format("%H:%MZ")))
                            .unwrap_or_else(|| "Vault AIS".into()),
                        last_seen: chrono::Utc::now(),
                    });
                }
            }
            let st_v = v.stats();
            initial_state.vault_stats_summary = format!(
                "{}KB │ {} iz │ {} kayit │ {} vaka",
                st_v.db_size_bytes / 1024,
                st_v.track_rows,
                st_v.intel_rows,
                st_v.case_rows
            );
        }

        let effective_muted = initial_state.audio_muted || initial_muted;
        initial_state.audio_muted = effective_muted;
        let state = Arc::new(RwLock::new(initial_state));
        let sdr_queue = Arc::clone(&state.read().sdr_audio_queue);

        let audio = AudioManager::init(effective_muted, audio_volume, sdr_queue);

        argus_ingest::start_ingestion_workers(Arc::clone(&state));
        web_map::start_web_map_server(Arc::clone(&state));
        ipc_mcp::start_ipc_socket_server(Arc::clone(&state));

        Self {
            state,
            audio,
            vault,
        }
    }

    /// Periyodik (~15s) olarak askeri izleri, alarmları ve OSINT haberlerini SQLite Vault'a yazar.
    pub fn sync_vault_snapshot(&self, st: &mut AppState) {
        let Some(ref vault) = self.vault else {
            return;
        };
        let mut batch = Vec::new();
        for t in st
            .air_targets
            .iter()
            .filter(|t| t.is_military)
            .take(60)
            .chain(st.sea_targets.iter().filter(|t| t.is_military).take(40))
        {
            batch.push(argus_vault::VaultTrackSample {
                ts_utc: t.last_seen.timestamp(),
                domain: if t.domain == Domain::Air {
                    "AIR".into()
                } else {
                    "SEA".into()
                },
                target_id: t.id.clone(),
                callsign: t.callsign.clone(),
                lat: t.geo.lat,
                lon: t.geo.lon,
                alt_m: t.geo.alt_m,
                speed_kts: t.speed_kts,
                heading_deg: t.heading_deg,
                is_military: t.is_military,
            });
        }
        vault.enqueue_tracks(batch);
        for a in st.alerts.iter().rev().take(12) {
            let grade = argus_core::tradecraft::AdmiraltyGrade::for_source_tag(&a.domain);
            vault.enqueue_intel(argus_vault::VaultIntelRecord {
                ts_utc: a.timestamp.timestamp(),
                kind: "ALERT".into(),
                source: a.domain.clone(),
                admiralty: grade.code().to_string(),
                entity_id: a.target_id.clone(),
                title: format!(
                    "[{}] {}",
                    a.domain,
                    a.message.chars().take(72).collect::<String>()
                ),
                body: a.message.clone(),
                lat: None,
                lon: None,
                dedup_key: Some(format!(
                    "alert:{}:{}",
                    a.timestamp.timestamp(),
                    a.message.chars().take(48).collect::<String>()
                )),
            });
        }
        for n in st.news.iter().take(12) {
            let grade = argus_core::tradecraft::AdmiraltyGrade::for_source_tag(&n.source);
            vault.enqueue_intel(argus_vault::VaultIntelRecord {
                ts_utc: n.published.timestamp(),
                kind: "NEWS".into(),
                source: n.source.clone(),
                admiralty: grade.code().to_string(),
                entity_id: None,
                title: n.title.clone(),
                body: format!("{} ({})", n.title, n.link),
                lat: None,
                lon: None,
                dedup_key: Some(format!("news:{}", n.link)),
            });
        }
        let vs = vault.stats();
        st.vault_stats_summary = format!(
            "{}KB │ {} iz │ {} kayit │ {} vaka",
            vs.db_size_bytes / 1024,
            vs.track_rows,
            vs.intel_rows,
            vs.case_rows
        );
    }

    /// Çıkışta oturumu, çizim sahnesini, PoL durumunu, vakaları ve ontolojiyi SQLite Vault'a kaydedip kapatır.
    pub fn save_and_shutdown(&self) {
        {
            let st_r = self.state.read();
            let _ = st_r.save_session();
            let _ = st_r.whiteboard.save_scene();
            let _ = st_r
                .pol_state
                .save_to(&argus_core::pol::PolState::default_path());
            if let Some(ref v) = self.vault {
                for c in &st_r.ach_cases {
                    if let Ok(js) = serde_json::to_string(c) {
                        v.save_case_json(c.id.clone(), c.title.clone(), js);
                    }
                }
                if let Ok(onto_js) = serde_json::to_string(&st_r.ontology) {
                    v.save_ontology_json(onto_js);
                }
                v.flush();
                v.shutdown();
            }
        }
        ipc_mcp::cleanup_ipc_socket();
        self.audio.shutdown();
    }
}
