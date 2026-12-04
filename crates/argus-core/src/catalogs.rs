//! Statik Stratejik Kataloglar: 40 Küresel Askeri Üs + 22 Kritik Altyapı Tesisi.
//! `state.rs` monolitinden ayrıştırılmıştır.

use crate::types::{InfraSite, MilitaryBase};

pub fn default_military_bases() -> Vec<MilitaryBase> {
    let entries: &[(&str, &str, &str, &str, f64, f64, &str)] = &[
        // Turkiye & Dogu Akdeniz
        ("LTAG", "Incirlik Hava Ussu", "TR", "AIRBASE", 37.0021, 35.4259, "TAF/USAF"),
        ("LTAN", "Konya 3. Ana Jet Ussu", "TR", "AIRBASE", 37.9790, 32.5619, "TAF"),
        ("LTBI", "Eskisehir 1. Ana Jet Ussu", "TR", "AIRBASE", 39.7841, 30.5821, "TAF"),
        ("LTAP", "Merzifon 5. Ana Jet Ussu", "TR", "AIRBASE", 40.8294, 35.5220, "TAF"),
        ("LTCC", "Diyarbakir 8. Ana Jet Ussu", "TR", "AIRBASE", 37.8939, 40.2010, "TAF"),
        ("LTBL", "Cigli 2. Ana Jet Ussu", "TR", "AIRBASE", 38.5130, 27.0101, "TAF"),
        ("TR-GLC", "Golcuk Donanma Ussu", "TR", "NAVAL", 40.7230, 29.8140, "TN"),
        ("TR-AKS", "Aksaz Deniz Ussu", "TR", "NAVAL", 36.8350, 28.3870, "TN"),
        ("TR-KRC", "Kurecik NATO Radar Ussu", "TR", "MISSILE/RADAR", 38.3480, 37.7940, "NATO"),
        ("LCRA", "RAF Akrotiri", "CY", "AIRBASE", 34.5904, 32.9879, "RAF"),
        ("LGSA", "Souda Bay Deniz/Hava Ussu", "GR", "JOINT", 35.5317, 24.1497, "HAF/USN"),
        ("LGLM", "Limni / Larissa Hava Ussu", "GR", "AIRBASE", 39.6502, 22.4650, "HAF"),
        // Karadeniz & Avrupa
        ("UKFF", "Sivastopol Deniz Ussu", "UA/RU", "NAVAL", 44.6166, 33.5225, "BSF"),
        ("LRCK", "Mihail Kogalniceanu NATO", "RO", "AIRBASE", 44.3622, 28.4883, "NATO"),
        ("ETAR", "Ramstein Hava Ussu", "DE", "AIRBASE", 49.4369, 7.6003, "USAFE"),
        ("LICZ", "NAS Sigonella (ISR Hub)", "IT", "AIRBASE", 37.4017, 14.9224, "USN/NATO"),
        ("LIPA", "Aviano Hava Ussu", "IT", "AIRBASE", 46.0319, 12.5965, "USAF"),
        ("EGUL", "RAF Lakenheath", "UK", "AIRBASE", 52.4093, 0.5610, "USAF"),
        ("EGUN", "RAF Mildenhall (Tanker/ISR)", "UK", "AIRBASE", 52.3619, 0.4864, "USAF"),
        ("EPRZ", "Rzeszow-Jasionka Lojistik", "PL", "JOINT", 50.1100, 22.0190, "NATO"),
        ("UMKK", "Kaliningrad Baltiysk", "RU", "NAVAL", 54.6510, 19.9110, "RU-BF"),
        ("ULLI-N", "Severomorsk Kuzey Filosu", "RU", "NAVAL", 69.0720, 33.4160, "RU-NF"),
        ("URWI", "Engels-2 Stratejik Bomba", "RU", "AIRBASE", 51.4830, 46.2030, "VKS"),
        // Orta Dogu & CENTCOM
        ("OSLK", "Hmeymim Hava Ussu", "SY", "AIRBASE", 35.4009, 35.9487, "VKS"),
        ("SY-TRT", "Tartus Deniz Ussu", "SY", "NAVAL", 34.9080, 35.8730, "RU-N"),
        ("OTBH", "Al Udeid Hava Ussu (CENTCOM)", "QA", "AIRBASE", 25.1173, 51.3150, "USAF/QAF"),
        ("OMAM", "Al Dhafra Hava Ussu", "AE", "AIRBASE", 24.2482, 54.5477, "USAF/UAE"),
        ("BH-NSA", "NSA Bahreyn (5. Filo)", "BH", "NAVAL", 26.2080, 50.6080, "USN"),
        ("OJMS", "Muwaffaq Salti Hava Ussu", "JO", "AIRBASE", 31.8264, 36.7820, "RJAF/USAF"),
        ("LLNV", "Nevatim Hava Ussu", "IL", "AIRBASE", 31.2083, 35.0123, "IAF"),
        ("OIKB", "Bandar Abbas Deniz/Hava", "IR", "JOINT", 27.2183, 56.3778, "IRIN/IRIAF"),
        ("OIFM", "Isfahan 8. Taktik Hava Ussu", "IR", "AIRBASE", 32.7508, 51.8613, "IRIAF"),
        ("HDAM", "Camp Lemonnier (Cibuti)", "DJ", "JOINT", 11.5473, 43.1595, "USAFRICOM"),
        // Hint-Pasifik & Kuresel
        ("FJDG", "Diego Garcia Stratejik Us", "IO", "JOINT", -7.3133, 72.4111, "USN/USAF"),
        ("RODN", "Kadena Hava Ussu (Okinawa)", "JP", "AIRBASE", 26.3556, 127.7676, "USAF"),
        ("PGUA", "Andersen Hava Ussu (Guam)", "US", "AIRBASE", 13.5840, 144.9245, "USAF"),
        ("RJTY", "Yokota Hava Ussu", "JP", "AIRBASE", 35.7485, 139.3485, "USAF"),
        ("RKSO", "Osan Hava Ussu", "KR", "AIRBASE", 37.0906, 127.0296, "USAF/ROKAF"),
        ("KOFF", "Offutt AFB (STRATCOM)", "US", "AIRBASE", 41.1183, -95.9125, "USAF"),
        ("KADW", "Joint Base Andrews", "US", "AIRBASE", 38.8108, -76.8670, "USAF"),
    ];
    entries
        .iter()
        .map(|&(code, name, country, kind, lat, lon, op)| MilitaryBase {
            code: code.to_string(),
            name: name.to_string(),
            country: country.to_string(),
            kind: kind.to_string(),
            lat,
            lon,
            operator: op.to_string(),
        })
        .collect()
}

