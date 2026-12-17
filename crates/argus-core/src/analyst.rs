//! Analist Sorgu Motoru, Nearby Çoklu-Katman Radar Tarayıcı, Anahtarsız Yer Çözümleyici
//! ve Canlı Taktik HUD Özetleyici (`gods-eye-view` ilhamlı, %100 terminal-yerel).

use crate::geo::{bearing_sector_tr, haversine_km, initial_bearing_deg};
use crate::state::AppState;
use crate::types::{Domain, FeedStatus};
use chrono::Utc;
use serde::{Deserialize, Serialize};

/// Yakın Temaslar (Nearby 25–1000 km) birleşik sonucu
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NearbyContact {
    pub domain_code: usize, // 20=Air, 21=Sea, 3=Sat, 50=Quake, 51=Fire, 52=Conflict, 60=Base, 61=Infra, 62=Radio
    pub item_idx: usize,    // Hedefin ilgili koleksiyondaki indeksi (Air/Sea: sorted_pos)
    pub target_id: Option<String>,
    pub kind_tag: String,   // "HAVA", "DENIZ", "UYDU", "US", "DEPREM", "YANGIN", "CATISMA", "ALTYAPI", "RADYO"
    pub label: String,
    pub detail: String,
    pub lat: f64,
    pub lon: f64,
    pub dist_km: f64,
    pub bearing_deg: f64,
    pub is_priority: bool,
}

/// Analist Sorgu Motoru (`:` veya `Ctrl+K` veya MCP `analyst_query`) çıktısı
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalystAnswer {
    pub query: String,
    pub headline: String,
    pub lines: Vec<String>,
    pub freshness: String,
    pub fly_to: Option<(f64, f64, f64, String)>, // (lat, lon, zoom, label)
    pub matched_target_id: Option<String>,
}

/// Anahtarsız Gömülü Yer / Şehir / Boğaz / Havalimanı Kataloğu
pub struct BundledPlace {
    pub name: &'static str,
    pub aliases: &'static [&'static str],
    pub lat: f64,
    pub lon: f64,
    pub default_zoom: f64,
}

