//! Faz 3 (Gotham Terminal): BBOT / web-check Tarzı 0-Key Özyinelemeli Siber OSINT Pivotu
//! Girilen IP veya Alan Adı için eşzamanlı olarak:
//! 1) Cloudflare DoH DNS (A / MX / TXT)
//! 2) IANA RDAP (Kurum / Kayıt Sahibi)
//! 3) RIPEstat BGP (ASN / Holder / Prefix)
//! 4) abuse.ch URLhaus / ThreatFox (Bilinen IOC kontrolü)
//!
//! Bulguları doğrudan Taktik Ontoloji Grafiğine (`TacticalOntology`) bağlar.

use argus_core::ontology::{EntityKind, LinkKind, TacticalOntology};
use argus_core::types::{CyberPivotResult, FeodoC2Node};
use chrono::Utc;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::net::IpAddr;
use std::time::Duration;

const FEODO_RECOMMENDED_URL: &str = "https://feodotracker.abuse.ch/downloads/ipblocklist_recommended.json";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InternetDbIntel {
    pub ip: String,
    pub hostnames: Vec<String>,
    pub ports: Vec<u16>,
    pub cpes: Vec<String>,
    pub vulns: Vec<String>,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UrlscanHit {
    pub url: String,
    pub ip: Option<String>,
    pub asn: Option<String>,
    pub country: Option<String>,
    pub server: Option<String>,
    pub malicious: bool,
    pub score: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeodoC2Entry {
    pub ip_address: String,
    pub port: u16,
    pub status: String,
    pub hostname: Option<String>,
    pub as_number: Option<u32>,
    pub as_name: Option<String>,
    pub country: Option<String>,
    pub first_seen: String,
    pub last_online: String,
    pub malware: String,
}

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
    let (rdap_org, bgp_info, threat_iocs, internetdb, urlscan_hits) = tokio::join!(
        fetch_rdap_org(&client, &clean, is_ip),
        async {
            if let Some(ref ip) = primary_ip {
                fetch_ripe_bgp(&client, ip).await
            } else {
                None
            }
        },
        fetch_urlhaus_ioc(&client, &clean, is_ip),
        async {
            if let Some(ref ip) = primary_ip {
                fetch_internetdb(&client, ip).await
            } else {
                None
            }
        },
        fetch_urlscan_search(&client, &clean, is_ip),
    );

    let (asn, holder) = bgp_info.unwrap_or((None, None));
    let mut threat_iocs = threat_iocs;

    if let Some(ref idb) = internetdb {
        if !idb.ports.is_empty() {
            let ports_str: Vec<String> = idb.ports.iter().take(12).map(|p| p.to_string()).collect();
            dns_records.push(format!("PORTS:{}", ports_str.join(",")));
        }
        for cpe in idb.cpes.iter().take(4) {
            dns_records.push(format!("CPE:{}", cpe));
        }
        for tag in idb.tags.iter().take(4) {
            dns_records.push(format!("TAG:{}", tag));
        }
        for cve in idb.vulns.iter().take(6) {
            threat_iocs.push(format!("InternetDB:{}", cve));
        }
    }

    for hit in urlscan_hits.iter().take(5) {
        if let Some(ref hit_ip) = hit.ip {
            if hit_ip.parse::<IpAddr>().is_ok() && !resolved_ips.contains(hit_ip) && resolved_ips.len() < 8 {
                resolved_ips.push(hit_ip.clone());
            }
        }
        if hit.malicious || hit.score > 0 {
            threat_iocs.push(format!("urlscan:malicious({}) {}", hit.score, hit.url));
        } else {
            dns_records.push(format!(
                "URLSCAN:{}",
                hit.url.chars().take(56).collect::<String>()
            ));
        }
    }

    // Sentinel v3 (OSIRIS RECON): RDAP/ASN organizasyon adını yerel OpenSanctions/OFAC SDN ile çapraz kontrol et
    if let Some(idx) = crate::sanctions::SanctionsIndex::load_fresh_cache(86_400) {
        for cand in [rdap_org.as_deref(), holder.as_deref()].into_iter().flatten() {
            if cand.len() >= 4 {
                let hits = idx.search_query(cand, 2);
                for h in hits {
                    threat_iocs.push(format!("OFAC-SDN: {} ({})", h.name, h.program));
                }
            }
        }
    }

    let (mut nodes_added, mut links_added) = inject_pivot_into_ontology(
        ontology,
        &clean,
        &resolved_ips,
        asn.as_deref(),
        holder.as_deref(),
        rdap_org.as_deref(),
        &threat_iocs,
    );
    let (en_n, en_l) = inject_internetdb_and_urlscan_into_ontology(
        ontology,
        &clean,
        internetdb.as_ref(),
        &urlscan_hits,
    );
    nodes_added += en_n;
    links_added += en_l;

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

pub fn parse_internetdb_json(ip: &str, raw: &str) -> Option<InternetDbIntel> {
    let v: Value = serde_json::from_str(raw).ok()?;
    let to_vec_str = |k: &str, lim: usize| -> Vec<String> {
        v.get(k)
            .and_then(|a| a.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|x| x.as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string))
                    .take(lim)
                    .collect()
            })
            .unwrap_or_default()
    };
    let ports = v
        .get("ports")
        .and_then(|a| a.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_u64().and_then(|p| u16::try_from(p).ok()))
                .take(32)
                .collect()
        })
        .unwrap_or_default();
    Some(InternetDbIntel {
        ip: v["ip"].as_str().unwrap_or(ip).to_string(),
        hostnames: to_vec_str("hostnames", 16),
        ports,
        cpes: to_vec_str("cpes", 16),
        vulns: to_vec_str("vulns", 24),
        tags: to_vec_str("tags", 16),
    })
}

