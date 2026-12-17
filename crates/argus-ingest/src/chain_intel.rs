//! Sentinel v3 — Kripto Cüzdan İstihbaratı & OFAC SDN Çapraz Kontrol (OSIRIS `chainIntel.ts` esinli)
//! - BTC: `blockstream.info` Esplora API (sıfır-anahtar)
//! - ETH: `eth.blockscout.com` v2 API (sıfır-anahtar)
//! - OFAC SDN: `0xB10C/ofac-sanctioned-digital-currency-addresses` yerel 24sa önbellekli çapraz kontrol

use crate::read_text_limited;
use anyhow::Result;
use argus_core::ontology::{EntityKind, LinkKind, TacticalOntology};
use argus_core::types::CryptoWalletReport;
use chrono::Utc;
use reqwest::Client;
use serde_json::Value;
use std::collections::HashSet;
use std::path::PathBuf;
use std::time::Duration;

const OFAC_BTC_LIST_URL: &str = "https://raw.githubusercontent.com/0xB10C/ofac-sanctioned-digital-currency-addresses/lists/sanctioned_addresses_XBT.txt";
const OFAC_ETH_LIST_URL: &str = "https://raw.githubusercontent.com/0xB10C/ofac-sanctioned-digital-currency-addresses/lists/sanctioned_addresses_ETH.txt";

pub fn ofac_crypto_cache_path() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_CACHE_HOME") {
        let t = xdg.trim();
        if !t.is_empty() {
            return PathBuf::from(t)
                .join("argus-osint")
                .join("ofac_crypto_sdn.txt");
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        let t = home.trim();
        if !t.is_empty() {
            return PathBuf::from(t).join(".cache/argus-osint/ofac_crypto_sdn.txt");
        }
    }
    PathBuf::from("ofac_crypto_sdn.txt")
}

/// Adresin BTC mi ETH mi olduğunu otomatik algılar.
pub fn detect_wallet_chain(input: &str) -> Option<&'static str> {
    let s = input.trim();
    if s.starts_with("0x")
        && s.len() == 42
        && s[2..].chars().all(|c| c.is_ascii_hexdigit())
    {
        return Some("ETH");
    }
    let is_bech32 = (s.starts_with("bc1") || s.starts_with("BC1"))
        && (26..=64).contains(&s.len())
        && s.chars().all(|c| c.is_ascii_alphanumeric());
    let is_base58 = (s.starts_with('1') || s.starts_with('3'))
        && (26..=35).contains(&s.len())
        && s.chars().all(|c| c.is_ascii_alphanumeric());
    if is_bech32 || is_base58 {
        return Some("BTC");
    }
    None
}

pub fn load_cached_ofac_crypto_set() -> HashSet<String> {
    let path = ofac_crypto_cache_path();
    let Ok(raw) = std::fs::read_to_string(&path) else {
        return HashSet::new();
    };
    raw.lines()
        .map(|l| l.trim().to_lowercase())
        .filter(|l| l.len() >= 20 && !l.starts_with('#'))
        .collect()
}

/// 24 saatlik yerel önbellekli OFAC SDN kripto adres listesini (BTC + ETH) indirir veya diskten yükler.
pub async fn fetch_or_load_ofac_crypto_set() -> HashSet<String> {
    let path = ofac_crypto_cache_path();
    if let Ok(meta) = std::fs::metadata(&path) {
        if let Ok(modified) = meta.modified() {
            if modified.elapsed().unwrap_or(Duration::MAX) < Duration::from_secs(24 * 3600) {
                let cached = load_cached_ofac_crypto_set();
                if !cached.is_empty() {
                    return cached;
                }
            }
        }
    }

    let client = Client::builder()
        .user_agent("ProjectSentinel/3.0")
        .timeout(Duration::from_secs(12))
        .build()
        .unwrap_or_else(|_| Client::new());

    let mut set = HashSet::new();
    for url in [OFAC_BTC_LIST_URL, OFAC_ETH_LIST_URL] {
        if let Ok(resp) = client.get(url).send().await {
            if resp.status().is_success() {
                if let Ok(txt) = read_text_limited(resp, 512_000).await {
                    for line in txt.lines() {
                        let clean = line.trim().to_lowercase();
                        if clean.len() >= 20 && !clean.starts_with('#') {
                            set.insert(clean);
                        }
                    }
                }
            }
        }
    }

    if !set.is_empty() {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let mut sorted: Vec<&str> = set.iter().map(String::as_str).collect();
        sorted.sort_unstable();
        let _ = std::fs::write(&path, sorted.join("\n"));
    }
    set
}