pub const BUNDLED_PLACES: &[BundledPlace] = &[
    // Türkiye & Boğazlar
    BundledPlace { name: "Istanbul", aliases: &["IST", "LTFM", "SAW", "LTFJ", "ISTANBUL"], lat: 41.0082, lon: 28.9784, default_zoom: 5.5 },
    BundledPlace { name: "Istanbul Bogazi", aliases: &["BOSPHORUS", "BOGAZ", "BOGAZICI"], lat: 41.12, lon: 29.07, default_zoom: 12.0 },
    BundledPlace { name: "Canakkale Bogazi", aliases: &["DARDANELLES", "CANAKKALE"], lat: 40.15, lon: 26.40, default_zoom: 10.0 },
    BundledPlace { name: "Ankara", aliases: &["ESB", "LTAC", "ANKARA"], lat: 39.9334, lon: 32.8597, default_zoom: 5.5 },
    BundledPlace { name: "Izmir", aliases: &["ADB", "LTBJ", "IZMIR"], lat: 38.4192, lon: 27.1287, default_zoom: 5.5 },
    BundledPlace { name: "Antalya", aliases: &["AYT", "LTAI", "ANTALYA"], lat: 36.8969, lon: 30.7133, default_zoom: 5.5 },
    BundledPlace { name: "Adana / Incirlik", aliases: &["ADA", "LTAG", "ADANA", "INCIRLIK"], lat: 37.0021, lon: 35.4259, default_zoom: 6.0 },
    BundledPlace { name: "Diyarbakir", aliases: &["DIY", "LTCC", "DIYARBAKIR"], lat: 37.9144, lon: 40.2306, default_zoom: 6.0 },
    BundledPlace { name: "Trabzon", aliases: &["TZX", "LTCG", "TRABZON"], lat: 41.0027, lon: 39.7168, default_zoom: 6.0 },
    BundledPlace { name: "Kibris / Lefkosa", aliases: &["CYPRUS", "KIBRIS", "NICOSIA", "AKROTIRI", "LCRA"], lat: 35.1856, lon: 33.3823, default_zoom: 6.0 },
    // Doğu Akdeniz, Orta Doğu & Boğazlar
    BundledPlace { name: "Dogu Akdeniz", aliases: &["EASTMED", "AKDENIZ", "MEDITERRANEAN"], lat: 34.5, lon: 31.5, default_zoom: 3.2 },
    BundledPlace { name: "Karadeniz", aliases: &["BLACKSEA", "BLACK SEA", "KARADENIZ"], lat: 43.3, lon: 34.0, default_zoom: 3.4 },
    BundledPlace { name: "Ege Denizi", aliases: &["AEGEAN", "EGE"], lat: 38.2, lon: 25.2, default_zoom: 4.5 },
    BundledPlace { name: "Kizildeniz", aliases: &["REDSEA", "RED SEA", "KIZILDENIZ"], lat: 19.5, lon: 39.5, default_zoom: 3.0 },
    BundledPlace { name: "Hurmuz Bogazi", aliases: &["HORMUZ", "HURMUZ"], lat: 26.56, lon: 56.25, default_zoom: 6.5 },
    BundledPlace { name: "Suveys Kanali", aliases: &["SUEZ", "SUVEYS"], lat: 30.58, lon: 32.34, default_zoom: 7.0 },
    BundledPlace { name: "Bab-el-Mendeb", aliases: &["BABELMANDEB", "MANDAB", "ADEN"], lat: 12.60, lon: 43.33, default_zoom: 6.5 },
    BundledPlace { name: "Cebelitarik", aliases: &["GIBRALTAR", "CEBELITARIK"], lat: 35.96, lon: -5.45, default_zoom: 7.0 },
    BundledPlace { name: "Malakka Bogazi", aliases: &["MALACCA", "SINGAPORE", "WSSS"], lat: 1.35, lon: 103.82, default_zoom: 5.5 },
    BundledPlace { name: "Tahran", aliases: &["TEHRAN", "TAHRAN", "IKA", "OIIE"], lat: 35.6892, lon: 51.3890, default_zoom: 5.0 },
    BundledPlace { name: "Tel Aviv", aliases: &["TELAVIV", "TLV", "LLBG", "ISRAEL", "ISRAIL"], lat: 32.0853, lon: 34.7818, default_zoom: 6.0 },
    BundledPlace { name: "Gazze", aliases: &["GAZA", "GAZZE"], lat: 31.5017, lon: 34.4668, default_zoom: 8.0 },
    BundledPlace { name: "Beyrut", aliases: &["BEIRUT", "BEYRUT", "BEY", "OLBA"], lat: 33.8938, lon: 35.5018, default_zoom: 6.5 },
    BundledPlace { name: "Sam", aliases: &["DAMASCUS", "SAM", "SYRIA", "SURIYE"], lat: 33.5138, lon: 36.2765, default_zoom: 6.0 },
    BundledPlace { name: "Bagdat", aliases: &["BAGHDAD", "BAGDAT", "BGW", "IRAQ", "IRAK"], lat: 33.3152, lon: 44.3661, default_zoom: 5.5 },
    BundledPlace { name: "Riyad", aliases: &["RIYADH", "RIYAD", "RUH", "OERK"], lat: 24.7136, lon: 46.6753, default_zoom: 5.0 },
    BundledPlace { name: "Dubai", aliases: &["DXB", "OMDB", "DUBAI", "UAE"], lat: 25.2048, lon: 55.2708, default_zoom: 5.5 },
    BundledPlace { name: "Doha", aliases: &["DOH", "OTHH", "DOHA", "QATAR", "KATAR"], lat: 25.2854, lon: 51.5310, default_zoom: 6.0 },
    BundledPlace { name: "Kahire", aliases: &["CAIRO", "KAHIRE", "CAI", "HECA", "EGYPT", "MISIR"], lat: 30.0444, lon: 31.2357, default_zoom: 5.5 },
    BundledPlace { name: "Sana", aliases: &["SANAA", "YEMEN", "HODEIDAH"], lat: 15.3694, lon: 44.1910, default_zoom: 5.5 },
    // Doğu Avrupa & Rusya
    BundledPlace { name: "Kiev", aliases: &["KYIV", "KIEV", "UKRAINE", "UKRAYNA"], lat: 50.4501, lon: 30.5234, default_zoom: 5.0 },
    BundledPlace { name: "Odessa", aliases: &["ODESA", "ODESSA"], lat: 46.4825, lon: 30.7233, default_zoom: 6.0 },
    BundledPlace { name: "Kirim / Sivastopol", aliases: &["CRIMEA", "KIRIM", "SEVASTOPOL", "SIVASTOPOL"], lat: 44.6166, lon: 33.5254, default_zoom: 6.0 },
    BundledPlace { name: "Moskova", aliases: &["MOSCOW", "MOSKOVA", "SVO", "UUEE"], lat: 55.7558, lon: 37.6173, default_zoom: 4.5 },
    BundledPlace { name: "Kaliningrad", aliases: &["KALININGRAD"], lat: 54.7104, lon: 20.4522, default_zoom: 6.0 },
    BundledPlace { name: "Varsova", aliases: &["WARSAW", "VARSOVA", "WAW", "POLAND", "POLONYA"], lat: 52.2297, lon: 21.0122, default_zoom: 5.0 },
    BundledPlace { name: "Bukres", aliases: &["BUCHAREST", "BUKRES", "OTP"], lat: 44.4268, lon: 26.1025, default_zoom: 5.5 },
    BundledPlace { name: "Atina", aliases: &["ATHENS", "ATINA", "ATH", "LGAV", "GREECE", "YUNANISTAN"], lat: 37.9838, lon: 23.7275, default_zoom: 5.5 },
    // Batı Avrupa & NATO
    BundledPlace { name: "Londra", aliases: &["LONDON", "LONDRA", "LHR", "EGLL"], lat: 51.5074, lon: -0.1278, default_zoom: 5.0 },
    BundledPlace { name: "Paris", aliases: &["PARIS", "CDG", "LFPG"], lat: 48.8566, lon: 2.3522, default_zoom: 5.0 },
    BundledPlace { name: "Berlin", aliases: &["BERLIN", "BER", "EDDB"], lat: 52.5200, lon: 13.4050, default_zoom: 5.0 },
    BundledPlace { name: "Frankfurt", aliases: &["FRA", "EDDF", "FRANKFURT"], lat: 50.1109, lon: 8.6821, default_zoom: 5.5 },
    BundledPlace { name: "Roma", aliases: &["ROME", "ROMA", "FCO", "LIRF"], lat: 41.9028, lon: 12.4964, default_zoom: 5.5 },
    BundledPlace { name: "Bruksel", aliases: &["BRUSSELS", "BRUKSEL", "NATO", "BRU"], lat: 50.8503, lon: 4.3517, default_zoom: 5.5 },
    BundledPlace { name: "Madrid", aliases: &["MADRID", "MAD", "LEMD"], lat: 40.4168, lon: -3.7038, default_zoom: 5.0 },
    BundledPlace { name: "Helsinki", aliases: &["HELSINKI", "HEL", "EFHK"], lat: 60.1699, lon: 24.9384, default_zoom: 5.0 },
    // Amerika & Asya-Pasifik
    BundledPlace { name: "Washington DC", aliases: &["WASHINGTON", "PENTAGON", "IAD", "DCA"], lat: 38.9072, lon: -77.0369, default_zoom: 5.0 },
    BundledPlace { name: "New York", aliases: &["NYC", "JFK", "KJFK", "NEWYORK"], lat: 40.7128, lon: -74.0060, default_zoom: 5.0 },
    BundledPlace { name: "Los Angeles", aliases: &["LAX", "KLAX", "LOSANGELES"], lat: 34.0522, lon: -118.2437, default_zoom: 5.0 },
    BundledPlace { name: "Cape Canaveral", aliases: &["CANAVERAL", "KENNEDY", "KSC"], lat: 28.5729, lon: -80.6490, default_zoom: 6.5 },
    BundledPlace { name: "Tayvan / Taipei", aliases: &["TAIWAN", "TAYVAN", "TAIPEI", "TPE", "RCTP"], lat: 25.0330, lon: 121.5654, default_zoom: 5.5 },
    BundledPlace { name: "Guney Cin Denizi", aliases: &["SCS", "SPRATLY", "SOUTH CHINA SEA"], lat: 12.0, lon: 114.0, default_zoom: 3.0 },
    BundledPlace { name: "Pekin", aliases: &["BEIJING", "PEKIN", "PEK", "ZBAA"], lat: 39.9042, lon: 116.4074, default_zoom: 4.5 },
    BundledPlace { name: "Tokyo", aliases: &["TOKYO", "HND", "RJTT", "NRT"], lat: 35.6762, lon: 139.6503, default_zoom: 5.0 },
    BundledPlace { name: "Seul", aliases: &["SEOUL", "SEUL", "ICN", "RKSI", "KOREA"], lat: 37.5665, lon: 126.9780, default_zoom: 5.5 },
    BundledPlace { name: "Pyongyang", aliases: &["PYONGYANG", "DPRK"], lat: 39.0392, lon: 125.7625, default_zoom: 5.5 },
    BundledPlace { name: "Yeni Delhi", aliases: &["DELHI", "NEWDELHI", "DEL", "VIDP"], lat: 28.6139, lon: 77.2090, default_zoom: 4.5 },
    BundledPlace { name: "Islamabad", aliases: &["ISLAMABAD", "PAKISTAN", "ISB"], lat: 33.6844, lon: 73.0479, default_zoom: 5.5 },
    BundledPlace { name: "Sidney", aliases: &["SYDNEY", "SIDNEY", "SYD", "YSSY"], lat: -33.8688, lon: 151.2093, default_zoom: 5.0 },
    BundledPlace { name: "Guam", aliases: &["GUAM", "PGUA", "ANDERSEN"], lat: 13.4443, lon: 144.7937, default_zoom: 6.5 },
    BundledPlace { name: "Diego Garcia", aliases: &["DIEGO", "FJDG"], lat: -7.3195, lon: 72.4229, default_zoom: 6.5 },
];

