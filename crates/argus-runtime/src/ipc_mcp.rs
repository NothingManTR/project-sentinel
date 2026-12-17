//! Faz 3: Yerleşik MCP Sunucusu (`--mcp`), Yerel Unix Socket TUI Köprüsü (0600) ve `--doctor` Teşhis Aracı

use argus_core::analyst::{find_nearby_contacts, resolve_keyless_place, run_analyst_query};
use argus_core::config::AppConfig;
use argus_core::state::AppState;
use argus_core::theme::SensorOptics;
use argus_core::whiteboard::{AnnotationKind, MapAnnotation};
use parking_lot::RwLock;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};

pub fn ipc_socket_path() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_RUNTIME_DIR") {
        let t = xdg.trim();
        if !t.is_empty() {
            return PathBuf::from(t).join("argus-sentinel.sock");
        }
    }
    let user = std::env::var("USER").unwrap_or_else(|_| "user".to_string());
    PathBuf::from(format!("/tmp/argus-sentinel-{}.sock", user))
}

/// Çalışan TUI örneğinde yerel Unix soketi açar (yalnızca kullanıcı erişimli 0600 izinle).
pub fn start_ipc_socket_server(state: Arc<RwLock<AppState>>) {
    tokio::spawn(async move {
        let sock_path = ipc_socket_path();
        let _ = std::fs::remove_file(&sock_path);
        let Ok(listener) = UnixListener::bind(&sock_path) else {
            return;
        };
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&sock_path, std::fs::Permissions::from_mode(0o600));
        }

        loop {
            let Ok((stream, _)) = listener.accept().await else {
                continue;
            };
            let st = Arc::clone(&state);
            tokio::spawn(async move {
                let (reader, mut writer) = stream.into_split();
                let mut lines = BufReader::new(reader).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    if line.len() > 65_536 {
                        continue;
                    }
                    let resp = match serde_json::from_str::<Value>(&line) {
                        Ok(req) => handle_tool_dispatch(&st, &req),
                        Err(e) => json!({"ok": false, "error": format!("JSON hatasi: {}", e)}),
                    };
                    let mut out = serde_json::to_string(&resp).unwrap_or_default();
                    out.push('\n');
                    if writer.write_all(out.as_bytes()).await.is_err() {
                        break;
                    }
                }
            });
        }
    });
}

pub fn cleanup_ipc_socket() {
    let _ = std::fs::remove_file(ipc_socket_path());
}

