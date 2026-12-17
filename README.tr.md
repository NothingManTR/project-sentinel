<div align="center">

# Project Sentinel v3 (`argus-osint`)

**Gerçek Zamanlı Çoklu Disiplinli C4ISR OSINT, SIGINT & Taktik Durumsal Farkındalık İş İstasyonu**

[English (README.md)](README.md) | **Türkçe**

[![Rust CI](https://github.com/NothingManTR/project-sentinel/actions/workflows/ci.yml/badge.svg)](https://github.com/NothingManTR/project-sentinel/actions/workflows/ci.yml)
![Rust](https://img.shields.io/badge/Rust-2021%20Edition-orange?logo=rust)
![TUI](https://img.shields.io/badge/TUI-ratatui%20v0.29-1f6feb)
![Vault](https://img.shields.io/badge/Kasa-SQLite%20WAL%20%2B%20FTS5-0f766e)
![MCP](https://img.shields.io/badge/MCP%20v3-24%20Ara%C3%A7-7c3aed)
![Languages](https://img.shields.io/badge/Aray%C3%BCz%20Dili-TR%20%2F%20EN-2563eb)
![License](https://img.shields.io/badge/License-MIT-green)

*Küresel ADS-B • Canlı AIS & 6-Boğaz Gatekeeper • KiwiSDR HF Ses, DFT Şelalesi & DF/TDoA • Çoklu-Alan Yakınsama & Sweep Delta Motoru • Anahtarsız Public Telegram OSINT & Makro Piyasa Radarı • BTC/ETH Kripto & OFAC SDN • 2-Yönlü Telegram/Discord Ops Botu • Çoklu LLM & OI Senaryo Tahmini • SQLite FTS5 Kasası • 24 Araçlı MCP v3 Sunucusu*

</div>

---

**Project Sentinel v3 (`argus-osint`)**, %100 saf Rust (`ratatui v0.29` + `tokio` + gömülü `SQLite WAL/FTS5`) ile geliştirilmiş, tek statik ikili olarak çalışan terminal tabanlı bir **C4ISR Açık Kaynak ve Sinyal İstihbaratı (OSINT / SIGINT)** iş istasyonudur — eşzamanlı yerel çift yönlü Leaflet Web Haritası ve yapay zeka ajanları için yerleşik **24 araçlı MCP v3 JSON-RPC 2.0 sunucusu** ile birlikte gelir.

> **Sıfır Sentetik Veri Prensibi:** Sistemde yapay hedef, sahte alarm veya simülasyon üretilmez. Her uçak, gemi, uydu geçişi, radyo DFT şelalesi, çatışma olayı, kurumsal LEI kaydı ve sismik gözlem doğrudan kamuya açık anahtarsız akışlardan, WebSocket yayınlarından veya opsiyonel API anahtarlarından beslenir; Docker ya da harici veritabanı gerektirmeden yerel SQLite Kasasında saklanır.

---

## İçindekiler

- [Ekran Görüntüleri](#ekran-görüntüleri)
- [Sentinel v2 ("AEGIS / Gotham") Yenilikleri](#sentinel-v2-aegis--gotham-yenilikleri)
- [İstihbarat Disiplinlerine Göre Yetenekler](#istihbarat-disiplinlerine-göre-yetenekler)
- [4-Crate Çalışma Alanı Mimarisi](#4-crate-çalışma-alanı-mimarisi)
- [Veri Kaynakları ve API Anahtarı Matrisi](#veri-kaynakları-ve-api-anahtarı-matrisi)
- [Kurulum, Yapılandırma ve Hızlı Başlangıç](#kurulum-yapılandırma-ve-hızlı-başlangıç)
- [Yerleşik MCP Sunucusu v2 (18 Yapay Zeka Aracı)](#yerleşik-mcp-sunucusu-v2-18-yapay-zeka-aracı)
- [Klavye & Fare Kısayol Referansı](#klavye--fare-kısayol-referansı)
- [Testler ve Teşhis](#testler-ve-teşhis)
- [Lisans](#lisans)

---

## Ekran Görüntüleri

### 1. Komuta Masası (`F1`)
> Gotham operasyon kokpiti: Natural Earth / Raster hero harita, birleşik 5 sekmeli alt istihbarat dock'u, canlı OSINT DEFCON & 32-ülke CII endeksi, kalıcı varlık denetçisi ve terminal içi canlı uçak fotoğrafları (`Sixel` / `Halfblocks`).

![Komuta Merkezi](docs/screenshots/01-komuta-merkezi.png)

### 2. Küresel Vektör & Raster GEOINT Haritası (`F2`)
> Resmî **Natural Earth** `1:50m` küresel kıyılar/sınırlar/göller + `1:10m` bölgesel detaylar + `720x360` kara maskesi üzerinde 21 açılıp kapanabilir taktik katman: denizaltı fiber kabloları, 300 KiwiSDR alıcısı, platform şekilli uçaklar (`ArgusTactical` vektör font), OSM Overpass taktik POI tesisleri, `[DF-FIX]` belirsizlik halkaları, GNSS bütünlük ızgarası ve K-4 füzyon kümeleri.

![Küresel Harita](docs/screenshots/02-kuresel-harita.png)

### 3. Küresel & CENTCOM ADS-B Hava Sahası Radarı (`F3`)
> Çok kaynaklı ADS-B (`opendata.adsb.fi`, `api.adsb.lol`, 20 bölgeli küresel mozaik + `OpenSky` + opsiyonel yerel `dump1090`), AOR filtreleri (`CENTCOM`, `TR/EUCOM`, `AFRICOM`, `INDOPACOM`, `NORTHCOM`, `SOUTHCOM`), askeri/tanker/ISR sezgisel tespiti, AAR hava yakıt ikmali eşleştirmesi, acil squawk (`7500/7600/7700`) ve GNSS karıştırma (`NIC/NACp`).

![Hava Radarı](docs/screenshots/03-hava-radari-kuresel.png)

### 4. Canlı KiwiSDR HF Ses, DFT Şelalesi & DF/TDoA (`F5`)
> `rx.linkfanel.net` üzerinden 300 canlı `0–30 MHz` KiwiSDR kısa dalga alıcısı, gerçek `/SND` WebSocket PCM ses akışı, 60-bin DFT şelalesi, opsiyonel Bant Tarayıcı (`T`), VOX Oto-WAV (`X`), ITU CW Morze Çözücü (`C`), Dünya Radyosu FM analog kadranı (`W`), Çoklu-Alıcı DF/RSSI konum kestirme (`[3]`) ve `eam.watch` doğrulanmış HFGCS EAM akışı.

![SIGINT KiwiSDR](docs/screenshots/04-sigint-kiwisdr.png)

### 5. CelesTrak SGP4 Polar Radar & SatNOGS Vericileri (`F8`)
> CelesTrak GP TLE verilerinden anlık `sgp4` yörünge propagasyonu (`ISS`, `Tiangong`, `Göktürk`, `Türksat`, `NOAA`, `Starlink`, EO/SAR keşif katalogları), Azimut/Yükseliş polar skobu, 90 dakikalık yer izi, bulut farkındalıklı keşif pencereleri, canlı **SatNOGS** downlink/uplink transponder listesi, Launch Library 2 roketleri ve NASA DSN 70m çanak bağlantıları.

![Uydu Polar Skobu](docs/screenshots/05-uydu-polar-skobu.png)

---

## Sentinel v3 ("ORACLE / AEGIS+") & v2 ("Gotham") Yenilikleri

| Ana Sütun | Öne Çıkan Özellikler |
| :--- | :--- |
| **Yakınsama & Sweep Delta Motoru (`v3`)** | Çapraz alan **Convergence Engine** (Mekansal/Ülke/Varlık 0–100 skor + trend), **Termal Eskalasyon Kümeleme** (FIRMS FRP, gece oranı, Z-skor, `conflict_adjacent`/`energy_adjacent` bağlamı), SHA-256 semantik tekilleştirmeli **Sweep Delta** (`FLASH`/`PRIORITY`/`ROUTINE`) ve SQLite Kasasında kalıcı **6-Akışlı Global Temporal Baseline**. |
| **Anahtarsız Telegram, Makro & Kripto/RECON (`v3`)** | Bot API gerektirmeyen **Public Telegram OSINT (`t.me/s/`)** dengeli HTML ayrıştırıcı + çok dilli geoparser (`F6` → `[6:TG]`), **Yahoo Finance v8 + WHO/ReliefWeb + opsiyonel FRED** jeopolitik makro radarı (`F6` → `[7:MAKRO]`), **BTC (Blockstream) + ETH (Blockscout) + US OFAC SDN Kripto** takibi (`F7`), ayrıca **Hudson Rock Infostealer**, **MAC OUI** ve otomatik **RDAP → OFAC SDN** çapraz kontrolü. |
| **2-Yönlü Ops Botu, Çoklu LLM & OI Tahmin (`v3`)** | Beyaz listeli (`chat_id`) **2-yönlü Telegram Ops Botu** (`/status`, `/brief`, `/delta`, `/cii`, `/alerts`, `/query`, `/mute`, `/unmute`) + renk kodlu **Discord Rich Embed**, **8 sağlayıcılı LLM Yönlendirici** (`Gemini`, `Ollama`, `OpenAI`, `Anthropic`, `OpenRouter`, `Groq`, `DeepSeek`, `Mistral`), **İddia Doğrulama (`V`)** ve Polymarket-kalibreli **OI Çok-Aktörlü Senaryo Tahmini (`O`)**. |
| **Açık CCTV, AOI GeoJSON & MCP v3 (`v3`)** | Anahtarsız **Açık Trafik CCTV** kataloğu (TfL JamCam + ITS), çizili poligon içindeki tüm canlı hedefleri tek tıkla **RFC 7946 GeoJSON** dışa aktarma ve **24 araçlı MCP Sunucusu v3** (`get_convergence_cards`, `get_sweep_delta`, `query_telegram_osint`, `get_macro_markets`, `trace_crypto_wallet`, `verify_claim`). |
| **Gotham Kabuğu v2 & Çift Dil (`TR/EN`)** | Kırpılan 13 üst sekme yerine **Sol Daraltılabilir İkon+Etiket Navigasyon Rayı** (`Ctrl+N`, 17 kolon / 5 kolon kompakt / gizli), temiz **2-satır Gotham HUD**, **3 Komuta Masası yerleşimi** (`Alt+L`), **6 gerçek zamanlı Sensör Optiği** (`Graphite`, `NVG`, `FLIR Ironbow`, `CRT Amber`, `Noir`, `Omarchy Canlı` — `T` / `Alt+1-6`) ve tam **Türkçe / İngilizce** dil geçişi (`--lang en`, `ARGUS_LANG=en`, `config.toml` veya canlı `Alt+G` / `[TR]` düğmesi). |
| **Gömülü SQLite Kasası (`argus-vault`)** | Harici sunucusuz `SQLite WAL + FTS5` istihbarat kasası (`~/.local/share/argus-osint/sentinel_vault.db`); TUI'yi bloklamayan asenkron toplu yazıcı (`argus-vault-writer`), 7 günlük dönen hedef iz tarihçesi, anlık FTS5 tam metin arama modalı (`Ctrl+G`) ve oturumlar arası kalıcı vaka/ontoloji kaydı. |
| **NATO / CIA / ICD 203 Analiz Masası** | Özel **Vaka & ACH Analiz Masası** (`Ctrl+W`): otomatik **NATO STANAG 2511 Admiralty derecelendirmesi (`A1–F6`)**, etkileşimli **ACH (Çelişen Hipotezler Matrisi)** tutarsızlık puanlayıcı, **ICD 203 WEP** olasılık dili ve Markdown + STIX 2.1 ihracı. |
| **Gotham Ontoloji & Link Grafiği** | Uçak, gemi, askeri üs, siber pivot, yaptırım eşleşmesi, OSM POI ve GLEIF şirketlerini kaynak soykütüğü (*provenance*) ile bağlayan etkileşimli 1-hop / 2-hop ego grafiği (`L`) + **STIX 2.1** ve **GraphML** ihracı. |
| **4 Yeni Anahtarsız İstihbarat Modülü** | **SatNOGS** canlı uydu vericileri (`F8`), **Çoklu-Alıcı KiwiSDR DF/RSSI Üçgenleme** (`F5` → `[3]`), **OSM Overpass Taktik POI Tarayıcı** (`F2`), **GLEIF LEI Şirket/Armatör Sahiplik Çözümleyici** (`F7`) ve **Bellingcat SunCalc Güneş/Gölge Kronolokasyon** (`F11` → `[2]`). |
| **Canlı Sensör Kontrol Merkezi (`F12`)** | Otomatik **Devre Kesici (Circuit Breaker)** (`30s → 60s → 180s → 300s`), kaynak bazlı gecikme sparkline grafikleri, canlı `Duraklat/Devam` (`Space`), `Şimdi Yenile` (`R`), `Tümünü Yenile` (`A`), AIP Playbook kuralları ve Pattern-of-Life (PoL) özeti. |

---

## İstihbarat Disiplinlerine Göre Yetenekler

### Komuta, Analitik & Yapay Zeka (`F1`, `Ctrl+W`, `L`, `Shift+A`)
- **Analist Sorgu Çubuğu (`:`):** Canlı telemetri üzerinde milisaniye-altı yapısal sorgular (`alt>40000 mil`, `near:Incirlik 300km`, `sat:ISS pass`, `class:tanker`, `count:flights`, `geo:41.0,28.9`), veri tazeliği raporu ve otomatik kamera odaklama.
- **Yakın Temaslar Radar Halkası (`Y`):** Harita merkezi veya seçili hedef çevresinde `25–1000 km` çoklu-alan temas listesi.
- **Otonom Analitik Motorları:** Pattern-of-Life (`PoL`) saatlik askeri üs yoğunluk Z-skoru & konvoy/eş-seyir tespiti, **OpenSanctions / OFAC SDN** canlı gemi/uçak yaptırım taraması, **32-Ülke 7-Akışlı CII** (Ülke İstikrarsızlık Endeksi) ve bildirimsel **AIP Playbook** kuralları (`~/.config/argus-osint/playbooks.toml`).
- **Yapay Zeka Baş Analisti (`Shift+A` / `Ctrl+A`):** **Google Gemini** (`gemini-3.8-flash` + otomatik yedek model zinciri) ve hava boşluklu **yerel Ollama** destekli 6 analiz modu (Küresel Flashpoint, Seçili Hedef, Bölgesel Kriz, Özel Soru, Kırmızı Hücre OPFOR, Delta Analizi); **ICD 203 WEP** & **NATO A1–F6** standartlı istemler ve çok-turlu takip sorusu (`F`).

### GEOINT, AIRINT, SEAINT & Kokpit (`F2`, `F3`, `F4`, `K`, `X`)
- **Çift Motorlu Harita:** Terminal içinde 4 çizim stili (`HalfBlockTerrain`, `HalfBlockDarkTile`, `HalfBlockSatellite`, `BrailleVector` — `V`) + `http://127.0.0.1:8090` adresinde canlı çift yönlü **Leaflet Web Haritası** (`Shift+W`).
- **Taktik Çizim Tahtası (`X`):** Harita üzerinde kalıcı İğne, Rota ve canlı ihlal alarmlı **Geofence Poligonları** çizimi + **GeoJSON** ve **KML** ihracı (`G`).
- **DVR Zaman Çizelgesi:** Otomatik JSONL kare kaydı (`recordings/`), geri sarma (`-5d`/`-15d`), oynatma (`1x/5x/10x`) ve günlük hedef rota izleri.
- **Deniz İstihbaratı (`F4`):** Canlı AIS (`10.000` gemi), MID bayrak çözümleme, **6-Boğaz Gatekeeper** sayaçları (İstanbul, Çanakkale, Hürmüz, Babülmendep, Süveyş, Cebelitarık), **Dark-Ship** ölü hesap (DR) kestirimi, STS transfer alarmları ve NGA MSI NAVAREA/ASAM uyarıları.
- **Terminal Kokpit (`K`):** Herhangi bir hava hedefine kilitlenen canlı PFD yapay ufuk, hız/irtifa şeritleri, pusula ve 50 NM TCAS radar skobu.

### SIGINT, SATINT, OSINT, CYBERINT & MASINT (`F5`–`F11`)
- **SIGINT (`F5`):** 300 canlı KiwiSDR alıcısı (`/SND` PCM ses + DFT şelalesi + Tarayıcı/VOX/CW), Radio Browser **Dünya Radyosu FM/Haber** analog tuneri (`[2]`), **Çoklu-Alıcı DF/TDoA Konum Kestirme** (`[3]`), RBN HF yayılım noktaları ve `eam.watch` HFGCS EAM akışı.
- **OSINT (`F6`):** Küresel kriz RSS akışları, GDELT kinetik çatışma akışı, EVI tırmanma hızı, 32-ülke CII tablosu ve Polymarket jeopolitik olasılıkları.
- **CYBERINT (`F7`):** Shodan / InternetDB + RIPE BGP + 16-port canlı TCP banner keşfi, anahtarsız özyinelemeli **Siber Graf Pivot** (`Ctrl+P`: RDAP + DoH DNS + RIPEstat + URLhaus), **GLEIF LEI** kurumsal sahiplik çözümleme, CISA KEV, IODA kesintileri, RIPE RIS Live BGP ve OONI sansür telemetrisi.
- **SATINT (`F8`):** CelesTrak SGP4 polar radar, keşif uydusu geçiş pencereleri, **SatNOGS** canlı transponderler, Launch Library 2 roket fırlatmaları ve NASA DSN bağlantıları.
- **MASINT (`F9`):** USGS/Kandilli/EMSC deprem ağı (yüzey patlama tespitiyle), NASA FIRMS VIIRS termal sıcak noktalar, WFIGS yangın çevreleri, NOAA kasırgaları, GDACS/EONET afetler, Safecast CBRN radyasyon, NOAA SWPC uzay havası, METAR ve NOTAM/SIGMET uyarıları.
- **Taktik Donatılar (`F10`–`F11`):** Kalıcı Markdown/HTML Brifing Arşivi & Not Defteri (`F10`), Havacılık/Deniz/RF Birim Çeviricili Hesap Makinesi (`F11` → `[1]`) ve **Bellingcat SunCalc Güneş/Gölge Kronolokasyon** (`F11` → `[2]`).

---

## 4-Crate Çalışma Alanı Mimarisi

```mermaid
flowchart TB
    subgraph Ingest["crates/argus-ingest (38+ Canlı Akış & Supervisor)"]
        SUP["Feed Supervisor\n(Devre Kesici + Duraklat/Devam + Yenile)"]
        FEEDS["ADS-B · AIS · KiwiSDR/DF · SatNOGS · SGP4\nGDELT · CISA · IODA · RIS Live · OONI\nOSM Overpass · GLEIF LEI · OpenSanctions · Gemini/Ollama"]
        SUP --> FEEDS
    end

    subgraph Vault["crates/argus-vault (Gömülü SQLite WAL + FTS5)"]
        DB["sentinel_vault.db\n• track_history (7g dönen arşiv)\n• intel_records + intel_fts (FTS5)\n• cases_store & ontology_store"]
    end

    subgraph Core["crates/argus-core (Alan Motoru & Analiz Standartları)"]
        CORE["AppState · i18n (TR/EN) · tradecraft.rs (A1-F6 / ACH / ICD 203 / SunCalc)\nontology.rs · cii.rs · pol.rs · playbooks.rs · fusion.rs · whiteboard.rs"]
    end

    subgraph TUI["crates/argus-tui (Gotham Kabuğu v2, Web Harita & MCP v2)"]
        UI["Daraltılabilir Sol Ray + 2-Satır HUD + 15 Ekran\nYerel Leaflet Web Harita (:8090) + 18 Araçlı MCP (--mcp)"]
    end

    Ingest --> Core
    Core <--> Vault
    TUI <--> Core
    TUI <--> Vault
```

---

## Veri Kaynakları ve API Anahtarı Matrisi

**30'dan fazla istihbarat kaynağı hiçbir API anahtarı olmadan doğrudan çalışır.** Opsiyonel anahtarlar ek derinlik sağlar:

| Kaynak / Yetenek | Anahtar? | Notlar |
| :--- | :---: | :--- |
| `adsb.fi` / `adsb.lol` / `OpenSky` ADS-B & GNSS Izgarası | **Anahtarsız** | 20 bölgeli küresel tarama + askeri/ISR + GNSS NIC/NACp |
| `CelesTrak` SGP4 + `SatNOGS` Vericiler + `LL2` + `NASA DSN` | **Anahtarsız** | Canlı yörünge propagasyonu + 24s önbellekli transponder DB |
| `KiwiSDR` (300 HF) + `Çoklu-Alıcı DF` + `Dünya Radyosu` + `eam.watch` | **Anahtarsız** | Canlı kısa dalga PCM ses, DFT şelalesi & FM akışları |
| `OSM Overpass` POI + `GLEIF LEI` + `OpenSanctions/OFAC` | **Anahtarsız** | Taktik tesisler, şirket/armatör sahipliği & yaptırımlar |
| `USGS` / `Kandilli` / `EMSC` / `GDACS` / `NOAA` / `WFIGS` / `METAR` | **Anahtarsız** | Küresel sismik, afet, kasırga, yangın & meteoroloji |
| `GDELT` Çatışma + `Kriz RSS` + `Polymarket` + `DeepStateMap` | **Anahtarsız** | Çatışma olayları, EVI/CII skorlaması & cephe hatları |
| `CISA KEV` / `IODA` / `RIPE RIS Live` / `OONI` / `InternetDB` / `URLhaus` | **Anahtarsız** | Siber zafiyet, kesinti, BGP anomali, sansür & graf pivot |
| `TeleGeography` Kablolar + `SondeHub` + `APRS/OGN` + `Safecast` | **Anahtarsız** | Denizaltı kabloları, balonlar, FLARM/SAR & CBRN |
| `AISStream` Canlı Küresel Deniz WebSocket | Opsiyonel | Ücretsiz anahtar (`aisstream.io` — `ARGUS_AISSTREAM_KEY`) |
| `NASA FIRMS` VIIRS Termal Sıcak Noktalar | Opsiyonel | Ücretsiz `MAP_KEY` (`ARGUS_FIRMS_KEY`) |
| `Gemini AI` / Yerel `Ollama` Stratejik Analist | Opsiyonel | `ARGUS_GEMINI_KEY` veya yerel `ollama_url` |
| `Shodan` / `OpenWeather` / `FlightAware` / `ACLED` / `dump1090` | Opsiyonel | Tümü için anahtarsız yedekler mevcuttur (`InternetDB`, `hexdb.io`, `GDELT`) |

---

## Kurulum, Yapılandırma ve Hızlı Başlangıç

### Gereksinimler
- **Rust araç zinciri** (`1.80+`, `cargo`)
- **Linux ses / opsiyonel araçlar:** ALSA/PipeWire (`libasound2-dev` veya `alsa-lib`) ve Dünya Radyosu FM akışları için opsiyonel `ffmpeg`. SQLite (`rusqlite`) otomatik gömülü derlenir.

### 1. Klonla ve Derle
```bash
git clone https://github.com/NothingManTR/project-sentinel.git
cd project-sentinel
cargo build --release --bin argus-osint
```

### 2. Yapılandırma (Opsiyonel — Anahtarsız Doğrudan Çalışır)
```bash
cp config.example.toml config.toml
# İsterseniz config.toml içinde `[ui] language = "tr"` (veya "en") ve opsiyonel anahtarları ayarlayın
```
> Güvenlik notu: `config.toml` dosyası `.gitignore` içindedir ve asla Git'e eklenmez. Tüm anahtarlar `ARGUS_*` ortam değişkenleriyle de verilebilir.

### 3. Çalıştırma
```bash
# Türkçe arayüz ile başlat:
./target/release/argus-osint --lang tr

# Tam İngilizce arayüz ile başlat:
./target/release/argus-osint --lang en

# Sistem, font, SQLite Vault & API teşhisi:
./target/release/argus-osint --doctor

# Opsiyonel: 8-yönlü özel taktik vektör fontunu kur:
cargo run --release --bin argus-fontgen
mkdir -p ~/.local/share/fonts && cp assets/fonts/ArgusTactical.ttf ~/.local/share/fonts/ && fc-cache -f
```

---

## Yerleşik MCP Sunucusu v2 (18 Yapay Zeka Aracı)

`argus-osint --mcp`, standart giriş/çıkış (stdio) üzerinden çalışan gömülü bir **Model Context Protocol (JSON-RPC 2.0)** sunucusudur. Açık bir TUI oturumu varsa `$XDG_RUNTIME_DIR/argus-sentinel.sock` (`0600`) üzerinden canlı duruma köprülenir; yoksa headless çalışır.

```json
{
  "mcpServers": {
    "project-sentinel": {
      "command": "/yol/project-sentinel/target/release/argus-osint",
      "args": ["--mcp"]
    }
  }
}
```

| # | MCP Aracı | Açıklama |
| :-: | :--- | :--- |
| 1 | `get_sitrep_snapshot` | Canlı çoklu-alan sayımları, HUD özeti, kamera, optik ve son alarmlar |
| 2 | `analyst_query` | Yapısal analist sorguları (`alt>40000 mil`, `near:Incirlik 300km`, `sat:ISS pass`) |
| 3 | `nearby_contacts` | `(lat, lon)` çevresinde `radius_km` yarıçapındaki tüm çoklu-katman temasları |
| 4 | `query_flights` | Canlı ADS-B hedeflerini askeri/irtifa filtreleriyle sorgulama |
| 5 | `query_vessels` | Canlı AIS filosu ve savaş gemilerini listeleme |
| 6 | `satellite_next_pass` | Belirtilen uydunun bir sonraki SGP4 geçiş bilgisi |
| 7 | `feed_health` | Tüm veri akışlarının sağlık, gecikme, kayıt sayısı ve hata durumu |
| 8 | `fly_to` | Canlı TUI harita kamerasını şehir/üs veya `(lat, lon)` koordinatına odaklama |
| 9 | `set_sensor_optics` | Canlı TUI optiğini değiştirme (`graphite`, `nvg`, `flir`, `crt`, `noir`, `omarchy`) |
| 10 | `add_map_annotation` | Taktik Çizim Tahtasına kalıcı İğne, Rota veya Geofence poligonu ekleme |
| 11 | `query_ontology_graph` | Gotham Ontolojisinden 1-hop/2-hop ego grafiği ve soykütüğü çekme |
| 12 | `get_cii_rankings` | 32 stratejik ülke için 7-akışlı CII istikrarsızlık skorlarını alma |
| 13 | `check_sanctions` | Canlı yaptırım eşleşmeleri ve yerel OpenSanctions/OFAC önbelleğini sorgulama |
| 14 | `cyber_pivot` | RDAP + DoH DNS + RIPEstat BGP + URLhaus özyinelemeli graf pivotu |
| 15 | `vault_search` | Gömülü SQLite FTS5 arşivi ve 7 günlük hedef iz tarihçesi sorgulama |
| 16 | `manage_case_ach` | ACH vakalarını listeleme, WEP puanlama ve NATO Admiralty kanıtı ekleme |
| 17 | `scan_tactical_poi` | OSM Overpass askeri/radar/havaalanı/liman/enerji taraması + Ontoloji bağlantısı |
| 18 | `lookup_corporate_owner` | GLEIF LEI şirket/armatör sahiplik çözümleme + Ontoloji bağlantısı |

---

## Klavye & Fare Kısayol Referansı

| Kısayol | İşlev |
| :--- | :--- |
| `Ctrl+K` | Küresel **Komut Paleti** (ekranlar, aksiyonlar, bölgeler, canlı hedefler) |
| `Ctrl+N` / `[≡]` | **Sol Navigasyon Rayı** (Geniş / Kompakt İkon / Gizli) |
| `Alt+G` / `[TR]` | **Arayüz Dilini Canlı Değiştir** (`TR` ↔ `EN`) |
| `F1` – `F11` | Ekranlar: Komuta, Harita, Hava, Deniz, SIGINT, OSINT, Siber, Uydu, MASINT, Notlar, Araç/SunCalc |
| `F12` | **Canlı Sensör Kontrol Merkezi** (`Space`: Duraklat/Devam, `R`: Yenile, `A`: Tümü) |
| `Ctrl+W` | **Vaka & ACH Analiz Masası** (Oklar: hücre, `Space`: puan, `A`/`1`: NATO A1–F6, `N`: yeni, `E`: ICD 203) |
| `Ctrl+G` | **SQLite Vault FTS5** küresel geçmiş istihbarat arama modalı |
| `Ctrl+B` | Seçili hedefi/varlığı Admiralty puanlı kanıt olarak aktif Vakaya ekle |
| `L` | **Gotham Ontoloji Link Grafiği** (`1`/`2`: Hop, `Enter`: Pivot, `S`: STIX 2.1 + GraphML) |
| `K` / `Y` / `X` | Terminal Kokpit (`K`), Yakın Temaslar (`Y`), Taktik Çizim Tahtası (`X`) |
| `:` / `/` | Analist Sorgu Motoru (`:`) / Canlı ekran filtresi (`/`) |
| `T` / `Alt+1..6` | **Sensör Optiği** (`Graphite`, `NVG`, `FLIR`, `CRT`, `Noir`, `Omarchy`) |
| `Alt+L` / `V` / `P` | Komuta Masası Yerleşimi (`Alt+L`), Harita Stili (`V`), Simge Paketi (`P`) |
| `Shift+A` / `Shift+W` | AI Baş Analist (`Shift+A`) / Canlı Web Harita Aç (`Shift+W`) |
| `?` / `M` / `Q` | Kullanım Kılavuzu (`?`), Sesi Kapat/Aç (`M`), Çıkış (`Q` / `Ctrl+C`) |

---

## Testler ve Teşhis

```bash
# Tüm 4 crate için sıfır uyarı clippy kontrolü
cargo clippy --workspace --all-targets -- -D warnings

# Tüm 4 crate birim testleri (105+ deterministik test)
cargo test -p argus-vault
cargo test -p argus-core
cargo test -p argus-tui
cargo test -p argus-ingest -- --skip test_live_ --skip test_aisstream --skip test_safecast --skip test_ioda --skip test_cisa --skip test_celestrak --skip test_usgs --skip test_noaa --skip test_all_feeds

# Canlı teşhis ve 18 araçlı MCP duman testi
./target/release/argus-osint --doctor
printf '{"jsonrpc":"2.0","id":1,"method":"tools/list"}\n' | ./target/release/argus-osint --mcp
```

---

## Lisans

[MIT Lisansı](LICENSE) altında lisanslanmıştır.