/// `geo:lat,lon` URI, ondalık koordinat, askeri üs veya gömülü yer adını 0 ms'de çözümler.
pub fn resolve_keyless_place(state: &AppState, raw: &str) -> Option<(f64, f64, f64, String)> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    // 1. geo:lat,lon URI
    let coord_candidate = trimmed
        .strip_prefix("geo:")
        .or_else(|| trimmed.strip_prefix("GEO:"))
        .unwrap_or(trimmed);
    let coord_clean = coord_candidate.split(';').next().unwrap_or(coord_candidate);
    let parts: Vec<&str> = coord_clean
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|p| !p.is_empty())
        .collect();
    if parts.len() == 2 {
        let parse_deg = |s: &str, neg_ch: char| -> Option<f64> {
            let up = s.to_uppercase();
            let neg = up.ends_with(neg_ch);
            let num = up
                .trim_end_matches(['N', 'S', 'E', 'W', '°'])
                .parse::<f64>()
                .ok()?;
            if !num.is_finite() {
                return None;
            }
            Some(if neg { -num.abs() } else { num })
        };
        if let (Some(lat), Some(lon)) = (parse_deg(parts[0], 'S'), parse_deg(parts[1], 'W')) {
            if (-85.0..=85.0).contains(&lat) && (-180.0..=180.0).contains(&lon) {
                return Some((lat, lon, 6.0, format!("{:.4}, {:.4}", lat, lon)));
            }
        }
    }

    let q_up = trimmed.to_uppercase();
    let q_compact = q_up.replace([' ', '-', '_', '/'], "");

    // 2. Askeri üs kataloğu (40 stratejik üs)
    for base in &state.military_bases {
        let b_code = base.code.to_uppercase();
        let b_name = base.name.to_uppercase();
        if b_code == q_up || b_name.contains(&q_up) {
            return Some((
                base.lat,
                base.lon,
                6.5,
                format!("{} ({})", base.name, base.code),
            ));
        }
    }

    // 3. Boğaz kapıları
    for gate in &state.strait_gates {
        if gate.id.eq_ignore_ascii_case(trimmed)
            || gate.name.to_uppercase().contains(&q_up)
        {
            return Some((gate.center_lat, gate.center_lon, 8.0, gate.name.clone()));
        }
    }

    // 4. Gömülü dünya yerleri
    for p in BUNDLED_PLACES {
        if p.name.to_uppercase() == q_up
            || p.aliases.iter().any(|a| *a == q_up || *a == q_compact)
        {
            return Some((p.lat, p.lon, p.default_zoom, p.name.to_string()));
        }
    }
    for p in BUNDLED_PLACES {
        if p.name.to_uppercase().contains(&q_up)
            || p.aliases.iter().any(|a| a.contains(&q_compact) && q_compact.len() >= 3)
        {
            return Some((p.lat, p.lon, p.default_zoom, p.name.to_string()));
        }
    }

    None
}

