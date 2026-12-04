//! S-7: GDACS Küresel Afetler + NASA EONET v3 Doğal Olaylar
//! S-10: AviationWeather.gov Canlı Stratejik Havalimanı METAR Raporları
//! %100 Ücretsiz, Sıfır Anahtar.

use argus_core::types::{MetarReport, NaturalEvent};
use serde_json::Value;
use std::time::Duration;

pub struct HazardsAndMetarClient {
    http: reqwest::Client,
}

impl Default for HazardsAndMetarClient {
    fn default() -> Self {
        Self::new()
    }
}

impl HazardsAndMetarClient {
    pub fn new() -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(16))
            .user_agent("ProjectSentinel-OSINT/1.0")
            .build()
            .unwrap_or_default();
        Self { http }
    }

    pub async fn fetch_natural_events(&self) -> anyhow::Result<Vec<NaturalEvent>> {
        let mut events = Vec::new();

        let gdacs_url = "https://www.gdacs.org/gdacsapi/api/events/geteventlist/SEARCH?eventlist=TC,VO,FL,DR&alertlevel=Green;Orange;Red&limit=35";
        let eonet_url = "https://eonet.gsfc.nasa.gov/api/v3/events?status=open&limit=30";

        let (gdacs_res, eonet_res) =
            tokio::join!(self.http.get(gdacs_url).send(), self.http.get(eonet_url).send());

        // 1. GDACS Küresel Afetler (Kasırga, Yanardağ, Sel, Kuraklık)
        if let Ok(resp) = gdacs_res {
            if resp.status().is_success() {
                if let Ok(bytes) = crate::read_bytes_limited(resp, 4 * 1024 * 1024).await {
                    if let Ok(json) = serde_json::from_slice::<Value>(&bytes) {
                        if let Some(feats) = json["features"].as_array() {
                            for f in feats.iter().take(35) {
                                let Some((lon, lat)) = extract_point_lon_lat(&f["geometry"]["coordinates"]) else {
                                    continue;
                                };
                                let props = &f["properties"];
                                let etype = props["eventtype"].as_str().unwrap_or("EV");
                                let cat = match etype {
                                    "TC" => "KASIRGA",
                                    "VO" => "YANARDAG",
                                    "FL" => "SEL",
                                    "DR" => "KURAKLIK",
                                    _ => etype,
                                };
                                events.push(NaturalEvent {
                                    id: format!(
                                        "GDACS-{}-{}",
                                        etype,
                                        props["eventid"].as_i64().unwrap_or(0)
                                    ),
                                    source: "GDACS".to_string(),
                                    category: cat.to_string(),
                                    title: props["name"]
                                        .as_str()
                                        .or_else(|| props["htmldescription"].as_str())
                                        .unwrap_or("GDACS Afet")
                                        .chars()
                                        .take(72)
                                        .collect(),
                                    alert_level: props["alertlevel"]
                                        .as_str()
                                        .unwrap_or("GREEN")
                                        .to_uppercase(),
                                    lat,
                                    lon,
                                    updated: props["fromdate"].as_str().unwrap_or("-").to_string(),
                                });
                            }
                        }
                    }
                }
            }
        }

        // 2. NASA EONET v3 (Açık Doğal Olaylar: Yanardağ, Kasırga, Buzdağı, Yangın)
        if let Ok(resp) = eonet_res {
            if resp.status().is_success() {
                if let Ok(bytes) = crate::read_bytes_limited(resp, 4 * 1024 * 1024).await {
                    if let Ok(json) = serde_json::from_slice::<Value>(&bytes) {
                        if let Some(arr) = json["events"].as_array() {
                            for ev in arr.iter().take(30) {
                                let Some(geom) = ev["geometry"].as_array().and_then(|g| g.last())
                                else {
                                    continue;
                                };
                                let Some((lon, lat)) = extract_point_lon_lat(&geom["coordinates"]) else {
                                    continue;
                                };
                                let raw_cat = ev["categories"]
                                    .as_array()
                                    .and_then(|c| c.first())
                                    .and_then(|c| c["id"].as_str())
                                    .unwrap_or("event");
                                let cat = match raw_cat {
                                    "wildfires" => "YANGIN",
                                    "volcanoes" => "YANARDAG",
                                    "severeStorms" => "KASIRGA",
                                    "seaLakeIce" => "BUZDAGI",
                                    "floods" => "SEL",
                                    _ => "DOGAL",
                                };
                                events.push(NaturalEvent {
                                    id: ev["id"].as_str().unwrap_or("EONET").to_string(),
                                    source: "EONET".to_string(),
                                    category: cat.to_string(),
                                    title: ev["title"]
                                        .as_str()
                                        .unwrap_or("EONET Olayi")
                                        .chars()
                                        .take(72)
                                        .collect(),
                                    alert_level: if matches!(cat, "YANARDAG" | "KASIRGA") {
                                        "ORANGE".to_string()
                                    } else {
                                        "GREEN".to_string()
                                    },
                                    lat,
                                    lon,
                                    updated: geom["date"].as_str().unwrap_or("-").to_string(),
                                });
                            }
                        }
                    }
                }
            }
        }

        if events.is_empty() {
            anyhow::bail!("GDACS/EONET yanit vermedi");
        }
        Ok(events)
    }

    pub async fn fetch_strategic_metars(&self) -> anyhow::Result<Vec<MetarReport>> {
        // Türkiye, Doğu Akdeniz, Avrupa, Orta Doğu ve Küresel stratejik askeri/sivil meydanlar
        let stations = "LTFM,LTFJ,LTAC,LTBJ,LTAI,LTAG,LTAN,LTCC,LCRA,LGAV,LBSF,LROP,UKBB,LLBG,OJAI,OTHH,OMDB,OERK,EGLL,EDDF,LFPG,KJFK,RJTT";
        let url = format!(
            "https://aviationweather.gov/api/data/metar?ids={}&format=json",
            stations
        );
        let resp = self.http.get(&url).send().await?;
        if !resp.status().is_success() {
            anyhow::bail!("AviationWeather METAR HTTP {}", resp.status());
        }
        let bytes = crate::read_bytes_limited(resp, 2 * 1024 * 1024).await?;
        let json: Value = serde_json::from_slice(&bytes)?;
        let arr = json.as_array().cloned().unwrap_or_default();
        let mut out = Vec::new();
        for m in arr {
            let icao = m["icaoId"].as_str().unwrap_or("").trim().to_string();
            if icao.is_empty() {
                continue;
            }
            let lat = m["lat"].as_f64().filter(|v| v.is_finite() && v.abs() <= 90.0).unwrap_or(0.0);
            let lon = m["lon"].as_f64().filter(|v| v.is_finite() && v.abs() <= 180.0).unwrap_or(0.0);
            let flt_cat = m["fltCat"].as_str().unwrap_or("VFR").to_uppercase();
            let vis = m["visib"]
                .as_f64()
                .filter(|v| v.is_finite())
                .or_else(|| m["visib"].as_str().and_then(parse_metar_visibility));
            let wind_dir = m["wdir"]
                .as_u64()
                .or_else(|| m["wdir"].as_f64().filter(|v| v.is_finite() && *v >= 0.0).map(|v| v.round() as u64))
                .map(|v| v as u16);
            let wind_kts = m["wspd"]
                .as_u64()
                .or_else(|| m["wspd"].as_f64().filter(|v| v.is_finite() && *v >= 0.0).map(|v| v.round() as u64))
                .map(|v| v as u16);
            out.push(MetarReport {
                icao,
                name: m["name"].as_str().unwrap_or("-").to_string(),
                lat,
                lon,
                flight_cat: flt_cat,
                temp_c: m["temp"].as_f64().filter(|v| v.is_finite()),
                wind_dir,
                wind_kts,
                vis_sm: vis,
                raw_ob: m["rawOb"].as_str().unwrap_or("").to_string(),
            });
        }
        if out.is_empty() {
            anyhow::bail!("AviationWeather METAR bos yanit dondu");
        }
        Ok(out)
    }
}

