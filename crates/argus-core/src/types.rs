use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GeoPoint {
    pub lat: f64,
    pub lon: f64,
    pub alt_m: Option<f64>,
}

impl GeoPoint {
    pub fn new(lat: f64, lon: f64, alt_m: Option<f64>) -> Self {
        Self { lat, lon, alt_m }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Domain {
    Air,
    Sea,
    Space,
    News,
    Cyber,
    Geo,
    Conflict,
}

impl Domain {
    pub fn as_str(&self) -> &'static str {
        use crate::i18n::t;
        match self {
            Domain::Air => t("HAVA", "AIR"),
            Domain::Sea => t("DENİZ", "SEA"),
            Domain::Space => t("UYDU", "SPACE"),
            Domain::News => t("HABER", "NEWS"),
            Domain::Cyber => t("SİBER", "CYBER"),
            Domain::Geo => t("AFET", "GEO"),
            Domain::Conflict => t("ÇATIŞMA", "CONFLICT"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ThreatSeverity {
    Low,
    Advisory,
    Warning,
    Critical,
    Emergency,
}

impl ThreatSeverity {
    pub fn as_str(&self) -> &'static str {
        use crate::i18n::t;
        match self {
            ThreatSeverity::Low => t("BİLGİ", "INFO"),
            ThreatSeverity::Advisory => t("İKAZ", "ADVISORY"),
            ThreatSeverity::Warning => t("DİKKAT", "WARNING"),
            ThreatSeverity::Critical => t("KRİTİK", "CRITICAL"),
            ThreatSeverity::Emergency => t("ACİL", "EMERGENCY"),
        }
    }
}

/// Canlı Takip Edilen Hava veya Deniz Hedefi (ADS-B / AIS)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TargetTrack {
    pub id: String,
    pub callsign: String,
    pub domain: Domain,
    pub geo: GeoPoint,
    #[serde(default)]
    pub alt_geom: Option<f64>,
    pub speed_kts: Option<f64>,
    pub heading_deg: Option<f64>,
    pub vertical_rate_fpm: Option<f64>,
    pub squawk: Option<String>,
    pub is_military: bool,
    pub operator_country: Option<String>,
    pub operator_branch: Option<String>,
    pub airframe_or_vessel_class: Option<String>,
    pub origin: Option<String>,
    pub destination: Option<String>,
    pub vessel_type: Option<String>,
    pub info: String,
    pub last_seen: DateTime<Utc>,
}

impl TargetTrack {
    /// Smooth Dead Reckoning: 15-30s aralikli ADS-B/AIS paketleri arasinda
    /// hiz ve bas acisina gore anlik (0..75sn arasi) akici konum ongorusu yapar.
    pub fn extrapolated_pos(&self, now: DateTime<Utc>) -> (f64, f64) {
        let base = (self.geo.lat, self.geo.lon);
        if !base.0.is_finite() || !base.1.is_finite() {
            return base;
        }
        let dt_secs = now.signed_duration_since(self.last_seen).num_milliseconds() as f64 / 1000.0;
        if !(0.5..=75.0).contains(&dt_secs) {
            return base;
        }
        let (Some(spd), Some(hdg)) = (self.speed_kts, self.heading_deg) else {
            return base;
        };
        if !spd.is_finite() || !hdg.is_finite() || spd < 5.0 || spd > 2200.0 {
            return base;
        }
        let dist_km = spd * 1.852 * (dt_secs / 3600.0);
        if dist_km <= 0.005 || dist_km > 60.0 {
            return base;
        }
        crate::geo::dest_point(base.0, base.1, hdg, dist_km)
    }
}

/// Canlı Uydu Yörünge Pozisyonu ve İstasyon Geçiş Verisi (CelesTrak SGP4)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SatellitePass {
    pub norad_id: u32,
    pub name: String,
    pub lat: f64,
    pub lon: f64,
    pub alt_km: f64,
    pub velocity_kms: f64,
    pub az_deg: f64,
    pub el_deg: f64,
    pub next_pass_secs: u64,
    pub pass_duration_secs: u64,
    #[serde(default)]
    pub ground_track: Vec<(f64, f64)>,
}

/// Shodan & Shodan InternetDB Host İnceleme Raporu
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ShodanHostInfo {
    pub ip: String,
    pub hostnames: Vec<String>,
    pub ports: Vec<u16>,
    pub cpes: Vec<String>,
    pub vulns: Vec<String>,
    pub tags: Vec<String>,
    pub isp: Option<String>,
    pub country: Option<String>,
    pub city: Option<String>,
    #[serde(default)]
    pub subdomains: Vec<String>,
}

/// NASA FIRMS Canlı Termal Sıcak Nokta & Patlama Verisi
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FirmsFire {
    pub lat: f64,
    pub lon: f64,
    pub brightness: f64,
    pub confidence: String,
    pub acq_date: String,
    pub acq_time: String,
    pub satellite: String,
}

/// ACLED Canlı Silahlı Çatışma, Füze veya İHA Olayı
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AcledEvent {
    pub event_id: String,
    pub event_date: String,
    pub event_type: String,
    pub sub_event_type: String,
    pub actor1: String,
    pub actor2: Option<String>,
    pub location: String,
    pub country: String,
    pub lat: f64,
    pub lon: f64,
    pub fatalities: u32,
    pub notes: String,
}

/// USGS & Kandilli Canlı Deprem Bilgisi
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Earthquake {
    pub id: String,
    pub place: String,
    pub mag: f64,
    pub depth_km: f64,
    pub time: DateTime<Utc>,
    pub lat: f64,
    pub lon: f64,
    pub url: String,
}

/// CISA KEV ve IODA Siber Olayları
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CyberIncident {
    pub id: String,
    pub event_type: String, // "BGP Drop", "Exploit In-Wild", "CVE"
    pub title: String,
    pub target: String,
    pub severity: ThreatSeverity,
    pub cve: Option<String>,
    pub asn: Option<String>,
    pub timestamp: DateTime<Utc>,
}

/// RSS ve Kriz Haber Başlığı
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OsintNews {
    pub id: String,
    pub source: String,
    pub title: String,
    pub link: String,
    pub published: DateTime<Utc>,
    pub category: String,
    pub severity: ThreatSeverity,
}

/// Safecast Canlı Çevresel Radyasyon / Geiger Sayacı Ölçümü
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RadiationMeasurement {
    pub id: u64,
    pub value: f64,
    pub unit: String,
    pub lat: f64,
    pub lon: f64,
    pub captured_at: Option<DateTime<Utc>>,
    pub location_name: Option<String>,
    pub device_id: Option<u64>,
}

/// NOAA Uzay Havası (Güneş Fırtınası)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SolarWeather {
    pub kp_index: f64,
    pub flare_class: String,
    pub storm_level: String,
    pub updated: DateTime<Utc>,
}

/// Harita Görüntüleme Motoru Modu
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MapRenderStyle {
    #[serde(alias = "HdOfflineVector")]
    HalfBlockTerrain,
    #[serde(alias = "HdDarkTile")]
    HalfBlockDarkTile,
    #[serde(alias = "HdSatellite", alias = "HdNasaGibs")]
    HalfBlockSatellite,
    BrailleVector,
}

impl MapRenderStyle {
    pub fn next(self) -> Self {
        match self {
            MapRenderStyle::HalfBlockTerrain => MapRenderStyle::HalfBlockDarkTile,
            MapRenderStyle::HalfBlockDarkTile => MapRenderStyle::HalfBlockSatellite,
            MapRenderStyle::HalfBlockSatellite => MapRenderStyle::BrailleVector,
            MapRenderStyle::BrailleVector => MapRenderStyle::HalfBlockTerrain,
        }
    }