async fn fetch_internetdb(client: &Client, ip: &str) -> Option<InternetDbIntel> {
    let parsed: IpAddr = ip.parse().ok()?;
    let url = format!("https://internetdb.shodan.io/{}", parsed);
    let resp = client.get(&url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let txt = crate::read_text_limited(resp, 128_000).await.ok()?;
    parse_internetdb_json(ip, &txt)
}

pub fn parse_urlscan_search_json(raw: &str, limit: usize) -> Vec<UrlscanHit> {
    let Ok(v) = serde_json::from_str::<Value>(raw) else {
        return Vec::new();
    };
    let Some(results) = v.get("results").and_then(|r| r.as_array()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in results.iter().take(limit) {
        let url = item["task"]["url"]
            .as_str()
            .or_else(|| item["page"]["url"].as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        if url.is_empty() {
            continue;
        }
        let ip = item["page"]["ip"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let asn = item["page"]["asn"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let country = item["page"]["country"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let server = item["page"]["server"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let malicious = item["verdicts"]["overall"]["malicious"]
            .as_bool()
            .unwrap_or(false);
        let score = item["verdicts"]["overall"]["score"].as_i64().unwrap_or(0);
        out.push(UrlscanHit {
            url,
            ip,
            asn,
            country,
            server,
            malicious,
            score,
        });
    }
    out
}

async fn fetch_urlscan_search(client: &Client, indicator: &str, is_ip: bool) -> Vec<UrlscanHit> {
    let q = if is_ip {
        format!("ip:{}", indicator)
    } else {
        format!("domain:{}", indicator)
    };
    let Ok(resp) = client
        .get("https://urlscan.io/api/v1/search/")
        .query(&[("q", q.as_str()), ("size", "8")])
        .send()
        .await
    else {
        return Vec::new();
    };
    if !resp.status().is_success() {
        return Vec::new();
    }
    let Ok(txt) = crate::read_text_limited(resp, 512_000).await else {
        return Vec::new();
    };
    parse_urlscan_search_json(&txt, 8)
}

pub fn inject_internetdb_and_urlscan_into_ontology(
    ontology: &mut TacticalOntology,
    indicator: &str,
    internetdb: Option<&InternetDbIntel>,
    urlscan_hits: &[UrlscanHit],
) -> (usize, usize) {
    let mut nodes_added = 0usize;
    let mut links_added = 0usize;
    let root_id = format!("cyber:{}", indicator);

    if let Some(idb) = internetdb {
        let ip_id = format!("cyber:{}", idb.ip);
        for cve in idb.vulns.iter().take(5) {
            let cve_id = format!("cyber:cve:{}", cve);
            ontology.upsert_node(
                &cve_id,
                EntityKind::CyberAsset,
                cve,
                "Shodan InternetDB CVE",
                None,
                true,
                "InternetDB",
                0.93,
            );
            ontology.upsert_link(&ip_id, &cve_id, LinkKind::ResolvesTo, "Vuln CVE", "InternetDB", 0.93);
            nodes_added += 1;
            links_added += 1;
        }
        for port in idb.ports.iter().take(6) {
            let port_label = format!("{}:{}/tcp", idb.ip, port);
            let port_id = format!("cyber:port:{}", port_label);
            ontology.upsert_node(
                &port_id,
                EntityKind::CyberAsset,
                &port_label,
                "Open Service Port",
                None,
                false,
                "InternetDB",
                0.9,
            );
            ontology.upsert_link(&ip_id, &port_id, LinkKind::ResolvesTo, "Open Port", "InternetDB", 0.9);
            nodes_added += 1;
            links_added += 1;
        }
    }

    for (idx, hit) in urlscan_hits.iter().take(4).enumerate() {
        if let Some(ref ip) = hit.ip {
            let ip_id = format!("cyber:{}", ip);
            ontology.upsert_node(
                &ip_id,
                EntityKind::CyberAsset,
                ip,
                hit.asn.as_deref().unwrap_or("urlscan IP"),
                None,
                hit.malicious,
                "urlscan.io",
                0.88,
            );
            ontology.upsert_link(&root_id, &ip_id, LinkKind::ResolvesTo, "urlscan.io", "urlscan.io", 0.88);
            nodes_added += 1;
            links_added += 1;
        }
        if hit.malicious {
            let hit_id = format!("cyber:urlscan:{}:{}", indicator, idx);
            ontology.upsert_node(
                &hit_id,
                EntityKind::CyberAsset,
                &hit.url,
                "urlscan Malicious Verdict",
                None,
                true,
                "urlscan.io",
                0.9,
            );
            ontology.upsert_link(&root_id, &hit_id, LinkKind::ResolvesTo, "Malicious Scan", "urlscan.io", 0.9);
            nodes_added += 1;
            links_added += 1;
        }
    }

    (nodes_added, links_added)
}

pub fn parse_feodotracker_json(raw: &str, max_entries: usize) -> anyhow::Result<Vec<FeodoC2Entry>> {
    if max_entries == 0 {
        return Ok(Vec::new());
    }
    let v: Value = serde_json::from_str(raw)?;
    let arr = v
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("FeodoTracker JSON kok dizisi bekleniyordu"))?;

    let mut out = Vec::with_capacity(arr.len().min(max_entries));
    for item in arr {
        if out.len() >= max_entries {
            break;
        }
        let ip_address = item["ip_address"]
            .as_str()
            .unwrap_or("")
            .trim()
            .to_string();
        if ip_address.is_empty() || ip_address.parse::<IpAddr>().is_err() {
            continue;
        }
        let port = item["port"]
            .as_u64()
            .and_then(|p| u16::try_from(p).ok())
            .unwrap_or(443);
        let status = item["status"]
            .as_str()
            .unwrap_or("online")
            .trim()
            .to_string();
        let hostname = item["hostname"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let as_number = item["as_number"]
            .as_u64()
            .and_then(|n| u32::try_from(n).ok());
        let as_name = item["as_name"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let country = item["country"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let first_seen = item["first_seen"].as_str().unwrap_or("").trim().to_string();
        let last_online = item["last_online"].as_str().unwrap_or("").trim().to_string();
        let malware = item["malware"]
            .as_str()
            .unwrap_or("Botnet-C2")
            .trim()
            .to_string();

        out.push(FeodoC2Entry {
            ip_address,
            port,
            status,
            hostname,
            as_number,
            as_name,
            country,
            first_seen,
            last_online,
            malware,
        });
    }
    Ok(out)
}

pub async fn fetch_feodotracker_blocklist(
    client: &Client,
    max_entries: usize,
) -> anyhow::Result<Vec<FeodoC2Entry>> {
    let resp = client
        .get(FEODO_RECOMMENDED_URL)
        .timeout(Duration::from_secs(12))
        .send()
        .await?;
    if !resp.status().is_success() {
        anyhow::bail!("FeodoTracker HTTP {}", resp.status());
    }
    let text = crate::read_text_limited(resp, 2 * 1024 * 1024).await?;
    parse_feodotracker_json(&text, max_entries)
}

pub async fn fetch_feodotracker_c2_nodes(
    client: &Client,
    max_entries: usize,
) -> anyhow::Result<(Vec<FeodoC2Node>, Vec<FeodoC2Entry>)> {
    let entries = fetch_feodotracker_blocklist(client, max_entries).await?;
    let nodes = entries
        .iter()
        .map(|e| FeodoC2Node {
            ip: e.ip_address.clone(),
            port: e.port,
            malware: e.malware.clone(),
            status: e.status.clone(),
            country: e.country.clone(),
            as_name: e.as_name.clone(),
            first_seen: e.first_seen.clone(),
            last_online: e.last_online.clone(),
        })
        .collect();
    Ok((nodes, entries))
}

pub fn inject_feodo_c2_into_ontology(
    ontology: &mut TacticalOntology,
    c2_nodes: &[FeodoC2Entry],
    max_inject: usize,
) -> (usize, usize) {
    let mut nodes_added = 0usize;
    let mut links_added = 0usize;

    for c2 in c2_nodes.iter().take(max_inject) {
        let ip_id = format!("cyber:{}", c2.ip_address);
        let detail = format!(
            "Feodo C2 ({}) {}:{} [{}]",
            c2.malware,
            c2.ip_address,
            c2.port,
            c2.country.as_deref().unwrap_or("--")
        );
        ontology.upsert_node(
            &ip_id,
            EntityKind::CyberAsset,
            &c2.ip_address,
            &detail,
            None,
            true,
            "FeodoTracker",
            0.94,
        );
        nodes_added += 1;

        let mal_id = format!("cyber:malware:{}", c2.malware.to_lowercase());
        ontology.upsert_node(
            &mal_id,
            EntityKind::CyberAsset,
            &c2.malware,
            "Botnet C2 Family",
            None,
            true,
            "FeodoTracker",
            0.92,
        );
        ontology.upsert_link(&ip_id, &mal_id, LinkKind::ResolvesTo, "C2 Malware", "FeodoTracker", 0.94);
        nodes_added += 1;
        links_added += 1;

        if let Some(asn) = c2.as_number {
            let asn_label = format!("AS{}", asn);
            let asn_id = format!("cyber:{}", asn_label);
            ontology.upsert_node(
                &asn_id,
                EntityKind::CyberAsset,
                &asn_label,
                c2.as_name.as_deref().unwrap_or("C2 Hosting ASN"),
                None,
                false,
                "FeodoTracker",
                0.85,
            );
            ontology.upsert_link(&ip_id, &asn_id, LinkKind::ResolvesTo, "Hosted On", "FeodoTracker", 0.88);
            nodes_added += 1;
            links_added += 1;
        }
    }

    (nodes_added, links_added)
}

/// Sentinel v3 (OSIRIS RECON): Hudson Rock Cavalier Infostealer Domain Check (Sıfır-Anahtar)
pub async fn fetch_hudson_rock_domain(domain: &str) -> Option<argus_core::types::HudsonRockSummary> {
    let clean = domain.trim().to_lowercase();
    if clean.is_empty() || !clean.contains('.') || clean.parse::<std::net::IpAddr>().is_ok() {
        return None;
    }
    let client = reqwest::Client::builder()
        .user_agent("ProjectSentinel/3.0")
        .timeout(std::time::Duration::from_secs(8))
        .build()
        .ok()?;
    let url = format!(
        "https://cavalier.hudsonrock.com/api/json/v2/osint-tools/search-by-domain?domain={}",
        clean
    );
    let resp = client.get(&url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let txt = crate::read_text_limited(resp, 128_000).await.ok()?;
    let json: Value = serde_json::from_str(&txt).ok()?;
    Some(parse_hudson_rock_json(&clean, &json))
}

pub fn parse_hudson_rock_json(domain: &str, val: &Value) -> argus_core::types::HudsonRockSummary {
    let employees = val.get("employees").and_then(|v| v.as_u64()).unwrap_or(0);
    let users = val.get("users").and_then(|v| v.as_u64()).unwrap_or(0);
    let total = val
        .get("total_corporate_services")
        .and_then(|v| v.as_u64())
        .unwrap_or(employees + users);
    let msg = val
        .get("message")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let summary = if employees > 0 || users > 0 {
        format!(
            "Infostealer hits: {} employees, {} users ({})",
            employees, users, domain
        )
    } else if !msg.is_empty() {
        msg
    } else {
        format!("No public infostealer records for {}", domain)
    };
    argus_core::types::HudsonRockSummary {
        domain: domain.to_string(),
        stealer_count: total,
        employee_count: employees,
        user_count: users,
        summary,
    }
}

/// Sentinel v3: Kompakt MAC OUI üretici tespiti (sıfır harici veritabanı)
pub fn lookup_mac_oui(mac: &str) -> Option<&'static str> {
    let hex: String = mac
        .chars()
        .filter(|c| c.is_ascii_hexdigit())
        .map(|c| c.to_ascii_uppercase())
        .collect();
    if hex.len() < 6 {
        return None;
    }
    let prefix = &hex[..6];
    let vendor = match prefix {
        "000C29" | "005056" => "VMware, Inc.",
        "080027" => "Oracle VirtualBox",
        "525400" => "QEMU / KVM Virtual NIC",
        "DC4A3E" | "B827EB" | "DCA632" | "E45F01" | "28CDC1" => "Raspberry Pi Foundation",
        "001A11" | "3C5AB4" => "Google, Inc.",
        "001B63" | "3C0754" | "F01898" | "ACDE48" => "Apple, Inc.",
        "000D3A" | "00155D" => "Microsoft / Hyper-V",
        "00156D" | "245A4C" | "788A20" | "F09FC2" => "Ubiquiti Networks",
        "000C42" | "4C5E0C" | "D4CA6D" | "6C3B6B" => "MikroTik RouterBOARD",
        "001E13" | "00000C" | "001BD4" | "F4CF52" => "Cisco Systems",
        "0010F3" | "002590" | "AC1F6B" => "Super Micro Computer",
        "60601F" | "34D262" => "SZ DJI Technology (UAV)",
        "001788" => "Philips Hue / Signify",
        "24A160" | "30AEA4" | "7C9EBD" => "Espressif Systems (ESP32 IoT)",
        "001122" => "CIMSYS / Lab Test",
        "00E04C" => "Realtek Semiconductor",
        "001372" | "D4BED9" => "Dell Inc.",
        "3C970E" | "00215A" => "Lenovo / HP Enterprise",
        "00090F" | "906CAC" => "Fortinet Inc.",
        "000496" | "0010DB" => "Juniper / Extreme Networks",
        "001E58" | "14D64D" => "D-Link / TP-Link",
        "74DA38" => "Edimax / Hikvision OEM",
        "4419B6" | "C056E3" | "BCAD28" => "Hikvision Digital Tech (CCTV)",
        "38AF29" | "A0BD1D" | "E0508B" => "Dahua Technology (CCTV)",
        _ => return None,
    };
    Some(vendor)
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

        // Sentinel v3 RECON: Hudson Rock & MAC OUI tests
        let hr = parse_hudson_rock_json(
            "corp.example",
            &serde_json::json!({"employees": 4, "users": 19}),
        );
        assert_eq!(hr.employee_count, 4);
        assert_eq!(hr.user_count, 19);
        assert_eq!(lookup_mac_oui("60:60:1f:aa:bb:cc"), Some("SZ DJI Technology (UAV)"));
        assert_eq!(lookup_mac_oui("44-19-B6-11-22-33"), Some("Hikvision Digital Tech (CCTV)"));
    }

    #[test]
    fn test_parse_internetdb_urlscan_feodo_and_ontology_enrichment() {
        let idb_raw = r#"{
            "ip": "93.184.216.34",
            "ports": [80, 443],
            "cpes": ["cpe:/a:nginx:nginx"],
            "vulns": ["CVE-2023-44487"],
            "tags": ["cdn"],
            "hostnames": ["example.org"]
        }"#;
        let idb = parse_internetdb_json("93.184.216.34", idb_raw).expect("internetdb parse");
        assert_eq!(idb.ports, vec![80, 443]);
        assert_eq!(idb.vulns, vec!["CVE-2023-44487"]);

        let urlscan_raw = r#"{
            "results": [
                {
                    "task": {"url": "https://example.org/login"},
                    "page": {"ip": "93.184.216.34", "asn": "AS15133", "country": "US", "server": "ECS"},
                    "verdicts": {"overall": {"malicious": true, "score": 85}}
                }
            ]
        }"#;
        let hits = parse_urlscan_search_json(urlscan_raw, 5);
        assert_eq!(hits.len(), 1);
        assert!(hits[0].malicious);
        assert_eq!(hits[0].score, 85);

        let feodo_raw = r#"[
            {
                "ip_address": "185.220.101.1",
                "port": 443,
                "status": "online",
                "hostname": null,
                "as_number": 24940,
                "as_name": "HETZNER-AS",
                "country": "DE",
                "first_seen": "2026-11-01",
                "last_online": "2026-12-09",
                "malware": "QakBot"
            }
        ]"#;
        let feodo = parse_feodotracker_json(feodo_raw, 100).expect("feodo parse");
        assert_eq!(feodo.len(), 1);
        assert_eq!(feodo[0].malware, "QakBot");
        assert_eq!(feodo[0].port, 443);

        let mut ont = TacticalOntology::default();
        let (n1, l1) = inject_internetdb_and_urlscan_into_ontology(
            &mut ont,
            "example.org",
            Some(&idb),
            &hits,
        );
        assert!(n1 >= 4 && l1 >= 4);
        let (n2, l2) = inject_feodo_c2_into_ontology(&mut ont, &feodo, 50);
        assert!(n2 >= 3 && l2 >= 2);
    }
}
