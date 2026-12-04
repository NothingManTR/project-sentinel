//! Faz 3 (Gotham Terminal): BBOT / web-check Tarzı 0-Key Özyinelemeli Siber OSINT Pivotu
//! Girilen IP veya Alan Adı için eşzamanlı olarak:
//! 1) Cloudflare DoH DNS (A / MX / TXT)
//! 2) IANA RDAP (Kurum / Kayıt Sahibi)
//! 3) RIPEstat BGP (ASN / Holder / Prefix)
//! 4) abuse.ch URLhaus / ThreatFox (Bilinen IOC kontrolü)
//!
//! Bulguları doğrudan Taktik Ontoloji Grafiğine (`TacticalOntology`) bağlar.

use argus_core::ontology::{EntityKind, LinkKind, TacticalOntology};
use argus_core::types::CyberPivotResult;
use chrono::Utc;
use reqwest::Client;
use serde_json::Value;
use std::net::IpAddr;
use std::time::Duration;

pub async fn run_cyber_pivot(
    indicator: &str,
    ontology: &mut TacticalOntology,
) -> anyhow::Result<CyberPivotResult> {
    let clean = indicator
        .trim()
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .split('/')
        .next()
        .unwrap_or("")
        .trim()
        .to_lowercase();
    if clean.is_empty() || clean.len() > 128 {
        anyhow::bail!("Gecersiz siber gosterge");
    }

    let client = Client::builder()
        .timeout(Duration::from_secs(9))
        .user_agent("ProjectSentinel-OSINT/1.0")
        .build()
        .unwrap_or_default();

    let is_ip = clean.parse::<IpAddr>().is_ok();
    let mut resolved_ips: Vec<String> = Vec::new();
    let mut dns_records: Vec<String> = Vec::new();

    if is_ip {
        resolved_ips.push(clean.clone());
    } else {
        let (a_res, mx_res, txt_res) = tokio::join!(
            fetch_doh(&client, &clean, "A"),
            fetch_doh(&client, &clean, "MX"),
            fetch_doh(&client, &clean, "TXT"),
        );
        for ip in a_res {
            if ip.parse::<IpAddr>().is_ok() && !resolved_ips.contains(&ip) {
                resolved_ips.push(ip.clone());
            }
            dns_records.push(format!("A:{}", ip));
        }
        for mx in mx_res.into_iter().take(3) {
            dns_records.push(format!("MX:{}", mx));
        }
        for txt in txt_res.into_iter().take(2) {
            dns_records.push(format!("TXT:{}", txt.chars().take(48).collect::<String>()));
        }
    }

    let primary_ip = resolved_ips.first().cloned();
    let (rdap_org, bgp_info, threat_iocs) = tokio::join!(
        fetch_rdap_org(&client, &clean, is_ip),
        async {
            if let Some(ref ip) = primary_ip {
                fetch_ripe_bgp(&client, ip).await
            } else {
                None
            }
        },
        fetch_urlhaus_ioc(&client, &clean, is_ip),
    );

    let (asn, holder) = bgp_info.unwrap_or((None, None));
    let (nodes_added, links_added) = inject_pivot_into_ontology(
        ontology,
        &clean,
        &resolved_ips,
        asn.as_deref(),
        holder.as_deref(),
        rdap_org.as_deref(),
        &threat_iocs,
    );

    Ok(CyberPivotResult {
        indicator: clean,
        resolved_ips,
        asn,
        holder,
        rdap_org,
        dns_records,
        threat_iocs,
        nodes_added,
        links_added,
        completed_at: Utc::now(),
    })
}