    pub fn label(self) -> &'static str {
        use crate::i18n::t;
        match self {
            MapRenderStyle::HalfBlockTerrain => t("TOPO RASTER", "TOPO RASTER"),
            MapRenderStyle::HalfBlockDarkTile => t("GECE RASTER", "NIGHT RASTER"),
            MapRenderStyle::HalfBlockSatellite => t("ARAZI RASTER", "SATELLITE RASTER"),
            MapRenderStyle::BrailleVector => t("VEKTOR RADAR", "VECTOR RADAR"),
        }
    }
}

/// TUI Harita Simge Paketi Seçimi (`P` tuşu ve üst çubuk düğmesiyle değiştirilir)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum MapIconPack {
    #[default]
    Classic,
    NerdFont,
    ArgusTactical,
    Custom,
}

impl MapIconPack {
    pub fn next(self) -> Self {
        match self {
            MapIconPack::Classic => MapIconPack::NerdFont,
            MapIconPack::NerdFont => MapIconPack::ArgusTactical,
            MapIconPack::ArgusTactical => MapIconPack::Custom,
            MapIconPack::Custom => MapIconPack::Classic,
        }
    }

    pub fn short_tag(self) -> &'static str {
        use crate::i18n::t;
        match self {
            MapIconPack::Classic => t("KLASIK", "CLASSIC"),
            MapIconPack::NerdFont => "NERD",
            MapIconPack::ArgusTactical => t("TAKTIK", "TACTICAL"),
            MapIconPack::Custom => t("OZEL", "CUSTOM"),
        }
    }

    pub fn label(self) -> &'static str {
        use crate::i18n::t;
        match self {
            MapIconPack::Classic => t("KLASIK ASCII (+ ^ * @ #)", "CLASSIC ASCII (+ ^ * @ #)"),
            MapIconPack::NerdFont => t("NERD FONT (Hazir Taktik Ikonlar)", "NERD FONT (Built-in Tactical Icons)"),
            MapIconPack::ArgusTactical => t("ARGUS TAKTIK (8-Yonlu Vektor Font)", "ARGUS TACTICAL (8-Dir Vector Font)"),
            MapIconPack::Custom => t("OZEL PAKET (~/.config/argus-osint/icons.toml)", "CUSTOM PACK (~/.config/argus-osint/icons.toml)"),
        }
    }
}

/// Canlı KiwiSDR Kısa Dalga Alıcı Sunucu Bilgisi (rx.linkfanel.net / kiwisdr.com)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SdrNodeInfo {
    pub name: String,
    pub url: String,
    pub host_port: String,
    pub location: String,
    pub users: u32,
    pub users_max: u32,
    pub snr: i32,
    #[serde(default)]
    pub lat: Option<f64>,
    #[serde(default)]
    pub lon: Option<f64>,
    #[serde(default)]
    pub grid: String,
}