/// Seçili konumun `radius_km` yarıçapındaki tüm çoklu-katman temaslarını mesafeye göre sıralar.
pub fn find_nearby_contacts(
    state: &mut AppState,
    center_lat: f64,
    center_lon: f64,
    radius_km: f64,
    limit: usize,
) -> Vec<NearbyContact> {
    if !center_lat.is_finite() || !center_lon.is_finite() || !radius_km.is_finite() || radius_km <= 0.0
    {
        return Vec::new();
    }

    state.ensure_air_indices();
    state.ensure_sea_indices();

    let mut out = Vec::with_capacity(64);
    let selected_id = state.selected_target_id.as_deref();

    // 1. Hava hedefleri
    for (sorted_pos, &buf_idx) in state.cached_air_indices.iter().enumerate() {
        let Some(t) = state.air_targets.get(buf_idx) else {
            continue;
        };
        if selected_id == Some(t.id.as_str()) {
            continue;
        }
        let d = haversine_km(center_lat, center_lon, t.geo.lat, t.geo.lon);
        if d <= radius_km {
            let brg = initial_bearing_deg(center_lat, center_lon, t.geo.lat, t.geo.lon);
            let fl = t
                .geo
                .alt_m
                .map(|m| format!("FL{:03}", (m * 3.28084 / 100.0).round() as i32))
                .unwrap_or_else(|| "GND".to_string());
            let cls = t.airframe_or_vessel_class.as_deref().unwrap_or("-");
            out.push(NearbyContact {
                domain_code: 20,
                item_idx: sorted_pos,
                target_id: Some(t.id.clone()),
                kind_tag: if t.is_military { "ASK-HAVA" } else { "HAVA" }.to_string(),
                label: t.callsign.clone(),
                detail: format!("{} {}", cls, fl),
                lat: t.geo.lat,
                lon: t.geo.lon,
                dist_km: d,
                bearing_deg: brg,
                is_priority: t.is_military,
            });
        }
    }

    // 2. Deniz hedefleri
    for (sorted_pos, &buf_idx) in state.cached_sea_indices.iter().enumerate() {
        let Some(t) = state.sea_targets.get(buf_idx) else {
            continue;
        };
        if selected_id == Some(t.id.as_str()) {
            continue;
        }
        let d = haversine_km(center_lat, center_lon, t.geo.lat, t.geo.lon);
        if d <= radius_km {
            let brg = initial_bearing_deg(center_lat, center_lon, t.geo.lat, t.geo.lon);
            let spd = t
                .speed_kts
                .map(|s| format!("{:.1}kt", s))
                .unwrap_or_else(|| "-".to_string());
            out.push(NearbyContact {
                domain_code: 21,
                item_idx: sorted_pos,
                target_id: Some(t.id.clone()),
                kind_tag: if t.is_military { "SVS-GEMI" } else { "DENIZ" }.to_string(),
                label: t.callsign.clone(),
                detail: spd,
                lat: t.geo.lat,
                lon: t.geo.lon,
                dist_km: d,
                bearing_deg: brg,
                is_priority: t.is_military,
            });
        }
    }

    // 3. Uydular (yer iz düşümü yakınlığı)
    for (idx, sat) in state.satellites.iter().enumerate() {
        let d = haversine_km(center_lat, center_lon, sat.lat, sat.lon);
        if d <= radius_km {
            let brg = initial_bearing_deg(center_lat, center_lon, sat.lat, sat.lon);
            let up_name = sat.name.to_uppercase();
            out.push(NearbyContact {
                domain_code: 3,
                item_idx: idx,
                target_id: None,
                kind_tag: "UYDU".to_string(),
                label: sat.name.clone(),
                detail: format!("{:.0}km El:{:.0}", sat.alt_km, sat.el_deg),
                lat: sat.lat,
                lon: sat.lon,
                dist_km: d,
                bearing_deg: brg,
                is_priority: up_name.contains("USA") || up_name.contains("COSMOS") || up_name.contains("ISS"),
            });
        }
    }

    // 4. Askeri üsler
    for (idx, b) in state.military_bases.iter().enumerate() {
        let d = haversine_km(center_lat, center_lon, b.lat, b.lon);
        if d <= radius_km {
            let brg = initial_bearing_deg(center_lat, center_lon, b.lat, b.lon);
            out.push(NearbyContact {
                domain_code: 60,
                item_idx: idx,
                target_id: None,
                kind_tag: "US".to_string(),
                label: format!("{} ({})", b.name, b.code),
                detail: b.kind.clone(),
                lat: b.lat,
                lon: b.lon,
                dist_km: d,
                bearing_deg: brg,
                is_priority: true,
            });
        }
    }

    // 5. Depremler
    for (idx, q) in state.earthquakes.iter().enumerate() {
        let d = haversine_km(center_lat, center_lon, q.lat, q.lon);
        if d <= radius_km {
            let brg = initial_bearing_deg(center_lat, center_lon, q.lat, q.lon);
            out.push(NearbyContact {
                domain_code: 50,
                item_idx: idx,
                target_id: None,
                kind_tag: "DEPREM".to_string(),
                label: format!("M{:.1} {}", q.mag, q.place),
                detail: format!("{:.0}km derin", q.depth_km),
                lat: q.lat,
                lon: q.lon,
                dist_km: d,
                bearing_deg: brg,
                is_priority: q.mag >= 5.0,
            });
        }
    }

    // 6. Termal yangınlar
    for (idx, f) in state.firms_fires.iter().enumerate() {
        let d = haversine_km(center_lat, center_lon, f.lat, f.lon);
        if d <= radius_km {
            let brg = initial_bearing_deg(center_lat, center_lon, f.lat, f.lon);
            out.push(NearbyContact {
                domain_code: 51,
                item_idx: idx,
                target_id: None,
                kind_tag: "TERMAL".to_string(),
                label: format!("FIRMS {:.0}K", f.brightness),
                detail: f.confidence.clone(),
                lat: f.lat,
                lon: f.lon,
                dist_km: d,
                bearing_deg: brg,
                is_priority: f.brightness >= 360.0,
            });
        }
    }

    // 7. Çatışmalar
    for (idx, ev) in state.acled_events.iter().enumerate() {
        let d = haversine_km(center_lat, center_lon, ev.lat, ev.lon);
        if d <= radius_km {
            let brg = initial_bearing_deg(center_lat, center_lon, ev.lat, ev.lon);
            out.push(NearbyContact {
                domain_code: 52,
                item_idx: idx,
                target_id: None,
                kind_tag: "CATISMA".to_string(),
                label: format!("{}: {}", ev.country, ev.event_type),
                detail: ev.location.clone(),
                lat: ev.lat,
                lon: ev.lon,
                dist_km: d,
                bearing_deg: brg,
                is_priority: true,
            });
        }
    }

    // 8. Kritik Altyapı
    for (idx, inf) in state.infra_sites.iter().enumerate() {
        let d = haversine_km(center_lat, center_lon, inf.lat, inf.lon);
        if d <= radius_km {
            let brg = initial_bearing_deg(center_lat, center_lon, inf.lat, inf.lon);
            out.push(NearbyContact {
                domain_code: 61,
                item_idx: idx,
                target_id: None,
                kind_tag: inf.kind.clone(),
                label: inf.name.clone(),
                detail: inf.country.clone(),
                lat: inf.lat,
                lon: inf.lon,
                dist_km: d,
                bearing_deg: brg,
                is_priority: false,
            });
        }
    }

    // 9. Dünya Radyosu istasyonları
    for (idx, rad) in state.world_radios.iter().enumerate() {
        let d = haversine_km(center_lat, center_lon, rad.lat, rad.lon);
        if d <= radius_km {
            let brg = initial_bearing_deg(center_lat, center_lon, rad.lat, rad.lon);
            out.push(NearbyContact {
                domain_code: 62,
                item_idx: idx,
                target_id: None,
                kind_tag: "RADYO".to_string(),
                label: rad.name.clone(),
                detail: format!("{} {}kbps", rad.country_code, rad.bitrate),
                lat: rad.lat,
                lon: rad.lon,
                dist_km: d,
                bearing_deg: brg,
                is_priority: false,
            });
        }
    }

    out.sort_by(|a, b| a.dist_km.total_cmp(&b.dist_km));
    out.truncate(limit);
    out
}