/// 10 MCP aracının listesi
pub fn mcp_tools_schema() -> Value {
    json!([
        {
            "name": "get_sitrep_snapshot",
            "description": "Canli Project Sentinel taktik ozetini (ucak, gemi, uydu, deprem, yangin, alarm, optik ve kamera durumu) dondurur.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "analyst_query",
            "description": "Analist sorgu motorunu calistirir (orn. 'alt>40000 mil', 'near:Incirlik 300km', 'sat:ISS pass', 'count:flights', 'geo:41.0,29.0').",
            "inputSchema": {
                "type": "object",
                "properties": { "query": { "type": "string" } },
                "required": ["query"]
            }
        },
        {
            "name": "nearby_contacts",
            "description": "Verilen (lat, lon) konumunun radius_km yaricapindaki tum coklu-katman temaslarini (hava, deniz, uydu, us, afet, altyapi, radyo) listeler.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "lat": { "type": "number" },
                    "lon": { "type": "number" },
                    "radius_km": { "type": "number", "default": 250.0 },
                    "limit": { "type": "integer", "default": 15 }
                },
                "required": ["lat", "lon"]
            }
        },
        {
            "name": "query_flights",
            "description": "Canli hava hedeflerini askeri/irtifa/sinif filtreleriyle sorgular.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "military_only": { "type": "boolean", "default": false },
                    "min_alt_ft": { "type": "number" },
                    "limit": { "type": "integer", "default": 20 }
                }
            }
        },
        {
            "name": "query_vessels",
            "description": "Canli deniz hedeflerini (AIS) ve savas gemilerini listeler.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "military_only": { "type": "boolean", "default": false },
                    "limit": { "type": "integer", "default": 20 }
                }
            }
        },
        {
            "name": "satellite_next_pass",
            "description": "Belirtilen uydunun (orn. ISS, TURKSAT, STARLINK) bir sonraki gecis bilgisini dondurur.",
            "inputSchema": {
                "type": "object",
                "properties": { "name": { "type": "string" } },
                "required": ["name"]
            }
        },
        {
            "name": "feed_health",
            "description": "Tum canli OSINT veri kaynaklarinin saglik, gecikme ve kayit sayilarini dondurur.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "fly_to",
            "description": "Canli TUI harita kamerasini verilen yere (sehir/us/geo URI) veya (lat, lon) koordinatina odaklar.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "place": { "type": "string" },
                    "lat": { "type": "number" },
                    "lon": { "type": "number" },
                    "zoom": { "type": "number" }
                }
            }
        },
        {
            "name": "set_sensor_optics",
            "description": "TUI sensor optik gorunumunu degistirir: graphite | nvg | flir | crt | noir | omarchy.",
            "inputSchema": {
                "type": "object",
                "properties": { "mode": { "type": "string" } },
                "required": ["mode"]
            }
        },
        {
            "name": "add_map_annotation",
            "description": "TUI Taktik Cizim Tahtasina (Whiteboard) kalici bir Pin, Rota veya Geofence poligonu ekler.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "name": { "type": "string" },
                    "kind": { "type": "string", "enum": ["pin", "route", "polygon"] },
                    "points": { "type": "array", "items": { "type": "array", "items": { "type": "number" } } },
                    "geofence_alert": { "type": "boolean", "default": false }
                },
                "required": ["name", "kind", "points"]
            }
        },
        {
            "name": "query_ontology_graph",
            "description": "Taktik Ontoloji Bilgi Grafiginden (Palantir Gotham modeli) bir varligin 1-hop veya 2-hop komsulugunu ve soykutugunu (provenance) dondurur.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "entity_id": { "type": "string" },
                    "hops": { "type": "integer", "default": 1 }
                }
            }
        },
        {
            "name": "get_cii_rankings",
            "description": "32 stratejik ulke icin 7-akisli Coklu-Alan Ulke Istikrarsizlik Endeksi (CII) skorlarini ve kriz etkenlerini dondurur.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "limit": { "type": "integer", "default": 15 }
                }
            }
        },
        {
            "name": "check_sanctions",
            "description": "Canli hedeflerdeki yaptirim eslesmelerini ve yerel OpenSanctions/OFAC SDN onbellegini sorgular.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": { "type": "string" }
                }
            }
        },
        {
            "name": "cyber_pivot",
            "description": "Verilen IP veya alan adi icin RDAP + DoH DNS + RIPEstat BGP + URLhaus IOC ozyinelemeli pivot taramasini baslatir ve Ontoloji grafigine baglar.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "indicator": { "type": "string" }
                },
                "required": ["indicator"]
            }
        },
        {
            "name": "vault_search",
            "description": "Gomulu SQLite FTS5 Istihbarat Kasasinda (argus-vault) gecmis haber, alarm, vaka veya hedef iz tarihcesini (target_id/callsign) sorgular.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": { "type": "string" },
                    "target_id": { "type": "string" },
                    "limit": { "type": "integer", "default": 20 }
                }
            }
        },
        {
            "name": "manage_case_ach",
            "description": "Analiz & Vaka Masasindaki (ACH Matrisi, NATO A1-F6, ICD 203 WEP) vakalari listeler, degerlendirir veya yeni kanit ekler.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "action": { "type": "string", "enum": ["list", "evaluate", "add_evidence"], "default": "evaluate" },
                    "source": { "type": "string" },
                    "summary": { "type": "string" },
                    "entity_id": { "type": "string" }
                }
            }
        },
        {
            "name": "scan_tactical_poi",
            "description": "Verilen (lat, lon) koordinati cevresinde OpenStreetMap Overpass uzerinden askeri tesis, havaalani, radar, liman ve enerji santrallerini tarar ve Ontolojiye baglar.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "lat": { "type": "number" },
                    "lon": { "type": "number" },
                    "radius_m": { "type": "integer", "default": 25000 }
                },
                "required": ["lat", "lon"]
            }
        },
        {
            "name": "lookup_corporate_owner",
            "description": "GLEIF LEI kuresel sirket ve armatör kayit veritabaninda kurumsal sahiplik sorgular ve Ontolojiye baglar.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": { "type": "string" },
                    "linked_entity_id": { "type": "string" }
                },
                "required": ["query"]
            }
        },
        {
            "name": "get_convergence_cards",
            "description": "Coklu-katman Yakinsama / Korelasyon Motoru kartlarini (0-100 skor, trend, kanitlar) ve Termal Eskalasyon kumelerini dondurur.",
            "inputSchema": {
                "type": "object",
                "properties": { "limit": { "type": "integer", "default": 10 } }
            }
        },
        {
            "name": "get_sweep_delta",
            "description": "Son tarama dongusu Sweep Delta raporunu (eskalasyon/de-eskalasyon, tehdit hizi, FLASH/PRIORITY/ROUTINE kademesi) ve 6-akisli Z-skor anomalilerini dondurur.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "query_telegram_osint",
            "description": "Anahtarsiz Public Telegram OSINT kanallarindan jeoparsed son gonderileri filtreler.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": { "type": "string" },
                    "breaking_only": { "type": "boolean", "default": false },
                    "limit": { "type": "integer", "default": 15 }
                }
            }
        },
        {
            "name": "get_macro_markets",
            "description": "Sifir-anahtar Yahoo Finance v8 / FRED jeopolitik makro piyasa radari (Brent, WTI, Altin, VIX, TLT, HYG, BTC) ve WHO/ReliefWeb insani uyarilari dondurur.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "trace_crypto_wallet",
            "description": "BTC (Blockstream) veya ETH (Blockscout) cuzdan adresini sorgular ve US OFAC SDN yaptirim listesiyle capraz kontrol eder.",
            "inputSchema": {
                "type": "object",
                "properties": { "address": { "type": "string" } },
                "required": ["address"]
            }
        },
        {
            "name": "verify_claim",
            "description": "Verilen bir haber/Telegram iddiasini canli fiziksel telemetriye (ADS-B, AIS, FIRMS, GNSS, Deprem, ACLED, Polymarket) karsi capraz dogrular ve NATO Admiralty notu onerir.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "claim": { "type": "string" },
                    "location": { "type": "string" },
                    "lat": { "type": "number" },
                    "lon": { "type": "number" }
                },
                "required": ["claim"]
            }
        }
    ])
}