/// Otonom HF Bant Tarayıcı & VOX Tarafından Yakalanan Yayın Kaydı
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SdrScanHit {
    pub timestamp: DateTime<Utc>,
    pub frequency_khz: f64,
    pub mode: String,
    pub snr_db: f32,
    pub rssi_dbm: f32,
    pub host_port: String,
    pub recorded_file: Option<String>,
}

/// Otomatik Tehdit ve İzleme Listesi (Watchlist) Alarm Kaydı
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlertItem {
    pub timestamp: DateTime<Utc>,
    pub domain: String,
    pub severity: ThreatSeverity,
    pub message: String,
    pub target_id: Option<String>,
}

/// Sentinel Çalışma Alanı / Ekran Seçimi
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActiveView {
    Dashboard,
    Geoint,
    AirTracks,
    SeaTracks,
    Sigint,
    Osint,
    Cyberint,
    Satint,
    Masint,
    Notepad,
    Calculator,
    Cockpit,
    Graph,
    Workbench,
    SystemOps,
}

impl ActiveView {
    pub fn title(&self) -> &'static str {
        use crate::i18n::t;
        match self {
            ActiveView::Dashboard => t("DASHBOARD (GOTHAM KOMUTA MASASI)", "DASHBOARD (GOTHAM COMMAND DECK)"),
            ActiveView::Geoint => t("GEOINT: COGRAFI ISTIHBARAT & VEKTOR HARITA", "GEOINT: GEOSPATIAL INTELLIGENCE & VECTOR MAP"),
            ActiveView::AirTracks => t("HAVA TRAFIGI & ASKERI HEDEFLER (ADS-B RADAR)", "AIR TRACKS & MILITARY TARGETS (ADS-B RADAR)"),
            ActiveView::SeaTracks => t("DENIZ FILOSU & SAVAS GEMILERI (AIS TAKIP)", "MARITIME FLEET & NAVAL VESSELS (AIS TRACKER)"),
            ActiveView::Sigint => t("SIGINT: SINYAL ISTIHBARATI, DUNYA RADYOSU & DF/TDOA", "SIGINT: HF KIWISDR, WORLD RADIO & DF/TDOA"),
            ActiveView::Osint => t("OSINT: ACIK KAYNAK, KRIZ & CII ENDEKSI", "OSINT: OPEN-SOURCE NEWS, CONFLICTS & CII INDEX"),
            ActiveView::Cyberint => t("CYBERINT: SIBER TEHDIT, SHODAN, PIVOT & GLEIF", "CYBERINT: CYBER THREATS, SHODAN, PIVOT & GLEIF"),
            ActiveView::Satint => t("SATINT: UYDU YORUNGE, SGP4 & SATNOGS VERICI DB", "SATINT: SATELLITE ORBITS, SGP4 & SATNOGS TX DB"),
            ActiveView::Masint => t("MASINT: JEOFIZIK, DEPREM & TERMAL ANALIZ", "MASINT: SEISMIC, THERMAL, CBRN & ALERTS"),
            ActiveView::Notepad => t("NOT DEFTERI (NOTEPAD) - [notes.txt]", "TACTICAL NOTEPAD & REPORTS - [notes.txt]"),
            ActiveView::Calculator => t("HESAP MAKINESI, BIRIM & SUNCALC KRONOLOKASYON", "CALCULATOR, CONVERTER & SUNCALC CHRONOLOCATION"),
            ActiveView::Cockpit => t("KOKPIT: PFD YAPAY UFUK & 50 NM TCAS TAKTIK KILIT", "COCKPIT: PFD ARTIFICIAL HORIZON & 50 NM TCAS"),
            ActiveView::Graph => t("ONTOLOJI & LINK ANALIZI (PALANTIR GOTHAM GRAF)", "ONTOLOGY & LINK ANALYSIS (GOTHAM GRAPH)"),
            ActiveView::Workbench => t("ANALIZ & VAKA MASASI (ADMIRALTY A1-F6 / ACH / ICD 203)", "ANALYSIS & CASE WORKBENCH (ADMIRALTY / ACH / ICD 203)"),
            ActiveView::SystemOps => t("SISTEM & SENSOR YONETIM MERKEZI (SUPERVISOR & VAULT)", "SYSTEM & SENSOR OPS CENTER (SUPERVISOR & VAULT)"),
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            ActiveView::Dashboard => "P000",
            ActiveView::Geoint => "P100",
            ActiveView::AirTracks => "P310",
            ActiveView::SeaTracks => "P320",
            ActiveView::Osint => "P200",
            ActiveView::Sigint => "P300",
            ActiveView::Satint => "P400",
            ActiveView::Cyberint => "P500",
            ActiveView::Masint => "P600",
            ActiveView::Notepad => "APP1",
            ActiveView::Calculator => "APP2",
            ActiveView::Cockpit => "P700",
            ActiveView::Graph => "P750",
            ActiveView::Workbench => "P760",
            ActiveView::SystemOps => "P950",
        }
    }
}

/// Köklü UI Yenilemesi: Komuta Masası Yerleşim Modu (`Alt+L`)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum DashboardLayout {
    #[default]
    OpsDeck,     // Yeni Varsayılan: %66 Hero Harita + Birleşik Sekmeli Alt Dock + %34 Gotham Dosya Sütunu
    FocusMap,    // Tiyatro Modu: %78 Tam Boy Harita + %22 İnce Denetçi Sütunu
    ClassicGrid, // Klasik 7 Panelli Mozaik
}