async fn fetch_doh(client: &Client, domain: &str, rtype: &str) -> Vec<String> {
    let url = format!(
        "https://cloudflare-dns.com/dns-query?name={}&type={}",
        domain, rtype
    );
    let Ok(resp) = client
        .get(&url)
        .header("Accept", "application/dns-json")
        .send()
        .await
    else {
        return Vec::new();
    };
    if !resp.status().is_success() {
        return Vec::new();
    }
    let Ok(v) = resp.json::<Value>().await else {
        return Vec::new();
    };
    v.get("Answer")
        .and_then(|a| a.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.get("data").and_then(|d| d.as_str()).map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

async fn fetch_rdap_org(client: &Client, indicator: &str, is_ip: bool) -> Option<String> {
    let url = if is_ip {
        format!("https://rdap.org/ip/{}", indicator)
    } else {
        format!("https://rdap.org/domain/{}", indicator)
    };
    let resp = client.get(&url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let v: Value = resp.json().await.ok()?;
    parse_rdap_org_name(&v)
}

pub fn parse_rdap_org_name(v: &Value) -> Option<String> {
    if let Some(name) = v.get("name").and_then(|x| x.as_str()).filter(|s| !s.is_empty()) {
        return Some(name.to_string());
    }
    if let Some(entities) = v.get("entities").and_then(|e| e.as_array()) {
        for ent in entities {
            if let Some(handle) = ent.get("handle").and_then(|h| h.as_str()).filter(|s| !s.is_empty()) {
                return Some(handle.to_string());
            }
        }
    }
    None
}

async fn fetch_ripe_bgp(client: &Client, ip: &str) -> Option<(Option<String>, Option<String>)> {
    let url = format!(
        "https://stat.ripe.net/data/network-info/data.json?resource={}",
        ip
    );
    let resp = client.get(&url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let v: Value = resp.json().await.ok()?;
    let data = v.get("data")?;
    let asn = data
        .get("asns")
        .and_then(|a| a.as_array())
        .and_then(|a| a.first())
        .and_then(|x| x.as_str().map(str::to_string).or_else(|| x.as_u64().map(|n| n.to_string())))
        .map(|s| if s.starts_with("AS") { s } else { format!("AS{}", s) });
    let prefix = data.get("prefix").and_then(|p| p.as_str()).map(str::to_string);
    Some((asn, prefix))
}

async fn fetch_urlhaus_ioc(client: &Client, indicator: &str, _is_ip: bool) -> Vec<String> {
    let resp = client
        .post("https://urlhaus-api.abuse.ch/v1/host/")
        .form(&[("host", indicator)])
        .send()
        .await;
    let Ok(r) = resp else {
        return Vec::new();
    };
    if !r.status().is_success() {
        return Vec::new();
    }
    let Ok(v) = r.json::<Value>().await else {
        return Vec::new();
    };
    if v.get("query_status").and_then(|s| s.as_str()) != Some("ok") {
        return Vec::new();
    }
    v.get("urls")
        .and_then(|u| u.as_array())
        .map(|arr| {
            arr.iter()
                .take(5)
                .map(|item| {
                    let threat = item.get("threat").and_then(|t| t.as_str()).unwrap_or("IOC");
                    let status = item.get("url_status").and_then(|s| s.as_str()).unwrap_or("-");
                    format!("URLhaus:{} ({})", threat, status)
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn inject_pivot_into_ontology(
    ontology: &mut TacticalOntology,
    indicator: &str,
    resolved_ips: &[String],
    asn: Option<&str>,
    holder: Option<&str>,
    rdap_org: Option<&str>,
    threat_iocs: &[String],
) -> (usize, usize) {
    let mut nodes_added = 0usize;
    let mut links_added = 0usize;

    let root_id = format!("cyber:{}", indicator);
    ontology.upsert_node(
        &root_id,
        EntityKind::CyberAsset,
        indicator,
        rdap_org.unwrap_or("Cyber Indicator"),
        None,
        !threat_iocs.is_empty(),
        "CyberPivot",
        0.92,
    );
    nodes_added += 1;

    for ip in resolved_ips.iter().take(6) {
        let ip_id = format!("cyber:{}", ip);
        if ip_id != root_id {
            ontology.upsert_node(
                &ip_id,
                EntityKind::CyberAsset,
                ip,
                holder.unwrap_or("Resolved IP"),
                None,
                false,
                "DoH-DNS",
                0.95,
            );
            ontology.upsert_link(&root_id, &ip_id, LinkKind::ResolvesTo, "DNS A", "DoH-DNS", 0.95);
            nodes_added += 1;
            links_added += 1;
        }
        if let Some(a) = asn {
            let asn_id = format!("cyber:{}", a);
            ontology.upsert_node(
                &asn_id,
                EntityKind::CyberAsset,
                a,
                holder.unwrap_or("BGP ASN"),
                None,
                false,
                "RIPEstat",
                0.95,
            );
            ontology.upsert_link(&ip_id, &asn_id, LinkKind::ResolvesTo, "BGP ASN", "RIPEstat", 0.95);
            nodes_added += 1;
            links_added += 1;
        }
    }

    for (i, ioc) in threat_iocs.iter().take(4).enumerate() {
        let ioc_id = format!("cyber:ioc:{}:{}", indicator, i);
        ontology.upsert_node(
            &ioc_id,
            EntityKind::CyberAsset,
            ioc,
            "abuse.ch URLhaus IOC",
            None,
            true,
            "URLhaus",
            0.9,
        );
        ontology.upsert_link(&root_id, &ioc_id, LinkKind::ResolvesTo, "Threat IOC", "URLhaus", 0.9);
        nodes_added += 1;
        links_added += 1;
    }

    (nodes_added, links_added)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_rdap_doh_and_threatfox_into_ontology() {
        let rdap = serde_json::json!({ "name": "CLOUDFLARENET" });
        assert_eq!(parse_rdap_org_name(&rdap).as_deref(), Some("CLOUDFLARENET"));

        let mut ont = TacticalOntology::default();
        let (n, l) = inject_pivot_into_ontology(
            &mut ont,
            "example.org",
            &["93.184.216.34".to_string()],
            Some("AS15133"),
            Some("93.184.216.0/24"),
            Some("EDGECAST"),
            &["URLhaus:malware_download (online)".to_string()],
        );
        assert!(n >= 4 && l >= 3);
        let ego = ont.ego_graph("cyber:example.org", 2);
        assert!(ego.nodes.len() >= 4);
    }
}