pub fn handle_tool_dispatch(state: &Arc<RwLock<AppState>>, req: &Value) -> Value {
    let tool = req.get("name").and_then(|v| v.as_str()).unwrap_or("");
    let args = req.get("arguments").cloned().unwrap_or_else(|| json!({}));

    match tool {
        "get_sitrep_snapshot" => {
            let st = state.read();
            let (region, hud) = argus_core::analyst::build_view_hud_summary(&st);
            json!({
                "ok": true,
                "data": {
                    "region": region,
                    "hud_summary": hud,
                    "map_center": [st.map_center_lat, st.map_center_lon],
                    "map_zoom": st.map_zoom,
                    "sensor_optics": st.sensor_optics.short_tag(),
                    "counts": {
                        "air_total": st.air_targets.len(),
                        "air_military": st.air_targets.iter().filter(|t| t.is_military).count(),
                        "sea_total": st.sea_targets.len(),
                        "satellites": st.satellites.len(),
                        "earthquakes": st.earthquakes.len(),
                        "firms_fires": st.firms_fires.len(),
                        "acled_conflicts": st.acled_events.len(),
                        "gnss_cells": st.gnss_grid.len(),
                        "cyclones": st.cyclones.len(),
                        "annotations": st.whiteboard.annotations.len(),
                        "world_radios": st.world_radios.len()
                    },
                    "recent_alerts": st.alerts.iter().rev().take(6).map(|a| json!({
                        "domain": a.domain,
                        "message": a.message
                    })).collect::<Vec<_>>()
                }
            })
        }
        "analyst_query" => {
            let q = args.get("query").and_then(|v| v.as_str()).unwrap_or("");
            let mut st = state.write();
            let ans = run_analyst_query(&mut st, q);
            json!({ "ok": true, "data": ans })
        }
        "nearby_contacts" => {
            let lat = args.get("lat").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let lon = args.get("lon").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let radius = args.get("radius_km").and_then(|v| v.as_f64()).unwrap_or(250.0);
            let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(15).min(50) as usize;
            let mut st = state.write();
            let list = find_nearby_contacts(&mut st, lat, lon, radius, limit);
            json!({ "ok": true, "data": list })
        }
        "query_flights" => {
            let mil = args.get("military_only").and_then(|v| v.as_bool()).unwrap_or(false);
            let min_alt = args.get("min_alt_ft").and_then(|v| v.as_f64());
            let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(20).min(100) as usize;
            let st = state.read();
            let items: Vec<Value> = st
                .air_targets
                .iter()
                .filter(|t| !mil || t.is_military)
                .filter(|t| {
                    min_alt
                        .map(|m| t.geo.alt_m.unwrap_or(0.0) * 3.28084 >= m)
                        .unwrap_or(true)
                })
                .take(limit)
                .map(|t| json!({
                    "id": t.id,
                    "callsign": t.callsign,
                    "military": t.is_military,
                    "class": t.airframe_or_vessel_class,
                    "lat": t.geo.lat,
                    "lon": t.geo.lon,
                    "alt_ft": t.geo.alt_m.map(|m| (m * 3.28084).round()),
                    "speed_kts": t.speed_kts,
                    "heading_deg": t.heading_deg,
                    "squawk": t.squawk
                }))
                .collect();
            json!({ "ok": true, "data": items })
        }
        "query_vessels" => {
            let mil = args.get("military_only").and_then(|v| v.as_bool()).unwrap_or(false);
            let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(20).min(100) as usize;
            let st = state.read();
            let items: Vec<Value> = st
                .sea_targets
                .iter()
                .filter(|t| !mil || t.is_military)
                .take(limit)
                .map(|t| json!({
                    "id": t.id,
                    "callsign": t.callsign,
                    "military": t.is_military,
                    "vessel_type": t.vessel_type,
                    "lat": t.geo.lat,
                    "lon": t.geo.lon,
                    "speed_kts": t.speed_kts,
                    "heading_deg": t.heading_deg
                }))
                .collect();
            json!({ "ok": true, "data": items })
        }
        "satellite_next_pass" => {
            let name = args.get("name").and_then(|v| v.as_str()).unwrap_or("ISS");
            let mut st = state.write();
            let ans = run_analyst_query(&mut st, &format!("sat:{} pass", name));
            json!({ "ok": true, "data": ans })
        }
        "feed_health" => {
            let st = state.read();
            let items: Vec<Value> = st
                .feed_health
                .iter()
                .map(|(k, v)| json!({
                    "name": k,
                    "status": format!("{:?}", v.status),
                    "items": v.record_count,
                    "latency_ms": v.latency_ms,
                    "last_error": v.last_error
                }))
                .collect();
            json!({ "ok": true, "data": items })
        }
        "fly_to" => {
            let mut st = state.write();
            if let Some(place) = args.get("place").and_then(|v| v.as_str()) {
                if let Some((lat, lon, dz, label)) = resolve_keyless_place(&st, place) {
                    st.map_center_lat = lat;
                    st.map_center_lon = lon;
                    st.map_zoom = args.get("zoom").and_then(|v| v.as_f64()).unwrap_or(dz).clamp(0.25, 50.0);
                    st.hud_flap_frame = 6;
                    st.total_events_received = st.total_events_received.wrapping_add(1);
                    return json!({ "ok": true, "data": { "focused": label, "lat": lat, "lon": lon } });
                }
                return json!({ "ok": false, "error": format!("Yer bulunamadi: {}", place) });
            }
            if let (Some(lat), Some(lon)) = (
                args.get("lat").and_then(|v| v.as_f64()),
                args.get("lon").and_then(|v| v.as_f64()),
            ) {
                if (-85.0..=85.0).contains(&lat) && (-180.0..=180.0).contains(&lon) {
                    st.map_center_lat = lat;
                    st.map_center_lon = lon;
                    if let Some(z) = args.get("zoom").and_then(|v| v.as_f64()) {
                        st.map_zoom = z.clamp(0.25, 50.0);
                    }
                    st.hud_flap_frame = 6;
                    st.total_events_received = st.total_events_received.wrapping_add(1);
                    return json!({ "ok": true, "data": { "lat": lat, "lon": lon } });
                }
            }
            json!({ "ok": false, "error": "Gecerli 'place' veya ('lat','lon') gerekli" })
        }
        "set_sensor_optics" => {
            let mode = args.get("mode").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
            let optics = match mode.as_str() {
                "graphite" | "grafit" => Some(SensorOptics::Graphite),
                "nvg" => Some(SensorOptics::Nvg),
                "flir" | "ironbow" | "thermal" => Some(SensorOptics::FlirIronbow),
                "crt" | "amber" => Some(SensorOptics::CrtAmber),
                "noir" | "mono" => Some(SensorOptics::Noir),
                "omarchy" => Some(SensorOptics::OmarchyLive),
                _ => None,
            };
            if let Some(o) = optics {
                let mut st = state.write();
                st.sensor_optics = o;
                st.hud_flap_frame = 6;
                st.total_events_received = st.total_events_received.wrapping_add(1);
                json!({ "ok": true, "data": { "optics": o.short_tag() } })
            } else {
                json!({ "ok": false, "error": "Gecersiz optik modu" })
            }
        }
        "add_map_annotation" => {
            let name = args.get("name").and_then(|v| v.as_str()).unwrap_or("MCP-NOT").to_string();
            let kind = match args.get("kind").and_then(|v| v.as_str()).unwrap_or("pin") {
                "route" => AnnotationKind::Route,
                "polygon" => AnnotationKind::Polygon,
                _ => AnnotationKind::Pin,
            };
            let pts: Vec<(f64, f64)> = args
                .get("points")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|p| {
                            let a = p.as_array()?;
                            let lon = a.first()?.as_f64()?;
                            let lat = a.get(1)?.as_f64()?;
                            if lon.is_finite() && lat.is_finite() {
                                Some((lon, lat))
                            } else {
                                None
                            }
                        })
                        .collect()
                })
                .unwrap_or_default();
            if pts.is_empty() {
                return json!({ "ok": false, "error": "En az 1 [lon, lat] noktasi gerekli" });
            }
            let gf = args.get("geofence_alert").and_then(|v| v.as_bool()).unwrap_or(false);
            let mut st = state.write();
            let ann = MapAnnotation {
                id: format!("MCP-{}", chrono::Utc::now().timestamp() % 100000),
                name: name.clone(),
                kind,
                points: pts,
                color: if gf { "red" } else { "yellow" }.to_string(),
                geofence_alert: gf,
                mil_only: true,
                created_at: chrono::Utc::now(),
            };
            st.whiteboard.annotations.push(ann);
            let _ = st.whiteboard.save_scene();
            st.total_events_received = st.total_events_received.wrapping_add(1);
            json!({ "ok": true, "data": { "added": name } })
        }
        "query_ontology_graph" => {
            let hops = args.get("hops").and_then(|v| v.as_u64()).unwrap_or(1).clamp(1, 2) as u8;
            let st = state.read();
            let cid = args
                .get("entity_id")
                .and_then(|v| v.as_str())
                .map(str::to_string)
                .or_else(|| st.graph_center_id.clone())
                .or_else(|| st.ontology.top_connected_node_id());
            if let Some(id) = cid {
                let ego = st.ontology.ego_graph(&id, hops);
                json!({
                    "ok": true,
                    "data": {
                        "total_nodes": st.ontology.nodes.len(),
                        "total_links": st.ontology.links.len(),
                        "ego": ego
                    }
                })
            } else {
                json!({ "ok": true, "data": { "total_nodes": 0, "total_links": 0, "ego": null } })
            }
        }
        "get_cii_rankings" => {
            let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(15).min(32) as usize;
            let st = state.read();
            let list = if st.cii_rankings.is_empty() {
                argus_core::cii::compute_cii_rankings(&st)
            } else {
                st.cii_rankings.clone()
            };
            json!({ "ok": true, "data": list.into_iter().take(limit).collect::<Vec<_>>() })
        }
        "check_sanctions" => {
            let q = args.get("query").and_then(|v| v.as_str()).unwrap_or("").trim();
            let st = state.read();
            let live_matches: Vec<_> = st.sanctions_matches.values().cloned().collect();
            let cache_hits = if !q.is_empty() {
                argus_ingest::sanctions::SanctionsIndex::load_fresh_cache(7 * 24 * 3600)
                    .map(|idx| idx.search_query(q, 15))
                    .unwrap_or_default()
            } else {
                Vec::new()
            };
            json!({
                "ok": true,
                "data": {
                    "index_count": st.sanctions_index_count,
                    "live_matches": live_matches,
                    "query_hits": cache_hits
                }
            })
        }
        "cyber_pivot" => {
            let ind = args.get("indicator").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
            if ind.is_empty() {
                return json!({ "ok": false, "error": "indicator alani gerekli" });
            }
            let st_arc = Arc::clone(state);
            let ind_clone = ind.clone();
            tokio::spawn(async move {
                let mut tmp = argus_core::ontology::TacticalOntology::default();
                if let Ok(res) = argus_ingest::cyber_pivot::run_cyber_pivot(&ind_clone, &mut tmp).await {
                    let mut lock = st_arc.write();
                    for n in tmp.nodes.values() {
                        lock.ontology.upsert_node(
                            &n.id,
                            n.kind,
                            &n.label,
                            &n.subtitle,
                            n.lat.zip(n.lon),
                            n.priority,
                            "CyberPivot",
                            n.provenance.confidence,
                        );
                    }
                    for l in &tmp.links {
                        lock.ontology.upsert_link(
                            &l.from_id,
                            &l.to_id,
                            l.kind,
                            &l.note,
                            "CyberPivot",
                            l.provenance.confidence,
                        );
                    }
                    lock.graph_center_id = Some(format!("cyber:{}", res.indicator));
                    lock.last_cyber_pivot = Some(res);
                    lock.total_events_received = lock.total_events_received.wrapping_add(1);
                }
            });
            json!({ "ok": true, "data": { "queued_indicator": ind, "status": "RDAP+DNS+BGP+URLhaus pivot baslatildi" } })
        }
        "vault_search" => {
            let query = args.get("query").and_then(|v| v.as_str()).unwrap_or("");
            let target_id = args.get("target_id").and_then(|v| v.as_str()).unwrap_or("");
            let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(20).min(100) as usize;
            match argus_vault::IntelligenceVault::open_default() {
                Ok(vault) => {
                    let intel_hits = vault.search_fts(query, limit).unwrap_or_default();
                    let track_hits = if !target_id.trim().is_empty() {
                        vault.query_track_history(target_id, limit).unwrap_or_default()
                    } else {
                        Vec::new()
                    };
                    let stats = vault.stats();
                    vault.shutdown();
                    json!({
                        "ok": true,
                        "data": {
                            "stats": stats,
                            "intel_hits": intel_hits,
                            "track_history": track_hits
                        }
                    })
                }
                Err(e) => json!({ "ok": false, "error": format!("Vault acilamadi: {}", e) }),
            }
        }
        "manage_case_ach" => {
            let action = args.get("action").and_then(|v| v.as_str()).unwrap_or("evaluate");
            let mut st = state.write();
            match action {
                "list" => {
                    let cases: Vec<Value> = st
                        .ach_cases
                        .iter()
                        .map(|c| json!({
                            "id": c.id,
                            "title": c.title,
                            "hypotheses": c.hypotheses.len(),
                            "evidence": c.evidence.len()
                        }))
                        .collect();
                    json!({ "ok": true, "data": { "active_idx": st.active_ach_case_idx, "cases": cases } })
                }
                "add_evidence" => {
                    let src = args.get("source").and_then(|v| v.as_str()).unwrap_or("MCP");
                    let summary = args.get("summary").and_then(|v| v.as_str()).unwrap_or("").trim();
                    if summary.is_empty() {
                        return json!({ "ok": false, "error": "summary alani gerekli" });
                    }
                    let eid = args.get("entity_id").and_then(|v| v.as_str()).map(str::to_string);
                    let grade = argus_core::tradecraft::AdmiraltyGrade::for_source_tag(src);
                    let active_idx = st.active_ach_case_idx;
                    if let Some(c) = st.ach_cases.get_mut(active_idx) {
                        c.add_evidence(src, grade, eid, summary);
                        let ev_cnt = c.evidence.len();
                        let cid = c.id.clone();
                        json!({ "ok": true, "data": { "case_id": cid, "admiralty": grade.code(), "evidence_count": ev_cnt } })
                    } else {
                        json!({ "ok": false, "error": "Aktif ACH vakasi yok" })
                    }
                }
                _ => {
                    if let Some(c) = st.ach_cases.get(st.active_ach_case_idx) {
                        let evals: Vec<Value> = c
                            .evaluate_hypotheses()
                            .into_iter()
                            .map(|h| {
                                let title = c
                                    .hypotheses
                                    .get(h.hypothesis_idx)
                                    .map(|x| x.title.clone())
                                    .unwrap_or_default();
                                json!({
                                    "hypothesis": title,
                                    "inconsistency": h.inconsistency,
                                    "support": h.support,
                                    "wep_likelihood": h.likelihood.label_tr()
                                })
                            })
                            .collect();
                        json!({
                            "ok": true,
                            "data": {
                                "case_id": c.id,
                                "title": c.title,
                                "evidence_count": c.evidence.len(),
                                "leading_idx": c.leading_hypothesis_idx(),
                                "evaluation": evals
                            }
                        })
                    } else {
                        json!({ "ok": false, "error": "Aktif ACH vakasi yok" })
                    }
                }
            }
        }
        "scan_tactical_poi" => {
            let lat = args.get("lat").and_then(|v| v.as_f64()).unwrap_or(39.92);
            let lon = args.get("lon").and_then(|v| v.as_f64()).unwrap_or(32.85);
            let radius_m = args.get("radius_m").and_then(|v| v.as_u64()).unwrap_or(25_000) as u32;
            let st_arc = Arc::clone(state);
            tokio::spawn(async move {
                if let Ok(pois) = argus_ingest::overpass_poi::scan_tactical_pois(lat, lon, radius_m).await {
                    let mut lock = st_arc.write();
                    argus_ingest::overpass_poi::inject_pois_into_ontology(&pois, &mut lock.ontology, None);
                    lock.tactical_pois = pois;
                    lock.total_events_received = lock.total_events_received.wrapping_add(1);
                }
            });
            json!({ "ok": true, "data": { "queued": true, "lat": lat, "lon": lon, "radius_m": radius_m } })
        }
        "lookup_corporate_owner" => {
            let q = args.get("query").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
            if q.len() < 2 {
                return json!({ "ok": false, "error": "query en az 2 karakter olmali" });
            }
            let linked = args.get("linked_entity_id").and_then(|v| v.as_str()).map(str::to_string);
            let st_arc = Arc::clone(state);
            let q_clone = q.clone();
            tokio::spawn(async move {
                if let Ok(ents) = argus_ingest::gleif_corp::lookup_gleif_entities(&q_clone).await {
                    let mut lock = st_arc.write();
                    argus_ingest::gleif_corp::inject_gleif_into_ontology(&ents, linked.as_deref(), &mut lock.ontology);
                    lock.gleif_results = ents;
                    lock.total_events_received = lock.total_events_received.wrapping_add(1);
                }
            });
            json!({ "ok": true, "data": { "queued_query": q, "status": "GLEIF LEI sorgusu baslatildi" } })
        }
        "get_convergence_cards" => {
            let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(10).clamp(1, 30) as usize;
            let st = state.read();
            let cards: Vec<_> = st.convergence_cards.iter().take(limit).cloned().collect();
            let thermal: Vec<_> = st.thermal_clusters.iter().take(limit).cloned().collect();
            json!({
                "ok": true,
                "data": {
                    "convergence_cards": cards,
                    "thermal_clusters": thermal
                }
            })
        }
        "get_sweep_delta" => {
            let st = state.read();
            json!({
                "ok": true,
                "data": {
                    "latest_delta": st.latest_delta,
                    "temporal_anomalies": st.pol_state.active_temporal_anomalies,
                    "history_count": st.delta_history.len()
                }
            })
        }
        "query_telegram_osint" => {
            let q = args.get("query").and_then(|v| v.as_str()).unwrap_or("").trim().to_lowercase();
            let breaking_only = args.get("breaking_only").and_then(|v| v.as_bool()).unwrap_or(false);
            let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(15).clamp(1, 50) as usize;
            let st = state.read();
            let posts: Vec<_> = st
                .telegram_posts
                .iter()
                .rev()
                .filter(|p| !breaking_only || p.is_breaking)
                .filter(|p| {
                    q.is_empty()
                        || p.text.to_lowercase().contains(&q)
                        || p.channel.to_lowercase().contains(&q)
                        || p.location_name.as_deref().unwrap_or("").to_lowercase().contains(&q)
                })
                .take(limit)
                .cloned()
                .collect();
            json!({ "ok": true, "data": { "count": posts.len(), "posts": posts } })
        }
        "get_macro_markets" => {
            let st = state.read();
            json!({
                "ok": true,
                "data": {
                    "quotes": st.macro_quotes,
                    "health_alerts": st.health_alerts
                }
            })
        }
        "trace_crypto_wallet" => {
            let addr = args.get("address").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
            let Some(chain) = argus_ingest::chain_intel::detect_wallet_chain(&addr) else {
                return json!({ "ok": false, "error": "Gecersiz BTC/ETH cuzdan adresi" });
            };
            let st_arc = Arc::clone(state);
            let addr_clone = addr.clone();
            tokio::spawn(async move {
                let ofac = argus_ingest::chain_intel::fetch_or_load_ofac_crypto_set().await;
                if let Ok(rep) = argus_ingest::chain_intel::trace_crypto_wallet(&addr_clone, &ofac).await {
                    let mut lock = st_arc.write();
                    argus_ingest::chain_intel::inject_wallet_into_ontology(&mut lock.ontology, &rep);
                    lock.ofac_crypto_count = ofac.len();
                    lock.crypto_wallet_report = Some(rep);
                }
            });
            json!({ "ok": true, "data": { "queued": true, "chain": chain, "address": addr } })
        }
        "verify_claim" => {
            let claim = args.get("claim").and_then(|v| v.as_str()).unwrap_or("").trim();
            if claim.is_empty() {
                return json!({ "ok": false, "error": "claim bos olamaz" });
            }
            let loc = args.get("location").and_then(|v| v.as_str());
            let explicit_ll = match (
                args.get("lat").and_then(|v| v.as_f64()),
                args.get("lon").and_then(|v| v.as_f64()),
            ) {
                (Some(la), Some(lo)) => Some((la, lo)),
                _ => None,
            };
            let st = state.read();
            let rep = argus_core::tradecraft::verify_claim(&st, claim, loc, explicit_ll);
            json!({ "ok": true, "data": rep })
        }
        _ => json!({ "ok": false, "error": format!("Bilinmeyen arac: {}", tool) }),
    }
}