impl DashboardLayout {
    pub fn next(self) -> Self {
        match self {
            DashboardLayout::OpsDeck => DashboardLayout::FocusMap,
            DashboardLayout::FocusMap => DashboardLayout::ClassicGrid,
            DashboardLayout::ClassicGrid => DashboardLayout::OpsDeck,
        }
    }

    pub fn label(self) -> &'static str {
        use crate::i18n::t;
        match self {
            DashboardLayout::OpsDeck => "OPS-DECK",
            DashboardLayout::FocusMap => t("ODAK-HARITA", "FOCUS-MAP"),
            DashboardLayout::ClassicGrid => t("KLASIK-7", "CLASSIC-7"),
        }
    }
}

/// OpenSanctions / OFAC SDN Yaptırım Eşleşme Kaydı
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SanctionMatch {
    pub target_id: String,
    pub target_callsign: String,
    pub sanction_id: String,
    pub entity_name: String,
    pub program: String, // "OFAC-SDN", "EU", "UN", "UK-OFSI", "OPENSANCTIONS"
    pub match_reason: String,
}

/// BBOT / web-check Tarzı 0-Key Özyinelemeli Siber Pivot Sonucu
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CyberPivotResult {
    pub indicator: String,
    pub resolved_ips: Vec<String>,
    pub asn: Option<String>,
    pub holder: Option<String>,
    pub rdap_org: Option<String>,
    pub dns_records: Vec<String>,
    pub threat_iocs: Vec<String>,
    pub nodes_added: usize,
    pub links_added: usize,
    pub completed_at: DateTime<Utc>,
}

/// Canlı EAM (Emergency Action Message) Formatı
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EamMessage {
    pub timestamp: DateTime<Utc>,
    pub frequency_khz: f64,
    pub mode: String, // "USB", "AM"
    pub preamble: String, // "M4Z", "A1B"
    pub length_chars: usize,
    pub content: String,
    pub auth_station: String, // "ANDREWS", "OFFUTT", "PUERTO RICO", "MAINS"
    pub raw_signal_snr_db: f32,
    pub is_flash_override: bool, // SkyKing / Flash broadcast
}

/// Telsiz / SDR İstasyon Tanımı
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RadioPreset {
    pub name: String,
    pub frequency_khz: f64,
    pub mode: String,
    pub description: String,
}

/// Win98 Not Defteri & Rapor Arşivi Durumu
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotepadState {
    pub content: String,
    pub scroll: u16,
    pub active_file: String,
    pub files: Vec<String>,
    pub selected_file_idx: usize,
    pub focus_sidebar: bool,
    pub status_message: String,
}

impl Default for NotepadState {
    fn default() -> Self {
        Self {
            content: String::new(),
            scroll: 0,
            active_file: "notes.txt".to_string(),
            files: vec!["notes.txt".to_string()],
            selected_file_idx: 0,
            focus_sidebar: false,
            status_message: "Hazır".to_string(),
        }
    }
}

/// Win98 Hesap Makinesi ve Birim Çevirici Durumu
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalcState {
    pub display: String,
    pub current_value: f64,
    pub pending_op: Option<char>,
    pub clear_on_next: bool,
    pub history: Vec<String>,
    // Birim çevirici girdisi ve çıktısı
    pub conv_mode: usize, // 0: Knots->km/h, 1: NM->km, 2: Ft->m, 3: MHz->m (Dalga boyu)
    pub conv_input: String,
    pub conv_result: String,
}

impl Default for CalcState {
    fn default() -> Self {
        Self {
            display: "0".to_string(),
            current_value: 0.0,
            pending_op: None,
            clear_on_next: false,
            history: Vec::new(),
            conv_mode: 0,
            conv_input: "100".to_string(),
            conv_result: "185.20 km/h".to_string(),
        }
    }
}

/// İnternetten çekilen canlı uçak fotoğrafı ve tescil özeti
#[derive(Debug, Clone)]
pub struct AircraftPhotoEntry {
    pub icao: String,
    pub registration: Option<String>,
    pub aircraft_type: Option<String>,
    pub registered_owner: Option<String>,
    pub photographer: Option<String>,
    pub source: String,
    pub image_bytes: Option<std::sync::Arc<Vec<u8>>>,
    pub note: String,
}

#[derive(Debug, Clone, Default)]
pub enum AircraftMediaStatus {
    #[default]
    Idle,
    Loading {
        icao: String,
    },
    Ready(AircraftPhotoEntry),
    NotFound {
        icao: String,
        registration: Option<String>,
        reason: String,
    },
}

/// Küresel OSINT DEFCON & Muharip Komutanlık Hazırlık Durumu (defconlevel.com + PizzINT)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DefconStatus {
    pub overall_level: u8,
    pub source: String,
    pub commands: Vec<(String, u8)>,
    pub doughcon_index: Option<i64>,
    pub updated_at: DateTime<Utc>,
}

/// K-1: Küresel Denizaltı Fiber Kablo Hattı (TeleGeography Submarine Cable Map)
#[derive(Debug, Clone)]
pub struct SubseaCable {
    pub id: String,
    pub name: String,
    pub color_hex: String,
    pub lines: Vec<Vec<(f64, f64)>>, // (lon, lat) segmentleri
}

