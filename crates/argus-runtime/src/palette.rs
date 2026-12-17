use argus_core::state::AppState;
use argus_core::types::ActiveView;

#[derive(Debug, Clone)]
pub enum PaletteCommand {
    SwitchView(ActiveView),
    RegionPreset(usize),
    ToggleLayer(usize),
    TriggerAi(usize),
    OpenFeedHealth,
    OpenWebMap,
    ExportMarkdown,
    ExportHtml,
    ToggleShapes,
    CycleMapStyle,
    ToggleDvrPlay,
    CycleDvrArchive,
    ToggleTrackHistory,
    OpenGeoGoTo,
    ToggleAudio,
    ToggleSdr,
    FocusTarget(String),
    CycleSensorOptics,
    OpenAnalystBar,
    CycleNearbyRadius,
    ToggleCockpit,
    ToggleDrawMode,
    ExportWhiteboardGeoJson,
    OpenWorldRadio,
    OpenGraphView,
    CycleDashboardLayout,
    AddSelectedToCase,
    ExportCaseBundle,
    ExportOntologyStix,
    OpenWorkbench,
    OpenSystemOps,
    OpenVaultSearch,
    ToggleNavRail,
    OverpassScanPoi,
    GleifLookup,
    OpenSunCalc,
    ToggleLanguage,
    ExportAoiGeoJson,
    ToggleCctvLayer,
    VerifyActiveClaim,
    RunOiForecast,
}

#[derive(Debug, Clone)]
pub struct PaletteEntry {
    pub category: &'static str,
    pub label: String,
    pub hint: String,
    pub command: PaletteCommand,
}