pub fn parse_blockstream_btc(
    address: &str,
    addr_json: &Value,
    txs_json: Option<&Value>,
    ofac_set: &HashSet<String>,
) -> CryptoWalletReport {
    let cs = addr_json.get("chain_stats");
    let funded = cs
        .and_then(|c| c.get("funded_txo_sum"))
        .and_then(|v| v.as_u64())
        .unwrap_or(0);
    let spent = cs
        .and_then(|c| c.get("spent_txo_sum"))
        .and_then(|v| v.as_u64())
        .unwrap_or(0);
    let tx_count = cs
        .and_then(|c| c.get("tx_count"))
        .and_then(|v| v.as_u64())
        .unwrap_or(0);

    let total_received = funded as f64 / 1e8;
    let total_sent = spent as f64 / 1e8;
    let balance_native = (funded.saturating_sub(spent)) as f64 / 1e8;

    let recent_txs = txs_json
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .take(5)
                .filter_map(|tx| {
                    let txid = tx.get("txid")?.as_str()?;
                    let confirmed = tx
                        .get("status")
                        .and_then(|s| s.get("confirmed"))
                        .and_then(|b| b.as_bool())
                        .unwrap_or(false);
                    let short_tx: String = txid.chars().take(14).collect();
                    Some(format!(
                        "{}.. [{}]",
                        short_tx,
                        if confirmed { "CONF" } else { "MEMPOOL" }
                    ))
                })
                .collect()
        })
        .unwrap_or_default();

    let ofac_sanctioned = ofac_set.contains(&address.trim().to_lowercase());
    CryptoWalletReport {
        chain: "BTC".to_string(),
        address: address.trim().to_string(),
        balance_native,
        tx_count,
        total_received,
        total_sent,
        recent_txs,
        ofac_sanctioned,
        ofac_note: if ofac_sanctioned {
            Some("US OFAC SDN Sanctioned Digital Currency Address".to_string())
        } else {
            None
        },
        checked_at: Utc::now(),
    }
}

pub fn parse_blockscout_eth(
    address: &str,
    addr_json: &Value,
    ofac_set: &HashSet<String>,
) -> CryptoWalletReport {
    let wei_str = addr_json
        .get("coin_balance")
        .and_then(|v| v.as_str())
        .unwrap_or("0");
    let balance_native = wei_str.parse::<f64>().unwrap_or(0.0) / 1e18;
    let is_contract = addr_json
        .get("is_contract")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let tx_count = addr_json
        .get("transactions_count")
        .and_then(|v| v.as_u64())
        .or_else(|| {
            addr_json
                .get("tx_count")
                .and_then(|v| v.as_str())
                .and_then(|s| s.parse::<u64>().ok())
        })
        .unwrap_or(0);

    let mut recent_txs = Vec::new();
    if is_contract {
        if let Some(name) = addr_json.get("name").and_then(|v| v.as_str()) {
            recent_txs.push(format!("Contract: {}", name));
        } else {
            recent_txs.push("Smart Contract Address".to_string());
        }
    }

    let ofac_sanctioned = ofac_set.contains(&address.trim().to_lowercase());
    CryptoWalletReport {
        chain: "ETH".to_string(),
        address: address.trim().to_string(),
        balance_native,
        tx_count,
        total_received: 0.0,
        total_sent: 0.0,
        recent_txs,
        ofac_sanctioned,
        ofac_note: if ofac_sanctioned {
            Some("US OFAC SDN Sanctioned Digital Currency Address".to_string())
        } else {
            None
        },
        checked_at: Utc::now(),
    }
}

