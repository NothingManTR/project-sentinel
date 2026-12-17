mod app;
mod design;
mod photo_ui;
mod ui;
mod views;
mod widgets;

pub use argus_runtime::{audio, ipc_mcp, web_map};

use app::App;
use argus_core::config::AppConfig;
use argus_runtime::{ArgusController, BootOptions};
use clap::Parser;
use crossterm::{
    cursor::{Hide, Show},
    event::{DisableMouseCapture, EnableMouseCapture},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;
use std::io::{self, stdout};
use std::path::PathBuf;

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

    // 2-4. Ortak ArgusRuntime baslatma (Config, Session, DVR, Vault, Audio, Ingest, WebMap, MCP IPC)
    let ctrl = ArgusController::boot(&BootOptions {
        config_path: args.config.clone(),
        lang_override: args.lang.clone(),
    });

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
    let mut app = App::new(ctrl.clone(), picker);
    let app_res = app.run(&mut terminal).await;

    // 6b. Çıkışta Oturumu, Vakaları & Ontolojiyi SQLite Vault'a Kaydet ve IPC/Audio temizle
    ctrl.save_and_shutdown();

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