pub fn default_infra_sites() -> Vec<InfraSite> {
    let raw: &[(&str, &str, &str, &str, f64, f64, &str)] = &[
        // Türkiye & Bölge Kritik Altyapı
        ("TR-ATAD", "Ataturk Baraji & HES", "DAM", "TR", 37.4820, 38.3168, "2400 MW / Firat"),
        ("TR-AKKY", "Akkuyu Nukleer Santrali", "NUCLEAR", "TR", 36.1445, 33.5410, "4800 MW VVER-1200"),
        ("TR-ISTX", "Istanbul DE-CIX / TI-IXP", "IXP", "TR", 41.0450, 29.0120, "Avrasya Omurga"),
        ("TR-KEBN", "Keban Baraji & HES", "DAM", "TR", 38.8056, 38.7569, "1330 MW"),
        // Avrupa & Karadeniz
        ("DE-FRAX", "DE-CIX Frankfurt (Tier-4)", "IXP", "DE", 50.1180, 8.7320, "18+ Tbps Kuresel IXP"),
        ("UK-LINX", "LINX Londra / Telehouse", "IXP", "UK", 51.5117, -0.0020, "Avrupa Ana Kavsak"),
        ("NL-AMSX", "AMS-IX Amsterdam", "IXP", "NL", 52.3560, 4.9550, "12+ Tbps IXP"),
        ("FR-MRS1", "Marsilya Denizalti Kablo Hub", "DATACENTER", "FR", 43.3180, 5.3690, "16+ Denizalti Kablo"),
        ("UA-ZNPP", "Zaporijya Nukleer Santrali", "NUCLEAR", "UA", 47.5082, 34.5855, "5700 MW (Avrupa #1)"),
        // Orta Doğu & Afrika
        ("EG-ASWN", "Asvan Yuksek Baraji", "DAM", "EG", 23.9706, 32.8778, "2100 MW / Nil"),
        ("ET-GERD", "Buyuk Etiyopya Ronesans Baraji", "DAM", "ET", 11.2150, 35.0933, "5150 MW / Mavi Nil"),
        ("IR-BUSH", "Busehr Nukleer Santrali", "NUCLEAR", "IR", 28.8295, 50.8858, "1000 MW VVER"),
        ("IR-NTNZ", "Natanz Nukleer Tesisi", "NUCLEAR", "IR", 33.7244, 51.7272, "Kritik Tesis"),
        ("AE-BRKA", "Barakah Nukleer Santrali", "NUCLEAR", "AE", 23.9600, 52.2630, "5600 MW APR1400"),
        ("AE-DXBX", "Equinix DX1 Dubai Hub", "DATACENTER", "AE", 25.1210, 55.3820, "MENA Omurga"),
        // Amerika & Asya-Pasifik
        ("US-IAD1", "Ashburn Data Center Alley", "DATACENTER", "US", 39.0438, -77.4874, "Kuresel Bulut #1"),
        ("US-HOOV", "Hoover Baraji", "DAM", "US", 36.0160, -114.7377, "2080 MW"),
        ("CN-3GRG", "Uc Bogaz Baraji (Three Gorges)", "DAM", "CN", 30.8231, 111.0036, "22500 MW (Dunya #1)"),
        ("SG-EQX1", "Equinix SG1 / Singapur Hub", "IXP", "SG", 1.2980, 103.7880, "APAC Ana Kavsak"),
        ("JP-TYO1", "Equinix TY2 Tokyo", "DATACENTER", "JP", 35.6210, 139.7480, "Pasifik Kablo Hub"),
        ("TW-TPE1", "Taipei Chief / TPIX Hub", "IXP", "TW", 25.0760, 121.5760, "Tayvan Omurga"),
        ("BR-ITAI", "Itaipu Baraji", "DAM", "BR/PY", -25.4081, -54.5889, "14000 MW"),
    ];
    raw.iter()
        .map(|&(id, name, kind, country, lat, lon, cap)| InfraSite {
            id: id.to_string(),
            name: name.to_string(),
            kind: kind.to_string(),
            country: country.to_string(),
            lat,
            lon,
            capacity_note: cap.to_string(),
        })
        .collect()
}