/// JSON-RPC 2.0 MCP isteğini işler (önce canlı TUI soketine köprüler, yoksa yerel state kullanır)
pub async fn process_mcp_jsonrpc(req: &Value, fallback_state: &Arc<RwLock<AppState>>) -> Option<Value> {
    let id = req.get("id").cloned();
    let method = req.get("method").and_then(|v| v.as_str()).unwrap_or("");

    // Bildirimlerde (id yok) yanıt dönülmez
    let req_id = id?;

    match method {
        "initialize" => Some(json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "result": {
                "protocolVersion": "2024-11-05",
                "capabilities": { "tools": {} },
                "serverInfo": {
                    "name": "project-sentinel-mcp",
                    "version": env!("CARGO_PKG_VERSION")
                }
            }
        })),
        "tools/list" => Some(json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "result": { "tools": mcp_tools_schema() }
        })),
        "tools/call" => {
            let params = req.get("params").cloned().unwrap_or_else(|| json!({}));
            let payload = match try_call_live_tui_socket(&params).await {
                Some(live_resp) => live_resp,
                None => handle_tool_dispatch(fallback_state, &params),
            };
            let is_err = !payload.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);
            let txt = serde_json::to_string_pretty(&payload).unwrap_or_else(|_| "{}".to_string());
            Some(json!({
                "jsonrpc": "2.0",
                "id": req_id,
                "result": {
                    "isError": is_err,
                    "content": [{ "type": "text", "text": txt }]
                }
            }))
        }
        _ => Some(json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "error": { "code": -32601, "message": format!("Desteklenmeyen metot: {}", method) }
        })),
    }
}

