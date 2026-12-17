//! Sentinel v3 — Sıfır-Anahtar Makro & Piyasa Jeopolitik Radarı + WHO/ReliefWeb İnsani Uyarılar
//! (Crucix `apis/sources/yfinance.mjs`, `who.mjs`, `reliefweb.mjs`, `fred.mjs` esinli)

use crate::read_text_limited;
use anyhow::Result;
use argus_core::types::{HealthAlertItem, MacroQuote, ThreatSeverity};
use reqwest::Client;
use serde_json::Value;
use std::time::Duration;

const YAHOO_SYMBOLS: &[(&str, &str, &str)] = &[
    ("BZ=F", "Brent Crude", "COMMODITY"),
    ("CL=F", "WTI Crude", "COMMODITY"),
    ("NG=F", "Natural Gas", "COMMODITY"),
    ("GC=F", "Gold", "COMMODITY"),
    ("SI=F", "Silver", "COMMODITY"),
    ("^VIX", "VIX Fear Index", "VOLATILITY"),
    ("^GSPC", "S&P 500", "INDEX"),
    ("TLT", "20Y+ Treasury", "RATES"),
    ("HYG", "High-Yield Credit", "RATES"),
    ("DX-Y.NYB", "US Dollar Index", "RATES"),
    ("BTC-USD", "Bitcoin", "CRYPTO"),
    ("ETH-USD", "Ethereum", "CRYPTO"),
];

pub fn parse_yahoo_chart_json(
    symbol: &str,
    default_name: &str,
    category: &str,
    val: &Value,
) -> Option<MacroQuote> {
    let result = val.get("chart")?.get("result")?.as_array()?.first()?;
    let meta = result.get("meta")?;
    let closes_arr = result
        .get("indicators")
        .and_then(|i| i.get("quote"))
        .and_then(|q| q.as_array())
        .and_then(|a| a.first())
        .and_then(|q0| q0.get("close"))
        .and_then(|c| c.as_array());

    let history: Vec<f64> = closes_arr
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_f64())
                .filter(|v| v.is_finite())
                .map(|v| (v * 100.0).round() / 100.0)
                .collect()
        })
        .unwrap_or_default();

    let price = meta
        .get("regularMarketPrice")
        .and_then(|v| v.as_f64())
        .or_else(|| history.last().copied())?;
    let prev_close = meta
        .get("chartPreviousClose")
        .or_else(|| meta.get("previousClose"))
        .and_then(|v| v.as_f64())
        .or_else(|| {
            if history.len() >= 2 {
                Some(history[history.len() - 2])
            } else {
                Some(price)
            }
        })
        .unwrap_or(price);

    let change_pct = if prev_close.abs() > 1e-9 {
        ((price - prev_close) / prev_close) * 100.0
    } else {
        0.0
    };

    Some(MacroQuote {
        symbol: symbol.to_string(),
        name: default_name.to_string(),
        category: category.to_string(),
        price: (price * 100.0).round() / 100.0,
        prev_close: (prev_close * 100.0).round() / 100.0,
        change_pct: (change_pct * 100.0).round() / 100.0,
        currency: meta
            .get("currency")
            .and_then(|v| v.as_str())
            .unwrap_or("USD")
            .to_string(),
        history,
    })
}