/// A-3: OpenWeatherMap Anlık Hava & Rüzgar Gözlemi
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeatherPoint {
    pub name: String,
    pub lat: f64,
    pub lon: f64,
    pub temp_c: f64,
    pub wind_kts: f64,
    pub wind_deg: f64,
    pub clouds_pct: u8,
    pub visibility_km: f64,
    pub condition: String,
}

/// A-2: Resmi Uçuş Programı & Rota Özeti (FlightAware AeroAPI / hexdb.io)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlightScheduleInfo {
    pub ident: String,
    pub origin_code: Option<String>,
    pub origin_name: Option<String>,
    pub dest_code: Option<String>,
    pub dest_name: Option<String>,
    pub origin_lat: Option<f64>,
    pub origin_lon: Option<f64>,
    pub dest_lat: Option<f64>,
    pub dest_lon: Option<f64>,
    pub status: Option<String>,
    pub scheduled_off: Option<String>,
    pub estimated_on: Option<String>,
    pub source: String,
}

/// K-4: Çoklu-Sensör Çapraz Korelasyon Kriz Kümesi
#[derive(Debug, Clone)]
pub struct FusionCluster {
    pub lat: f64,
    pub lon: f64,
    pub score: u32,
    pub domains: Vec<String>,
    pub summary: String,
}