/// GeoJSON Point (`[lon, lat]`) veya Polygon (`[[[lon, lat], ...]]`) koordinatlarından geçerli `(lon, lat)` çıkarır.
fn extract_point_lon_lat(val: &Value) -> Option<(f64, f64)> {
    let arr = val.as_array()?;
    if arr.len() >= 2 {
        if let (Some(lon), Some(lat)) = (arr[0].as_f64(), arr[1].as_f64()) {
            if lon.is_finite()
                && lat.is_finite()
                && lon.abs() <= 180.0
                && lat.abs() <= 90.0
                && !(lat == 0.0 && lon == 0.0)
            {
                return Some((lon, lat));
            }
            return None;
        }
    }
    // Polygon / MultiPoint durumunda ilk iç koordinat çiftini al
    for item in arr {
        if let Some(pair) = extract_point_lon_lat(item) {
            return Some(pair);
        }
    }
    None
}

fn parse_metar_visibility(raw: &str) -> Option<f64> {
    let s = raw.trim().trim_end_matches('+');
    if let Ok(v) = s.parse::<f64>() {
        return Some(v);
    }
    // "1/2" veya "1 1/2" kesirli görüş mesafesi
    let mut total = 0.0;
    let mut parsed_any = false;
    for part in s.split_whitespace() {
        if let Some((num_s, den_s)) = part.split_once('/') {
            if let (Ok(num), Ok(den)) = (num_s.parse::<f64>(), den_s.parse::<f64>()) {
                if den > 0.0 && num.is_finite() && den.is_finite() {
                    total += num / den;
                    parsed_any = true;
                }
            }
        } else if let Ok(v) = part.parse::<f64>() {
            if v.is_finite() {
                total += v;
                parsed_any = true;
            }
        }
    }
    if parsed_any {
        Some(total)
    } else {
        None
    }
}
