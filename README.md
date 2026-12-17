<div align="center">

# Project Sentinel v4 (`argus-osint` / `argus-gui`)

**Real-Time Multi-Discipline C4ISR OSINT, SIGINT & Tactical Situational Awareness Workstation**

**English** | [Türkçe (README.tr.md)](README.tr.md)

[![Rust CI](https://github.com/NothingManTR/project-sentinel/actions/workflows/ci.yml/badge.svg)](https://github.com/NothingManTR/project-sentinel/actions/workflows/ci.yml)
![Rust](https://img.shields.io/badge/Rust-2021%20Edition-orange?logo=rust)
![GUI](https://img.shields.io/badge/GUI-egui%20%2F%20eframe%202D%2B3D%20Globe-0ea5e9)
![TUI](https://img.shields.io/badge/TUI-ratatui%20v0.29-1f6feb)
![Workspace](https://img.shields.io/badge/Workspace-6%20Crates-6366f1)
![Vault](https://img.shields.io/badge/Vault-SQLite%20WAL%20%2B%20FTS5-0f766e)
![MCP](https://img.shields.io/badge/MCP%20v3-24%20Tools-7c3aed)
![Languages](https://img.shields.io/badge/UI%20Lang-EN%20%2F%20TR-2563eb)
![License](https://img.shields.io/badge/License-MIT-green)

*Native GPU 2D Map & 3D Orbital Globe (`argus-gui`) • Zero-GPU Terminal TUI (`argus-osint`) • Global ADS-B & Live AIS + 6-Strait Gatekeeper • KiwiSDR HF Audio, DFT Waterfall & Multi-RX DF/TDoA • Terrarium DEM Viewshed & CBRN Plume • STAC Sentinel-2 EO • ATAK CoT 2.0 XML • Multi-INT Convergence & Sweep Delta • Keyless Public Telegram OSINT & Macro Radar • BTC/ETH Crypto & OFAC SDN • 8-Provider LLM Router • SQLite FTS5 Vault • 24-Tool MCP v3 Server*

<br/>

![Project Sentinel Desktop Workstation Showcase](docs/screenshots/sentinel-gui-showcase.gif)

</div>

---

**Project Sentinel (`argus-gui` + `argus-osint`)** is a pure-Rust, zero-Docker **C4ISR Open-Source & Signals Intelligence (OSINT / SIGINT) workstation** powered by a shared 6-crate runtime (`argus-core`, `argus-vault`, `argus-ingest`, `argus-runtime`, `argus-tui`, `argus-gui`). It offers both a **hardware-accelerated native desktop GUI** (`egui` / `eframe` with dockable `egui_tiles`, 2D Esri/OSM/Satellite tiles + DEM hillshade, and an interactive 3D Orbital Globe) and a **zero-GPU terminal TUI** (`ratatui v0.29` with `Sixel`/Halfblock graphics and a local bidirectional Leaflet Web Map) — both backed by an embedded `SQLite WAL + FTS5` Vault and a **24-tool MCP v3 JSON-RPC 2.0 server** for AI agents.

> **Zero Synthetic Data Principle:** Project Sentinel never fabricates tracks, alerts, or telemetry. Every aircraft, vessel, satellite pass, radio waterfall frame, STAC imagery footprint, conflict event, corporate LEI record, CCTV frame, and seismic detection is ingested live from public zero-key feeds, WebSockets, or optional user-supplied API keys — and persists locally in SQLite with no external database required.

---

## Table of Contents

- [Visual Showcase (GIFs & Screenshots)](#-visual-showcase-gifs--screenshots)
  - [Animated Walkthroughs (GUI & TUI)](#-animated-walkthroughs-gui--tui)
  - [Desktop Workstation (`argus-gui`) Gallery](#-desktop-workstation-argus-gui-gallery)
  - [Terminal Workstation (`argus-osint`) Gallery](#-terminal-workstation-argus-osint-gallery)
- [Dual-Frontend Architecture: `argus-gui` vs `argus-osint`](#-dual-frontend-architecture-argus-gui-vs-argus-osint)
- [Sentinel v4 / v3 Core Capabilities](#-sentinel-v4--v3-core-capabilities)
- [Capabilities by Intelligence Discipline](#-capabilities-by-intelligence-discipline)
- [6-Crate Workspace Architecture](#-6-crate-workspace-architecture)
- [Data Sources & API Key Matrix](#-data-sources--api-key-matrix)
- [Installation, Configuration & Quickstart](#-installation-configuration--quickstart)
- [Embedded MCP Server v3 (24 AI Agent Tools)](#-embedded-mcp-server-v3-24-ai-agent-tools)
- [Keyboard & Mouse Command Reference](#-keyboard--mouse-command-reference)
- [Testing & Diagnostics](#-testing--diagnostics)
- [License](#-license)

---

## Visual Showcase (GIFs & Screenshots)

### Animated Walkthroughs (GUI & TUI)

| Native GPU Desktop GUI (`argus-gui`) | Zero-GPU Terminal TUI (`argus-osint`) |
| :---: | :---: |
| ![Project Sentinel Desktop GUI Walkthrough](docs/screenshots/sentinel-gui-showcase.gif) | ![Project Sentinel Terminal TUI Walkthrough](docs/screenshots/sentinel-tui-showcase.gif) |
| *2D/3D Globe • 21 Tactical Layers • Inspector + STAC EO • Military Radar + PFD PiP • Global CCTV Wall • Ontology + ACH* | *Command Deck • Natural Earth GEOINT • Global/CENTCOM ADS-B • KiwiSDR HF Waterfall • CelesTrak SGP4 Polar Scope* |

---

### Desktop Workstation (`argus-gui`) Gallery

#### 1. Full-Bleed 2D Tactical Map & 21-Layer Control Drawer (`F1` / `F2`)
> Hardware-accelerated `Esri Dark` / `OSM Dark` / `Satellite` tile map with **DEM Hillshade** relief, **Solar Terminator** day/night shadow, **GNSS Integrity Grid** (`NIC/NACp` EW jamming rings), **WSPR HF propagation arcs**, **Subsea fiber cables**, military base & frontline overlays, and the collapsible 21-layer filter panel. The top Gotham HUD displays live air/sea/alert/DEFCON counters, quick `Ctrl+K` command search, and live `Graphite` / `NVG` / `FLIR` / `CRT` / `Noir` / `Omarchy` optics switching.

![argus-gui 2D Tactical Map and Layer Drawer](docs/screenshots/gui-01-2d-tactical-map.png)

#### 2. Interactive 3D Orbital Globe & Live SGP4 Satellite Constellations (`2D / 3D`)
> Seamless 1-click switch from 2D Mercator to a real-time **3D Orbital Globe** (`crates/argus-gui/src/map/globe.rs`) rendering live `sgp4`-propagated LEO/MEO/GEO satellites (ISS, recon, SAR, communications) with 3D orbital rings, altitude tags, ground footprints, live ADS-B/AIS tracks, and OFAC sanctions ticker alerts along the bottom status/DVR bar.

![argus-gui 3D Orbital Globe](docs/screenshots/gui-02-3d-orbital-globe.png)

#### 3. 3D Globe Quick-Telemetry Hover Card & Multi-Domain Fusion
> Hovering any aircraft, warship, or satellite on the 3D globe or 2D map reveals an instant dark-glass telemetry card (callsign, ICAO hex, platform class, barometric/geometric altitude, ground speed, heading, AOR, and route) without cluttering the viewport.

![argus-gui 3D Globe Telemetry Hover](docs/screenshots/gui-03-3d-globe-telemetry.png)

#### 4. Entity Inspector, Live Aircraft Photo, Sentinel-2 STAC EO & CBRN / Viewshed (`Ctrl+I`)
> Selecting a target (here `TITAN03`, US C-130J / KC-130J `ae6c13` near active `NOTAM GPS-JAM` polygons) opens the floating glass **Entity Inspector** with live aircraft photography, full flight/squawk metadata, 1-click **360° RF Viewshed** & **CBRN Blast / Gaussian Plume** overlay controls, **ATAK CoT 2.0 XML** & **GeoJSON** export, and an inline **Copernicus/Element84 STAC Sentinel-2 EO** quicklook scanner (`[1/8]`) directly over the target's coordinates.

![argus-gui Entity Inspector with STAC EO and CBRN/ATAK Tools](docs/screenshots/gui-04-inspector-stac-cbrn.png)

#### 5. Military-Only Radar Split (`MIL` Filter), Altitude Histogram & Floating PFD/TCAS PiP (`F3` + `K`)
> Dockable `egui_tiles` split view combining the tactical map (filtered to `421 MIL` military aircraft with active GNSS spoofing/jamming rings) with a sortable **Air (ADS-B) / Sea (AIS)** radar table, live altitude band histogram, and the draggable floating **PFD Artificial Horizon + 50 NM TCAS Scope PiP** locked onto `20892` (`ae5d86`).

![argus-gui Military Radar Split and Floating PFD/TCAS PiP](docs/screenshots/gui-05-mil-radar-pip.png)

#### 6. Global Public Traffic CCTV Wall & Multi-Source Intel Tabs (`F6`)
> Keyless **Global Public Traffic CCTV Wall** aggregating live road/border/port feeds across Europe, Asia-Pacific, and North America (`Singapore LTA`, `Digitraffic Finland`, `Austin TX`, `Hong Kong TD`, `London TfL JamCam`) in `2x2` / `3x2` / `3x3` grids alongside **Telegram (35+) & News**, **CII-32 Geopolitics**, and **Cyber & MASINT** tabs.

![argus-gui Global Public CCTV Wall](docs/screenshots/gui-06-cctv-telegram.png)

#### 7. Gotham Ontology Link Graph & NATO / CIA ACH Analysis Workbench (`L` + `Ctrl+W`)
> Split analytical workspace pairing the interactive **1-hop / 2-hop Gotham Ontology Link Graph** (with **STIX 2.1** & **GraphML** export) against the **NATO STANAG 2511 Admiralty (`A1–F6`) + CIA ACH (Analysis of Competing Hypotheses)** inconsistency matrix, scoring competing hypotheses (`H1 67%`, `H2 50%`, `H3 32%`) with live evidence from ADS-B, CII-32, and SGP4 streams.

![argus-gui Ontology Graph and ACH Workbench](docs/screenshots/gui-07-graph-ach.png)

---

### Terminal Workstation (`argus-osint`) Gallery

<details>
<summary><strong>Expand Terminal TUI Screenshots (5 views — <code>ratatui v0.29</code> over SSH / local terminal)</strong></summary>

#### 1. Command Deck (`F1`)
> Multi-pane Gotham operations deck featuring the Natural Earth / Raster hero map, unified bottom intel dock, live OSINT DEFCON & 32-country CII telemetry, persistent entity inspector, and inline terminal aircraft photos (`Sixel` / `Halfblocks`).

![TUI Command Deck](docs/screenshots/01-komuta-merkezi.png)

#### 2. Global Vector & Raster GEOINT Map (`F2`)
> Official **Natural Earth** `1:50m` global coastlines/borders/lakes + `1:10m` regional detail + `720x360` land mask with toggleable tactical layers: subsea fiber cables, 300 KiwiSDR nodes, platform-shaped aircraft (`ArgusTactical` vector font), OSM Overpass tactical POIs, `[DF-FIX]` uncertainty rings, GNSS integrity grid, and K-4 fusion clusters.

![TUI Global Map](docs/screenshots/02-kuresel-harita.png)

#### 3. Global & CENTCOM ADS-B Airspace Radar (`F3`)
> Multi-source ADS-B (`opendata.adsb.fi`, `api.adsb.lol`, 20-sector global mosaic + `OpenSky` + optional local `dump1090`), AOR filtering (`CENTCOM`, `TR/EUCOM`, `AFRICOM`, `INDOPACOM`, `NORTHCOM`, `SOUTHCOM`), military/tanker/ISR heuristics, AAR tanker pairing, emergency squawks (`7500/7600/7700`), and GNSS degradation (`NIC/NACp`).

![TUI Air Radar](docs/screenshots/03-hava-radari-kuresel.png)

#### 4. Live KiwiSDR HF Audio, DFT Waterfall & DF/TDoA (`F5`)
> 300 live public `0–30 MHz` KiwiSDR shortwave receivers (`rx.linkfanel.net`), real `/SND` WebSocket PCM audio playback, 60-bin DFT waterfall, optional Band Scanner (`T`), VOX Auto-WAV (`X`), ITU CW Morse Decoder (`C`), World Radio FM analog tuner (`W`), Multi-Receiver DF/RSSI triangulation (`[3]`), and verified `eam.watch` HFGCS EAM messages.

![TUI SIGINT KiwiSDR](docs/screenshots/04-sigint-kiwisdr.png)

#### 5. CelesTrak SGP4 Polar Radar & SatNOGS Transponders (`F8`)
> Live `sgp4` orbital propagation from CelesTrak GP TLEs (`ISS`, `Tiangong`, `NOAA`, `Starlink`, EO/SAR recon catalogs), Azimuth/Elevation polar scope, 90-minute ground tracks, cloud-aware recon windows, live **SatNOGS** downlink/uplink transponders, Launch Library 2 rockets, and NASA Deep Space Network 70m dish links.

![TUI Satellite Polar Scope](docs/screenshots/05-uydu-polar-skobu.png)

</details>

---

## Dual-Frontend Architecture: `argus-gui` vs `argus-osint`

Both binaries share the exact same ingestion engine (`argus-ingest`), analytics/tradecraft engine (`argus-core`), persistence layer (`argus-vault`), and orchestration controller (`argus-runtime`), including the Unix socket MCP bridge and SQLite Vault:

| Feature | `argus-gui` (Native Desktop Workstation) | `argus-osint` (Terminal TUI Workstation) |
| :--- | :--- | :--- |
| **Rendering Backend** | `eframe` / `egui` (`glow` OpenGL, optional `wgpu` feature) | `ratatui v0.29` + `crossterm` (SSH & headless friendly) |
| **Map & Globe** | Tile-based 2D Map (`Esri Dark`, `OSM`, `Satellite`) + **3D Orbital Globe** + **DEM Hillshade** + **RainViewer** flow | Natural Earth `1:50m`/`1:10m` Halfblock Terrain, Dark Tile, Satellite, Braille Vector + local **Leaflet Web Map** (`:8090`) |
| **Workspace Layout** | Dockable multi-pane `egui_tiles` + floating **PFD/TCAS Cockpit & CCTV PiP** + glass Inspector | Collapsible Left NavRail (`Ctrl+N`), 3 Dashboard presets (`Alt+L`), 15 full views |
| **Tactical Overlays** | 21-layer filter drawer, **STAC Sentinel-2 EO**, **360° DEM Viewshed**, **CBRN Plume**, **WSPR HF arcs**, **ATAK CoT 2.0 XML** | 21 toggleable layers, `[DF-FIX]` rings, Tactical Whiteboard (`X`), GeoJSON/KML export |
| **Imagery & Media** | Native GPU textures (`Planespotters` photos, live **CCTV Wall** thumbnails, **STAC** EO chips) | Inline `Sixel` / `Halfblocks` aircraft photos + Audio (`rodio`) |
| **AI & Automation** | Same **24-tool `--mcp`**, `--doctor`, **8-provider LLM Router**, `--screenshot-qa` | Same **24-tool `--mcp`**, `--doctor`, **8-provider LLM Router** |

---

## Sentinel v4 / v3 Core Capabilities

| Pillar | Highlights |
| :--- | :--- |
| **3D Globe, DEM Terrain & CBRN (`v4`)** | Interactive **3D Orbital Globe**, Terrarium RGB **DEM Hillshade** & **360° Raymarched RF Viewshed** (`4/3` Earth curvature + `60%` 1st Fresnel zone clearance in `terrain.rs`), **CBRN Blast Overpressure** (`20/5/1 psi` + thermal rings) & wind-rotated **Gaussian Plume** (`cbrn.rs`), **STAC Sentinel-2 EO** optical imagery chip scanner (`stac_eo.rs`), and **ATAK Cursor-on-Target (CoT 2.0) XML** + GeoJSON export (`tak_cot.rs`). |
| **Tactical Forensics Engine (`v4`)** | High-frequency `tar1090`-style `TargetTrailBuffer` (`forensics.rs`), automated **GPS Spoofing vs EW Jamming** classification (`\|alt_geom - alt_baro\|`, `Mach > 3.5`, spoof circle clusters), maritime **STS Dark Transfer** detection (`< 400 m` & `< 2 kts`), and ocean-current-aware **Dark-Ship Drift Cones** (`DarkDriftCone`). |
| **Multi-INT Convergence & Sweep Delta (`v3`)** | Cross-domain **Convergence Engine** (`correlation.rs`, Spatial/Country/Entity `0–100` score + trend), **Thermal Escalation Clustering** (`thermal_escalation.rs`: FIRMS FRP, night ratio, Z-score, `conflict_adjacent`/`energy_adjacent` context), **Sweep Delta** (`delta.rs`) with SHA-256 semantic deduplication & `FLASH`/`PRIORITY`/`ROUTINE` tiers, and **6-stream Global Temporal Baselines** persisted in SQLite Vault. |
| **Keyless Telegram, Macro & Crypto/RECON (`v3`)** | Unauthenticated **Public Telegram OSINT (`t.me/s/`)** balanced HTML parser + multilingual geoparser (`telegram_osint.rs`), **Yahoo Finance v8 + WHO/ReliefWeb + optional FRED** geopolitical macro radar (`markets.rs`), **BTC (Blockstream) + ETH (Blockscout) + US OFAC SDN Crypto** tracing (`chain_intel.rs`), plus **Hudson Rock Infostealer**, **MAC OUI**, and automatic **RDAP → OFAC SDN** cross-checks (`cyber_pivot.rs`). |
| **2-Way Ops Bot, Multi-LLM & OI Forecast (`v3`)** | Whitelisted **2-way Telegram Ops Bot** (`ops_bot.rs`: `/status`, `/brief`, `/delta`, `/cii`, `/alerts`, `/query`, `/mute`, `/unmute`) + color-coded **Discord Rich Embeds**, **8-provider LLM Router** (`llm_router.rs`: `Gemini`, `Ollama`, `OpenAI`, `Anthropic`, `OpenRouter`, `Groq`, `DeepSeek`, `Mistral`), **Claim Verification (`verify_claim`)**, and Polymarket-calibrated **OI Multi-Actor Scenario Forecast**. |
| **Public CCTV, WSPR, Marine & MCP v3** | Keyless **Public Traffic CCTV Wall** (`cctv.rs`: TfL JamCam, Singapore LTA, HK TD, Digitraffic FI, Austin TX), **Digitraffic Baltic AIS** (`digitraffic_ais.rs`), **WSPR HF Propagation** (`wspr_prop.rs`), **Open-Meteo Wind/Marine + RainViewer Doppler** (`wind_marine.rs`), one-click **Save-an-Area RFC 7946 GeoJSON**, and **24-tool MCP Server v3**. |
| **Embedded SQLite Vault (`argus-vault`)** | Zero-server `SQLite WAL + FTS5` intelligence database (`~/.local/share/argus-osint/sentinel_vault.db`) with dedicated non-blocking batch writer (`argus-vault-writer`), 7-day rolling track history, instant FTS5 full-text search modal (`Ctrl+G`), and persistent cases/ontology across sessions. |
| **NATO / CIA / ICD 203 Workbench & Ontology** | Dedicated **Analysis & Case Workbench** (`Ctrl+W`): automatic **NATO STANAG 2511 Admiralty grading (`A1–F6`)**, interactive **ACH (Analysis of Competing Hypotheses)** inconsistency matrix, **ICD 203 WEP** probability scoring, and 1-hop / 2-hop **Gotham Ontology Link Graph** (`L`) with **STIX 2.1** & **GraphML** export. |

---

## Capabilities by Intelligence Discipline

### Command, Analytics & AI (`F1`, `Ctrl+W`, `L`, `Shift+A`)
- **Analyst Query Bar (`:`):** Sub-millisecond structured queries directly over live telemetry (`alt>40000 mil`, `near:Incirlik 300km`, `sat:ISS pass`, `class:tanker`, `count:flights`, `geo:41.0,28.9`) with freshness reporting and camera fly-to.
- **Nearby Contacts Radar Ring (`Y`):** Dynamic `25–1000 km` multi-domain proximity ring around map center or selected target.
- **Autonomous Analytics:** Pattern-of-Life (`PoL`) hourly military base surge Z-score detection & convoy/co-traveler correlation, **OpenSanctions / OFAC SDN** live vessel & aircraft screening, **32-Country 7-Stream CII** (Country Instability Index), and declarative **AIP Playbooks** (`~/.config/argus-osint/playbooks.toml`).
- **AI Strategic Analyst (`Shift+A`):** Powered by the **8-provider LLM Router** (`Gemini`, local `Ollama`, `OpenAI`, `Anthropic`, `OpenRouter`, `Groq`, `DeepSeek`, `Mistral`) across 6 modes (Global Flashpoint, Selected Target, Regional Crisis, Custom Prompt, Red-Cell OPFOR, Delta Analysis) using **ICD 203 WEP** & **NATO A1–F6** tradecraft prompts plus multi-turn follow-up.

### GEOINT, AIRINT, SEAINT & Cockpit (`F2`, `F3`, `F4`, `K`, `X`)
- **Multi-Mode Spatial Engine:** GPU 2D Slippy Tiles + DEM Hillshade + 3D Orbital Globe in `argus-gui`; 4 terminal render modes (`HalfBlockTerrain`, `HalfBlockDarkTile`, `HalfBlockSatellite`, `BrailleVector` via `V`) + bidirectional **Leaflet Web Map** at `http://127.0.0.1:8090` (`Shift+W`) in `argus-osint`.
- **Tactical Whiteboard & Exports (`X`):** Draw persistent Pins, Routes, and **Geofence Polygons** with live breach alerts, exported to **GeoJSON**, **KML**, and **ATAK CoT 2.0 XML**.
- **DVR Timeline Replay:** Automatic rolling JSONL snapshot recording (`recordings/`), rewind (`-5m`/`-15m`), playback (`1x/5x/10x`), and daily target route trails.
- **Maritime Intelligence (`F4`):** Live AIS (`AISStream` + `Digitraffic` Finland), MID flag decoding, **6-Strait Gatekeeper** counters (Istanbul, Canakkale, Hormuz, Bab el-Mandeb, Suez, Gibraltar), **Dark-Ship** dead-reckoning drift cones, STS transfer alerts, and NGA MSI NAVAREA/ASAM warnings.
- **PFD / TCAS Cockpit (`K`):** Live PFD artificial horizon, airspeed/altitude tapes, heading compass, and 50 NM TCAS traffic scope (floating PiP in `argus-gui`, full view in `argus-osint`).

### SIGINT, SATINT, OSINT, CYBERINT & MASINT (`F5`–`F11`)
- **SIGINT (`F5`):** 300 live KiwiSDR receivers (`/SND` PCM audio + 60-bin DFT waterfall + Scanner/VOX/CW), Radio Browser **World Radio FM/News** analog tuner, **Multi-Receiver DF/TDoA Locator**, **WSPR HF** propagation arcs, Reverse Beacon Network spots, and `eam.watch` HFGCS EAM feed.
- **OSINT (`F6`):** Keyless **Public Telegram OSINT (`t.me/s/`)** with multilingual geoparsing, **Global Public Traffic CCTV Wall**, Global crisis RSS feeds, GDELT kinetic conflict feed, EVI escalation velocity index, 32-country CII dashboard, Polymarket geopolitical odds, and **Yahoo Finance v8 / WHO / ReliefWeb / FRED** macro radar.
- **CYBERINT (`F7`):** Shodan / InternetDB + RIPE BGP + 16-port live TCP banner recon, 0-key recursive **Cyber Graph Pivot** (`RDAP + DoH DNS + RIPEstat + URLhaus + RDAP→OFAC`), **BTC/ETH Crypto Tracing + OFAC SDN**, **Hudson Rock Infostealer**, **MAC OUI**, **GLEIF LEI** corporate ownership lookup, CISA KEV, IODA outages, RIPE RIS Live BGP anomalies, and OONI censorship telemetry.
- **SATINT (`F8`):** CelesTrak SGP4 polar radar & 3D orbital rings, **STAC Sentinel-2 EO** quicklook footprints, **SatNOGS** live transponders, Launch Library 2 launches, and NASA DSN links.
- **MASINT (`F9`):** USGS/Kandilli/EMSC seismic network (with shallow blast detection), NASA FIRMS VIIRS thermal escalation clusters, WFIGS fire perimeters, NOAA cyclones, GDACS/EONET hazards, Safecast CBRN radiation, NOAA SWPC space weather (D-RAP / Aurora), Open-Meteo wind/marine + RainViewer Doppler, AviationWeather METAR, and NOTAM/SIGMET warnings.
- **Tactical Utilities (`F10`–`F11`):** Persistent Markdown/HTML Briefing Archive & Notepad (`F10`), Aviation/Maritime/RF Unit Converter Calculator (`F11` → `[1]`), and **Bellingcat SunCalc Solar/Shadow Chronolocation** (`F11` → `[2]`).

---

## 6-Crate Workspace Architecture

```mermaid
flowchart TB
    subgraph Ingest["crates/argus-ingest (45+ Live Feeds, LLM Router & Ops Bot)"]
        SUP["Feed Supervisor\n(Circuit Breaker + Pause/Resume + Refresh)"]
        FEEDS["ADS-B · AIS/Digitraffic · KiwiSDR/DF · WSPR · STAC EO · SGP4/SatNOGS\nTelegram OSINT · Macro Markets · BTC/ETH · CCTV · Cyber Pivot\nGDELT · CISA · IODA · RIS Live · OONI · OSM Overpass · GLEIF · LLM Router"]
        SUP --> FEEDS
    end

    subgraph Vault["crates/argus-vault (Embedded SQLite WAL + FTS5)"]
        DB["sentinel_vault.db\n• track_history (7d rolling)\n• intel_records + intel_fts (FTS5)\n• temporal_baselines + cases_store + ontology_store"]
    end

    subgraph Core["crates/argus-core (Domain Engine, Forensics & Tradecraft)"]
        CORE["AppState · i18n (EN/TR) · tradecraft.rs (A1-F6 / ACH / ICD 203 / SunCalc)\nforensics.rs · terrain.rs · cbrn.rs · tak_cot.rs · correlation.rs · delta.rs\nthermal_escalation.rs · ontology.rs · cii.rs · pol.rs · playbooks.rs · fusion.rs"]
    end

    subgraph Runtime["crates/argus-runtime (Shared Controller, Audio, Web Map & MCP v3)"]
        RT["ArgusController · actions · dossiers · palette · straits_geo\nRodio Audio · Local Leaflet Web Map (:8090) · 24-Tool MCP v3 (--mcp)"]
    end

    subgraph Frontends["Dual Native Frontends"]
        GUI["crates/argus-gui (Native GPU Desktop)\neframe/egui · 2D Tiles + DEM + 3D Globe · egui_tiles · Floating PiP"]
        TUI["crates/argus-tui (Zero-GPU Terminal)\nratatui v0.29 · Gotham Shell · Sixel/Halfblocks · argus-fontgen"]
    end

    Ingest --> Runtime
    Core <--> Vault
    Runtime <--> Core
    Runtime <--> Vault
    GUI <--> Runtime
    TUI <--> Runtime
```

| Crate | Responsibility |
| :--- | :--- |
| `crates/argus-core` | Core telemetry models, `AppState`, `i18n` (`EN`/`TR`), `forensics.rs`, `terrain.rs` (Terrarium DEM & Viewshed), `cbrn.rs`, `tak_cot.rs`, `correlation.rs`, `delta.rs`, `thermal_escalation.rs`, `tradecraft.rs` (NATO A1–F6 / ACH / ICD 203 / SunCalc), `ontology.rs`, `cii.rs`, `pol.rs`, `playbooks.rs`, `fusion.rs`, `dvr.rs`, and `whiteboard.rs`. |
| `crates/argus-vault` | Embedded `rusqlite` (bundled SQLite) WAL + FTS5 intelligence vault with asynchronous batch writer (`argus-vault-writer`), 6-stream temporal baselines, and instant full-text / track-history query APIs. |
| `crates/argus-ingest` | 45+ async ingestion modules, smart Feed Supervisor with Circuit Breaker, KiwiSDR `/SND` PCM + DSP + Multi-RX DF, WSPR, Digitraffic AIS, STAC EO, Telegram OSINT, Macro Markets, BTC/ETH Chain Intel, Public CCTV, SatNOGS, OSM Overpass, GLEIF LEI, Cyber Pivot, 8-provider LLM Router, and 2-way Telegram/Discord Ops Bot. |
| `crates/argus-runtime` | Shared `ArgusController` bootstrap, unified command/action dispatcher, `CommandPalette`, dossier builder, `icon_pack`, `world_vectors`, `straits_geo`, `Rodio` audio engine, Axum Leaflet Web Map (`:8090`), `--doctor`, and the **24-tool MCP v3** JSON-RPC 2.0 server (`--mcp`). |
| `crates/argus-gui` | Hardware-accelerated `eframe` / `egui` desktop workstation (`--bin argus-gui`): 2D tile map + DEM hillshade + **3D Orbital Globe**, dockable `egui_tiles`, floating Cockpit/CCTV PiP, STAC/CBRN/Viewshed inspector, CCTV Wall, Ontology Graph, ACH Workbench, and `--screenshot-qa`. |
| `crates/argus-tui` | Ratatui `v0.29` Gotham terminal workstation (`--bin argus-osint`): responsive left NavRail, 15 full workspaces, Natural Earth/Raster/Braille map engine, custom vector font generator (`argus-fontgen`), and `Sixel`/Halfblock media rendering. |

---

## Data Sources & API Key Matrix

**35+ intelligence feeds work immediately with zero API keys.** Optional keys unlock extra depth:

| Source / Capability | Key Required? | Notes |
| :--- | :---: | :--- |
| `adsb.fi` / `adsb.lol` / `OpenSky` ADS-B & GNSS Grid | **Zero-Key** | Global 20-sector coverage + military/ISR + GNSS NIC/NACp |
| `CelesTrak` SGP4 + `SatNOGS` + `STAC Sentinel-2` + `LL2` + `NASA DSN` | **Zero-Key** | Live orbital propagation, transponder DB & EO quicklook footprints |
| `KiwiSDR` (300 HF RX) + `Multi-RX DF` + `WSPR` + `World Radio` + `eam.watch` | **Zero-Key** | Live shortwave PCM audio, DFT waterfall, HF prop & FM streams |
| `Public Telegram (t.me/s/)` + `Public CCTV Wall` (TfL/LTA/HK/FI/TX) | **Zero-Key** | Balanced HTML OSINT geoparser + live multi-continent traffic cams |
| `Yahoo Finance v8` + `WHO` / `ReliefWeb` + `Polymarket` + `DeepStateMap` | **Zero-Key** | Geopolitical macro radar (Brent/WTI/Gold/VIX/BTC) & frontline data |
| `Blockstream (BTC)` + `Blockscout (ETH)` + `OpenSanctions` + `OFAC SDN` | **Zero-Key** | Crypto wallet tracing, sanctions screening & corporate LEI (`GLEIF`) |
| `OSM Overpass` POIs + `Digitraffic AIS` + `TeleGeography` + `SondeHub` + `APRS` | **Zero-Key** | Tactical facilities, Baltic AIS, subsea cables, balloons & FLARM |
| `USGS` / `Kandilli` / `EMSC` / `GDACS` / `NOAA` / `WFIGS` / `Open-Meteo` / `RainViewer` | **Zero-Key** | Seismic, disasters, cyclones, wildfires, wind/marine & Doppler radar |
| `CISA KEV` / `IODA` / `RIPE RIS Live` / `OONI` / `InternetDB` / `URLhaus` / `Hudson Rock` | **Zero-Key** | Cyber vulns, outages, BGP anomalies, censorship & recursive pivot |
| `AISStream` Live Global Maritime WebSocket | Optional | Free API key (`aisstream.io`) via `config.toml` or `ARGUS_AISSTREAM_KEY` |
| `NASA FIRMS` VIIRS Thermal Hotspots | Optional | Free `MAP_KEY` via `config.toml` or `ARGUS_FIRMS_KEY` |
| `Multi-Provider LLM Router` (`Gemini`, `Ollama`, `OpenAI`, `Anthropic`, `OpenRouter`, `Groq`, `DeepSeek`, `Mistral`) | Optional | `[llm]` section in `config.toml` or `ARGUS_GEMINI_KEY` / `ollama_url` |
| `2-Way Telegram Ops Bot` & `Discord Rich Embeds` | Optional | `[notifications]` `telegram_bot_token` + `telegram_chat_id` / `discord_webhook_url` |
| `FRED` / `Shodan` / `OpenWeather` / `FlightAware` / `ACLED` / Local `dump1090` | Optional | All non-FRED feeds have built-in zero-key fallbacks |

---

## Installation, Configuration & Quickstart

### Prerequisites
- **Rust toolchain** (`1.80+`, `cargo`)
- **Linux system libraries:** ALSA/PipeWire (`libasound2-dev` on Debian/Ubuntu or `alsa-lib` on Arch for `rodio`), plus Wayland/X11/OpenGL runtime libraries for `argus-gui`, and `ffmpeg` (optional, for World Radio FM streams). SQLite is bundled automatically via `rusqlite`.

### 1. Clone & Build
```bash
git clone https://github.com/NothingManTR/project-sentinel.git
cd project-sentinel

# Build both Desktop GUI and Terminal TUI binaries:
cargo build --release --bin argus-gui --bin argus-osint
```

### 2. Configure (Optional — Works Out-of-the-Box Without Keys)
```bash
cp config.example.toml config.toml
# Edit config.toml to set `[ui] language = "en"` (or "tr"), `[llm]`, `[osint]`, or optional API keys
```
> Security note: `config.toml` is listed in `.gitignore` and is never committed. Keys can also be supplied via `ARGUS_*` environment variables (`ARGUS_LANG`, `ARGUS_AISSTREAM_KEY`, `ARGUS_GEMINI_KEY`, `ARGUS_FIRMS_KEY`, `ARGUS_SHODAN_KEY`).

### 3. Run
```bash
# Launch Native GPU Desktop Workstation (English / Turkish):
./target/release/argus-gui --lang en
./target/release/argus-gui --lang tr

# Launch Terminal TUI Workstation (English / Turkish):
./target/release/argus-osint --lang en
./target/release/argus-osint --lang tr

# Run system, font, SQLite Vault & API diagnostics:
./target/release/argus-osint --lang en --doctor

# Optional: install custom 8-direction tactical aircraft/vessel vector font:
cargo run --release --bin argus-fontgen
mkdir -p ~/.local/share/fonts && cp assets/fonts/ArgusTactical.ttf ~/.local/share/fonts/ && fc-cache -f
```

---

## Embedded MCP Server v3 (24 AI Agent Tools)

Both binaries ship with a built-in stdio **Model Context Protocol (JSON-RPC 2.0)** server (`--mcp`) that automatically bridges to a running GUI or TUI instance over a user-private `0600` Unix domain socket (`$XDG_RUNTIME_DIR/argus-sentinel.sock`), or runs headless if no UI is open.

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
| 8 | `fly_to` | Pan/zoom the live map camera to a place, base, or `(lat, lon)` |
| 9 | `set_sensor_optics` | Switch live optics (`graphite`, `nvg`, `flir`, `crt`, `noir`, `omarchy`) |
| 10 | `add_map_annotation` | Add a persistent Pin, Route, or Geofence polygon to the Tactical Whiteboard |
| 11 | `query_ontology_graph` | Fetch 1-hop or 2-hop ego-graph & provenance from the Gotham Ontology |
| 12 | `get_cii_rankings` | Retrieve 32-country 7-stream Country Instability Index rankings |
| 13 | `check_sanctions` | Query live target sanctions matches & local OpenSanctions/OFAC index |
| 14 | `cyber_pivot` | Run 0-key recursive RDAP + DoH DNS + RIPEstat BGP + URLhaus graph pivot |
| 15 | `vault_search` | Search embedded SQLite FTS5 archive & 7-day target track history |
| 16 | `manage_case_ach` | List cases, evaluate ACH/WEP scores, or add NATO Admiralty-graded evidence |
| 17 | `scan_tactical_poi` | Scan OSM Overpass military/radar/airfield/port/power POIs & link to graph |
| 18 | `lookup_corporate_owner` | Resolve GLEIF LEI corporate/ship-owner entities & link to Ontology Graph |
| 19 | `get_convergence_cards` | Retrieve Multi-INT Convergence cards (`0–100` score + trend) & Thermal Escalation clusters |
| 20 | `get_sweep_delta` | Retrieve latest Sweep Delta escalation/de-escalation report (`FLASH`/`PRIORITY`/`ROUTINE`) & 6-stream Z-scores |
| 21 | `query_telegram_osint` | Filter geoparsed messages from keyless Public Telegram OSINT channels |
| 22 | `get_macro_markets` | Retrieve zero-key Yahoo Finance v8 / FRED macro radar (Brent, WTI, Gold, VIX, BTC) & WHO/ReliefWeb alerts |
| 23 | `trace_crypto_wallet` | Trace BTC (Blockstream) or ETH (Blockscout) wallet & cross-check US OFAC SDN |
| 24 | `verify_claim` | Cross-verify a news/Telegram claim against live telemetry (ADS-B, AIS, FIRMS, GNSS, Seismic, ACLED, Polymarket) & suggest NATO Admiralty grade |

---

## Keyboard & Mouse Command Reference

| Shortcut | Action |
| :--- | :--- |
| `Ctrl+K` | Global **Command Palette** (views, actions, regions, live targets) |
| `Ctrl+N` / `[≡]` | Toggle **Left Navigation Rail** (Full / Compact Icon / Hidden) |
| `Ctrl+I` | Toggle **Entity Inspector** panel (`argus-gui`) |
| `Alt+G` / `[EN]` | Switch **Interface Language** live (`EN` ↔ `TR`) |
| `F1` – `F11` | Workspaces: Command, Map, Air, Sea, SIGINT, OSINT, Cyber, Space, MASINT, Notes, Tools/SunCalc |
| `F12` | **Live Sensor Ops Center** (`Space`: Pause/Resume, `R`: Refresh, `A`: Refresh All) |
| `Ctrl+W` | **Case & ACH Analysis Workbench** (NATO `A1–F6`, ACH matrix, ICD 203 WEP, STIX export) |
| `Ctrl+G` | **SQLite Vault FTS5** global historical search modal |
| `Ctrl+B` | Add selected target/entity as Admiralty-graded evidence to the active Case |
| `L` | **Gotham Ontology Link Graph** (`1`/`2`: Hops, `Enter`: Pivot, **STIX 2.1 + GraphML** export) |
| `K` / `Y` / `X` | PFD/TCAS Cockpit (`K`), Nearby Radar Ring (`Y`), Tactical Whiteboard (`X`) |
| `:` / `/` | Analyst Query Engine (`:`) / Live view filter (`/`) |
| `T` / `Alt+1..6` | Cycle / select **Sensor Optics** (`Graphite`, `NVG`, `FLIR`, `CRT`, `Noir`, `Omarchy`) |
| `Alt+L` / `V` / `P` | Cycle Workspace/Dashboard Preset (`Alt+L`), Map Style (`V`), Icon Pack (`P`) |
| `Shift+A` / `Shift+W` | AI Strategic Analyst (`Shift+A`) / Open Live Web Map (`Shift+W`) |
| `?` / `M` / `Q` | Operator Manual (`?`), Mute Audio (`M`), Quit (`Q` / `Ctrl+C`) |

---

## Testing & Diagnostics

```bash
# Strict lint check across all 6 crates
cargo clippy --workspace --all-targets -- -D warnings

# Run the full 6-crate workspace unit & integration test suite
cargo test --workspace

# Live diagnostic & 24-tool MCP smoke test
./target/release/argus-osint --lang en --doctor
printf '{"jsonrpc":"2.0","id":1,"method":"tools/list"}\n' | ./target/release/argus-osint --mcp
```

---

## License

Licensed under the [MIT License](LICENSE).