/// N-4: Canlı NOTAM / Çatışma Hava Sahası / Uluslararası SIGMET / GPS Jamming Çokgeni
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AirspaceWarning {
    pub id: String,
    pub fir_or_zone: String,
    pub kind: String,     // "SIGMET", "NOTAM-CONFLICT", "GPS-JAM"
    pub hazard: String,
    pub top_fl: Option<u32>,
    pub polygon: Vec<(f64, f64)>, // (lon, lat)
    pub center_lat: f64,
    pub center_lon: f64,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DarkShipTrack {
    pub id: String,
    pub callsign: String,
    pub last_lat: f64,
    pub last_lon: f64,
    pub dr_lat: f64,
    pub dr_lon: f64,
    pub sog_kts: f64,
    pub cog_deg: f64,
    pub silent_mins: u64,
    pub is_military: bool,
    pub vessel_type: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StraitGateStat {
    pub id: String,
    pub name: String,
    pub center_lat: f64,
    pub center_lon: f64,
    pub gate_a: (f64, f64),
    pub gate_b: (f64, f64),
    pub fwd_label: String,
    pub rev_label: String,
    pub fwd_count: u32,
    pub rev_count: u32,
    pub mil_count: u32,
    pub tanker_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AarPair {
    pub tanker_id: String,
    pub tanker_callsign: String,
    pub receiver_id: String,
    pub receiver_callsign: String,
    pub lat: f64,
    pub lon: f64,
    pub alt_ft: f64,
    pub dist_km: f64,
    pub is_locked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TacticalRuler {
    pub pin_a: (f64, f64, String),
    pub pin_b: Option<(f64, f64, String)>,
    pub threat_ring_km: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EscalationMetric {
    pub country_code: String,
    pub country_name: String,
    pub evi_score: u32,
    pub delta_pct: i32,
    pub event_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReconWindow {
    pub sat_name: String,
    pub norad_id: u32,
    pub sensor_type: String,
    pub target_name: String,
    pub target_lat: f64,
    pub target_lon: f64,
    pub aos_secs: u64,
    pub max_el_deg: f64,
    pub cloud_blocked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlashAlertBanner {
    pub message: String,
    pub severity: ThreatSeverity,
    pub lat: f64,
    pub lon: f64,
    pub target_id: Option<String>,
    pub acked: bool,
    pub triggered_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FeedStatus {
    Ok,
    Degraded,
    Error,
    NoKey,
}

impl FeedStatus {
    pub fn as_str(&self) -> &'static str {
        use crate::i18n::t;
        match self {
            FeedStatus::Ok => "OK",
            FeedStatus::Degraded => t("YAVAS", "SLOW"),
            FeedStatus::Error => t("HATA", "ERROR"),
            FeedStatus::NoKey => t("ANAHTAR YOK", "NO KEY"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeedHealth {
    pub name: String,
    pub status: FeedStatus,
    pub last_ok: Option<DateTime<Utc>>,
    pub last_error: Option<String>,
    pub latency_ms: u64,
    pub record_count: usize,
    pub fail_streak: u32,
    #[serde(default)]
    pub latency_history: std::collections::VecDeque<u64>,
    #[serde(default)]
    pub paused: bool,
    #[serde(default)]
    pub circuit_open_until: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone)]
pub struct PendingNotification {
    pub title: String,
    pub body: String,
    pub severity: ThreatSeverity,
}

#[derive(Debug, Clone, Default)]
pub struct CommandPaletteState {
    pub is_open: bool,
    pub query: String,
    pub selected_idx: usize,
}

// ============================================================================
// YENİ CANLI VERİ SİSTEMLERİ & WAR MONITOR İSTİHBARAT TİPLERİ (S-1..S-10, W-1..W-6)
// ============================================================================

/// S-1: NGA MSI Denizcilik Güvenlik Uyarıları (NAVAREA / ASAM Korsanlık / MODU Petrol Platformu)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MaritimeWarning {
    pub id: String,
    pub kind: String, // "NAVAREA", "ASAM", "MODU"
    pub area: String,
    pub title: String,
    pub summary: String,
    pub center_lat: f64,
    pub center_lon: f64,
    pub polygon: Vec<(f64, f64)>, // (lon, lat)
    pub issued_at: String,
}

/// S-2: SondeHub v2 Canlı Stratosferik & Amatör Balon Telemetrisi (0-35 km)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StratBalloon {
    pub serial: String,
    pub model: String,
    pub lat: f64,
    pub lon: f64,
    pub alt_m: f64,
    pub climb_mps: f64,
    pub speed_mps: f64,
    pub heading_deg: f64,
    pub freq_mhz: Option<f64>,
    pub temp_c: Option<f64>,
    pub is_amateur: bool,
    pub updated_at: DateTime<Utc>,
}

/// S-3: APRS-IS & Open Glider Network (OGN) Kara / SAR / FLARM / İHA Canlı İzleri
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AprsTrack {
    pub callsign: String,
    pub source: String, // "APRS" veya "OGN"
    pub kind: String,   // "ARAC", "SAR", "HAVA", "IHA/FLARM", "METEO"
    pub lat: f64,
    pub lon: f64,
    pub alt_m: Option<f64>,
    pub speed_kts: Option<f64>,
    pub heading_deg: Option<f64>,
    pub comment: String,
    pub last_seen: DateTime<Utc>,
}

/// S-4a: Launch Library 2 Küresel Roket Fırlatma Görevleri
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RocketLaunch {
    pub id: String,
    pub name: String,
    pub provider: String,
    pub pad_name: String,
    pub location: String,
    pub lat: f64,
    pub lon: f64,
    pub net_utc: String,
    pub status: String,
    pub orbit: String,
}

/// S-4b: NASA Deep Space Network (DSN Now) Canlı 70m Çanak Haberleşme Linki
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DsnDishLink {
    pub site: String, // "Goldstone", "Madrid", "Canberra"
    pub dish: String, // "DSS14", "DSS63", "DSS43"
    pub spacecraft: String,
    pub signal_band: String,
    pub down_rate_kbps: f64,
    pub power_dbm: f64,
    pub rtt_secs: f64,
}

/// S-5: RIPE RIS Live Saniye-Altı BGP Yönlendirme Anomali Olayı
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BgpLiveEvent {
    pub timestamp: DateTime<Utc>,
    pub event_kind: String, // "WITHDRAWAL-STORM", "PREFIX-FLAP", "ORIGIN-CHANGE"
    pub prefix: String,
    pub asn: String,
    pub peer_count: u32,
    pub summary: String,
}

/// S-6: Reverse Beacon Network (RBN) / HF Radyo Yayılım Noktası
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HfPropagationSpot {
    pub timestamp: DateTime<Utc>,
    pub spotter: String,
    pub dx_call: String,
    pub freq_khz: f64,
    pub band: String,
    pub snr_db: i32,
    pub wpm: u16,
    pub mode: String,
}

/// S-7: GDACS Küresel Afetler + NASA EONET + NOAA DART Tsunami Şamandıra Uyarısı
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NaturalEvent {
    pub id: String,
    pub source: String,   // "GDACS", "EONET", "DART"
    pub category: String, // "KASIRGA", "YANARDAG", "SEL", "BUZDAGI", "TSUNAMI", "YANGIN"
    pub title: String,
    pub alert_level: String, // "RED", "ORANGE", "GREEN"
    pub lat: f64,
    pub lon: f64,
    pub updated: String,
}

/// S-10: AviationWeather.gov Canlı Havalimanı METAR Raporu
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetarReport {
    pub icao: String,
    pub name: String,
    pub lat: f64,
    pub lon: f64,
    pub flight_cat: String, // "VFR", "MVFR", "IFR", "LIFR"
    pub temp_c: Option<f64>,
    pub wind_dir: Option<u16>,
    pub wind_kts: Option<u16>,
    pub vis_sm: Option<f64>,
    pub raw_ob: String,
}

/// W-1: Canlı Çatışma Cephe Hattı / Kontrol Bölgesi Poligonu (DeepStateMap Mirror)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FrontlineZone {
    pub name: String,
    pub faction: String, // "OCCUPIED", "CONTESTED", "LIBERATED"
    pub polygon: Vec<(f64, f64)>, // (lon, lat)
}

/// W-2: Küresel Stratejik Askeri Üs / Hava Üssü / Deniz Üssü
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MilitaryBase {
    pub code: String,
    pub name: String,
    pub country: String,
    pub kind: String, // "AIRBASE", "NAVAL", "MISSILE/RADAR", "JOINT"
    pub lat: f64,
    pub lon: f64,
    pub operator: String,
}

/// W-3: Polymarket Jeopolitik Risk & Kriz Tahmin Piyasası Olasılığı
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeoMarketOdds {
    pub id: String,
    pub question: String,
    pub yes_prob_pct: f64,
    pub volume_usd: f64,
    pub change_24h_pct: f64,
    pub end_date: String,
}

/// W-4: OONI Küresel İnternet Sansürü / Uygulama Engelleme Ölçümü
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CensorshipEvent {
    pub country_code: String,
    pub target: String, // "Telegram", "WhatsApp", "Signal", "Twitter/X", "Web"
    pub test_name: String,
    pub anomaly_count: u32,
    pub confirmed_blocked: bool,
    pub measured_at: String,
}

/// Faz 3: GNSS Bütünlük Izgara Hücresi (adsb.lol NIC/NACp agregasyonu — 1°x1°)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GnssGridCell {
    pub lat: f64,
    pub lon: f64,
    pub total_aircraft: u32,
    pub degraded_aircraft: u32,
    pub degraded_pct: f32,
    pub severity: u8, // 1=LOW, 2=MED, 3=HIGH
}

/// Faz 3: NOAA NHC / JTWC Aktif Kasırga / Siklon İz ve Tahmin Konisi
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CycloneTrack {
    pub id: String,
    pub name: String,
    pub basin: String,    // "ATL", "EPAC", "WPAC", "IO"
    pub category: String, // "TD", "TS", "CAT1..5"
    pub max_wind_kts: u16,
    pub lat: f64,
    pub lon: f64,
    pub forecast_track: Vec<(f64, f64)>, // (lon, lat)
}

/// Faz 3: WFIGS / NIFC Büyük Yangın Çevre Poligonu
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FirePerimeter {
    pub id: String,
    pub name: String,
    pub acres: f64,
    pub percent_contained: Option<f64>,
    pub center_lat: f64,
    pub center_lon: f64,
    pub polygon: Vec<(f64, f64)>, // (lon, lat)
}

/// Faz 3: Küresel Kritik Altyapı Tesisi (Veri Merkezi / Baraj / Nükleer Santral)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InfraSite {
    pub id: String,
    pub name: String,
    pub kind: String, // "DATACENTER", "DAM", "NUCLEAR", "IXP"
    pub country: String,
    pub lat: f64,
    pub lon: f64,
    pub capacity_note: String,
}

/// Faz 3: Radio Browser API Dünya Radyosu Canlı Yayın İstasyonu
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorldRadioStation {
    pub uuid: String,
    pub name: String,
    pub country_code: String,
    pub tags: String,
    pub stream_url: String,
    pub bitrate: u32,
    pub codec: String,
    pub lat: f64,
    pub lon: f64,
}

/// SENTINEL v2: SatNOGS Canlı Uydu Verici / Transponder Kaydı
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SatnogsTransmitter {
    pub uuid: String,
    pub norad_cat_id: u32,
    pub description: String,
    pub mode: String,
    pub downlink_mhz: Option<f64>,
    pub uplink_mhz: Option<f64>,
    pub baud: Option<f64>,
    pub alive: bool,
}

/// SENTINEL v2: OSM Overpass Taktik Tesis (POI) Kaydı
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TacticalPoi {
    pub id: String,
    pub name: String,
    pub category: String, // "MILITARY", "AIRFIELD", "RADAR", "POWER", "PORT"
    pub lat: f64,
    pub lon: f64,
    pub tags_summary: String,
}

/// SENTINEL v2: Çoklu-Alıcı KiwiSDR Sinyal Konum Kestirme (DF / RSSI Üçgenleme) Sonucu
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DfTriangulationFix {
    pub frequency_khz: f64,
    pub mode: String,
    pub est_lat: f64,
    pub est_lon: f64,
    pub radius_km: f64,
    pub receivers: Vec<(String, f64, f64, f32)>, // (host, lat, lon, avg_snr_db)
    pub timestamp: DateTime<Utc>,
}

/// SENTINEL v2: GLEIF LEI Küresel Şirket & Armatör Tüzel Kimlik Kaydı
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GleifEntity {
    pub lei: String,
    pub legal_name: String,
    pub country: String,
    pub city: String,
    pub status: String,
    pub category: String,
}

/// SENTINEL v2: Vault FTS5 Arama Sonucu (UI görünüm önbelleği)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultHitView {
    pub ts_utc: i64,
    pub kind: String,
    pub source: String,
    pub admiralty: String,
    pub entity_id: Option<String>,
    pub title: String,
    pub snippet: String,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
}

/// SENTINEL v2: Bellingcat SunCalc Gölge Kronolokasyon Form Durumu
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SunCalcForm {
    pub tab_mode: usize, // 0: Hesap Makinesi, 1: SunCalc Kronolokasyon
    pub date_ymd: String,
    pub object_height_m: f64,
    pub shadow_length_m: f64,
    pub shadow_azimuth_deg: Option<f64>,
}

impl Default for SunCalcForm {
    fn default() -> Self {
        Self {
            tab_mode: 0,
            date_ymd: Utc::now().format("%Y-%m-%d").to_string(),
            object_height_m: 10.0,
            shadow_length_m: 7.5,
            shadow_azimuth_deg: None,
        }
    }
}

/// SENTINEL v3: Anahtarsız Public Telegram OSINT Gönderisi (`t.me/s/<channel>`)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelegramOsintPost {
    pub id: String,
    pub channel: String,
    pub url: String,
    pub published_at: String,
    pub headline: String,
    pub text: String,
    pub is_breaking: bool,
    pub views: Option<u64>,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    pub country_code: Option<String>,
    pub location_name: Option<String>,
}

/// SENTINEL v3: Sıfır-Anahtar Makro & Piyasa Jeopolitik Kotasyonu (Yahoo Finance / FRED)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MacroQuote {
    pub symbol: String,
    pub name: String,
    /// "INDEX" | "RATES" | "COMMODITY" | "CRYPTO" | "VOLATILITY" | "FRED"
    pub category: String,
    pub price: f64,
    pub prev_close: f64,
    pub change_pct: f64,
    pub currency: String,
    pub history: Vec<f64>,
}

/// SENTINEL v3: İnsani Kriz & Sağlık Uyarısı (WHO DON / ReliefWeb)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthAlertItem {
    pub source: String,
    pub title: String,
    pub region: String,
    pub published_at: String,
    pub link: String,
    pub severity: ThreatSeverity,
}

/// SENTINEL v3: Kripto Cüzdan İstihbaratı & OFAC SDN Çapraz Kontrol Sonucu
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CryptoWalletReport {
    /// "BTC" | "ETH"
    pub chain: String,
    pub address: String,
    pub balance_native: f64,
    pub tx_count: u64,
    pub total_received: f64,
    pub total_sent: f64,
    pub recent_txs: Vec<String>,
    pub ofac_sanctioned: bool,
    pub ofac_note: Option<String>,
    pub checked_at: DateTime<Utc>,
}

/// SENTINEL v3: Hudson Rock Infostealer & Genişletilmiş RECON Özeti
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HudsonRockSummary {
    pub domain: String,
    pub stealer_count: u64,
    pub employee_count: u64,
    pub user_count: u64,
    pub summary: String,
}

/// SENTINEL v3: Açık Trafik/Şehir CCTV Kamera Kaydı
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CctvCamera {
    pub id: String,
    pub name: String,
    pub region: String,
    pub source: String,
    pub lat: f64,
    pub lon: f64,
    pub snapshot_url: String,
}

/// SENTINEL v3: Yapısal İddia Doğrulama (Claim Verification) Raporu
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClaimVerificationReport {
    pub claim: String,
    pub location_hint: Option<String>,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    pub supporting_evidence: Vec<String>,
    pub conflicting_evidence: Vec<String>,
    pub suggested_admiralty: String,
    pub verdict: String,
    pub checked_at: DateTime<Utc>,
}

// ============================================================================
// SENTINEL v5: STAC EO, Open-Meteo Wind/Marine, RainViewer, WSPR, DRAP/Aurora, Feodo, ChronoMap
// ============================================================================

/// Element84 Earth Search STAC Sentinel-2 L2A Scene Item
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StacSceneItem {
    pub id: String,
    pub collection: String,
    pub datetime: String,
    pub cloud_cover_pct: f64,
    pub sun_azimuth_deg: Option<f64>,
    /// `[min_lon, min_lat, max_lon, max_lat]`
    pub bbox: [f64; 4],
    pub thumbnail_url: Option<String>,
    #[serde(skip)]
    pub thumbnail_bytes: Option<std::sync::Arc<Vec<u8>>>,
}

/// Open-Meteo gridded surface (10m) & jetstream (250 hPa) wind sample
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WindGridSample {
    pub lat: f64,
    pub lon: f64,
    pub speed_10m_kts: f64,
    pub dir_10m_deg: f64,
    pub speed_250hpa_kts: f64,
    pub dir_250hpa_deg: f64,
}

/// Open-Meteo Marine wave & ocean current vector sample
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarineGridSample {
    pub lat: f64,
    pub lon: f64,
    pub wave_height_m: f64,
    pub wave_dir_deg: f64,
    pub current_speed_kts: f64,
    pub current_dir_deg: f64,
}

/// RainViewer global weather radar frame index entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RainViewerFrame {
    pub time_unix: i64,
    pub host: String,
    pub path: String,
}

