//! S-1: NGA Maritime Safety Information (MSI) — NAVAREA Askeri Atış/Tatbikat Poligonları,
//! ASAM Deniz Korsanlığı/Saldırı Olayları ve MODU Açık Deniz Platformları (%100 Ücretsiz, Sıfır Anahtar)

use argus_core::types::MaritimeWarning;
use serde_json::Value;
use std::time::Duration;

pub struct NgaMsiClient {
    http: reqwest::Client,
}

impl Default for NgaMsiClient {
    fn default() -> Self {
        Self::new()
    }
}

impl NgaMsiClient {
    pub fn new() -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(18))
            .user_agent("ProjectSentinel-OSINT/1.0")
            .build()
            .unwrap_or_default();
        Self { http }
    }

    pub async fn fetch_all(&self) -> anyhow::Result<Vec<MaritimeWarning>> {
        let (nav_res, asam_res, modu_res) =
            tokio::join!(self.fetch_navarea(), self.fetch_asam(), self.fetch_modu());
        let mut out = Vec::new();
        if let Ok(mut navs) = nav_res {
            out.append(&mut navs);
        }
        if let Ok(mut asams) = asam_res {
            out.append(&mut asams);
        }
        if let Ok(mut modus) = modu_res {
            out.append(&mut modus);
        }
        if out.is_empty() {
            anyhow::bail!("NGA MSI yanit vermedi veya kayit bulunamadi");
        }
        Ok(out)
    }

    async fn fetch_navarea(&self) -> anyhow::Result<Vec<MaritimeWarning>> {
        let url = "https://msi.nga.mil/api/publications/broadcast-warn?status=A&output=json";
        let resp = self.http.get(url).send().await?;
        if !resp.status().is_success() {
            anyhow::bail!("NGA NAVAREA HTTP {}", resp.status());
        }
        let json: Value = resp.json().await?;
        let arr = json
            .get("broadcast-warn")
            .and_then(|v| v.as_array())
            .or_else(|| json.as_array())
            .cloned()
            .unwrap_or_default();

        let mut results = Vec::new();
        for item in arr.iter().take(160) {
            let text = item["text"].as_str().unwrap_or("");
            let coords = extract_dms_coords(text);
            if coords.is_empty() {
                continue;
            }
            let (clat, clon) = centroid(&coords);
            let msg_num = item["msgNumber"].as_i64().unwrap_or(0);
            let msg_yr = item["msgYear"].as_i64().unwrap_or(0);
            let nav_area = item["navArea"].as_str().unwrap_or("NAV").to_string();
            let subreg = item["subregion"].as_str().unwrap_or("").to_string();
            let first_line = text
                .lines()
                .find(|l| !l.trim().is_empty())
                .unwrap_or("NAVAREA UYARISI")
                .trim();
            let summary = text
                .replace('\n', " ")
                .chars()
                .take(180)
                .collect::<String>();

            results.push(MaritimeWarning {
                id: format!("NAV-{}-{}-{}", nav_area, msg_yr, msg_num),
                kind: "NAVAREA".to_string(),
                area: if subreg.is_empty() {
                    format!("NAVAREA {}", nav_area)
                } else {
                    format!("NAVAREA {} ({})", nav_area, subreg)
                },
                title: first_line.chars().take(64).collect(),
                summary,
                center_lat: clat,
                center_lon: clon,
                polygon: coords,
                issued_at: item["issueDate"].as_str().unwrap_or("-").to_string(),
            });
            if results.len() >= 60 {
                break;
            }
        }
        Ok(results)
    }

    async fn fetch_asam(&self) -> anyhow::Result<Vec<MaritimeWarning>> {
        let url = "https://msi.nga.mil/api/publications/asam?output=json";
        let resp = self.http.get(url).send().await?;
        if !resp.status().is_success() {
            anyhow::bail!("NGA ASAM HTTP {}", resp.status());
        }
        let json: Value = resp.json().await?;
        let arr = json
            .get("asam")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();

        let mut results = Vec::new();
        for item in arr.iter().rev().take(40) {
            let lat = item["latitude"].as_f64().unwrap_or(0.0);
            let lon = item["longitude"].as_f64().unwrap_or(0.0);
            if !lat.is_finite()
                || !lon.is_finite()
                || lat.abs() > 90.0
                || lon.abs() > 180.0
                || (lat.abs() < 0.001 && lon.abs() < 0.001)
            {
                continue;
            }
            let reference = item["reference"].as_str().unwrap_or("ASAM").to_string();
            let host = item["hostility"].as_str().unwrap_or("DENIZ OLAYI");
            let victim = item["victim"].as_str().unwrap_or("-");
            let desc = item["description"].as_str().unwrap_or("");
            results.push(MaritimeWarning {
                id: format!("ASAM-{}", reference),
                kind: "ASAM".to_string(),
                area: item["subreg"].as_str().unwrap_or("DENIZ").to_string(),
                title: format!("{} ({})", host, victim).chars().take(64).collect(),
                summary: desc.chars().take(180).collect(),
                center_lat: lat,
                center_lon: lon,
                polygon: Vec::new(),
                issued_at: item["date"].as_str().unwrap_or("-").to_string(),
            });
        }
        Ok(results)
    }

    async fn fetch_modu(&self) -> anyhow::Result<Vec<MaritimeWarning>> {
        let url = "https://msi.nga.mil/api/publications/modu?output=json";
        let resp = self.http.get(url).send().await?;
        if !resp.status().is_success() {
            anyhow::bail!("NGA MODU HTTP {}", resp.status());
        }
        let json: Value = resp.json().await?;
        let arr = json
            .get("modu")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();

        let mut results = Vec::new();
        for item in arr.iter().take(35) {
            let lat = item["latitude"].as_f64().unwrap_or(0.0);
            let lon = item["longitude"].as_f64().unwrap_or(0.0);
            if !lat.is_finite()
                || !lon.is_finite()
                || lat.abs() > 90.0
                || lon.abs() > 180.0
                || (lat.abs() < 0.001 && lon.abs() < 0.001)
            {
                continue;
            }
            let name = item["name"].as_str().unwrap_or("MODU").to_string();
            results.push(MaritimeWarning {
                id: format!("MODU-{}", name),
                kind: "MODU".to_string(),
                area: item["subregion"].as_str().unwrap_or("OFFSHORE").to_string(),
                title: format!("RIG: {}", name),
                summary: item["specialStatus"]
                    .as_str()
                    .unwrap_or("Acik deniz sondaj/uretim platformu")
                    .chars()
                    .take(160)
                    .collect(),
                center_lat: lat,
                center_lon: lon,
                polygon: Vec::new(),
                issued_at: item["date"].as_str().unwrap_or("-").to_string(),
            });
        }
        Ok(results)
    }
}