pub fn format_feed_freshness(state: &AppState) -> String {
    let now = Utc::now();
    let keys = ["ADS-B Hava", "AISStream VHF", "CelesTrak SGP4", "USGS Sismik", "NASA FIRMS"];
    let mut parts = Vec::new();
    for k in keys {
        if let Some(fh) = state.feed_health.get(k) {
            let tag = match fh.status {
                FeedStatus::Ok => {
                    if let Some(ts) = fh.last_ok {
                        let age = now.signed_duration_since(ts).num_seconds().max(0);
                        if age > 300 {
                            format!("{}:BAYAT({}dk)", k.split_whitespace().next().unwrap_or(k), age / 60)
                        } else {
                            format!("{}:{}sn", k.split_whitespace().next().unwrap_or(k), age)
                        }
                    } else {
                        format!("{}:OK", k.split_whitespace().next().unwrap_or(k))
                    }
                }
                FeedStatus::NoKey => format!("{}:ANAHTARSIZ", k.split_whitespace().next().unwrap_or(k)),
                FeedStatus::Error => format!("{}:HATA", k.split_whitespace().next().unwrap_or(k)),
                FeedStatus::Degraded => format!("{}:YAVAS", k.split_whitespace().next().unwrap_or(k)),
            };
            parts.push(tag);
        }
    }
    if parts.is_empty() {
        "Veri akislari baslatiliyor...".to_string()
    } else {
        parts.join(" | ")
    }
}