/// WSPR.live HF propagation spot
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WsprSpot {
    pub timestamp: DateTime<Utc>,
    pub tx_sign: String,
    pub tx_lat: f64,
    pub tx_lon: f64,
    pub rx_sign: String,
    pub rx_lat: f64,
    pub rx_lon: f64,
    pub freq_mhz: f64,
    pub snr_db: i32,
    pub distance_km: f64,
}

/// NOAA SWPC D-RAP HF absorption point
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DrapPoint {
    pub lat: f64,
    pub lon: f64,
    pub absorption_mhz: f64,
}

/// NOAA SWPC Ovation Aurora probability point
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuroraPoint {
    pub lat: f64,
    pub lon: f64,
    pub probability: u8,
}

/// abuse.ch FeodoTracker active botnet C2 node
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeodoC2Node {
    pub ip: String,
    pub port: u16,
    pub malware: String,
    pub status: String,
    pub country: Option<String>,
    pub as_name: Option<String>,
    pub first_seen: String,
    pub last_online: String,
}

/// Interactive Map Chronolocation & SunCalc / DVR Time-Scrubber state
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChronoMapState {
    pub enabled: bool,
    pub cursor_offset_mins: i64,
    pub window_mins: i64,
    pub playing: bool,
    pub playback_speed: f32,
    pub sun_azimuth_deg: f64,
    pub sun_elevation_deg: f64,
    pub shadow_ratio: f64,
    pub selected_utc: Option<DateTime<Utc>>,
}

impl Default for ChronoMapState {
    fn default() -> Self {
        Self {
            enabled: false,
            cursor_offset_mins: 0,
            window_mins: 360,
            playing: false,
            playback_speed: 1.0,
            sun_azimuth_deg: 180.0,
            sun_elevation_deg: 45.0,
            shadow_ratio: 1.0,
            selected_utc: None,
        }
    }
}