/// NGA NAVAREA metnindeki "36-45.2N 028-12.5E" veya "36-45N 028-12E" koordinat çiftlerini (lon, lat) olarak çıkarır
pub fn extract_dms_coords(text: &str) -> Vec<(f64, f64)> {
    let tokens: Vec<&str> = text
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '(' | ')'))
        .filter(|s| !s.is_empty())
        .collect();
    let mut coords = Vec::new();
    let mut i = 0;
    while i + 1 < tokens.len() {
        let a = tokens[i].trim_end_matches('.');
        let b = tokens[i + 1].trim_end_matches('.');
        if let (Some(lat), Some(lon)) = (parse_nga_lat(a), parse_nga_lon(b)) {
            coords.push((lon, lat));
            i += 2;
        } else {
            i += 1;
        }
    }
    coords
}

fn parse_nga_lat(tok: &str) -> Option<f64> {
    let hemi = tok.chars().last()?;
    if hemi != 'N' && hemi != 'S' {
        return None;
    }
    let body = tok.strip_suffix(hemi)?;
    let deg = parse_dm_parts(body)?;
    if !(0.0..=90.0).contains(&deg) {
        return None;
    }
    Some(if hemi == 'S' { -deg } else { deg })
}

fn parse_nga_lon(tok: &str) -> Option<f64> {
    let hemi = tok.chars().last()?;
    if hemi != 'E' && hemi != 'W' {
        return None;
    }
    let body = tok.strip_suffix(hemi)?;
    let deg = parse_dm_parts(body)?;
    if !(0.0..=180.0).contains(&deg) {
        return None;
    }
    Some(if hemi == 'W' { -deg } else { deg })
}

fn parse_dm_parts(body: &str) -> Option<f64> {
    let mut parts = body.split('-');
    let d: f64 = parts.next()?.parse().ok()?;
    let m: f64 = parts.next()?.parse().ok()?;
    let s: f64 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0.0);
    if !(0.0..60.0).contains(&m) || !(0.0..60.0).contains(&s) {
        return None;
    }
    Some(d + m / 60.0 + s / 3600.0)
}

fn centroid(pts: &[(f64, f64)]) -> (f64, f64) {
    if pts.is_empty() {
        return (0.0, 0.0);
    }
    let slice = if pts.len() > 3 && pts.first() == pts.last() {
        &pts[..pts.len() - 1]
    } else {
        pts
    };
    let n = slice.len() as f64;
    let sum_lon: f64 = slice.iter().map(|p| p.0).sum();
    let sum_lat: f64 = slice.iter().map(|p| p.1).sum();
    (sum_lat / n, sum_lon / n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_nga_navarea_polygon_coords() {
        let sample = "EASTERN MEDITERRANEAN. GUNNERY EXERCISES IN AREA BOUND BY \
            36-30.0N 028-15.0E, 36-30.0N 029-45.0E, 35-30.0N 029-45.0E, 35-30.0N 028-15.0E.";
        let pts = extract_dms_coords(sample);
        assert_eq!(pts.len(), 4);
        assert!((pts[0].0 - 28.25).abs() < 1e-4);
        assert!((pts[0].1 - 36.5).abs() < 1e-4);
        assert!((pts[2].1 - 35.5).abs() < 1e-4);
    }
}