pub fn parse_reliefweb_json(val: &Value) -> Vec<HealthAlertItem> {
    let mut out = Vec::new();
    let Some(data) = val.get("data").and_then(|v| v.as_array()) else {
        return out;
    };
    for item in data.iter().take(15) {
        let fields = match item.get("fields") {
            Some(f) => f,
            None => continue,
        };
        let title = fields
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        if title.is_empty() {
            continue;
        }
        let region = fields
            .get("country")
            .and_then(|v| v.as_array())
            .and_then(|a| a.first())
            .and_then(|c| c.get("name"))
            .and_then(|v| v.as_str())
            .unwrap_or("Global")
            .to_string();
        let status = fields
            .get("status")
            .and_then(|v| v.as_str())
            .unwrap_or("ongoing");
        let published_at = fields
            .get("date")
            .and_then(|d| d.get("created"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .chars()
            .take(10)
            .collect();
        let link = fields
            .get("url")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let severity = if status.eq_ignore_ascii_case("alert") {
            ThreatSeverity::Critical
        } else {
            ThreatSeverity::Warning
        };
        out.push(HealthAlertItem {
            source: "ReliefWeb".to_string(),
            title,
            region,
            published_at,
            link,
            severity,
        });
    }
    out
}

pub struct MarketsClient {
    http: Client,
}

impl Default for MarketsClient {
    fn default() -> Self {
        Self::new()
    }
}

impl MarketsClient {
    pub fn new() -> Self {
        let http = Client::builder()
            .user_agent("Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 ProjectSentinel/3.0")
            .timeout(Duration::from_secs(10))
            .build()
            .unwrap_or_else(|_| Client::new());
        Self { http }
    }

    pub async fn fetch_all_quotes(&self, fred_key: Option<&str>) -> Vec<MacroQuote> {
        let mut quotes = Vec::with_capacity(YAHOO_SYMBOLS.len() + 2);
        let mut handles = Vec::new();
        for &(sym, name, cat) in YAHOO_SYMBOLS {
            let client = self.http.clone();
            handles.push(tokio::spawn(async move {
                let encoded = sym.replace('^', "%5E").replace('=', "%3D");
                let url = format!(
                    "https://query1.finance.yahoo.com/v8/finance/chart/{}?range=5d&interval=1d&includePrePost=false",
                    encoded
                );
                let resp = client.get(&url).send().await.ok()?;
                if !resp.status().is_success() {
                    return None;
                }
                let text = read_text_limited(resp, 256_000).await.ok()?;
                let json: Value = serde_json::from_str(&text).ok()?;
                parse_yahoo_chart_json(sym, name, cat, &json)
            }));
        }
        for h in handles {
            if let Ok(Some(q)) = h.await {
                quotes.push(q);
            }
        }

        // Opsiyonel FRED makro serileri (10Y-2Y getiri eğrisi & HY Spread)
        if let Some(key) = fred_key {
            for (series_id, name) in [("T10Y2Y", "FRED 10Y-2Y Spread"), ("BAMLH0A0HYM2", "FRED HY Spread")] {
                if let Ok(Some(q)) = self.fetch_fred_series(series_id, name, key).await {
                    quotes.push(q);
                }
            }
        }
        quotes
    }

    async fn fetch_fred_series(
        &self,
        series_id: &str,
        name: &str,
        api_key: &str,
    ) -> Result<Option<MacroQuote>> {
        let url = format!(
            "https://api.stlouisfed.org/fred/series/observations?series_id={}&api_key={}&file_type=json&sort_order=desc&limit=5",
            series_id, api_key
        );
        let resp = self.http.get(&url).send().await?;
        if !resp.status().is_success() {
            return Ok(None);
        }
        let text = read_text_limited(resp, 128_000).await?;
        let val: Value = serde_json::from_str(&text)?;
        let vals: Vec<f64> = val
            .get("observations")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|o| o.get("value").and_then(|v| v.as_str()))
                    .filter_map(|s| s.parse::<f64>().ok())
                    .filter(|v| v.is_finite())
                    .collect()
            })
            .unwrap_or_default();
        let Some(&latest) = vals.first() else {
            return Ok(None);
        };
        let prev = vals.get(1).copied().unwrap_or(latest);
        let pct = if prev.abs() > 1e-6 {
            ((latest - prev) / prev.abs()) * 100.0
        } else {
            0.0
        };
        let mut hist = vals;
        hist.reverse();
        Ok(Some(MacroQuote {
            symbol: series_id.to_string(),
            name: name.to_string(),
            category: "FRED".to_string(),
            price: (latest * 100.0).round() / 100.0,
            prev_close: (prev * 100.0).round() / 100.0,
            change_pct: (pct * 100.0).round() / 100.0,
            currency: "%".to_string(),
            history: hist,
        }))
    }

    pub async fn fetch_humanitarian_alerts(&self) -> Vec<HealthAlertItem> {
        let mut out = Vec::new();
        // 1. ReliefWeb Disasters (Zero-Key)
        let rw_url = "https://api.reliefweb.int/v1/disasters?appname=project-sentinel&limit=10&sort[]=date:desc&fields[include][]=name&fields[include][]=status&fields[include][]=country.name&fields[include][]=date.created&fields[include][]=url";
        if let Ok(resp) = self.http.get(rw_url).send().await {
            if resp.status().is_success() {
                if let Ok(txt) = read_text_limited(resp, 256_000).await {
                    if let Ok(val) = serde_json::from_str::<Value>(&txt) {
                        out.extend(parse_reliefweb_json(&val));
                    }
                }
            }
        }
        // 2. WHO Disease Outbreak News API (Zero-Key)
        let who_url = "https://www.who.int/api/news/diseaseoutbreaknews?$top=8&$orderby=PublicationDate%20desc";
        if let Ok(resp) = self.http.get(who_url).send().await {
            if resp.status().is_success() {
                if let Ok(txt) = read_text_limited(resp, 256_000).await {
                    if let Ok(val) = serde_json::from_str::<Value>(&txt) {
                        if let Some(arr) = val.get("value").and_then(|v| v.as_array()) {
                            for item in arr.iter().take(8) {
                                let title = item
                                    .get("Title")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("")
                                    .trim()
                                    .to_string();
                                if title.is_empty() {
                                    continue;
                                }
                                let date = item
                                    .get("PublicationDate")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("")
                                    .chars()
                                    .take(10)
                                    .collect();
                                out.push(HealthAlertItem {
                                    source: "WHO-DON".to_string(),
                                    title,
                                    region: "Global Health".to_string(),
                                    published_at: date,
                                    link: "https://www.who.int/emergencies/disease-outbreak-news"
                                        .to_string(),
                                    severity: ThreatSeverity::Advisory,
                                });
                            }
                        }
                    }
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_yahoo_and_reliefweb_fixtures() {
        let yf = serde_json::json!({
            "chart": {
                "result": [{
                    "meta": { "regularMarketPrice": 84.52, "chartPreviousClose": 80.50, "currency": "USD" },
                    "indicators": { "quote": [{ "close": [79.1, 80.5, 84.52] }] }
                }]
            }
        });
        let q = parse_yahoo_chart_json("BZ=F", "Brent Crude", "COMMODITY", &yf).expect("quote");
        assert_eq!(q.symbol, "BZ=F");
        assert!((q.price - 84.52).abs() < 0.01);
        assert!(q.change_pct > 4.9);
        assert_eq!(q.history.len(), 3);

        let rw = serde_json::json!({
            "data": [{
                "fields": {
                    "name": "Eastern Med Floods",
                    "status": "alert",
                    "country": [{"name": "Turkey"}],
                    "date": {"created": "2026-12-07T10:00:00+00:00"},
                    "url": "https://reliefweb.int/disaster/1"
                }
            }]
        });
        let alerts = parse_reliefweb_json(&rw);
        assert_eq!(alerts.len(), 1);
        assert_eq!(alerts[0].severity, ThreatSeverity::Critical);
        assert_eq!(alerts[0].region, "Turkey");
    }
}