async fn try_call_live_tui_socket(params: &Value) -> Option<Value> {
    let path = ipc_socket_path();
    let stream = UnixStream::connect(&path).await.ok()?;
    let (reader, mut writer) = stream.into_split();
    let mut line = serde_json::to_string(params).ok()?;
    line.push('\n');
    writer.write_all(line.as_bytes()).await.ok()?;
    let mut br = BufReader::new(reader);
    let mut resp_line = String::new();
    let n = tokio::time::timeout(
        std::time::Duration::from_secs(4),
        br.read_line(&mut resp_line),
    )
    .await
    .ok()?
    .ok()?;
    if n == 0 {
        return None;
    }
    serde_json::from_str(&resp_line).ok()
}

/// `argus-osint --mcp`: Stdio üzerinden MCP JSON-RPC 2.0 sunucusu çalıştırır.
pub async fn run_mcp_stdio_server(config: AppConfig) -> anyhow::Result<()> {
    let mut initial = AppState::new(config);
    let _ = initial.load_session();
    let fallback_state = Arc::new(RwLock::new(initial));

    let stdin = tokio::io::stdin();
    let mut stdout = tokio::io::stdout();
    let mut lines = BufReader::new(stdin).lines();

    while let Ok(Some(line)) = lines.next_line().await {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(req) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };
        if let Some(resp) = process_mcp_jsonrpc(&req, &fallback_state).await {
            let mut out = serde_json::to_string(&resp)?;
            out.push('\n');
            stdout.write_all(out.as_bytes()).await?;
            stdout.flush().await?;
        }
    }
    Ok(())
}

