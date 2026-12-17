<div align="center">

# Project Sentinel v3 (`argus-osint`)

**Real-Time Multi-Discipline C4ISR OSINT, SIGINT & Tactical Situational Awareness Workstation**

**English** | [Türkçe (README.tr.md)](README.tr.md)

[![Rust CI](https://github.com/NothingManTR/project-sentinel/actions/workflows/ci.yml/badge.svg)](https://github.com/NothingManTR/project-sentinel/actions/workflows/ci.yml)
![Rust](https://img.shields.io/badge/Rust-2021%20Edition-orange?logo=rust)
![TUI](https://img.shields.io/badge/TUI-ratatui%20v0.29-1f6feb)
![Vault](https://img.shields.io/badge/Vault-SQLite%20WAL%20%2B%20FTS5-0f766e)
![MCP](https://img.shields.io/badge/MCP%20v3-24%20Tools-7c3aed)
![Languages](https://img.shields.io/badge/UI%20Lang-EN%20%2F%20TR-2563eb)
![License](https://img.shields.io/badge/License-MIT-green)

*Global ADS-B • Live AIS & 6-Strait Gatekeeper • KiwiSDR HF Audio, DFT Waterfall & Multi-RX DF/TDoA • Multi-INT Convergence & Sweep Delta Engine • Keyless Public Telegram OSINT & Macro Market Radar • BTC/ETH Crypto Wallet & OFAC SDN • 2-Way Telegram/Discord Ops Bot • Multi-Provider LLM Router & OI Forecast • SQLite FTS5 Vault • 24-Tool MCP v3 Server*

</div>

---

**Project Sentinel v3 (`argus-osint`)** is a single-binary, pure-Rust (`ratatui v0.29` + `tokio` + embedded `SQLite WAL/FTS5`) **C4ISR Open-Source & Signals Intelligence workstation** built for the terminal — paired with a local bidirectional Leaflet Web Map and an embedded **24-tool MCP v3 JSON-RPC 2.0 server** for AI agents.

> **Zero Synthetic Data Principle:** Project Sentinel never fabricates tracks, alerts, or telemetry. Every aircraft, vessel, satellite pass, radio waterfall frame, conflict record, corporate LEI filing, and seismic event is ingested live from public zero-key feeds, WebSockets, or optional user-supplied API keys — and persists locally in a zero-dependency SQLite Vault with no Docker or external database required.

---

## Table of Contents

- [Screenshots](#screenshots)
- [What's New in Sentinel v2 ("AEGIS / Gotham")](#whats-new-in-sentinel-v2-aegis--gotham)
- [Capabilities by Intelligence Discipline](#capabilities-by-intelligence-discipline)
- [4-Crate Workspace Architecture](#4-crate-workspace-architecture)
- [Data Sources & API Key Matrix](#data-sources--api-key-matrix)
- [Installation, Configuration & Quickstart](#installation-configuration--quickstart)
- [Embedded MCP Server v2 (18 AI Agent Tools)](#embedded-mcp-server-v2-18-ai-agent-tools)
- [Keyboard & Mouse Command Reference](#keyboard--mouse-command-reference)
- [Testing & Diagnostics](#testing--diagnostics)
- [License](#license)

---

## Screenshots

### 1. Command Deck (`F1`)
> Multi-pane Gotham operations deck featuring the Natural Earth / Raster hero map, unified bottom intel dock, live OSINT DEFCON & 32-country CII telemetry, persistent entity inspector, and inline terminal aircraft photos (`Sixel` / `Halfblocks`).

![Command Deck](docs/screenshots/01-komuta-merkezi.png)

### 2. Global Vector & Raster GEOINT Map (`F2`)
> Official **Natural Earth** `1:50m` global coastlines/borders/lakes + `1:10m` regional detail + `720x360` land mask with 21 toggleable tactical layers: subsea fiber cables, 300 KiwiSDR nodes, platform-shaped aircraft (`ArgusTactical` vector font), OSM Overpass tactical POIs, `[DF-FIX]` uncertainty rings, GNSS integrity grid, and K-4 fusion clusters.

![Global Map](docs/screenshots/02-kuresel-harita.png)

### 3. Global & CENTCOM ADS-B Airspace Radar (`F3`)
> Multi-source ADS-B (`opendata.adsb.fi`, `api.adsb.lol`, 20-sector global mosaic + `OpenSky` + optional local `dump1090`), AOR filtering (`CENTCOM`, `TR/EUCOM`, `AFRICOM`, `INDOPACOM`, `NORTHCOM`, `SOUTHCOM`), military/tanker/ISR heuristics, AAR tanker pairing, emergency squawks (`7500/7600/7700`), and GNSS degradation (`NIC/NACp`).

![Air Radar](docs/screenshots/03-hava-radari-kuresel.png)

### 4. Live KiwiSDR HF Audio, DFT Waterfall & DF/TDoA (`F5`)
> 300 live public `0–30 MHz` KiwiSDR shortwave receivers (`rx.linkfanel.net`), real `/SND` WebSocket PCM audio playback, 60-bin DFT waterfall, optional Band Scanner (`T`), VOX Auto-WAV (`X`), ITU CW Morse Decoder (`C`), World Radio FM analog tuner (`W`), Multi-Receiver DF/RSSI triangulation (`[3]`), and verified `eam.watch` HFGCS EAM messages.

![SIGINT KiwiSDR](docs/screenshots/04-sigint-kiwisdr.png)

### 5. CelesTrak SGP4 Polar Radar & SatNOGS Transponders (`F8`)
> Live `sgp4` orbital propagation from CelesTrak GP TLEs (`ISS`, `Tiangong`, `NOAA`, `Starlink`, EO/SAR recon catalogs), Azimuth/Elevation polar scope, 90-minute ground tracks, cloud-aware recon windows, live **SatNOGS** downlink/uplink transponders, Launch Library 2 rockets, and NASA Deep Space Network 70m dish links.

![Satellite Polar Scope](docs/screenshots/05-uydu-polar-skobu.png)

---

## What's New in Sentinel v3 ("ORACLE / AEGIS+") & v2 ("Gotham")

| Pillar | Highlights |
| :--- | :--- |
| **Multi-INT Convergence & Sweep Delta (`v3`)** | Cross-domain **Convergence Engine** (Spatial/Country/Entity 0–100 score + trend), **Thermal Escalation Clustering** (FIRMS FRP, night ratio, Z-score, `conflict_adjacent`/`energy_adjacent` context), **Sweep Delta** with SHA-256 semantic deduplication & `FLASH`/`PRIORITY`/`ROUTINE` tiers, and **6-stream Global Temporal Baselines** persisted in SQLite Vault. |
| **Keyless Telegram, Macro & Crypto/RECON (`v3`)** | Unauthenticated **Public Telegram OSINT (`t.me/s/`)** balanced HTML parser + multilingual geoparser (`F6` → `[6:TG]`), **Yahoo Finance v8 + WHO/ReliefWeb + optional FRED** geopolitical macro radar (`F6` → `[7:MACRO]`), **BTC (Blockstream) + ETH (Blockscout) + US OFAC SDN Crypto** tracing (`F7`), plus **Hudson Rock Infostealer**, **MAC OUI**, and automatic **RDAP → OFAC SDN** cross-checks. |
| **2-Way Ops Bot, Multi-LLM & OI Forecast (`v3`)** | Whitelisted **2-way Telegram Ops Bot** (`/status`, `/brief`, `/delta`, `/cii`, `/alerts`, `/query`, `/mute`, `/unmute`) + color-coded **Discord Rich Embeds**, **8-provider LLM Router** (`Gemini`, `Ollama`, `OpenAI`, `Anthropic`, `OpenRouter`, `Groq`, `DeepSeek`, `Mistral`), **Claim Verification (`V`)**, and Polymarket-calibrated **OI Multi-Actor Scenario Forecast (`O`)**. |
| **Public CCTV, AOI GeoJSON & MCP v3 (`v3`)** | Keyless **Public Traffic CCTV** catalog (TfL JamCam + ITS), one-click **Save-an-Area RFC 7946 GeoJSON** export of all live targets inside drawn polygons, and **24-tool MCP Server v3** (`get_convergence_cards`, `get_sweep_delta`, `query_telegram_osint`, `get_macro_markets`, `trace_crypto_wallet`, `verify_claim`). |
| **Gotham Shell v2 & Bilingual UI** | Replaced cramped top tabs with a **Collapsible Left Icon+Label Navigation Rail** (`Ctrl+N`, 17-col / 5-col / hidden), a clean **2-row Gotham HUD**, **3 Dashboard layouts** (`Alt+L`), **6 real-time Sensor Optics** (`Graphite`, `NVG`, `FLIR Ironbow`, `CRT Amber`, `Noir`, `Omarchy Live` via `T` / `Alt+1-6`), and full **English / Turkish** switching (`--lang en`, `ARGUS_LANG=en`, `[ui] language = "en"`, or live `Alt+G` / `[EN]` HUD pill). |
| **Embedded SQLite Vault (`argus-vault`)** | Zero-server `SQLite WAL + FTS5` intelligence database (`~/.local/share/argus-osint/sentinel_vault.db`) with dedicated non-blocking batch writer (`argus-vault-writer`), 7-day rolling track history, instant FTS5 full-text search modal (`Ctrl+G`), and persistent cases/ontology across sessions. |
| **NATO / CIA / ICD 203 Workbench** | Dedicated **Analysis & Case Workbench** (`Ctrl+W`): automatic **NATO STANAG 2511 Admiralty grading (`A1–F6`)**, interactive **ACH (Analysis of Competing Hypotheses)** inconsistency matrix, **ICD 203 WEP** probability scoring, and Markdown + STIX 2.1 case export. |
| **Gotham Ontology & Link Graph** | Interactive 1-hop / 2-hop ego-graph (`L`) linking aircraft, vessels, military bases, cyber pivots, sanctions matches, OSM POIs, and GLEIF organizations with source provenance, plus **STIX 2.1** and **GraphML** export. |
| **4 New Zero-Key Intel Modules** | **SatNOGS** live satellite transmitters (`F8`), **Multi-Receiver KiwiSDR DF/RSSI Triangulation** (`F5` → `[3]`), **OSM Overpass Tactical POI Scanner** (`F2`), **GLEIF LEI Corporate & Ship-Owner Resolution** (`F7`), and **Bellingcat SunCalc Solar/Shadow Chronolocation** (`F11` → `[2]`). |
| **Live Sensor Ops Center (`F12`)** | Real-time feed supervisor with automatic **Circuit Breaker** (`30s → 60s → 180s → 300s` backoff), per-feed latency sparklines, live `Pause/Resume` (`Space`), `Refresh Now` (`R`), `Refresh All` (`A`), AIP Playbook rules, and Pattern-of-Life (PoL) anomaly dashboard. |

---

## Capabilities by Intelligence Discipline

### Command, Analytics & AI (`F1`, `Ctrl+W`, `L`, `Shift+A`)
- **Analyst Query Bar (`:`):** Sub-millisecond structured queries directly over live telemetry (`alt>40000 mil`, `near:Incirlik 300km`, `sat:ISS pass`, `class:tanker`, `count:flights`, `geo:41.0,28.9`) with freshness reporting and camera fly-to.
- **Nearby Contacts Radar Ring (`Y`):** Dynamic `25–1000 km` multi-domain proximity ring around map center or selected target.
- **Autonomous Analytics:** Pattern-of-Life (`PoL`) hourly military base surge Z-score detection & convoy/co-traveler correlation, **OpenSanctions / OFAC SDN** live vessel & aircraft screening, **32-Country 7-Stream CII** (Country Instability Index), and declarative **AIP Playbooks** (`~/.config/argus-osint/playbooks.toml`).
- **AI Strategic Analyst (`Shift+A` / `Ctrl+A`):** Supports **Google Gemini** (`gemini-3.8-flash` with automatic fallback chain) and air-gapped **local Ollama** across 6 modes (Global Flashpoint, Selected Target, Regional Crisis, Custom Prompt, Red-Cell OPFOR, Delta Analysis) using **ICD 203 WEP** & **NATO A1–F6** tradecraft prompts plus multi-turn follow-up (`F`).

### GEOINT, AIRINT, SEAINT & Cockpit (`F2`, `F3`, `F4`, `K`, `X`)
- **Dual Map Engine:** 4 terminal render modes (`HalfBlockTerrain`, `HalfBlockDarkTile`, `HalfBlockSatellite`, `BrailleVector` via `V`) + bidirectional **Leaflet Web Map** at `http://127.0.0.1:8090` (`Shift+W`).
- **Tactical Whiteboard (`X`):** Draw persistent Pins, Routes, and **Geofence Polygons** with live breach alerts, exported to **GeoJSON** & **KML** (`G`).
- **DVR Timeline Replay:** Automatic rolling JSONL snapshot recording (`recordings/`), rewind (`-5m`/`-15m`), playback (`1x/5x/10x`), and daily target route trails.
- **Maritime Intelligence (`F4`):** Live AIS (`10,000` vessels), MID flag decoding, **6-Strait Gatekeeper** counters (Istanbul, Canakkale, Hormuz, Bab el-Mandeb, Suez, Gibraltar), **Dark-Ship** dead-reckoning predictions, STS transfer alerts, and NGA MSI NAVAREA/ASAM warnings.
- **Terminal Cockpit (`K`):** Live PFD artificial horizon, airspeed/altitude tapes, heading compass, and 50 NM TCAS traffic scope locked to any tracked aircraft.

### SIGINT, SATINT, OSINT, CYBERINT & MASINT (`F5`–`F11`)
- **SIGINT (`F5`):** 300 live KiwiSDR receivers (`/SND` PCM audio + DFT waterfall + Scanner/VOX/CW), Radio Browser **World Radio FM/News** analog tuner (`[2]`), **Multi-Receiver DF/TDoA Locator** (`[3]`), Reverse Beacon Network HF propagation spots, and `eam.watch` HFGCS EAM feed.
- **OSINT (`F6`):** Global crisis RSS feeds, GDELT kinetic conflict feed, EVI escalation velocity index, 32-country CII dashboard, and Polymarket geopolitical odds.
- **CYBERINT (`F7`):** Shodan / InternetDB + RIPE BGP + 16-port live TCP banner recon, 0-key recursive **Cyber Graph Pivot** (`Ctrl+P`: RDAP + DoH DNS + RIPEstat + URLhaus), **GLEIF LEI** corporate ownership lookup, CISA KEV, IODA outages, RIPE RIS Live BGP anomalies, and OONI censorship telemetry.
- **SATINT (`F8`):** CelesTrak SGP4 polar radar, recon satellite pass windows, **SatNOGS** live transponders, Launch Library 2 launches, and NASA DSN links.
- **MASINT (`F9`):** USGS/Kandilli/EMSC seismic network (with shallow blast detection), NASA FIRMS VIIRS thermal hotspots, WFIGS fire perimeters, NOAA cyclones, GDACS/EONET hazards, Safecast CBRN radiation, NOAA SWPC space weather, AviationWeather METAR, and NOTAM/SIGMET warnings.
- **Tactical Utilities (`F10`–`F11`):** Persistent Markdown/HTML Briefing Archive & Notepad (`F10`), Aviation/Maritime/RF Unit Converter Calculator (`F11` → `[1]`), and **Bellingcat SunCalc Solar/Shadow Chronolocation** (`F11` → `[2]`).

---

## 4-Crate Workspace Architecture

```mermaid
flowchart TB
    subgraph Ingest["crates/argus-ingest (38+ Live Feeds & Supervisor)"]
        SUP["Feed Supervisor\n(Circuit Breaker + Pause/Resume + Refresh)"]
        FEEDS["ADS-B · AIS · KiwiSDR/DF · SatNOGS · SGP4\nGDELT · CISA · IODA · RIS Live · OONI\nOSM Overpass · GLEIF LEI · OpenSanctions · Gemini/Ollama"]
        SUP --> FEEDS
    end

    subgraph Vault["crates/argus-vault (Embedded SQLite WAL + FTS5)"]
        DB["sentinel_vault.db\n• track_history (7d rolling)\n• intel_records + intel_fts (FTS5)\n• cases_store & ontology_store"]
    end

    subgraph Core["crates/argus-core (Domain Engine & Tradecraft)"]
        CORE["AppState · i18n (EN/TR) · tradecraft.rs (A1-F6 / ACH / ICD 203 / SunCalc)\nontology.rs · cii.rs · pol.rs · playbooks.rs · fusion.rs · whiteboard.rs"]
    end

    subgraph TUI["crates/argus-tui (Gotham Shell v2, Web Map & MCP v2)"]
        UI["Collapsible NavRail + 2-Row HUD + 15 Views\nLocal Leaflet Web Map (:8090) + 18-Tool MCP Server (--mcp)"]
    end

    Ingest --> Core
    Core <--> Vault
    TUI <--> Core
    TUI <--> Vault
```

| Crate | Responsibility |
| :--- | :--- |
| `crates/argus-core` | Core telemetry models, `AppState`, `i18n` (`EN`/`TR`), NATO Admiralty / ACH / ICD 203 / SunCalc (`tradecraft.rs`), `TacticalOntology`, 32-country CII, Pattern-of-Life, AIP Playbooks, K-4 fusion, DVR, and Whiteboard. |
| `crates/argus-vault` | Embedded `rusqlite` (bundled SQLite) WAL + FTS5 intelligence vault with asynchronous batch writer (`argus-vault-writer`) and instant full-text / track-history query APIs. |
| `crates/argus-ingest` | 38+ async ingestion clients, smart Feed Supervisor with Circuit Breaker, KiwiSDR `/SND` PCM + DSP (Scanner/VOX/CW) + Multi-RX DF, SatNOGS, OSM Overpass, GLEIF LEI, Cyber Pivot, OpenSanctions, and Gemini/Ollama AI. |
| `crates/argus-tui` | Ratatui Gotham Shell v2, responsive left NavRail, 15 full workspaces, Natural Earth/Raster map engine, custom vector font generator (`argus-fontgen`), Rodio audio engine, Axum Web Map, `--doctor`, and 18-tool `--mcp` server. |

---

## Data Sources & API Key Matrix

**30+ intelligence feeds work immediately with zero API keys.** Optional keys unlock additional depth:

| Source / Capability | Key Required? | Notes |
| :--- | :---: | :--- |
| `adsb.fi` / `adsb.lol` / `OpenSky` ADS-B & GNSS Grid | **Zero-Key** | Global 20-sector coverage + military/ISR + GNSS NIC/NACp |
| `CelesTrak` SGP4 + `SatNOGS` Transmitters + `LL2` + `NASA DSN` | **Zero-Key** | Live orbital propagation + 24h cached transponder DB |
| `KiwiSDR` (300 HF RX) + `Multi-RX DF` + `World Radio` + `eam.watch` | **Zero-Key** | Live shortwave PCM audio, DFT waterfall & FM streams |
| `OSM Overpass` POIs + `GLEIF LEI` + `OpenSanctions/OFAC` | **Zero-Key** | Tactical facilities, corporate/ship owners & sanctions |
| `USGS` / `Kandilli` / `EMSC` / `GDACS` / `NOAA` / `WFIGS` / `METAR` | **Zero-Key** | Global seismic, disasters, cyclones, wildfires & weather |
| `GDELT` Conflicts + `Crisis RSS` + `Polymarket` + `DeepStateMap` | **Zero-Key** | Conflict events, EVI/CII scoring, markets & frontlines |
| `CISA KEV` / `IODA` / `RIPE RIS Live` / `OONI` / `InternetDB` / `URLhaus` | **Zero-Key** | Cyber vulns, outages, BGP anomalies, censorship & pivot |
| `TeleGeography` Cables + `SondeHub` + `APRS/OGN` + `Safecast` | **Zero-Key** | Subsea cables, balloons, FLARM/SAR & CBRN radiation |
| `AISStream` Live Global Maritime WebSocket | Optional | Free API key (`aisstream.io`) via `config.toml` or `ARGUS_AISSTREAM_KEY` |
| `NASA FIRMS` VIIRS Thermal Hotspots | Optional | Free `MAP_KEY` via `config.toml` or `ARGUS_FIRMS_KEY` |
| `Gemini AI` / Local `Ollama` Strategic Analyst | Optional | `ARGUS_GEMINI_KEY` / `GEMINI_API_KEY` or local `ollama_url` |
| `Shodan` / `OpenWeather` / `FlightAware` / `ACLED` / Local `dump1090` | Optional | All have zero-key fallbacks (`InternetDB`, `hexdb.io`, `GDELT`) |

---

## Installation, Configuration & Quickstart

### Prerequisites
- **Rust toolchain** (`1.80+`, `cargo`)
- **Linux audio/optional tools:** ALSA/PipeWire (`libasound2-dev` on Debian/Ubuntu or `alsa-lib` on Arch for building `rodio`) and `ffmpeg` (optional, for World Radio FM streams). SQLite is bundled automatically via `rusqlite`.

### 1. Clone & Build
```bash
git clone https://github.com/NothingManTR/project-sentinel.git
cd project-sentinel
cargo build --release --bin argus-osint
```

### 2. Configure (Optional — Works Out-of-the-Box Without Keys)
```bash
cp config.example.toml config.toml
# Edit config.toml to set `[ui] language = "en"` (or "tr") and any optional API keys
```
> Security note: `config.toml` is listed in `.gitignore` and is never committed. All keys can also be supplied via `ARGUS_*` environment variables (`ARGUS_LANG`, `ARGUS_AISSTREAM_KEY`, `ARGUS_GEMINI_KEY`, `ARGUS_FIRMS_KEY`, `ARGUS_SHODAN_KEY`).

### 3. Run
```bash
# Launch in English:
./target/release/argus-osint --lang en

# Launch in Turkish:
./target/release/argus-osint --lang tr

# Run system, font, SQLite Vault & API diagnostics:
./target/release/argus-osint --lang en --doctor

# Optional: install custom 8-direction tactical aircraft/vessel vector font:
cargo run --release --bin argus-fontgen
mkdir -p ~/.local/share/fonts && cp assets/fonts/ArgusTactical.ttf ~/.local/share/fonts/ && fc-cache -f
```

---

## Embedded MCP Server v2 (18 AI Agent Tools)

Project Sentinel ships with a built-in stdio **Model Context Protocol (JSON-RPC 2.0)** server (`argus-osint --mcp`) that automatically bridges to a running TUI instance over a user-private `0600` Unix domain socket (`$XDG_RUNTIME_DIR/argus-sentinel.sock`), or runs headless if no TUI is open.

```json
{
  "mcpServers": {
    "project-sentinel": {
      "command": "/path/to/project-sentinel/target/release/argus-osint",
      "args": ["--mcp", "--lang", "en"]
    }
  }
}
```

| # | MCP Tool | Description |
| :-: | :--- | :--- |
| 1 | `get_sitrep_snapshot` | Live multi-domain counts, HUD summary, camera state, optics & recent alerts |
| 2 | `analyst_query` | Run structured queries (`alt>40000 mil`, `near:Incirlik 300km`, `sat:ISS pass`, `geo:`) |
| 3 | `nearby_contacts` | Multi-layer proximity search within `radius_km` of `(lat, lon)` |
| 4 | `query_flights` | Filter live ADS-B targets by military flag, altitude & limit |
| 5 | `query_vessels` | Query live AIS fleet & naval warships |
| 6 | `satellite_next_pass` | Compute next SGP4 pass for a named satellite |
| 7 | `feed_health` | Retrieve status, latency, record counts & errors across all feeds |
| 8 | `fly_to` | Pan/zoom the live TUI map camera to a place, base, or `(lat, lon)` |
| 9 | `set_sensor_optics` | Switch live TUI optics (`graphite`, `nvg`, `flir`, `crt`, `noir`, `omarchy`) |
| 10 | `add_map_annotation` | Add a persistent Pin, Route, or Geofence polygon to the Tactical Whiteboard |
| 11 | `query_ontology_graph` | Fetch 1-hop or 2-hop ego-graph & provenance from the Gotham Ontology |
| 12 | `get_cii_rankings` | Retrieve 32-country 7-stream Country Instability Index rankings |
| 13 | `check_sanctions` | Query live target sanctions matches & local OpenSanctions/OFAC index |
| 14 | `cyber_pivot` | Run 0-key recursive RDAP + DoH DNS + RIPEstat BGP + URLhaus graph pivot |
| 15 | `vault_search` | Search embedded SQLite FTS5 archive & 7-day target track history |
| 16 | `manage_case_ach` | List cases, evaluate ACH/WEP scores, or add NATO Admiralty-graded evidence |
| 17 | `scan_tactical_poi` | Scan OSM Overpass military/radar/airfield/port/power POIs & link to graph |
| 18 | `lookup_corporate_owner` | Resolve GLEIF LEI corporate/ship-owner entities & link to Ontology Graph |

---

## Keyboard & Mouse Command Reference

| Shortcut | Action |
| :--- | :--- |
| `Ctrl+K` | Global **Command Palette** (views, actions, regions, live targets) |
| `Ctrl+N` / `[≡]` | Toggle **Left Navigation Rail** (Full / Compact Icon / Hidden) |
| `Alt+G` / `[EN]` | Switch **Interface Language** live (`EN` ↔ `TR`) |
| `F1` – `F11` | Workspaces: Command, Map, Air, Sea, SIGINT, OSINT, Cyber, Space, MASINT, Notes, Tools/SunCalc |
| `F12` | **Live Sensor Ops Center** (`Space`: Pause/Resume, `R`: Refresh, `A`: Refresh All) |
| `Ctrl+W` | **Case & ACH Analysis Workbench** (Arrows: cell, `Space`: rate, `A`/`1`: NATO A1–F6, `N`: new, `E`: ICD 203) |
| `Ctrl+G` | **SQLite Vault FTS5** global historical search modal |
| `Ctrl+B` | Add selected target/entity as Admiralty-graded evidence to the active Case |
| `L` | **Gotham Ontology Link Graph** (`1`/`2`: Hops, `Enter`: Pivot, `S`: STIX 2.1 + GraphML) |
| `K` / `Y` / `X` | Terminal Cockpit (`K`), Nearby Radar Ring (`Y`), Tactical Whiteboard (`X`) |
| `:` / `/` | Analyst Query Engine (`:`) / Live view filter (`/`) |
| `T` / `Alt+1..6` | Cycle / select **Sensor Optics** (`Graphite`, `NVG`, `FLIR`, `CRT`, `Noir`, `Omarchy`) |
| `Alt+L` / `V` / `P` | Dashboard Layout (`Alt+L`), Map Style (`V`), Icon Pack (`P`) |
| `Shift+A` / `Shift+W` | AI Strategic Analyst (`Shift+A`) / Open Live Web Map (`Shift+W`) |
| `?` / `M` / `Q` | Operator Manual (`?`), Mute Audio (`M`), Quit (`Q` / `Ctrl+C`) |

---

## Testing & Diagnostics

```bash
# Strict lint check across all 4 crates (0 warnings)
cargo clippy --workspace --all-targets -- -D warnings

# Run deterministic unit test suites across all 4 crates (105+ tests)
cargo test -p argus-vault
cargo test -p argus-core
cargo test -p argus-tui
cargo test -p argus-ingest -- --skip test_live_ --skip test_aisstream --skip test_safecast --skip test_ioda --skip test_cisa --skip test_celestrak --skip test_usgs --skip test_noaa --skip test_all_feeds

# Live diagnostic & MCP smoke test
./target/release/argus-osint --lang en --doctor
printf '{"jsonrpc":"2.0","id":1,"method":"tools/list"}\n' | ./target/release/argus-osint --mcp
```

---

## License

Licensed under the [MIT License](LICENSE).