/// BTC veya ETH cüzdanını sıfır-anahtarlı gezgin API'lerinden sorgular ve OFAC SDN ile çapraz kontrol eder.
pub async fn trace_crypto_wallet(
    address: &str,
    ofac_set: &HashSet<String>,
) -> Result<CryptoWalletReport> {
    let clean = address.trim();
    let chain = detect_wallet_chain(clean)
        .ok_or_else(|| anyhow::anyhow!("Desteklenmeyen cuzdan formati (BTC/ETH bekleniyor)"))?;

    let client = Client::builder()
        .user_agent("ProjectSentinel/3.0")
        .timeout(Duration::from_secs(12))
        .build()
        .unwrap_or_else(|_| Client::new());

    if chain == "BTC" {
        let info_url = format!("https://blockstream.info/api/address/{}", clean);
        let resp = client.get(&info_url).send().await?;
        if !resp.status().is_success() {
            anyhow::bail!("Blockstream HTTP {}", resp.status());
        }
        let info_txt = read_text_limited(resp, 128_000).await?;
        let info_json: Value = serde_json::from_str(&info_txt)?;

        let txs_url = format!("https://blockstream.info/api/address/{}/txs", clean);
        let txs_json = if let Ok(r) = client.get(&txs_url).send().await {
            if r.status().is_success() {
                read_text_limited(r, 256_000)
                    .await
                    .ok()
                    .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            } else {
                None
            }
        } else {
            None
        };
        Ok(parse_blockstream_btc(clean, &info_json, txs_json.as_ref(), ofac_set))
    } else {
        let info_url = format!("https://eth.blockscout.com/api/v2/addresses/{}", clean);
        let resp = client.get(&info_url).send().await?;
        if !resp.status().is_success() {
            anyhow::bail!("Blockscout HTTP {}", resp.status());
        }
        let info_txt = read_text_limited(resp, 256_000).await?;
        let info_json: Value = serde_json::from_str(&info_txt)?;
        Ok(parse_blockscout_eth(clean, &info_json, ofac_set))
    }
}

pub fn inject_wallet_into_ontology(
    ontology: &mut TacticalOntology,
    report: &CryptoWalletReport,
) {
    let node_id = format!("wallet:{}:{}", report.chain, report.address);
    let head: String = report.address.chars().take(8).collect();
    let tail: String = report
        .address
        .chars()
        .rev()
        .take(4)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    let label = format!("{} {}..{}", report.chain, head, tail);
    let subtitle = format!(
        "{:.4} {} | {} tx{}",
        report.balance_native,
        report.chain,
        report.tx_count,
        if report.ofac_sanctioned { " [OFAC SDN]" } else { "" }
    );
    ontology.upsert_node(
        &node_id,
        EntityKind::CyberAsset,
        &label,
        &subtitle,
        None,
        report.ofac_sanctioned,
        "ChainIntel",
        0.95,
    );
    if report.ofac_sanctioned {
        ontology.upsert_node(
            "sanction:OFAC-CRYPTO",
            EntityKind::Organization,
            "US OFAC SDN (Crypto)",
            "Sanctioned Digital Currency Watchlist",
            None,
            true,
            "OFAC-SDN",
            0.99,
        );
        ontology.upsert_link(
            &node_id,
            "sanction:OFAC-CRYPTO",
            LinkKind::SanctionedMatch,
            "OFAC SDN Wallet Match",
            "0xB10C/OFAC",
            0.99,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_wallet_detection_parsing_and_ofac_flag() {
        assert_eq!(
            detect_wallet_chain("0x8589427373D6D84E98730D7795D8f6f8731FDA16"),
            Some("ETH")
        );
        assert_eq!(
            detect_wallet_chain("1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa"),
            Some("BTC")
        );
        assert_eq!(detect_wallet_chain("example.com"), None);

        let mut ofac = HashSet::new();
        ofac.insert("0x8589427373d6d84e98730d7795d8f6f8731fda16".to_string());

        let eth_json = serde_json::json!({
            "coin_balance": "2500000000000000000",
            "is_contract": true,
            "name": "TornadoCash",
            "transactions_count": 420
        });
        let rep = parse_blockscout_eth("0x8589427373D6D84E98730D7795D8f6f8731FDA16", &eth_json, &ofac);
        assert!(rep.ofac_sanctioned);
        assert!((rep.balance_native - 2.5).abs() < 1e-6);
        assert_eq!(rep.tx_count, 420);

        let btc_json = serde_json::json!({
            "chain_stats": { "funded_txo_sum": 500_000_000u64, "spent_txo_sum": 200_000_000u64, "tx_count": 12 }
        });
        let brep = parse_blockstream_btc("1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa", &btc_json, None, &ofac);
        assert!(!brep.ofac_sanctioned);
        assert!((brep.balance_native - 3.0).abs() < 1e-6);
    }
}