/// `argus-osint --doctor`: Yapılandırma, font, simge paketi ve canlı uç nokta teşhis raporu.
pub async fn run_doctor(config_path: &Path) -> anyhow::Result<()> {
    use argus_core::i18n::t;
    println!("=== PROJECT SENTINEL v3 // --doctor {} ===", t("TESHIS RAPORU", "DIAGNOSTIC REPORT"));
    let cfg_exists = config_path.exists();
    let cfg = AppConfig::load_from_file(config_path).unwrap_or_else(|_| AppConfig::load_or_default());
    println!(
        "[CFG]  {} : {} ({})",
        t("config dosyasi", "config file   "),
        config_path.display(),
        if cfg_exists { "OK" } else { t("VARSAYILAN", "DEFAULT") }
    );
    println!(
        "[STN]  {} : {} ({:.4}N, {:.4}E)",
        t("istasyon      ", "station       "),
        cfg.station.name, cfg.station.default_lat, cfg.station.default_lon
    );
    println!(
        "[LANG] {} : {}",
        t("arayuz dili   ", "ui language   "),
        argus_core::active_lang().label()
    );

    // Font & Simge Paketi
    let tactical_ok = crate::icon_pack::tactical_font_installed();
    println!(
        "[FONT] ArgusTactical  : {}",
        if tactical_ok {
            t(
                "KURULU (~/.local/share/fonts/ArgusTactical.ttf)",
                "INSTALLED (~/.local/share/fonts/ArgusTactical.ttf)",
            )
        } else {
            t(
                "EKSIK (cargo run --bin argus-fontgen && cp assets/fonts/ArgusTactical.ttf ~/.local/share/fonts/)",
                "MISSING (cargo run --bin argus-fontgen && cp assets/fonts/ArgusTactical.ttf ~/.local/share/fonts/)",
            )
        }
    );
    let custom_icons = crate::icon_pack::custom_icons_path();
    println!(
        "[ICON] icons.toml     : {} ({})",
        custom_icons.display(),
        if custom_icons.exists() {
            t("MEVCUT", "PRESENT")
        } else {
            t("OTOMATIK SABLON (P -> OZEL)", "AUTO TEMPLATE (P -> CUSTOM)")
        }
    );
    let omarchy_ok = std::env::var("HOME")
        .ok()
        .map(|h| PathBuf::from(h).join(".local/state/omarchy/current/theme/colors.toml").exists())
        .unwrap_or(false);
    println!(
        "[THM]  {} : {}",
        t("Omarchy Tema  ", "Omarchy Theme "),
        if omarchy_ok {
            t("CANLI ALGILANDI", "LIVE DETECTED")
        } else {
            t("BULUNAMADI (Mat Grafit yedegi)", "NOT FOUND (Matte Graphite fallback)")
        }
    );

    // API anahtarı varlık kontrolü (ASLA değer basılmaz!)
    let key_badge = |opt: &Option<String>| {
        if opt.is_some() {
            t("TANIMLI", "CONFIGURED")
        } else {
            t("YOK (Opsiyonel)", "NOT SET (Optional)")
        }
    };
    println!(
        "\n--- {} ---",
        t(
            "API ANAHTARI DURUMU (DEGERLER GIZLI)",
            "API KEY STATUS (VALUES REDACTED)"
        )
    );
    println!("  AISStream VHF   : {}", key_badge(&cfg.api_keys.aisstream_key));
    println!("  NASA FIRMS      : {}", key_badge(&cfg.api_keys.nasa_firms_key));
    println!("  Gemini AI       : {}", key_badge(&cfg.api_keys.gemini_key));
    println!(
        "  {} : {}",
        t("Yerel Ollama   ", "Local Ollama   "),
        key_badge(&cfg.api_keys.ollama_url)
    );
    println!("  Shodan          : {}", key_badge(&cfg.api_keys.shodan_key));
    println!("  OpenWeather     : {}", key_badge(&cfg.api_keys.openweather_key));
    println!("  Local RTL-SDR   : {}", key_badge(&cfg.api_keys.local_adsb_url));
    println!("  FRED Macro      : {}", key_badge(&cfg.api_keys.fred_key));
    let llm_str = argus_ingest::llm_router::resolve_llm(&cfg)
        .map(|r| format!("{} ({})", r.provider.name(), r.model))
        .unwrap_or_else(|| t("YOK (Opsiyonel)", "NOT SET (Optional)").to_string());
    println!("  LLM Router      : {}", llm_str);
    println!(
        "  2-Way Ops Bot   : TG={} | Discord={}",
        key_badge(&cfg.notifications.telegram_bot_token),
        key_badge(&cfg.notifications.discord_webhook_url)
    );

    // SQLite Vault & SatNOGS Önbellek Durumu
    let vault_path = argus_vault::IntelligenceVault::default_db_path();
    if let Ok(v) = argus_vault::IntelligenceVault::open_default() {
        let vs = v.stats();
        v.shutdown();
        println!(
            "\n[VAULT] SQLite FTS5   : {} ({} KB │ {} {} │ {} {} │ {} {})",
            vault_path.display(),
            vs.db_size_bytes / 1024,
            vs.track_rows,
            t("iz", "tracks"),
            vs.intel_rows,
            t("kayit", "records"),
            vs.case_rows,
            t("vaka", "cases")
        );
    } else {
        println!(
            "\n[VAULT] SQLite FTS5   : {} ({})",
            vault_path.display(),
            t("OLUSTURULACAK", "WILL BE CREATED")
        );
    }
    let sat_cache = argus_ingest::satnogs::cache_path();
    println!(
        "[SAT]  SatNOGS DB     : {} ({})",
        sat_cache.display(),
        if sat_cache.exists() {
            t("ONBELLEK MEVCUT", "CACHED")
        } else {
            t("ILK CALISMADA CEKILECEK", "FETCHES ON FIRST RUN")
        }
    );

    // Canlı TUI IPC soketi
    let sock = ipc_socket_path();
    println!(
        "[MCP]  {} : {} ({} | {})",
        t("TUI IPC Soketi", "TUI IPC Socket"),
        sock.display(),
        if sock.exists() {
            t("CANLI TUI ACIK", "LIVE TUI ATTACHED")
        } else {
            t("KAPALI (MCP headless calisir)", "OFFLINE (MCP runs headless)")
        },
        t("24 MCP v3 araci", "24 MCP v3 tools")
    );
    println!("=== {} ===", t("TESHIS TAMAMLANDI", "DIAGNOSTICS COMPLETE"));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_mcp_jsonrpc_initialize_list_and_call() {
        let st = Arc::new(RwLock::new(AppState::new(AppConfig::default())));

        let init = process_mcp_jsonrpc(&json!({"jsonrpc":"2.0","id":1,"method":"initialize"}), &st)
            .await
            .expect("init resp");
        assert_eq!(init["result"]["serverInfo"]["name"], "project-sentinel-mcp");

        let list = process_mcp_jsonrpc(&json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}), &st)
            .await
            .expect("list resp");
        let tools = list["result"]["tools"].as_array().expect("tools array");
        assert_eq!(tools.len(), 24);

        let conv_resp = handle_tool_dispatch(
            &st,
            &json!({ "name": "get_convergence_cards", "arguments": { "limit": 5 } }),
        );
        assert_eq!(conv_resp["ok"], true);

        let verify_resp = handle_tool_dispatch(
            &st,
            &json!({ "name": "verify_claim", "arguments": { "claim": "Test strike near Incirlik", "location": "Incirlik" } }),
        );
        assert_eq!(verify_resp["ok"], true);

        let cii_resp = handle_tool_dispatch(
            &st,
            &json!({ "name": "get_cii_rankings", "arguments": { "limit": 5 } }),
        );
        assert_eq!(cii_resp["ok"], true);
        assert_eq!(cii_resp["data"].as_array().map(|a| a.len()), Some(5));

        let fly_resp = handle_tool_dispatch(
            &st,
            &json!({ "name": "fly_to", "arguments": { "place": "Incirlik" } }),
        );
        assert_eq!(fly_resp["ok"], true);
        assert!((st.read().map_center_lat - 37.0021).abs() < 0.05);

        let add_ev = handle_tool_dispatch(
            &st,
            &json!({
                "name": "manage_case_ach",
                "arguments": {
                    "action": "add_evidence",
                    "source": "ADS-B",
                    "summary": "FORTE11 Karadeniz ISR devriyesi"
                }
            }),
        );
        assert_eq!(add_ev["ok"], true);
        assert_eq!(add_ev["data"]["admiralty"], "A1");

        let eval_ach = handle_tool_dispatch(
            &st,
            &json!({ "name": "manage_case_ach", "arguments": { "action": "evaluate" } }),
        );
        assert_eq!(eval_ach["ok"], true);
        assert_eq!(eval_ach["data"]["evidence_count"], 1);
    }
}