/// Yapılandırılmış ve doğal Analist Sorgu Motoru (`:` komut çubuğu & MCP)
pub fn run_analyst_query(state: &mut AppState, raw_query: &str) -> AnalystAnswer {
    let q = raw_query.trim();
    let freshness = format_feed_freshness(state);
    if q.is_empty() {
        return AnalystAnswer {
            query: String::new(),
            headline: "ANALIST SORGU KILAVUZU".to_string(),
            lines: vec![
                "Ornekler:".to_string(),
                "  alt>40000 mil          -> 40.000 ft ustu askeri ucaklar".to_string(),
                "  near:Incirlik 300km    -> Incirlik cevresindeki tum temaslar".to_string(),
                "  class:tanker           -> Tanker / kargo / ISR / fighter / heli".to_string(),
                "  squawk:7700            -> Acil durum transponder kodlari".to_string(),
                "  sat:ISS pass           -> Uydunun sonraki gecis saati ve gorunurlugu".to_string(),
                "  count:flights          -> Canli sayim (flights/mil/ships/sats/fires/quakes)".to_string(),
                "  geo:41.0082,28.9784    -> Koordinata veya sehir/us adina uc".to_string(),
            ],
            freshness,
            fly_to: None,
            matched_target_id: None,
        };
    }

    let low = q.to_lowercase();

    // 1. Uydu geçiş sorgusu: `sat:<ad> pass`
    if let Some(rest) = low.strip_prefix("sat:") {
        let needle = rest
            .replace("pass", "")
            .replace("gecis", "")
            .trim()
            .to_uppercase();
        let matches: Vec<_> = state
            .satellites
            .iter()
            .filter(|s| needle.is_empty() || s.name.to_uppercase().contains(&needle))
            .take(8)
            .collect();
        let mut lines = Vec::new();
        let mut fly = None;
        for sat in &matches {
            let pass_txt = if sat.el_deg > 0.0 {
                format!("SU AN UFUK USTUNDE (El:{:.1}deg Az:{:.0}deg)", sat.el_deg, sat.az_deg)
            } else if sat.next_pass_secs >= 86_400 {
                "24s icinde gecis yok".to_string()
            } else {
                format!(
                    "+{}dk sonra (Sure:{}sn, Hiz:{:.1}km/s)",
                    sat.next_pass_secs / 60,
                    sat.pass_duration_secs,
                    sat.velocity_kms
                )
            };
            lines.push(format!(
                "{:<16} NORAD:{} Alt:{:.0}km | {}",
                sat.name, sat.norad_id, sat.alt_km, pass_txt
            ));
            if fly.is_none() && sat.lat.is_finite() && sat.lon.is_finite() {
                fly = Some((sat.lat, sat.lon, 2.5, sat.name.clone()));
            }
        }
        return AnalystAnswer {
            query: q.to_string(),
            headline: format!("UYDU GECIS ANALIZI ({} eslesme)", matches.len()),
            lines: if lines.is_empty() {
                vec![format!("'{}' ile eslesen yuklu uydu bulunamadi.", needle)]
            } else {
                lines
            },
            freshness,
            fly_to: fly,
            matched_target_id: None,
        };
    }

    // 2. Sayım sorgusu: `count:<domain>`
    if let Some(rest) = low.strip_prefix("count:") {
        let what = rest.trim();
        let air_total = state.air_targets.len();
        let air_mil = state.air_targets.iter().filter(|t| t.is_military).count();
        let sea_total = state.sea_targets.len();
        let sea_mil = state.sea_targets.iter().filter(|t| t.is_military).count();
        let lines = match what {
            "flights" | "air" | "ucak" | "hava" => vec![
                format!("Toplam Canli Ucak : {}", air_total),
                format!("Askeri / Devlet   : {}", air_mil),
                format!("Sivil Trafik      : {}", air_total.saturating_sub(air_mil)),
                format!("AAR Tanker Cifti  : {}", state.aar_pairs.len()),
            ],
            "mil" | "askeri" => vec![
                format!("Askeri Hava       : {}", air_mil),
                format!("Savas Gemisi      : {}", sea_mil),
                format!("Stratejik Us      : {}", state.military_bases.len()),
                format!("Cephe Poligonu    : {}", state.frontline_zones.len()),
            ],
            "ships" | "sea" | "gemi" | "deniz" => vec![
                format!("Toplam Gemi (AIS) : {}", sea_total),
                format!("Savas Gemisi      : {}", sea_mil),
                format!("Dark-Ship Hayalet : {}", state.dark_ships.len()),
                format!("NAVAREA / ASAM    : {}", state.maritime_warnings.len()),
            ],
            "sats" | "uydu" => vec![
                format!("Toplam Uydu       : {}", state.satellites.len()),
                format!("Ufuk Ustunde      : {}", state.satellites.iter().filter(|s| s.el_deg > 0.0).count()),
                format!("Roket Firlatma    : {}", state.rocket_launches.len()),
                format!("NASA DSN Baglanti : {}", state.dsn_links.len()),
            ],
            "fires" | "yangin" => vec![
                format!("NASA FIRMS Nokta  : {}", state.firms_fires.len()),
                format!("WFIGS Poligon     : {}", state.fire_perimeters.len()),
            ],
            "quakes" | "deprem" => vec![
                format!("Toplam Deprem     : {}", state.earthquakes.len()),
                format!("M5.0+ Guclu       : {}", state.earthquakes.iter().filter(|q| q.mag >= 5.0).count()),
            ],
            _ => vec![
                format!("Hava: {} (Ask:{}) | Deniz: {} (Svs:{}) | Uydu: {}", air_total, air_mil, sea_total, sea_mil, state.satellites.len()),
                format!("Deprem: {} | FIRMS: {} | Catisma: {} | Afet: {} | Siklon: {}", state.earthquakes.len(), state.firms_fires.len(), state.acled_events.len(), state.natural_events.len(), state.cyclones.len()),
                format!("Us: {} | Altyapi: {} | Radyo: {} | Geofence: {}", state.military_bases.len(), state.infra_sites.len(), state.world_radios.len(), state.whiteboard.annotations.len()),
            ],
        };
        return AnalystAnswer {
            query: q.to_string(),
            headline: format!("KURESEL SAYIM: {}", what.to_uppercase()),
            lines,
            freshness,
            fly_to: None,
            matched_target_id: None,
        };
    }

    // 3. Yakın temas sorgusu: `near:<yer> [300km]`
    if let Some(rest) = low.strip_prefix("near:") {
        let tokens: Vec<&str> = rest.split_whitespace().collect();
        let mut radius_km = 250.0f64;
        let mut place_tokens = Vec::new();
        for tok in tokens {
            if let Some(num_s) = tok.strip_suffix("km") {
                if let Ok(v) = num_s.parse::<f64>() {
                    if v.is_finite() && v > 0.0 {
                        radius_km = v.clamp(10.0, 2500.0);
                        continue;
                    }
                }
            }
            place_tokens.push(tok);
        }
        let place_str = place_tokens.join(" ");
        if let Some((lat, lon, z, pname)) = resolve_keyless_place(state, &place_str) {
            let contacts = find_nearby_contacts(state, lat, lon, radius_km, 14);
            let lines: Vec<String> = contacts
                .iter()
                .map(|c| {
                    format!(
                        "[{:<8}] {:<18} {:>5.0}km {:03.0}deg {} | {}",
                        c.kind_tag,
                        c.label.chars().take(18).collect::<String>(),
                        c.dist_km,
                        c.bearing_deg,
                        bearing_sector_tr(c.bearing_deg),
                        c.detail
                    )
                })
                .collect();
            let first_tid = contacts.iter().find_map(|c| c.target_id.clone());
            return AnalystAnswer {
                query: q.to_string(),
                headline: format!("NEARBY {} ({:.0}km): {} temas", pname, radius_km, contacts.len()),
                lines: if lines.is_empty() {
                    vec![format!("{} cevresinde {:.0}km icinde aktif temas yok.", pname, radius_km)]
                } else {
                    lines
                },
                freshness,
                fly_to: Some((lat, lon, z, pname)),
                matched_target_id: first_tid,
            };
        }
    }

    // 4. Filtreli Hava/Deniz Analist Sorgusu (`alt>40000`, `alt<5000`, `spd>500`, `mil`, `class:...`, `squawk:...`, `to:...`, `from:...`)
    let has_filter_syntax = low.contains("alt>")
        || low.contains("alt<")
        || low.contains("spd>")
        || low.contains("class:")
        || low.contains("squawk:")
        || low.contains("to:")
        || low.contains("from:")
        || low.split_whitespace().any(|t| t == "mil" || t == "askeri" || t == "ships" || t == "gemi");

    if has_filter_syntax {
        let mut min_alt_ft: Option<f64> = None;
        let mut max_alt_ft: Option<f64> = None;
        let mut min_spd_kts: Option<f64> = None;
        let mut mil_only = false;
        let mut sea_only = false;
        let mut class_filter: Option<String> = None;
        let mut squawk_filter: Option<String> = None;
        let mut to_filter: Option<String> = None;
        let mut from_filter: Option<String> = None;

        for tok in low.split_whitespace() {
            if let Some(v) = tok.strip_prefix("alt>").and_then(|s| s.parse::<f64>().ok()) {
                min_alt_ft = Some(v);
            } else if let Some(v) = tok.strip_prefix("alt<").and_then(|s| s.parse::<f64>().ok()) {
                max_alt_ft = Some(v);
            } else if let Some(v) = tok.strip_prefix("spd>").and_then(|s| s.parse::<f64>().ok()) {
                min_spd_kts = Some(v);
            } else if tok == "mil" || tok == "askeri" {
                mil_only = true;
            } else if tok == "ships" || tok == "sea" || tok == "gemi" {
                sea_only = true;
            } else if let Some(c) = tok.strip_prefix("class:") {
                if c == "warship" || c == "tanker_sea" || c == "cargo" {
                    sea_only = true;
                }
                class_filter = Some(c.to_uppercase());
            } else if let Some(sq) = tok.strip_prefix("squawk:") {
                squawk_filter = Some(sq.to_string());
            } else if let Some(dst) = tok.strip_prefix("to:") {
                to_filter = Some(dst.to_uppercase());
            } else if let Some(org) = tok.strip_prefix("from:") {
                from_filter = Some(org.to_uppercase());
            }
        }

        let iter_src: Vec<_> = if sea_only {
            state.sea_targets.iter().cloned().collect()
        } else {
            state.air_targets.iter().cloned().collect()
        };

        let mut matched: Vec<_> = iter_src
            .into_iter()
            .filter(|t| {
                if mil_only && !t.is_military {
                    return false;
                }
                let alt_ft = t.geo.alt_m.map(|m| m * 3.28084).unwrap_or(0.0);
                if let Some(min_a) = min_alt_ft {
                    if alt_ft < min_a {
                        return false;
                    }
                }
                if let Some(max_a) = max_alt_ft {
                    if alt_ft > max_a {
                        return false;
                    }
                }
                if let Some(min_s) = min_spd_kts {
                    if t.speed_kts.unwrap_or(0.0) < min_s {
                        return false;
                    }
                }
                if let Some(ref sq) = squawk_filter {
                    if t.squawk.as_deref() != Some(sq.as_str()) {
                        return false;
                    }
                }
                if let Some(ref cf) = class_filter {
                    let hay = format!(
                        "{} {} {} {}",
                        t.airframe_or_vessel_class.as_deref().unwrap_or(""),
                        t.vessel_type.as_deref().unwrap_or(""),
                        t.operator_branch.as_deref().unwrap_or(""),
                        t.info
                    )
                    .to_uppercase();
                    if !hay.contains(cf) {
                        return false;
                    }
                }
                if let Some(ref dst) = to_filter {
                    let d = t.destination.as_deref().unwrap_or("").to_uppercase();
                    if !d.contains(dst) {
                        return false;
                    }
                }
                if let Some(ref org) = from_filter {
                    let o = t.origin.as_deref().unwrap_or("").to_uppercase();
                    if !o.contains(org) {
                        return false;
                    }
                }
                true
            })
            .collect();

        matched.sort_by(|a, b| {
            b.geo
                .alt_m
                .unwrap_or(0.0)
                .total_cmp(&a.geo.alt_m.unwrap_or(0.0))
        });
        let total = matched.len();
        let first_fly = matched
            .first()
            .map(|t| (t.geo.lat, t.geo.lon, 4.5, t.callsign.clone()));
        let first_id = matched.first().map(|t| t.id.clone());
        let lines: Vec<String> = matched
            .iter()
            .take(12)
            .map(|t| {
                let alt_ft = t.geo.alt_m.map(|m| (m * 3.28084).round() as i32).unwrap_or(0);
                let spd = t.speed_kts.map(|s| format!("{:.0}kt", s)).unwrap_or_else(|| "-".to_string());
                let cls = t
                    .airframe_or_vessel_class
                    .as_deref()
                    .or(t.vessel_type.as_deref())
                    .unwrap_or("-");
                format!(
                    "{:<10} [{}] {:<12} {:>6}ft {:>6} | {:.2}N,{:.2}E {}",
                    t.callsign,
                    if t.domain == Domain::Sea { "DEN" } else if t.is_military { "ASK" } else { "SIV" },
                    cls.chars().take(12).collect::<String>(),
                    alt_ft,
                    spd,
                    t.geo.lat,
                    t.geo.lon,
                    t.destination.as_deref().unwrap_or("")
                )
            })
            .collect();

        return AnalystAnswer {
            query: q.to_string(),
            headline: format!("ANALIST FILTRE SONUCU: {} hedef eslesti", total),
            lines: if lines.is_empty() {
                vec!["Kriterlere uyan canli hedef bulunamadi.".to_string()]
            } else {
                lines
            },
            freshness,
            fly_to: first_fly,
            matched_target_id: first_id,
        };
    }

    // 5. Doğrudan Yer / Koordinat / Üs Uçuşu (Anahtarsız Geocoder)
    if let Some((lat, lon, z, pname)) = resolve_keyless_place(state, q) {
        let contacts = find_nearby_contacts(state, lat, lon, 200.0, 6);
        let mut lines = vec![format!(
            "HARITA ODAKLANDI: {} ({:.4}N, {:.4}E) | 200km cevrede {} temas",
            pname,
            lat,
            lon,
            contacts.len()
        )];
        for c in &contacts {
            lines.push(format!(
                "  [{:<8}] {:<18} {:.0}km {} | {}",
                c.kind_tag,
                c.label.chars().take(18).collect::<String>(),
                c.dist_km,
                bearing_sector_tr(c.bearing_deg),
                c.detail
            ));
        }
        return AnalystAnswer {
            query: q.to_string(),
            headline: format!("KONUM: {}", pname),
            lines,
            freshness,
            fly_to: Some((lat, lon, z, pname)),
            matched_target_id: None,
        };
    }

    // 6. Çağrı adı / ICAO / MMSI arama
    let q_up = q.to_uppercase();
    if let Some(t) = state
        .air_targets
        .iter()
        .chain(state.sea_targets.iter())
        .find(|t| t.callsign.to_uppercase().contains(&q_up) || t.id.to_uppercase() == q_up)
    {
        return AnalystAnswer {
            query: q.to_string(),
            headline: format!("HEDEF BULUNDU: {} ({})", t.callsign, t.id),
            lines: vec![format!(
                "Konum: {:.4}N, {:.4}E | Hiz: {:.0}kt | Irtifa: {:.0}m | {}",
                t.geo.lat,
                t.geo.lon,
                t.speed_kts.unwrap_or(0.0),
                t.geo.alt_m.unwrap_or(0.0),
                t.info
            )],
            freshness,
            fly_to: Some((t.geo.lat, t.geo.lon, 5.5, t.callsign.clone())),
            matched_target_id: Some(t.id.clone()),
        };
    }

    AnalystAnswer {
        query: q.to_string(),
        headline: format!("ESLESME YOK: '{}'", q),
        lines: vec![
            "Gecersiz yer/cagri adi. Ornek: 'alt>35000 mil', 'near:Incirlik 300km', 'sat:ISS pass', 'geo:41.0,29.0'".to_string(),
        ],
        freshness,
        fly_to: None,
        matched_target_id: None,
    }
}

