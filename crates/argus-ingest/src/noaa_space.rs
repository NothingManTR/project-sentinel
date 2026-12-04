use argus_core::types::SolarWeather;
use chrono::Utc;

pub struct NoaaSpaceClient {
    client: reqwest::Client,
}

impl Default for NoaaSpaceClient {
    fn default() -> Self {
        Self::new()
    }
}

impl NoaaSpaceClient {
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(8))
                .build()
                .unwrap_or_default(),
        }
    }

    /// NOAA SWPC Planetary K-Index ve GOES X-Ray Flare akışını canlı sorgular
    pub async fn fetch_space_weather(&self) -> anyhow::Result<SolarWeather> {
        let kp_url = "https://services.swpc.noaa.gov/products/noaa-planetary-k-index.json";
        let xray_url = "https://services.swpc.noaa.gov/json/goes/primary/xray-flares-latest.json";

        let (kp_res, xray_res) = tokio::join!(self.client.get(kp_url).send(), self.client.get(xray_url).send());

        let resp = kp_res?;
        if !resp.status().is_success() {
            anyhow::bail!("NOAA SWPC HTTP {}", resp.status());
        }

        let json: serde_json::Value = resp.json().await?;
        let kp = parse_latest_kp(&json)
            .ok_or_else(|| anyhow::anyhow!("NOAA SWPC Kp degeri ayristirilamadi"))?;

        // Gerçek GOES X-Ray Flare sınıfını çek
        let mut flare_class = "N/A".to_string();
        if let Ok(x_resp) = xray_res {
            if x_resp.status().is_success() {
                if let Ok(x_json) = x_resp.json::<serde_json::Value>().await {
                    if let Some(first) = x_json.as_array().and_then(|a| a.first()) {
                        let curr = first["current_class"].as_str().unwrap_or("");
                        let max_c = first["max_class"].as_str().unwrap_or("");
                        if !curr.is_empty() && !max_c.is_empty() {
                            flare_class = format!("{} (Max:{})", curr, max_c);
                        } else if !curr.is_empty() {
                            flare_class = curr.to_string();
                        }
                    }
                }
            }
        }

        let storm_level = if kp >= 9.0 {
            "G5 (ASIRI FIRTINA)".to_string()
        } else if kp >= 8.0 {
            "G4 (SIDDETLI FIRTINA)".to_string()
        } else if kp >= 7.0 {
            "G3 (GUCLU FIRTINA)".to_string()
        } else if kp >= 6.0 {
            "G2 (ORTA FIRTINA)".to_string()
        } else if kp >= 5.0 {
            "G1 (KUCUK FIRTINA)".to_string()
        } else {
            "G0 (SAKIN/NORMAL)".to_string()
        };

        Ok(SolarWeather {
            kp_index: kp,
            flare_class,
            storm_level,
            updated: Utc::now(),
        })
    }
}

fn parse_latest_kp(json: &serde_json::Value) -> Option<f64> {
    let arr = json.as_array()?;
    for row in arr.iter().rev() {
        let candidate = row
            .get(1)
            .or_else(|| row.get("Kp"))
            .or_else(|| row.get("kp_index"));
        if let Some(val) = candidate {
            let parsed = val
                .as_f64()
                .or_else(|| val.as_str().and_then(|s| s.trim().parse::<f64>().ok()));
            if let Some(kp) = parsed.filter(|v| v.is_finite() && (0.0..=9.5).contains(v)) {
                return Some(kp);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_latest_kp_formats_and_trailing_null() {
        let arr_fmt = serde_json::json!([
            ["time_tag", "Kp", "a_running", "station_count"],
            ["2026-11-20 12:00:00", "4.33", "32", "8"],
            ["2026-11-20 15:00:00", null, null, "0"]
        ]);
        assert_eq!(parse_latest_kp(&arr_fmt), Some(4.33));

        let obj_fmt = serde_json::json!([
            {"time_tag": "2026-11-20T15:00:00Z", "Kp": 5.67}
        ]);
        assert_eq!(parse_latest_kp(&obj_fmt), Some(5.67));
    }
}