pub fn build_palette_entries(state: &AppState) -> Vec<PaletteEntry> {
    use argus_core::i18n::t;
    let q = state.command_palette.query.trim().to_lowercase();

    let mut all = vec![
        PaletteEntry { category: t("ARAYUZ", "UI"), label: format!("{}: {}", t("Arayuz Dilini Degistir (TR <-> EN)", "Switch Interface Language (EN <-> TR)"), state.ui_lang.label()), hint: "Alt+G".into(), command: PaletteCommand::ToggleLanguage },
        PaletteEntry { category: t("SEKME", "VIEW"), label: t("F1: OZET (Komuta Konsolu)", "F1: COMMAND DECK (Ops Overview)").into(), hint: "F1".into(), command: PaletteCommand::SwitchView(ActiveView::Dashboard) },
        PaletteEntry { category: t("SEKME", "VIEW"), label: t("F2: HARITA (Tam Ekran GEOINT & Go-To)", "F2: GEOINT (Full Tactical Map & Go-To)").into(), hint: "F2".into(), command: PaletteCommand::SwitchView(ActiveView::Geoint) },
        PaletteEntry { category: t("SEKME", "VIEW"), label: t("F3: HAVA (ADS-B Hava Sahasi)", "F3: AIR TRACKS (Global ADS-B Radar)").into(), hint: "F3".into(), command: PaletteCommand::SwitchView(ActiveView::AirTracks) },
        PaletteEntry { category: t("SEKME", "VIEW"), label: t("F4: DENIZ (AIS Filo & 6-Bogaz)", "F4: SEA TRACKS (AIS Fleet & 6-Straits)").into(), hint: "F4".into(), command: PaletteCommand::SwitchView(ActiveView::SeaTracks) },
        PaletteEntry { category: t("SEKME", "VIEW"), label: t("F5: SIGINT (KiwiSDR HF, Dunya Radyosu & DF)", "F5: SIGINT (KiwiSDR HF, World Radio & DF)").into(), hint: "F5".into(), command: PaletteCommand::SwitchView(ActiveView::Sigint) },
        PaletteEntry { category: t("SEKME", "VIEW"), label: t("F6: OSINT (Haberler, Catisma, CII & EVI)", "F6: OSINT (News, Conflicts, CII & EVI)").into(), hint: "F6".into(), command: PaletteCommand::SwitchView(ActiveView::Osint) },
        PaletteEntry { category: t("SEKME", "VIEW"), label: t("F7: SIBER (Shodan, BGP, CISA, IODA & GLEIF)", "F7: CYBERINT (Shodan, BGP, CISA, IODA & GLEIF)").into(), hint: "F7".into(), command: PaletteCommand::SwitchView(ActiveView::Cyberint) },
        PaletteEntry { category: t("SEKME", "VIEW"), label: t("F8: UYDU (SGP4 Polar Radar & SatNOGS TX)", "F8: SATINT (SGP4 Polar Radar & SatNOGS TX)").into(), hint: "F8".into(), command: PaletteCommand::SwitchView(ActiveView::Satint) },
        PaletteEntry { category: t("SEKME", "VIEW"), label: t("F9: MASINT (Deprem, Termal, CBRN, NOTAM, Alarmlar)", "F9: MASINT (Seismic, Thermal, CBRN, NOTAM, Alerts)").into(), hint: "F9".into(), command: PaletteCommand::SwitchView(ActiveView::Masint) },
        PaletteEntry { category: t("SEKME", "VIEW"), label: t("F10: NOTLAR & AI Rapor Arsivi", "F10: TACTICAL NOTEPAD & AI Report Archive").into(), hint: "F10".into(), command: PaletteCommand::SwitchView(ActiveView::Notepad) },
        PaletteEntry { category: t("SEKME", "VIEW"), label: t("F11: ARAC (Hesap Makinesi & SunCalc Golge Kronolokasyon)", "F11: TOOLS (Calculator & SunCalc Chronolocation)").into(), hint: "F11".into(), command: PaletteCommand::SwitchView(ActiveView::Calculator) },
        PaletteEntry { category: t("SEKME", "VIEW"), label: t("F12: SENSOR & SISTEM KONTROL MERKEZI (Circuit Breaker)", "F12: SYSTEM & SENSOR OPS CENTER (Circuit Breaker)").into(), hint: "F12".into(), command: PaletteCommand::OpenSystemOps },
        PaletteEntry { category: t("ANALIZ", "INTEL"), label: t("VAKA & ACH ANALIZ TEZGAHI (NATO A1-F6 + ICD 203)", "CASE & ACH ANALYSIS WORKBENCH (NATO A1-F6 + ICD 203)").into(), hint: "Ctrl+W".into(), command: PaletteCommand::OpenWorkbench },
        PaletteEntry { category: t("KASA", "VAULT"), label: format!("{} ({})", t("SQLite Vault FTS5 Gecmis Istihbarat Arama", "SQLite Vault FTS5 Historical Intel Search"), state.vault_stats_summary), hint: "Ctrl+G".into(), command: PaletteCommand::OpenVaultSearch },
        PaletteEntry { category: t("ARAYUZ", "UI"), label: t("Sol Navigasyon Rayini Degistir (Genis/Kompakt/Gizli)", "Toggle Left Navigation Rail (Full/Compact/Hidden)").into(), hint: "Ctrl+N".into(), command: PaletteCommand::ToggleNavRail },
        PaletteEntry { category: t("HARITA", "MAP"), label: t("OSM Overpass Taktik POI Tarama (Askeri/Enerji/Radar/Havaalani)", "OSM Overpass Tactical POI Scan (Military/Power/Radar/Airfield)").into(), hint: "POI".into(), command: PaletteCommand::OverpassScanPoi },
        PaletteEntry { category: t("SIBER", "CYBER"), label: t("GLEIF LEI Kurumsal Sahiplik & Gemi Sahibi Sorgusu", "GLEIF LEI Corporate Ownership & Ship-Owner Lookup").into(), hint: "LEI".into(), command: PaletteCommand::GleifLookup },
        PaletteEntry { category: t("ANALIZ", "INTEL"), label: t("SunCalc Gunes/Golge Kronolokasyon Hesaplayici", "SunCalc Solar/Shadow Chronolocation Calculator").into(), hint: "F11".into(), command: PaletteCommand::OpenSunCalc },
        PaletteEntry { category: t("HARITA", "MAP"), label: t("AOI Icindekileri GeoJSON Disa Aktar (Save-an-Area)", "Export AOI Targets to GeoJSON (Save-an-Area)").into(), hint: "AOI".into(), command: PaletteCommand::ExportAoiGeoJson },
        PaletteEntry { category: t("HARITA", "MAP"), label: format!("{}: {}", t("Acik Trafik CCTV Katmanini Ac/Kapat", "Toggle Public Traffic CCTV Layer"), if state.show_cctv_layer { "ON" } else { "OFF" }), hint: "CCTV".into(), command: PaletteCommand::ToggleCctvLayer },
        PaletteEntry { category: t("ANALIZ", "INTEL"), label: t("Aktif Iddiayi Fiziksel Telemetriyle Dogrula (Verify Claim)", "Verify Active Claim Against Live Telemetry").into(), hint: "V".into(), command: PaletteCommand::VerifyActiveClaim },
        PaletteEntry { category: "AI", label: t("OI Cok-Aktorlu Senaryo Tahmini (Polymarket Kalibreli)", "OI Multi-Actor Scenario Forecast (Polymarket Calibrated)").into(), hint: "O".into(), command: PaletteCommand::RunOiForecast },
        PaletteEntry { category: "AI", label: t("AI SITREP — Mod 1: Kuresel Flashpoint Analizi", "AI SITREP — Mode 1: Global Flashpoint Analysis").into(), hint: "Shift+A".into(), command: PaletteCommand::TriggerAi(0) },
        PaletteEntry { category: "AI", label: t("AI SITREP — Mod 5: Kirmizi Hucre / OPFOR", "AI SITREP — Mode 5: Red Cell / OPFOR Assessment").into(), hint: "Mod 5".into(), command: PaletteCommand::TriggerAi(4) },
        PaletteEntry { category: "AI", label: t("AI SITREP — Mod 6: Delta / Degisim Analizi", "AI SITREP — Mode 6: Delta / Change Analysis").into(), hint: "Mod 6".into(), command: PaletteCommand::TriggerAi(5) },
        PaletteEntry {
            category: t("SISTEM", "SYSTEM"),
            label: if state.feed_health.is_empty() {
                t("Sensor & API Saglik Matrisi", "Sensor & API Health Matrix").into()
            } else {
                format!("{} ({})", t("Sensor & API Saglik Matrisi", "Sensor & API Health Matrix"), state.feed_health.len())
            },
            hint: "API".into(),
            command: PaletteCommand::OpenFeedHealth,
        },
        PaletteEntry { category: t("HARITA", "MAP"), label: t("Koordinata Git (Lat, Lon Girisi)", "Go-To Coordinates / Place (Lat, Lon)").into(), hint: "F2".into(), command: PaletteCommand::OpenGeoGoTo },
        PaletteEntry { category: t("HARITA", "MAP"), label: t("Canli Web Harita Ac (127.0.0.1:8090)", "Open Live Web Map (127.0.0.1:8090)").into(), hint: "Shift+W".into(), command: PaletteCommand::OpenWebMap },
        PaletteEntry { category: t("HARITA", "MAP"), label: t("Harita Simge Paketi (Klasik/Nerd/Taktik/Ozel)", "Cycle Map Icon Pack (Classic/Nerd/Tactical/Custom)").into(), hint: "P".into(), command: PaletteCommand::ToggleShapes },
        PaletteEntry { category: t("HARITA", "MAP"), label: t("Harita Render Stilini Degistir", "Cycle Map Render Style").into(), hint: "V".into(), command: PaletteCommand::CycleMapStyle },
        PaletteEntry { category: "DVR", label: t("DVR Replay Oynat / Duraklat", "DVR Replay Play / Pause").into(), hint: "DVR".into(), command: PaletteCommand::ToggleDvrPlay },
        PaletteEntry { category: "DVR", label: t("DVR JSONL Arsiv Dosyasi Degistir", "Cycle DVR JSONL Archive File").into(), hint: "Archive".into(), command: PaletteCommand::CycleDvrArchive },
        PaletteEntry { category: "DVR", label: t("Secili Hedef Gunluk DVR Rota Izini Ac/Kapat", "Toggle Selected Target Daily DVR Trail").into(), hint: "Trail".into(), command: PaletteCommand::ToggleTrackHistory },
        PaletteEntry { category: t("RAPOR", "REPORT"), label: t("Markdown Istihbarat Raporu Disa Aktar", "Export Markdown Intelligence Report").into(), hint: "Ctrl+E".into(), command: PaletteCommand::ExportMarkdown },
        PaletteEntry { category: t("RAPOR", "REPORT"), label: t("HTML Komuta Brifing Paketi Olustur", "Export HTML Command Briefing Deck").into(), hint: "HTML".into(), command: PaletteCommand::ExportHtml },
        PaletteEntry { category: t("BOLGE", "REGION"), label: t("Odak: Turkiye (TR)", "Focus: Turkey (TR)").into(), hint: "39N,35E".into(), command: PaletteCommand::RegionPreset(0) },
        PaletteEntry { category: t("BOLGE", "REGION"), label: t("Odak: Istanbul & Bogazlar (IST)", "Focus: Istanbul & Straits (IST)").into(), hint: "41N,29E".into(), command: PaletteCommand::RegionPreset(1) },
        PaletteEntry { category: t("BOLGE", "REGION"), label: t("Odak: Dogu Akdeniz (D.Akd)", "Focus: Eastern Mediterranean").into(), hint: "35N,33E".into(), command: PaletteCommand::RegionPreset(2) },
        PaletteEntry { category: t("BOLGE", "REGION"), label: t("Odak: Karadeniz (Karad)", "Focus: Black Sea").into(), hint: "43N,34E".into(), command: PaletteCommand::RegionPreset(3) },
        PaletteEntry { category: t("BOLGE", "REGION"), label: t("Odak: CENTCOM / Orta Dogu", "Focus: CENTCOM / Middle East").into(), hint: "26N,46E".into(), command: PaletteCommand::RegionPreset(5) },
        PaletteEntry { category: t("BOLGE", "REGION"), label: t("Odak: Kuresel Gorunum (Tum Dunya)", "Focus: Global Overview (World)").into(), hint: "Global".into(), command: PaletteCommand::RegionPreset(4) },
        PaletteEntry { category: t("KATMAN", "LAYER"), label: t("Katman: Hava (ADS-B)", "Layer: Air Tracks (ADS-B)").into(), hint: "Air".into(), command: PaletteCommand::ToggleLayer(0) },
        PaletteEntry { category: t("KATMAN", "LAYER"), label: t("Katman: Deniz (AIS)", "Layer: Sea Tracks (AIS)").into(), hint: "Sea".into(), command: PaletteCommand::ToggleLayer(1) },
        PaletteEntry { category: t("KATMAN", "LAYER"), label: t("Katman: Uydu (SGP4)", "Layer: Satellites (SGP4)").into(), hint: "Sat".into(), command: PaletteCommand::ToggleLayer(2) },
        PaletteEntry { category: t("KATMAN", "LAYER"), label: t("Katman: Denizalti Kablolar", "Layer: Subsea Cables").into(), hint: "Cbl".into(), command: PaletteCommand::ToggleLayer(8) },
        PaletteEntry { category: t("KATMAN", "LAYER"), label: t("Katman: K-4 Fuzyon", "Layer: K-4 Fusion Clusters").into(), hint: "Fuz".into(), command: PaletteCommand::ToggleLayer(10) },
        PaletteEntry { category: t("KATMAN", "LAYER"), label: t("Katman: NOTAM / SIGMET", "Layer: NOTAM / SIGMET").into(), hint: "Ntm".into(), command: PaletteCommand::ToggleLayer(11) },
        PaletteEntry { category: t("KATMAN", "LAYER"), label: t("Katman: Gece/Gunduz Terminatori", "Layer: Day/Night Terminator").into(), hint: "N".into(), command: PaletteCommand::ToggleLayer(12) },
        PaletteEntry { category: t("KATMAN", "LAYER"), label: t("Katman: Askeri Usler, Cephe & Roket", "Layer: Military Bases, Frontlines & Rockets").into(), hint: "Base".into(), command: PaletteCommand::ToggleLayer(13) },
        PaletteEntry { category: t("KATMAN", "LAYER"), label: t("Katman: GNSS Butunluk Izgarasi (NIC/NACp)", "Layer: GNSS Integrity Grid (NIC/NACp)").into(), hint: "GNSS".into(), command: PaletteCommand::ToggleLayer(16) },
        PaletteEntry { category: t("KATMAN", "LAYER"), label: t("Katman: Kritik Altyapi & OSM POI", "Layer: Critical Infra & OSM POIs").into(), hint: "POI".into(), command: PaletteCommand::ToggleLayer(18) },
        PaletteEntry { category: t("KATMAN", "LAYER"), label: t("Katman: Taktik Cizim & Geofence", "Layer: Tactical Whiteboard & Geofences").into(), hint: "Draw".into(), command: PaletteCommand::ToggleLayer(19) },
        PaletteEntry { category: t("OPTIK", "OPTICS"), label: format!("{} ({})", t("Sensor Optigi Degistir", "Cycle Sensor Optics"), state.sensor_optics.label()), hint: "T / Alt+1-6".into(), command: PaletteCommand::CycleSensorOptics },
        PaletteEntry { category: t("ANALIZ", "INTEL"), label: t("Analist Sorgu Cubugu (alt>, mil, near:, sat:, geo:)", "Analyst Query Bar (alt>, mil, near:, sat:, geo:)").into(), hint: ":".into(), command: PaletteCommand::OpenAnalystBar },
        PaletteEntry { category: t("ANALIZ", "INTEL"), label: t("Yakin Temaslar Radar Halkasi (25-1000 km)", "Nearby Contacts Radar Ring (25-1000 km)").into(), hint: "Y".into(), command: PaletteCommand::CycleNearbyRadius },
        PaletteEntry { category: t("KOKPIT", "COCKPIT"), label: t("Terminal Kokpit & 50 NM TCAS Gorunumu", "Terminal Cockpit & 50 NM TCAS View").into(), hint: "K".into(), command: PaletteCommand::ToggleCockpit },
        PaletteEntry { category: t("GRAF", "GRAPH"), label: t("Gotham Link Analizi & Ontoloji Grafigi", "Gotham Link Analysis & Ontology Graph").into(), hint: "L".into(), command: PaletteCommand::OpenGraphView },
        PaletteEntry { category: t("GRAF", "GRAPH"), label: t("Ontoloji Grafigini STIX 2.1 + GraphML Disa Aktar", "Export Ontology Graph to STIX 2.1 + GraphML").into(), hint: "STIX".into(), command: PaletteCommand::ExportOntologyStix },
        PaletteEntry { category: t("ARAYUZ", "UI"), label: format!("{} ({})", t("Komuta Masasi Yerlesimi Degistir", "Cycle Command Deck Layout"), state.dashboard_layout.label()), hint: "Alt+L".into(), command: PaletteCommand::CycleDashboardLayout },
        PaletteEntry { category: t("VAKA", "CASE"), label: format!("{} ({}: {})", t("Secili Hedefi Vakaya Ekle", "Add Selected Target to Case"), state.active_case.id, state.active_case.items.len()), hint: "Ctrl+B".into(), command: PaletteCommand::AddSelectedToCase },
        PaletteEntry { category: t("VAKA", "CASE"), label: t("Aktif Vaka Dosyasini STIX 2.1 + Markdown Disa Aktar", "Export Active Case Bundle (STIX 2.1 + Markdown)").into(), hint: "Case".into(), command: PaletteCommand::ExportCaseBundle },
        PaletteEntry { category: t("CIZIM", "DRAW"), label: t("Taktik Cizim Tahtasi (Pin / Rota / Geofence)", "Tactical Whiteboard (Pin / Route / Geofence)").into(), hint: "X".into(), command: PaletteCommand::ToggleDrawMode },
        PaletteEntry { category: t("CIZIM", "DRAW"), label: t("Taktik Sahneyi GeoJSON & KML Disa Aktar", "Export Tactical Scene to GeoJSON & KML").into(), hint: "G".into(), command: PaletteCommand::ExportWhiteboardGeoJson },
        PaletteEntry { category: t("SES", "AUDIO"), label: t("Uygulama Seslerini Ac/Kapat", "Mute / Unmute Application Audio").into(), hint: "M".into(), command: PaletteCommand::ToggleAudio },
        PaletteEntry { category: "SIGINT", label: t("Canli KiwiSDR Radyo Akisini Ac/Kapat", "Toggle Live KiwiSDR HF Audio Stream").into(), hint: "R/S".into(), command: PaletteCommand::ToggleSdr },
        PaletteEntry { category: "SIGINT", label: t("Dunya Radyosu Analog Tuneri Ac (FM/Haber)", "Open World Radio Analog Tuner (FM/News)").into(), hint: "F5->2".into(), command: PaletteCommand::OpenWorldRadio },
    ];

    let mut filtered: Vec<PaletteEntry> = if q.is_empty() {
        all
    } else {
        all.retain(|e| {
            e.label.to_lowercase().contains(&q)
                || e.category.to_lowercase().contains(&q)
                || e.hint.to_lowercase().contains(&q)
        });
        if q.chars().count() >= 2 {
            let mut matched_targets = 0usize;
            for t in state.air_targets.iter().chain(state.sea_targets.iter()) {
                if matched_targets >= 8 {
                    break;
                }
                if t.callsign.to_lowercase().contains(&q) || t.id.to_lowercase().contains(&q) {
                    let dom = if t.domain == argus_core::types::Domain::Air { "HAVA" } else { "DENIZ" };
                    all.push(PaletteEntry {
                        category: "HEDEF",
                        label: format!("{} [{}] ({})", t.callsign, t.id, dom),
                        hint: format!("{:.2}N,{:.2}E", t.geo.lat, t.geo.lon),
                        command: PaletteCommand::FocusTarget(t.id.clone()),
                    });
                    matched_targets += 1;
                }
            }
        }
        all
    };

    filtered.truncate(40);
    filtered
}
