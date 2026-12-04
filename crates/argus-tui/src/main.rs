mod app;
mod audio;
mod design;
mod ipc_mcp;
mod photo_ui;
mod ui;
mod views;
mod web_map;
mod widgets;

use app::App;
use audio::AudioManager;
use argus_core::config::AppConfig;
use argus_core::state::AppState;
use clap::Parser;
use crossterm::{
    cursor::{Hide, Show},
    event::{DisableMouseCapture, EnableMouseCapture},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use parking_lot::RwLock;
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;
use std::io::{self, stdout};
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Parser, Debug)]
#[command(author, version, about = "ARGUS-OSINT Situational Awareness & Global Monitoring Terminal", long_about = None)]
struct Args {
    /// Path to config.toml file
    #[arg(short, long, default_value = "config.toml")]
    config: PathBuf,

    /// Run embedded stdio MCP JSON-RPC 2.0 server (bridges to live TUI via Unix socket)
    #[arg(long)]
    mcp: bool,

    /// Run startup & environment diagnostic check without launching TUI
    #[arg(long)]
    doctor: bool,

    /// Interface language override: "en" (English) or "tr" (Turkish)
    #[arg(long, value_name = "LANG")]
    lang: Option<String>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args = Args::parse();

    if let Some(ref lang_arg) = args.lang {
        argus_core::set_active_lang(argus_core::UiLang::from_str_lossy(lang_arg));
    }

    if args.doctor {
        return ipc_mcp::run_doctor(&args.config).await;
    }

    // 1. Yapılandırma dosyasını yükle
    let mut config = AppConfig::load_from_file(&args.config).unwrap_or_else(|_| {
        AppConfig::load_or_default()
    });
    if let Some(lang_arg) = args.lang.clone() {
        config.ui.language = Some(lang_arg);
    }

    if args.mcp {
        return ipc_mcp::run_mcp_stdio_server(config).await;
    }

    let initial_muted = !config.audio.enabled;
    let audio_volume = config.audio.volume;

    // 2. Global State oluştur + Kayıtlı Oturum, SQLite Vault & DVR Arşivini Geri Yükle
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
                if let Ok(c) = serde_json::from_str::<argus_core::tradecraft::AchCase>(&payload) {
                    loaded_cases.push(c);
                }
            }
            if !loaded_cases.is_empty() {
                initial_state.ach_cases = loaded_cases;
                initial_state.active_ach_case_idx = 0;
            }
        }
        if let Ok(Some(onto_json)) = v.load_ontology_json() {
            if let Ok(onto) = serde_json::from_str::<argus_core::ontology::TacticalOntology>(&onto_json) {
                if !onto.nodes.is_empty() {
                    initial_state.ontology = onto;
                }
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

    // 3. Audio Manager başlat (Gerçek KiwiSDR PCM kuyruğuna bağlı)
    let audio = AudioManager::init(effective_muted, audio_volume, sdr_queue);

    // 4. Veri toplama arka plan işçilerini, yerel Web Harita sunucusunu ve MCP IPC soketini başlat
    argus_ingest::start_ingestion_workers(Arc::clone(&state));
    web_map::start_web_map_server(Arc::clone(&state));
    ipc_mcp::start_ipc_socket_server(Arc::clone(&state));

    // 5. Terminal Ayarları ve Panic Hook
    setup_panic_hook();

    enable_raw_mode()?;
    let mut stdout = stdout();
    if let Err(e) = execute!(stdout, EnterAlternateScreen, EnableMouseCapture, Hide) {
        let _ = disable_raw_mode();
        return Err(e.into());
    }
    let picker = if std::env::var_os("TMUX").is_some() {
        ratatui_image::picker::Picker::from_fontsize((8, 16))
    } else {
        ratatui_image::picker::Picker::from_query_stdio()
            .unwrap_or_else(|_| ratatui_image::picker::Picker::from_fontsize((8, 16)))
    };
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = match Terminal::new(backend) {
        Ok(t) => t,
        Err(e) => {
            let _ = disable_raw_mode();
            let _ = execute!(io::stdout(), LeaveAlternateScreen, DisableMouseCapture, Show);
            return Err(e.into());
        }
    };

    // 6. Ana TUI Uygulamasını Çalıştır
    let mut app = App::new(Arc::clone(&state), audio, picker, vault.clone());
    let app_res = app.run(&mut terminal).await;

    // 6b. Çıkışta Oturumu, Vakaları & Ontolojiyi SQLite Vault'a Kaydet ve IPC soketini temizle
    {
        let st_r = state.read();
        let _ = st_r.save_session();
        let _ = st_r.whiteboard.save_scene();
        let _ = st_r
            .pol_state
            .save_to(&argus_core::pol::PolState::default_path());
        if let Some(ref v) = vault {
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

    // 7. Terminali Güvenle Geri Yükle
    restore_terminal(&mut terminal)?;

    if let Err(e) = app_res {
        eprintln!("[ARGUS HATA]: {}", e);
    }

    Ok(())
}

fn setup_panic_hook() {
    let original_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic_info| {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), LeaveAlternateScreen, DisableMouseCapture, Show);
        original_hook(panic_info);
    }));
}

fn restore_terminal<B: ratatui::backend::Backend + io::Write>(
    terminal: &mut Terminal<B>,
) -> anyhow::Result<()> {
    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture,
        Show
    )?;
    terminal.show_cursor()?;
    Ok(())
}
