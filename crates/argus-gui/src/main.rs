mod app;
mod icons;
mod map;
mod shell;
mod theme;
mod views;
mod widgets;
mod workspace;

use app::ArgusGuiApp;
use argus_core::config::AppConfig;
use argus_runtime::{ipc_mcp, ArgusController, BootOptions};
use clap::Parser;
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(
    author,
    version,
    about = "Project Sentinel v4 (ARGUS-OSINT) — Native Rust GPU Desktop Workstation"
)]
struct Args {
    /// Path to config.toml file
    #[arg(short, long, default_value = "config.toml")]
    config: PathBuf,

    /// Run embedded stdio MCP JSON-RPC 2.0 server (bridges to live GUI/TUI via Unix socket)
    #[arg(long)]
    mcp: bool,

    /// Run startup & environment diagnostic check without launching GUI
    #[arg(long)]
    doctor: bool,

    /// Interface language override: "en" (English) or "tr" (Turkish)
    #[arg(long, value_name = "LANG")]
    lang: Option<String>,

    /// Capture 5 automated QA screenshots into DIR and exit
    #[arg(long, value_name = "DIR")]
    screenshot_qa: Option<PathBuf>,
}

fn main() -> anyhow::Result<()> {
    let args = Args::parse();

    if let Some(ref lang_arg) = args.lang {
        argus_core::set_active_lang(argus_core::UiLang::from_str_lossy(lang_arg));
    }

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .thread_name("argus-tokio")
        .build()?;

    if args.doctor {
        return rt.block_on(ipc_mcp::run_doctor(&args.config));
    }

    if args.mcp {
        let mut config = AppConfig::load_from_file(&args.config)
            .unwrap_or_else(|_| AppConfig::load_or_default());
        if let Some(lang_arg) = args.lang.clone() {
            config.ui.language = Some(lang_arg);
        }
        return rt.block_on(ipc_mcp::run_mcp_stdio_server(config));
    }

    // Tokio runtime baglaminda ortak ArgusRuntime'i baslat (38+ ingest iscisi, Vault, Audio, WebMap, MCP)
    let _guard = rt.enter();
    let ctrl = ArgusController::boot(&BootOptions {
        config_path: args.config.clone(),
        lang_override: args.lang.clone(),
    });

    let screenshot_qa = args.screenshot_qa.clone();
    let native_options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Project Sentinel v4 // ARGUS-OSINT C4ISR Workstation")
            .with_inner_size([1600.0, 960.0])
            .with_min_inner_size([1024.0, 640.0]),
        ..Default::default()
    };

    eframe::run_native(
        "argus-gui",
        native_options,
        Box::new(move |cc| Ok(Box::new(ArgusGuiApp::new(cc, ctrl, screenshot_qa)))),
    )
    .map_err(|e| anyhow::anyhow!("eframe başlatma hatası: {}", e))?;

    Ok(())
}