/// Haritanın baktığı bölgeye göre 5–8 kelimelik canlı taktik HUD özeti üretir.
pub fn build_view_hud_summary(state: &AppState) -> (String, String) {
    let clat = state.map_center_lat;
    let clon = state.map_center_lon;
    let zoom = state.map_zoom.max(0.25);
    let radius_km = (3200.0 / zoom).clamp(180.0, 4500.0);

    // En yakın bilinen bölge/şehir adı
    let region = if zoom < 0.75 {
        "KURESEL SAHA".to_string()
    } else {
        BUNDLED_PLACES
            .iter()
            .map(|p| (p.name, haversine_km(clat, clon, p.lat, p.lon)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .filter(|(_, d)| *d < 1200.0)
            .map(|(n, _)| n.to_uppercase())
            .unwrap_or_else(|| format!("{:.1}N,{:.1}E", clat, clon))
    };

    let mut mil_air = 0usize;
    let mut civ_air = 0usize;
    for t in state.air_targets.iter() {
        if haversine_km(clat, clon, t.geo.lat, t.geo.lon) <= radius_km {
            if t.is_military {
                mil_air += 1;
            } else {
                civ_air += 1;
            }
        }
    }
    let warships = state
        .sea_targets
        .iter()
        .filter(|t| t.is_military && haversine_km(clat, clon, t.geo.lat, t.geo.lon) <= radius_km)
        .count();
    let jams = state
        .gps_jamming_zones
        .iter()
        .filter(|&&(lat, lon, _, _)| haversine_km(clat, clon, lat, lon) <= radius_km)
        .count()
        + state
            .gnss_grid
            .iter()
            .filter(|c| c.severity >= 2 && haversine_km(clat, clon, c.lat, c.lon) <= radius_km)
            .count();
    let conflicts = state
        .acled_events
        .iter()
        .filter(|e| haversine_km(clat, clon, e.lat, e.lon) <= radius_km)
        .count();

    let posture = if conflicts >= 5 || jams >= 3 || mil_air >= 15 {
        "YUKSEK GERILIM"
    } else if mil_air >= 4 || warships >= 2 || conflicts > 0 {
        "AKTIF GOZLEM"
    } else {
        "SAKIN SEYIR"
    };

    let summary = format!(
        "{}: {} ASK / {} SIV | {} SVS | {} JAM | {} CTS -- {}",
        region, mil_air, civ_air, warships, jams, conflicts, posture
    );
    (region, summary)
}

/// Havalimanı mekanik tabela (Split-Flap) geçiş animasyonu (frame 0 = tam net metin)
pub fn split_flap_text(target: &str, frame: u8) -> String {
    if frame == 0 {
        return target.to_string();
    }
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789:-/ ";
    target
        .chars()
        .enumerate()
        .map(|(i, ch)| {
            if !ch.is_ascii_alphanumeric() {
                return ch;
            }
            let threshold = ((i * 3) % 6) as u8;
            if frame <= threshold {
                ch
            } else {
                let idx = (i.wrapping_mul(7) + (frame as usize) * 5) % ALPHABET.len();
                ALPHABET[idx] as char
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AppConfig;
    use crate::types::{GeoPoint, TargetTrack};

    #[test]
    fn test_keyless_place_and_geo_uri() {
        let st = AppState::new(AppConfig::default());
        let g = resolve_keyless_place(&st, "geo:41.0082,28.9784").expect("geo uri");
        assert!((g.0 - 41.0082).abs() < 1e-4);
        let inc = resolve_keyless_place(&st, "Incirlik").expect("incirlik");
        assert!(inc.0 > 36.0 && inc.0 < 38.0);
        let tok = resolve_keyless_place(&st, "Tokyo").expect("tokyo");
        assert!(tok.1 > 138.0);
    }

    #[test]
    fn test_analyst_query_and_nearby() {
        let mut st = AppState::new(AppConfig::default());
        st.upsert_target(TargetTrack {
            id: "AE0001".to_string(),
            callsign: "FORTE12".to_string(),
            domain: Domain::Air,
            geo: GeoPoint::new(37.10, 35.50, Some(16500.0)), // ~54,000 ft
            alt_geom: None,
            speed_kts: Some(340.0),
            heading_deg: Some(90.0),
            vertical_rate_fpm: None,
            squawk: Some("7700".to_string()),
            is_military: true,
            operator_country: Some("USA".to_string()),
            operator_branch: Some("USAF".to_string()),
            airframe_or_vessel_class: Some("RQ-4B Global Hawk".to_string()),
            origin: Some("LTAG".to_string()),
            destination: Some("EASTMED".to_string()),
            vessel_type: None,
            info: "ISR".to_string(),
            last_seen: Utc::now(),
        });

        let ans = run_analyst_query(&mut st, "alt>45000 mil");
        assert!(ans.headline.contains("1 hedef"));
        assert_eq!(ans.matched_target_id.as_deref(), Some("AE0001"));

        let near = run_analyst_query(&mut st, "near:Incirlik 100km");
        assert!(near.headline.contains("NEARBY"));
        assert!(near.lines.iter().any(|l| l.contains("FORTE12")));

        assert_eq!(split_flap_text("TEST", 0), "TEST");
    }
}
