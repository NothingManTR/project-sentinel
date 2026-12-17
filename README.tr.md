<div align="center">

# Project Sentinel v4 (`argus-osint` / `argus-gui`)

**Gerçek Zamanlı Çoklu Disiplinli C4ISR OSINT, SIGINT & Taktik Durumsal Farkındalık İş İstasyonu**

[English (README.md)](README.md) | **Türkçe**

[![Rust CI](https://github.com/NothingManTR/project-sentinel/actions/workflows/ci.yml/badge.svg)](https://github.com/NothingManTR/project-sentinel/actions/workflows/ci.yml)
![Rust](https://img.shields.io/badge/Rust-2021%20Edition-orange?logo=rust)
![GUI](https://img.shields.io/badge/GUI-egui%20%2F%20eframe%202D%2B3D%20K%C3%BCre-0ea5e9)
![TUI](https://img.shields.io/badge/TUI-ratatui%20v0.29-1f6feb)
![Workspace](https://img.shields.io/badge/%C3%87al%C4%B1%C5%9Fma%20Alan%C4%B1-6%20Crate-6366f1)
![Vault](https://img.shields.io/badge/Kasa-SQLite%20WAL%20%2B%20FTS5-0f766e)
![MCP](https://img.shields.io/badge/MCP%20v3-24%20Ara%C3%A7-7c3aed)
![Languages](https://img.shields.io/badge/Aray%C3%BCz%20Dili-TR%20%2F%20EN-2563eb)
![License](https://img.shields.io/badge/License-MIT-green)

*Yerleşik GPU 2D Harita & 3D Yörünge Küresi (`argus-gui`) • Sıfır-GPU Terminal TUI (`argus-osint`) • Küresel ADS-B & Canlı AIS + 6-Boğaz Gatekeeper • KiwiSDR HF Ses, DFT Şelalesi & Multi-RX DF/TDoA • Terrarium DEM Viewshed & CBRN Bulutu • STAC Sentinel-2 EO • ATAK CoT 2.0 XML • Çoklu-Alan Yakınsama & Sweep Delta • Anahtarsız Public Telegram OSINT & Makro Radar • BTC/ETH Kripto & OFAC SDN • 8 Sağlayıcılı LLM Router • SQLite FTS5 Kasası • 24 Araçlı MCP v3 Sunucusu*

<br/>

![Project Sentinel Masaüstü İş İstasyonu Tanıtımı](docs/screenshots/sentinel-gui-showcase.gif)

</div>

---

**Project Sentinel (`argus-gui` + `argus-osint`)**, ortak bir 6-crate çekirdek (`argus-core`, `argus-vault`, `argus-ingest`, `argus-runtime`, `argus-tui`, `argus-gui`) üzerine kurulu, %100 saf Rust ile yazılmış, Docker gerektirmeyen bir **C4ISR Açık Kaynak ve Sinyal İstihbaratı (OSINT / SIGINT) iş istasyonudur**. Hem donanım hızlandırmalı **yerel masaüstü arayüzü** (`egui` / `eframe`, yerleştirilebilir `egui_tiles` panelleri, 2D Esri/OSM/Uydu karoları + DEM kabartma ve etkileşimli **3D Yörünge Küresi**) hem de SSH üzerinden dahi çalışan **sıfır-GPU terminal arayüzü** (`ratatui v0.29`, `Sixel`/Halfblock grafikler ve yerel çift yönlü Leaflet Web Haritası) sunar; ikisi de gömülü `SQLite WAL + FTS5` Kasası ve yapay zeka ajanları için **24 araçlı MCP v3 JSON-RPC 2.0 sunucusu** ile bütünleşik çalışır.

> **Sıfır Sentetik Veri Prensibi:** Project Sentinel hiçbir zaman yapay hedef, sahte alarm veya simüle telemetri üretmez. Her uçak, gemi, uydu geçişi, radyo DFT şelalesi, STAC uydu görüntüsü izi, çatışma olayı, kurumsal LEI kaydı, CCTV karesi ve sismik gözlem doğrudan kamuya açık anahtarsız akışlardan, WebSocket yayınlarından veya opsiyonel API anahtarlarından beslenir ve harici bir veritabanı gerektirmeden yerel SQLite Kasasında saklanır.

---

## İçindekiler

- [Görsel Vitrin (GIF ve Ekran Görüntüleri)](#-görsel-vitrin-gif-ve-ekran-görüntüleri)
  - [Animasyonlu Tanıtımlar (GUI & TUI)](#-animasyonlu-tanıtımlar-gui--tui)
  - [Masaüstü İş İstasyonu (`argus-gui`) Galerisi](#-masaüstü-iş-istasyonu-argus-gui-galerisi)
  - [Terminal İş İstasyonu (`argus-osint`) Galerisi](#-terminal-iş-istasyonu-argus-osint-galerisi)
- [Çift Arayüz Mimarisi: `argus-gui` vs `argus-osint`](#-çift-arayüz-mimarisi-argus-gui-vs-argus-osint)
- [Sentinel v4 / v3 Temel Yetenekleri](#-sentinel-v4--v3-temel-yetenekleri)
- [İstihbarat Disiplinlerine Göre Yetenekler](#-istihbarat-disiplinlerine-göre-yetenekler)
- [6-Crate Çalışma Alanı Mimarisi](#-6-crate-çalışma-alanı-mimarisi)
- [Veri Kaynakları ve API Anahtarı Matrisi](#-veri-kaynakları-ve-api-anahtarı-matrisi)
- [Kurulum, Yapılandırma ve Hızlı Başlangıç](#-kurulum-yapılandırma-ve-hızlı-başlangıç)
- [Yerleşik MCP Sunucusu v3 (24 Yapay Zeka Aracı)](#-yerleşik-mcp-sunucusu-v3-24-yapay-zeka-aracı)
- [Klavye & Fare Kısayol Referansı](#-klavye--fare-kısayol-referansı)
- [Testler ve Teşhis](#-testler-ve-teşhis)
- [Lisans](#-lisans)

---

## Görsel Vitrin (GIF ve Ekran Görüntüleri)

### Animasyonlu Tanıtımlar (GUI & TUI)

| Yerel GPU Masaüstü GUI (`argus-gui`) | Sıfır-GPU Terminal TUI (`argus-osint`) |
| :---: | :---: |
| ![Project Sentinel Masaüstü GUI Tanıtımı](docs/screenshots/sentinel-gui-showcase.gif) | ![Project Sentinel Terminal TUI Tanıtımı](docs/screenshots/sentinel-tui-showcase.gif) |
| *2D/3D Küre • 21 Taktik Katman • Denetçi + STAC EO • Askeri Radar + PFD PiP • Küresel CCTV Duvarı • Ontoloji + ACH* | *Komuta Masası • Natural Earth GEOINT • Küresel/CENTCOM ADS-B • KiwiSDR HF Şelalesi • CelesTrak SGP4 Polar Skobu* |

---

### Masaüstü İş İstasyonu (`argus-gui`) Galerisi

#### 1. Tam Ekran 2D Taktik Harita & 21 Katmanlı Kontrol Çekmecesi (`F1` / `F2`)
> Donanım hızlandırmalı `Esri Karanlık` / `OSM Karanlık` / `Uydu` harita motoru üzerinde **DEM Kabartma (Hillshade)**, **Solar Terminatör** gündüz/gece gölgesi, **GNSS Bütünlük Izgarası** (`NIC/NACp` EW karıştırma halkaları), **WSPR HF yayılım yayları**, **Denizaltı fiber kabloları**, askeri üs & cephe hatları ve sol tarafta açılıp kapanabilen **21 katmanlı filtre çekmecesi**. Üst Gotham HUD çubuğu canlı hava/deniz/uyarı/DEFCON sayaçlarını, `Ctrl+K` hızlı komut aramasını ve canlı `Grafik/Graphite` / `NVG` / `FLIR` / `CRT` / `Noir` / `Omarchy` optik geçişini sunar.

![argus-gui 2D Taktik Harita ve Katman Çekmecesi](docs/screenshots/gui-01-2d-tactical-map.png)

#### 2. Etkileşimli 3D Yörünge Küresi & Canlı SGP4 Uydu Takımyıldızları (`2D / 3D`)
> 2D Mercator haritadan tek tıkla **3D Yörünge Küresi** (`crates/argus-gui/src/map/globe.rs`) moduna geçiş. `sgp4` ile canlı hesaplanan LEO/MEO/GEO uydularını (ISS, keşif, SAR, haberleşme) 3 boyutlu yörünge halkaları, irtifa etiketleri, yer izleri ve canlı ADS-B/AIS hedefleriyle birlikte gösterir; alt DVR çubuğunda ise gerçek zamanlı OFAC yaptırım eşleşme şeridi akar.

![argus-gui 3D Yörünge Küresi](docs/screenshots/gui-02-3d-orbital-globe.png)

#### 3. 3D Küre Üzerinde Hızlı Telemetri Kartı & Çoklu-Alan Füzyon
> 3D küre veya 2D harita üzerinde herhangi bir uçak, savaş gemisi ya da uydunun üzerine gelindiğinde, ekranı kalabalıklaştırmadan anlık koyu cam telemetri kartı açılır (çağrı kodu, ICAO hex, platform sınıfı, barometrik/geometrik irtifa, yer hızı, baş açısı, AOR bölgesi ve rota).

![argus-gui 3D Küre Telemetri Kartı](docs/screenshots/gui-03-3d-globe-telemetry.png)

#### 4. Varlık Denetçisi, Canlı Uçak Fotoğrafı, Sentinel-2 STAC EO & CBRN / Viewshed (`Ctrl+I`)
> Harita üzerinde bir hedef seçildiğinde (örnekte aktif `NOTAM GPS-JAM` poligonları yakınındaki `TITAN03` ABD KC-130J `ae6c13`), sağda yüzer cam **Denetçi (Inspector)** açılır: canlı uçak fotoğrafı, tam uçuş/squawk telemetrisi, tek tıkla **360° RF Viewshed** kapsaması, **CBRN Patlama / Gauss Bulutu** simülasyonu, **ATAK CoT 2.0 XML** & **GeoJSON** ihracı ve hedefin konumu üzerinde doğrudan **Sentinel-2 EO (STAC)** uydu görüntüsü tarayıcısı (`[1/8]`).

![argus-gui Denetçi, STAC EO ve CBRN/ATAK Araçları](docs/screenshots/gui-04-inspector-stac-cbrn.png)

#### 5. Askeri Odaklı Radar Bölünmüş Görünüm (`MIL` Filtresi), İrtifa Histogramı & Yüzer PFD/TCAS PiP (`F3` + `K`)
> `egui_tiles` tabanlı bölünmüş çalışma alanında, yalnızca `421 MIL` askeri hedeflere ve aktif GPS karıştırma halkalarına filtrelenmiş harita ile sıralanabilir **Hava (ADS-B) / Deniz (AIS)** radar tablosu, canlı irtifa bandı histogramı ve seçili `20892` (`ae5d86`) hedefine kilitli sürüklenebilir yüzer **PFD Yapay Ufuk + 50 NM TCAS Radarı PiP** penceresi bir arada çalışır.

![argus-gui Askeri Radar ve Yüzer PFD/TCAS PiP](docs/screenshots/gui-05-mil-radar-pip.png)

#### 6. Küresel Açık Trafik CCTV Duvarı & Çoklu İstihbarat Sekmeleri (`F6`)
> Anahtarsız **Küresel Açık Trafik CCTV Duvarı**, Avrupa, Asya-Pasifik ve Kuzey Amerika'daki kamuya açık trafik/sınır/liman kameralarını (`Singapore LTA`, `Digitraffic Finlandiya`, `Austin TX`, `Hong Kong TD`, `Londra TfL JamCam`) `2x2` / `3x2` / `3x3` ızgaralarda toplar; aynı pencerede **Telegram (35+) & Haberler**, **CII-32 Jeopolitik** ve **Siber & MASINT** sekmelerine tek tıkla geçilir.

![argus-gui Küresel Açık CCTV Duvarı](docs/screenshots/gui-06-cctv-telegram.png)

#### 7. Gotham Ontoloji Link Grafiği & NATO / CIA ACH Analiz Masası (`L` + `Ctrl+W`)
> Analiz çalışma alanında etkileşimli **1-hop / 2-hop Gotham Ontoloji Link Grafiği** (**STIX 2.1** ve **GraphML** ihracı ile) ile **NATO STANAG 2511 Admiralty (`A1–F6`) + CIA ACH (Çelişen Hipotezler Matrisi)** yan yana çalışır; ADS-B, CII-32 ve SGP4 akışlarından eklenen kanıtlarla hipotezler (`H1 %67`, `H2 %50`, `H3 %32`) anlık puanlanır.

![argus-gui Ontoloji Grafiği ve ACH Analiz Masası](docs/screenshots/gui-07-graph-ach.png)

---

### Terminal İş İstasyonu (`argus-osint`) Galerisi

<details>
<summary><strong>Terminal TUI Ekran Görüntülerini Aç (5 görünüm — SSH / yerel terminal için <code>ratatui v0.29</code>)</strong></summary>

#### 1. Komuta Masası (`F1`)
> Gotham operasyon kokpiti: Natural Earth / Raster hero harita, birleşik alt istihbarat dock'u, canlı OSINT DEFCON & 32-ülke CII endeksi, kalıcı varlık denetçisi ve terminal içi canlı uçak fotoğrafları (`Sixel` / `Halfblocks`).

![TUI Komuta Merkezi](docs/screenshots/01-komuta-merkezi.png)

#### 2. Küresel Vektör & Raster GEOINT Haritası (`F2`)
> Resmî **Natural Earth** `1:50m` küresel kıyılar/sınırlar/göller + `1:10m` bölgesel detaylar + `720x360` kara maskesi üzerinde açılıp kapanabilir taktik katmanlar: denizaltı fiber kabloları, 300 KiwiSDR alıcısı, platform şekilli uçaklar (`ArgusTactical` vektör font), OSM Overpass taktik POI tesisleri, `[DF-FIX]` belirsizlik halkaları, GNSS bütünlük ızgarası ve K-4 füzyon kümeleri.

![TUI Küresel Harita](docs/screenshots/02-kuresel-harita.png)

#### 3. Küresel & CENTCOM ADS-B Hava Sahası Radarı (`F3`)
> Çok kaynaklı ADS-B (`opendata.adsb.fi`, `api.adsb.lol`, 20 bölgeli küresel mozaik + `OpenSky` + opsiyonel yerel `dump1090`), AOR filtreleri (`CENTCOM`, `TR/EUCOM`, `AFRICOM`, `INDOPACOM`, `NORTHCOM`, `SOUTHCOM`), askeri/tanker/ISR sezgisel tespiti, AAR hava yakıt ikmali eşleştirmesi, acil squawk (`7500/7600/7700`) ve GNSS karıştırma (`NIC/NACp`).

![TUI Hava Radarı](docs/screenshots/03-hava-radari-kuresel.png)

#### 4. Canlı KiwiSDR HF Ses, DFT Şelalesi & DF/TDoA (`F5`)
> `rx.linkfanel.net` üzerinden 300 canlı `0–30 MHz` KiwiSDR kısa dalga alıcısı, gerçek `/SND` WebSocket PCM ses akışı, 60-bin DFT şelalesi, opsiyonel Bant Tarayıcı (`T`), VOX Oto-WAV (`X`), ITU CW Morze Çözücü (`C`), Dünya Radyosu FM analog kadranı (`W`), Çoklu-Alıcı DF/RSSI konum kestirme (`[3]`) ve `eam.watch` doğrulanmış HFGCS EAM akışı.

![TUI SIGINT KiwiSDR](docs/screenshots/04-sigint-kiwisdr.png)

#### 5. CelesTrak SGP4 Polar Radar & SatNOGS Vericileri (`F8`)
> CelesTrak GP TLE verilerinden anlık `sgp4` yörünge propagasyonu (`ISS`, `Tiangong`, `NOAA`, `Starlink`, EO/SAR keşif katalogları), Azimut/Yükseliş polar skobu, 90 dakikalık yer izi, bulut farkındalıklı keşif pencereleri, canlı **SatNOGS** downlink/uplink transponder listesi, Launch Library 2 roketleri ve NASA DSN 70m çanak bağlantıları.

![TUI Uydu Polar Skobu](docs/screenshots/05-uydu-polar-skobu.png)

</details>

---

## Çift Arayüz Mimarisi: `argus-gui` vs `argus-osint`

Her iki çalıştırılabilir ikili de aynı veri toplama motorunu (`argus-ingest`), analitik/tradecraft çekirdeğini (`argus-core`), kalıcı kasayı (`argus-vault`) ve orkestrasyon katmanını (`argus-runtime`) paylaşır; MCP Unix soketi ve SQLite Kasası üzerinden tam uyumludur:

| Özellik | `argus-gui` (Yerel Masaüstü İş İstasyonu) | `argus-osint` (Terminal TUI İş İstasyonu) |
| :--- | :--- | :--- |
| **Çizim Motoru** | `eframe` / `egui` (`glow` OpenGL, opsiyonel `wgpu`) | `ratatui v0.29` + `crossterm` (SSH & başsız sunucu uyumlu) |
| **Harita & Küre** | Kayan karolu 2D Harita (`Esri Karanlık`, `OSM`, `Uydu`) + **3D Yörünge Küresi** + **DEM Kabartma** + **RainViewer** | Natural Earth `1:50m`/`1:10m` Halfblock Terrain, Dark Tile, Satellite, Braille Vektör + yerel **Leaflet Web Haritası** (`:8090`) |
| **Çalışma Alanı** | Sürüklenip yerleştirilebilen `egui_tiles` panelleri + yüzer **PFD/TCAS & CCTV PiP** + cam Denetçi | Daraltılabilir Sol NavRail (`Ctrl+N`), 3 Komuta Masası yerleşimi (`Alt+L`), 15 tam görünüm |
| **Taktik Katmanlar** | 21 katmanlı filtre çekmecesi, **STAC Sentinel-2 EO**, **360° DEM Viewshed**, **CBRN Bulutu**, **WSPR HF yayları**, **ATAK CoT 2.0 XML** | 21 katman, `[DF-FIX]` halkaları, Taktik Çizim Tahtası (`X`), GeoJSON/KML ihracı |
| **Görüntü & Medya** | Yerel GPU dokuları (`Planespotters` fotoğrafları, canlı **CCTV Duvarı**, **STAC** EO kareleri) | Terminal içi `Sixel` / `Halfblocks` uçak fotoğrafları + Ses (`rodio`) |
| **Yapay Zeka & Otomasyon** | Aynı **24 araçlı `--mcp`**, `--doctor`, **8 sağlayıcılı LLM Router**, `--screenshot-qa` | Aynı **24 araçlı `--mcp`**, `--doctor`, **8 sağlayıcılı LLM Router** |

---

## Sentinel v4 / v3 Temel Yetenekleri

| Ana Sütun | Öne Çıkan Özellikler |
| :--- | :--- |
| **3D Küre, DEM Arazi & CBRN (`v4`)** | Etkileşimli **3D Yörünge Küresi**, Terrarium RGB **DEM Kabartma (Hillshade)** ve **360° Raymarched RF Viewshed** (`4/3` Dünya eğriliği + `%60` 1. Fresnel bölgesi temizliği — `terrain.rs`), **CBRN Patlama Aşırı Basıncı** (`20/5/1 psi` + termal halkalar) ve rüzgar yönlü **Gauss Bulutu** (`cbrn.rs`), **STAC Sentinel-2 EO** optik görüntü tarayıcı (`stac_eo.rs`) ve **ATAK Cursor-on-Target (CoT 2.0) XML** + GeoJSON ihracı (`tak_cot.rs`). |
| **Taktik Adli Bilişim / Forensics (`v4`)** | `tar1090` tarzı yüksek frekanslı `TargetTrailBuffer` (`forensics.rs`), otomatik **GPS Spoofing vs EW Jamming** sınıflandırması (`\|alt_geom - alt_baro\|`, `Mach > 3.5`, sahte konum halkaları), denizcilik **STS Karanlık Aktarım** tespiti (`< 400 m` ve `< 2 kts`) ve okyanus akıntısı destekli **Karanlık Gemi Sürüklenme Konisi** (`DarkDriftCone`). |
| **Yakınsama & Sweep Delta Motoru (`v3`)** | Çapraz alan **Convergence Engine** (`correlation.rs`, Mekansal/Ülke/Varlık `0–100` skor + trend), **Termal Eskalasyon Kümeleme** (`thermal_escalation.rs`: FIRMS FRP, gece oranı, Z-skor, `conflict_adjacent`/`energy_adjacent` bağlamı), SHA-256 semantik tekilleştirmeli **Sweep Delta** (`delta.rs`, `FLASH`/`PRIORITY`/`ROUTINE`) ve SQLite Kasasında kalıcı **6-Akışlı Global Temporal Baseline**. |
| **Anahtarsız Telegram, Makro & Kripto (`v3`)** | Bot API gerektirmeyen **Public Telegram OSINT (`t.me/s/`)** dengeli HTML ayrıştırıcı + çok dilli geoparser (`telegram_osint.rs`), **Yahoo Finance v8 + WHO/ReliefWeb + opsiyonel FRED** jeopolitik makro radarı (`markets.rs`), **BTC (Blockstream) + ETH (Blockscout) + US OFAC SDN Kripto** takibi (`chain_intel.rs`), ayrıca **Hudson Rock Infostealer**, **MAC OUI** ve otomatik **RDAP → OFAC SDN** çapraz kontrolü (`cyber_pivot.rs`). |
| **2-Yönlü Ops Botu, Çoklu LLM & OI Tahmin (`v3`)** | Beyaz listeli (`chat_id`) **2-yönlü Telegram Ops Botu** (`ops_bot.rs`: `/status`, `/brief`, `/delta`, `/cii`, `/alerts`, `/query`, `/mute`, `/unmute`) + renk kodlu **Discord Rich Embed**, **8 sağlayıcılı LLM Yönlendirici** (`llm_router.rs`: `Gemini`, `Ollama`, `OpenAI`, `Anthropic`, `OpenRouter`, `Groq`, `DeepSeek`, `Mistral`), **İddia Doğrulama (`verify_claim`)** ve Polymarket-kalibreli **OI Çok-Aktörlü Senaryo Tahmini**. |
| **Açık CCTV, WSPR, Deniz & MCP v3** | Anahtarsız **Açık Trafik CCTV Duvarı** (`cctv.rs`: TfL JamCam, Singapore LTA, HK TD, Digitraffic FI, Austin TX), **Digitraffic Baltık AIS** (`digitraffic_ais.rs`), **WSPR HF Yayılım** (`wspr_prop.rs`), **Open-Meteo Rüzgar/Deniz + RainViewer Doppler** (`wind_marine.rs`), tek tıkla **AOI RFC 7946 GeoJSON** ve **24 araçlı MCP Sunucusu v3**. |
| **Gömülü SQLite Kasası (`argus-vault`)** | Harici sunucusuz `SQLite WAL + FTS5` istihbarat kasası (`~/.local/share/argus-osint/sentinel_vault.db`); arayüzü bloklamayan asenkron toplu yazıcı (`argus-vault-writer`), 7 günlük dönen hedef iz tarihçesi, anlık FTS5 tam metin arama modalı (`Ctrl+G`) ve oturumlar arası kalıcı vaka/ontoloji kaydı. |
| **NATO / CIA / ICD 203 Masası & Ontoloji** | Özel **Vaka & ACH Analiz Masası** (`Ctrl+W`): otomatik **NATO STANAG 2511 Admiralty (`A1–F6`)**, etkileşimli **ACH** tutarsızlık matrisi, **ICD 203 WEP** olasılık dili ve **STIX 2.1** / **GraphML** ihracı ile 1-hop / 2-hop **Gotham Ontoloji Link Grafiği** (`L`). |

---

## İstihbarat Disiplinlerine Göre Yetenekler

### Komuta, Analitik & Yapay Zeka (`F1`, `Ctrl+W`, `L`, `Shift+A`)
- **Analist Sorgu Çubuğu (`:`):** Canlı telemetri üzerinde milisaniye-altı yapısal sorgular (`alt>40000 mil`, `near:Incirlik 300km`, `sat:ISS pass`, `class:tanker`, `count:flights`, `geo:41.0,28.9`), veri tazeliği raporu ve otomatik kamera odaklama.
- **Yakın Temaslar Radar Halkası (`Y`):** Harita merkezi veya seçili hedef çevresinde `25–1000 km` çoklu-alan temas listesi.
- **Otonom Analitik Motorları:** Pattern-of-Life (`PoL`) saatlik askeri üs yoğunluk Z-skoru & konvoy/eş-seyir tespiti, **OpenSanctions / OFAC SDN** canlı gemi/uçak yaptırım taraması, **32-Ülke 7-Akışlı CII** (Ülke İstikrarsızlık Endeksi) ve bildirimsel **AIP Playbook** kuralları (`~/.config/argus-osint/playbooks.toml`).
- **Yapay Zeka Baş Analisti (`Shift+A`):** **8 sağlayıcılı LLM Router** (`Gemini`, yerel `Ollama`, `OpenAI`, `Anthropic`, `OpenRouter`, `Groq`, `DeepSeek`, `Mistral`) destekli 6 analiz modu (Küresel Flashpoint, Seçili Hedef, Bölgesel Kriz, Özel Soru, Kırmızı Hücre OPFOR, Delta Analizi); **ICD 203 WEP** & **NATO A1–F6** standartlı istemler ve çok-turlu takip sorusu.

### GEOINT, AIRINT, SEAINT & Kokpit (`F2`, `F3`, `F4`, `K`, `X`)
- **Çok Modlu Mekansal Motor:** `argus-gui` içinde GPU 2D Slippy Harita + DEM Hillshade + 3D Yörünge Küresi; `argus-osint` içinde 4 terminal çizim stili (`HalfBlockTerrain`, `HalfBlockDarkTile`, `HalfBlockSatellite`, `BrailleVector` — `V`) + `http://127.0.0.1:8090` adresinde canlı çift yönlü **Leaflet Web Haritası** (`Shift+W`).
- **Taktik Çizim Tahtası & İhraç (`X`):** Kalıcı İğne, Rota ve canlı ihlal alarmlı **Geofence Poligonları** çizimi + **GeoJSON**, **KML** ve **ATAK CoT 2.0 XML** ihracı.
- **DVR Zaman Çizelgesi Tekrar Oynatma:** Otomatik dönen JSONL anlık kayıt (`recordings/`), geri sarma (`-5dk`/`-15dk`), oynatma (`1x/5x/10x`) ve günlük hedef rota izleri.
- **Denizcilik İstihbaratı (`F4`):** Canlı AIS (`AISStream` + `Digitraffic` Finlandiya), MID bayrak çözümleme, **6-Boğaz Gatekeeper** sayaçları (İstanbul, Çanakkale, Hürmüz, Babü'l-Mendeb, Süveyş, Cebelitarık), **Karanlık Gemi** ölü-hesap sürüklenme konileri, STS transfer uyarıları ve NGA MSI NAVAREA/ASAM ikazları.
- **PFD / TCAS Kokpit (`K`):** Canlı PFD yapay ufuk, hız/irtifa şeritleri, pusula ve 50 NM TCAS trafik skobu (`argus-gui`'de yüzer PiP, `argus-osint`'te tam görünüm).

### SIGINT, SATINT, OSINT, CYBERINT & MASINT (`F5`–`F11`)
- **SIGINT (`F5`):** 300 canlı KiwiSDR alıcısı (`/SND` PCM ses + 60-bin DFT şelalesi + Tarayıcı/VOX/CW), Radio Browser **Dünya Radyosu FM/Haber** analog kadranı, **Çoklu-Alıcı DF/TDoA Konum Kestirme**, **WSPR HF** yayılım yayları, Reverse Beacon Network ve `eam.watch` HFGCS EAM akışı.
- **OSINT (`F6`):** Anahtarsız **Public Telegram OSINT (`t.me/s/`)**, **Küresel Açık Trafik CCTV Duvarı**, küresel kriz RSS kaynakları, GDELT kinetik çatışma akışı, EVI tırmanma hızı endeksi, 32-ülke CII panosu, Polymarket jeopolitik oranları ve **Yahoo Finance v8 / WHO / ReliefWeb / FRED** makro radarı.
- **CYBERINT (`F7`):** Shodan / InternetDB + RIPE BGP + 16-port canlı TCP banner keşfi, sıfır-anahtar özyinelemeli **Siber Grafik Pivot** (`RDAP + DoH DNS + RIPEstat + URLhaus + RDAP→OFAC`), **BTC/ETH Kripto İzleme + OFAC SDN**, **Hudson Rock Infostealer**, **MAC OUI**, **GLEIF LEI** kurumsal sahiplik çözümleme, CISA KEV, IODA kesintileri, RIPE RIS Live BGP anomalileri ve OONI sansür telemetrisi.
- **SATINT (`F8`):** CelesTrak SGP4 polar radar & 3D yörünge halkaları, **STAC Sentinel-2 EO** hızlı bakış izleri, **SatNOGS** canlı transponder vericileri, Launch Library 2 fırlatmaları ve NASA DSN bağlantıları.
- **MASINT (`F9`):** USGS/Kandilli/EMSC sismik ağı (sığ patlama tespitiyle), NASA FIRMS VIIRS termal eskalasyon kümeleri, WFIGS yangın çevreleri, NOAA kasırgaları, GDACS/EONET afetleri, Safecast CBRN radyasyonu, NOAA SWPC uzay havası (D-RAP / Aurora), Open-Meteo rüzgar/deniz + RainViewer Doppler, AviationWeather METAR ve NOTAM/SIGMET uyarıları.
- **Taktik Araçlar (`F10`–`F11`):** Kalıcı Markdown/HTML Brifing Arşivi & Not Defteri (`F10`), Havacılık/Denizcilik/RF Birim Dönüştürücü (`F11` → `[1]`) ve **Bellingcat SunCalc Güneş/Gölge Kronolokasyon** (`F11` → `[2]`).

---

## 6-Crate Çalışma Alanı Mimarisi

```mermaid
flowchart TB
    subgraph Ingest["crates/argus-ingest (45+ Canlı Akış, LLM Router & Ops Bot)"]
        SUP["Feed Supervisor\n(Devre Kesici + Duraklat/Devam + Yenile)"]
        FEEDS["ADS-B · AIS/Digitraffic · KiwiSDR/DF · WSPR · STAC EO · SGP4/SatNOGS\nTelegram OSINT · Makro Piyasalar · BTC/ETH · CCTV · Siber Pivot\nGDELT · CISA · IODA · RIS Live · OONI · OSM Overpass · GLEIF · LLM Router"]
        SUP --> FEEDS
    end

    subgraph Vault["crates/argus-vault (Gömülü SQLite WAL + FTS5)"]
        DB["sentinel_vault.db\n• track_history (7 günlük dönen iz)\n• intel_records + intel_fts (FTS5)\n• temporal_baselines + cases_store + ontology_store"]
    end

    subgraph Core["crates/argus-core (Alan Motoru, Forensics & Tradecraft)"]
        CORE["AppState · i18n (TR/EN) · tradecraft.rs (A1-F6 / ACH / ICD 203 / SunCalc)\nforensics.rs · terrain.rs · cbrn.rs · tak_cot.rs · correlation.rs · delta.rs\nthermal_escalation.rs · ontology.rs · cii.rs · pol.rs · playbooks.rs · fusion.rs"]
    end

    subgraph Runtime["crates/argus-runtime (Ortak Denetleyici, Ses, Web Harita & MCP v3)"]
        RT["ArgusController · actions · dossiers · palette · straits_geo\nRodio Ses · Yerel Leaflet Web Haritası (:8090) · 24 Araçlı MCP v3 (--mcp)"]
    end

    subgraph Frontends["Çift Yerel Arayüz"]
        GUI["crates/argus-gui (Yerel GPU Masaüstü)\neframe/egui · 2D Karo + DEM + 3D Küre · egui_tiles · Yüzer PiP"]
        TUI["crates/argus-tui (Sıfır-GPU Terminal)\nratatui v0.29 · Gotham Kabuğu · Sixel/Halfblocks · argus-fontgen"]
    end

    Ingest --> Runtime
    Core <--> Vault
    Runtime <--> Core
    Runtime <--> Vault
    GUI <--> Runtime
    TUI <--> Runtime
```

| Crate | Sorumluluk |
| :--- | :--- |
| `crates/argus-core` | Çekirdek telemetri modelleri, `AppState`, `i18n` (`TR`/`EN`), `forensics.rs`, `terrain.rs` (Terrarium DEM & Viewshed), `cbrn.rs`, `tak_cot.rs`, `correlation.rs`, `delta.rs`, `thermal_escalation.rs`, `tradecraft.rs` (NATO A1–F6 / ACH / ICD 203 / SunCalc), `ontology.rs`, `cii.rs`, `pol.rs`, `playbooks.rs`, `fusion.rs`, `dvr.rs` ve `whiteboard.rs`. |
| `crates/argus-vault` | Gömülü `rusqlite` (dahili SQLite) WAL + FTS5 istihbarat kasası, asenkron toplu yazıcı (`argus-vault-writer`), 6-akışlı zamansal temel çizgiler ve anlık tam metin / iz tarihçesi sorgu API'leri. |
| `crates/argus-ingest` | 45+ asenkron veri toplayıcı, Devre Kesicili Feed Supervisor, KiwiSDR `/SND` PCM + DSP + Multi-RX DF, WSPR, Digitraffic AIS, STAC EO, Telegram OSINT, Makro Piyasalar, BTC/ETH Chain Intel, Açık CCTV, SatNOGS, OSM Overpass, GLEIF LEI, Siber Pivot, 8 sağlayıcılı LLM Router ve 2-yönlü Telegram/Discord Ops Botu. |
| `crates/argus-runtime` | Ortak `ArgusController` başlatıcı, birleşik komut/eylem dağıtıcısı, `CommandPalette`, dosya/brifing oluşturucu, `icon_pack`, `world_vectors`, `straits_geo`, `Rodio` ses motoru, Axum Leaflet Web Haritası (`:8090`), `--doctor` ve **24 araçlı MCP v3** JSON-RPC 2.0 sunucusu (`--mcp`). |
| `crates/argus-gui` | Donanım hızlandırmalı `eframe` / `egui` masaüstü iş istasyonu (`--bin argus-gui`): 2D karo harita + DEM kabartma + **3D Yörünge Küresi**, `egui_tiles` bölmeli paneller, yüzer Kokpit/CCTV PiP, STAC/CBRN/Viewshed denetçisi, CCTV Duvarı, Ontoloji Grafiği, ACH Masası ve `--screenshot-qa`. |
| `crates/argus-tui` | Ratatui `v0.29` Gotham terminal iş istasyonu (`--bin argus-osint`): daraltılabilir sol NavRail, 15 tam çalışma alanı, Natural Earth/Raster/Braille harita motoru, özel vektör font üreticisi (`argus-fontgen`) ve `Sixel`/Halfblock medya çizimi. |

---

## Veri Kaynakları ve API Anahtarı Matrisi

**35+ istihbarat akışı hiçbir API anahtarı olmadan doğrudan çalışır.** Opsiyonel anahtarlar ek derinlik sağlar:

| Kaynak / Yetenek | Anahtar Gerekli mi? | Notlar |
| :--- | :---: | :--- |
| `adsb.fi` / `adsb.lol` / `OpenSky` ADS-B & GNSS Izgarası | **Anahtarsız** | Küresel 20-bölge kapsama + askeri/ISR + GNSS NIC/NACp |
| `CelesTrak` SGP4 + `SatNOGS` + `STAC Sentinel-2` + `LL2` + `NASA DSN` | **Anahtarsız** | Canlı yörünge propagasyonu, transponder DB & EO hızlı bakış izleri |
| `KiwiSDR` (300 HF Alıcı) + `Multi-RX DF` + `WSPR` + `World Radio` + `eam.watch` | **Anahtarsız** | Canlı kısa dalga PCM ses, DFT şelalesi, HF yayılım & FM yayınları |
| `Public Telegram (t.me/s/)` + `Açık CCTV Duvarı` (TfL/LTA/HK/FI/TX) | **Anahtarsız** | Dengeli HTML OSINT geoparser + kıtalararası canlı trafik kameraları |
| `Yahoo Finance v8` + `WHO` / `ReliefWeb` + `Polymarket` + `DeepStateMap` | **Anahtarsız** | Jeopolitik makro radar (Brent/WTI/Altın/VIX/BTC) & cephe verileri |
| `Blockstream (BTC)` + `Blockscout (ETH)` + `OpenSanctions` + `OFAC SDN` | **Anahtarsız** | Kripto cüzdan izleme, yaptırım taraması & kurumsal LEI (`GLEIF`) |
| `OSM Overpass` POI + `Digitraffic AIS` + `TeleGeography` + `SondeHub` + `APRS` | **Anahtarsız** | Taktik tesisler, Baltık AIS, denizaltı kabloları, balonlar & FLARM |
| `USGS` / `Kandilli` / `EMSC` / `GDACS` / `NOAA` / `WFIGS` / `Open-Meteo` / `RainViewer` | **Anahtarsız** | Sismik, afetler, kasırgalar, yangınlar, rüzgar/deniz & Doppler radar |
| `CISA KEV` / `IODA` / `RIPE RIS Live` / `OONI` / `InternetDB` / `URLhaus` / `Hudson Rock` | **Anahtarsız** | Siber zafiyetler, kesintiler, BGP anomalileri, sansür & özyinelemeli pivot |
| `AISStream` Canlı Küresel Denizcilik WebSocket | Opsiyonel | Ücretsiz API anahtarı (`aisstream.io`) — `config.toml` veya `ARGUS_AISSTREAM_KEY` |
| `NASA FIRMS` VIIRS Termal Sıcak Noktalar | Opsiyonel | Ücretsiz `MAP_KEY` — `config.toml` veya `ARGUS_FIRMS_KEY` |
| `Çoklu LLM Router` (`Gemini`, `Ollama`, `OpenAI`, `Anthropic`, `OpenRouter`, `Groq`, `DeepSeek`, `Mistral`) | Opsiyonel | `config.toml` `[llm]` bölümü veya `ARGUS_GEMINI_KEY` / `ollama_url` |
| `2-Yönlü Telegram Ops Botu` & `Discord Rich Embed` | Opsiyonel | `[notifications]` `telegram_bot_token` + `telegram_chat_id` / `discord_webhook_url` |
| `FRED` / `Shodan` / `OpenWeather` / `FlightAware` / `ACLED` / Yerel `dump1090` | Opsiyonel | FRED dışındakilerin tümünde yerleşik anahtarsız yedekler bulunur |

---

## Kurulum, Yapılandırma ve Hızlı Başlangıç

### Gereksinimler
- **Rust araç zinciri** (`1.80+`, `cargo`)
- **Linux sistem kütüphaneleri:** `rodio` için ALSA/PipeWire (`Debian/Ubuntu`: `libasound2-dev`, `Arch`: `alsa-lib`), `argus-gui` için Wayland/X11/OpenGL çalışma zamanı kütüphaneleri ve opsiyonel olarak `ffmpeg` (Dünya Radyosu FM yayınları için). SQLite `rusqlite` ile dahili derlenir.

### 1. Klonla ve Derle
```bash
git clone https://github.com/NothingManTR/project-sentinel.git
cd project-sentinel

# Hem Masaüstü GUI hem de Terminal TUI ikililerini derle:
cargo build --release --bin argus-gui --bin argus-osint
```

### 2. Yapılandırma (Opsiyonel — Anahtarsız Doğrudan Çalışır)
```bash
cp config.example.toml config.toml
# İsterseniz config.toml içinde `[ui] language = "tr"` (veya "en"), `[llm]`, `[osint]` ve opsiyonel anahtarları ayarlayın
```
> Güvenlik notu: `config.toml`, `.gitignore` içinde yer alır ve asla commit edilmez. Anahtarlar `ARGUS_*` ortam değişkenleriyle de (`ARGUS_LANG`, `ARGUS_AISSTREAM_KEY`, `ARGUS_GEMINI_KEY`, `ARGUS_FIRMS_KEY`, `ARGUS_SHODAN_KEY`) sağlanabilir.

### 3. Çalıştırma
```bash
# Yerel GPU Masaüstü İş İstasyonunu başlat (Türkçe / İngilizce):
./target/release/argus-gui --lang tr
./target/release/argus-gui --lang en

# Terminal TUI İş İstasyonunu başlat (Türkçe / İngilizce):
./target/release/argus-osint --lang tr
./target/release/argus-osint --lang en

# Sistem, font, SQLite Vault & API teşhisi:
./target/release/argus-osint --lang tr --doctor

# Opsiyonel: 8-yönlü özel taktik vektör fontunu kur:
cargo run --release --bin argus-fontgen
mkdir -p ~/.local/share/fonts && cp assets/fonts/ArgusTactical.ttf ~/.local/share/fonts/ && fc-cache -f
```

---

## Yerleşik MCP Sunucusu v3 (24 Yapay Zeka Aracı)

Her iki ikili de çalışan bir GUI veya TUI örneğine kullanıcıya özel `0600` izinli Unix soketi (`$XDG_RUNTIME_DIR/argus-sentinel.sock`) üzerinden otomatik bağlanan — arayüz kapalıysa başsız (*headless*) modda çalışan — yerleşik stdio **Model Context Protocol (JSON-RPC 2.0)** sunucusu (`--mcp`) içerir:

```json
{
  "mcpServers": {
    "project-sentinel": {
      "command": "/path/to/project-sentinel/target/release/argus-osint",
      "args": ["--mcp", "--lang", "tr"]
    }
  }
}
```

| # | MCP Aracı | Açıklama |
| :-: | :--- | :--- |
| 1 | `get_sitrep_snapshot` | Canlı çoklu-alan sayıları, HUD özeti, kamera durumu, optik mod ve son alarmlar |
| 2 | `analyst_query` | Yapısal sorgu çalıştırır (`alt>40000 mil`, `near:Incirlik 300km`, `sat:ISS pass`, `geo:`) |
| 3 | `nearby_contacts` | `(lat, lon)` çevresinde `radius_km` yarıçapındaki tüm çoklu-katman temasları |
| 4 | `query_flights` | Canlı ADS-B hedeflerini askeri bayrak, irtifa ve limite göre filtreler |
| 5 | `query_vessels` | Canlı AIS deniz filosunu ve savaş gemilerini sorgular |
| 6 | `satellite_next_pass` | Belirtilen uydu için bir sonraki SGP4 geçiş zamanını hesaplar |
| 7 | `feed_health` | Tüm veri kaynaklarının durumunu, gecikmesini, kayıt sayısını ve hatalarını döndürür |
| 8 | `fly_to` | Canlı harita kamerasını belirtilen yer, üs veya `(lat, lon)` koordinatına odaklar |
| 9 | `set_sensor_optics` | Canlı optiği değiştirir (`graphite`, `nvg`, `flir`, `crt`, `noir`, `omarchy`) |
| 10 | `add_map_annotation` | Taktik Çizim Tahtasına kalıcı İğne, Rota veya Geofence poligonu ekler |
| 11 | `query_ontology_graph` | Gotham Ontolojisinden 1-hop / 2-hop ego grafiği ve soykütüğü (*provenance*) çeker |
| 12 | `get_cii_rankings` | 32 stratejik ülkenin 7-akışlı Ülke İstikrarsızlık Endeksi (CII) sıralamasını getirir |
| 13 | `check_sanctions` | Canlı hedeflerdeki yaptırım eşleşmelerini ve yerel OpenSanctions/OFAC önbelleğini sorgular |
| 14 | `cyber_pivot` | 0-anahtarlı özyinelemeli RDAP + DoH DNS + RIPEstat BGP + URLhaus grafik pivotu çalıştırır |
| 15 | `vault_search` | Gömülü SQLite FTS5 arşivinde ve 7 günlük iz tarihçesinde arama yapar |
| 16 | `manage_case_ach` | Vakaları listeler, ACH/WEP skorlarını hesaplar veya NATO Admiralty kanıtı ekler |
| 17 | `scan_tactical_poi` | OSM Overpass üzerinden askeri/radar/havaalanı/liman/enerji POI taraması yapar ve grafa bağlar |
| 18 | `lookup_corporate_owner` | GLEIF LEI küresel şirket/armatör sahiplik sorgusu yapar ve Ontoloji Grafiğine bağlar |
| 19 | `get_convergence_cards` | Çoklu-katman Yakınsama kartlarını (`0–100` skor + trend) ve Termal Eskalasyon kümelerini döndürür |
| 20 | `get_sweep_delta` | Son Sweep Delta eskalasyon/de-eskalasyon raporunu (`FLASH`/`PRIORITY`/`ROUTINE`) ve 6-akışlı Z-skorları döndürür |
| 21 | `query_telegram_osint` | Anahtarsız Public Telegram OSINT kanallarından jeoparsed son gönderileri filtreler |
| 22 | `get_macro_markets` | Sıfır-anahtar Yahoo Finance v8 / FRED makro radarını (Brent, WTI, Altın, VIX, BTC) & WHO/ReliefWeb uyarılarını döndürür |
| 23 | `trace_crypto_wallet` | BTC (Blockstream) veya ETH (Blockscout) cüzdan adresini izler ve US OFAC SDN listesiyle çapraz kontrol eder |
| 24 | `verify_claim` | Bir haber/Telegram iddiasını canlı fiziksel telemetriye (ADS-B, AIS, FIRMS, GNSS, Deprem, ACLED, Polymarket) karşı doğrular ve NATO Admiralty notu önerir |

---

## Klavye & Fare Kısayol Referansı

| Kısayol | İşlev |
| :--- | :--- |
| `Ctrl+K` | Küresel **Komut Paleti** (görünümler, eylemler, bölgeler, canlı hedefler) |
| `Ctrl+N` / `[≡]` | **Sol Navigasyon Rayını** değiştir (Tam / Kompakt İkon / Gizli) |
| `Ctrl+I` | **Varlık Denetçisi (Inspector)** panelini aç/kapat (`argus-gui`) |
| `Alt+G` / `[TR]` | **Arayüz Dilini** anında değiştir (`TR` ↔ `EN`) |
| `F1` – `F11` | Çalışma Alanları: Komuta, Harita, Hava, Deniz, SIGINT, OSINT, Siber, Uzay, MASINT, Notlar, Araçlar/SunCalc |
| `F12` | **Canlı Sensör Kontrol Merkezi** (`Space`: Duraklat/Devam, `R`: Yenile, `A`: Tümünü Yenile) |
| `Ctrl+W` | **Vaka & ACH Analiz Masası** (NATO `A1–F6`, ACH matrisi, ICD 203 WEP, STIX ihracı) |
| `Ctrl+G` | **SQLite Kasa FTS5** küresel geçmiş arama modalı |
| `Ctrl+B` | Seçili hedef/varlığı aktif Vakaya Admiralty dereceli kanıt olarak ekle |
| `L` | **Gotham Ontoloji Link Grafiği** (`1`/`2`: Hop, `Enter`: Pivot, **STIX 2.1 + GraphML** ihracı) |
| `K` / `Y` / `X` | PFD/TCAS Kokpit (`K`), Yakın Temaslar Halkası (`Y`), Taktik Çizim Tahtası (`X`) |
| `:` / `/` | Analist Sorgu Motoru (`:`) / Canlı görünüm filtresi (`/`) |
| `T` / `Alt+1..6` | **Sensör Optiğini** değiştir (`Graphite`, `NVG`, `FLIR`, `CRT`, `Noir`, `Omarchy`) |
| `Alt+L` / `V` / `P` | Çalışma Alanı Düzeni (`Alt+L`), Harita Stili (`V`), İkon Paketi (`P`) |
| `Shift+A` / `Shift+W` | Yapay Zeka Baş Analisti (`Shift+A`) / Canlı Web Haritasını Aç (`Shift+W`) |
| `?` / `M` / `Q` | Operatör El Kitabı (`?`), Sesi Kapat (`M`), Çıkış (`Q` / `Ctrl+C`) |

---

## Testler ve Teşhis

```bash
# Tüm 6 crate için sıfır uyarı clippy kontrolü
cargo clippy --workspace --all-targets -- -D warnings

# Tüm 6 crate çalışma alanı birim ve entegrasyon testleri
cargo test --workspace

# Canlı teşhis ve 24 araçlı MCP duman testi
./target/release/argus-osint --lang tr --doctor
printf '{"jsonrpc":"2.0","id":1,"method":"tools/list"}\n' | ./target/release/argus-osint --mcp
```

---

## Lisans

[MIT Lisansı](LICENSE) altında lisanslanmıştır.
