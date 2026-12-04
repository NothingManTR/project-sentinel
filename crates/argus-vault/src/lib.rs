//! SENTINEL v2 Gömülü İstihbarat Kasası (`argus-vault`)
//! SQLite WAL + FTS5 tam metin arama, 7 günlük hedef iz tarihçesi, kalıcı vaka/ACH deposu
//! ve TUI render döngüsünü asla bloklamayan asenkron toplu (batched) yazıcı.

pub mod schema;

use anyhow::Result;
use chrono::{DateTime, Utc};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultIntelRecord {
    pub ts_utc: i64,
    pub kind: String,
    pub source: String,
    pub admiralty: String,
    pub entity_id: Option<String>,
    pub title: String,
    pub body: String,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    pub dedup_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultTrackSample {
    pub ts_utc: i64,
    pub domain: String,
    pub target_id: String,
    pub callsign: String,
    pub lat: f64,
    pub lon: f64,
    pub alt_m: Option<f64>,
    pub speed_kts: Option<f64>,
    pub heading_deg: Option<f64>,
    pub is_military: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultSearchHit {
    pub id: i64,
    pub ts_utc: i64,
    pub kind: String,
    pub source: String,
    pub admiralty: String,
    pub entity_id: Option<String>,
    pub title: String,
    pub snippet: String,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VaultStats {
    pub db_path: String,
    pub db_size_bytes: u64,
    pub track_rows: u64,
    pub intel_rows: u64,
    pub case_rows: u64,
}

enum WriteOp {
    TrackBatch(Vec<VaultTrackSample>),
    Intel(VaultIntelRecord),
    SaveCase {
        case_id: String,
        title: String,
        payload_json: String,
    },
    SaveOntology(String),
    PruneOlderThan(i64),
    Flush(mpsc::SyncSender<()>),
    Shutdown,
}

#[derive(Clone)]
pub struct IntelligenceVault {
    db_path: Arc<PathBuf>,
    tx: Sender<WriteOp>,
}

impl IntelligenceVault {
    pub fn default_db_path() -> PathBuf {
        if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
            let t = xdg.trim();
            if !t.is_empty() {
                return PathBuf::from(t)
                    .join("argus-osint")
                    .join("sentinel_vault.db");
            }
        }
        if let Ok(home) = std::env::var("HOME") {
            let t = home.trim();
            if !t.is_empty() {
                return PathBuf::from(t)
                    .join(".local/share/argus-osint/sentinel_vault.db");
            }
        }
        PathBuf::from("sentinel_vault.db")
    }

    pub fn open_default() -> Result<Self> {
        Self::open_at(Self::default_db_path())
    }

    pub fn open_at(path: PathBuf) -> Result<Self> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        let conn = Connection::open(&path)?;
        schema::init_schema(&conn)?;
        drop(conn);

        let (tx, rx) = mpsc::channel::<WriteOp>();
        let writer_path = path.clone();
        std::thread::Builder::new()
            .name("argus-vault-writer".to_string())
            .spawn(move || {
                let Ok(mut conn) = Connection::open(&writer_path) else {
                    return;
                };
                let _ = schema::init_schema(&conn);
                let mut pending: Vec<WriteOp> = Vec::with_capacity(64);
                let mut last_flush = Instant::now();

                loop {
                    match rx.recv_timeout(Duration::from_millis(250)) {
                        Ok(WriteOp::Shutdown) => {
                            flush_ops(&mut conn, &mut pending);
                            break;
                        }
                        Ok(WriteOp::Flush(ack)) => {
                            flush_ops(&mut conn, &mut pending);
                            let _ = ack.send(());
                            last_flush = Instant::now();
                        }
                        Ok(op) => {
                            pending.push(op);
                            if pending.len() >= 120 || last_flush.elapsed() >= Duration::from_millis(500) {
                                flush_ops(&mut conn, &mut pending);
                                last_flush = Instant::now();
                            }
                        }
                        Err(mpsc::RecvTimeoutError::Timeout) => {
                            if !pending.is_empty() {
                                flush_ops(&mut conn, &mut pending);
                                last_flush = Instant::now();
                            }
                        }
                        Err(mpsc::RecvTimeoutError::Disconnected) => {
                            flush_ops(&mut conn, &mut pending);
                            break;
                        }
                    }
                }
            })?;

        Ok(Self {
            db_path: Arc::new(path),
            tx,
        })
    }

    pub fn path(&self) -> &Path {
        self.db_path.as_path()
    }

    pub fn enqueue_tracks(&self, batch: Vec<VaultTrackSample>) {
        if !batch.is_empty() {
            let _ = self.tx.send(WriteOp::TrackBatch(batch));
        }
    }

    pub fn enqueue_intel(&self, rec: VaultIntelRecord) {
        let _ = self.tx.send(WriteOp::Intel(rec));
    }

    pub fn save_case_json(&self, case_id: String, title: String, payload_json: String) {
        let _ = self.tx.send(WriteOp::SaveCase {
            case_id,
            title,
            payload_json,
        });
    }

    pub fn save_ontology_json(&self, payload_json: String) {
        let _ = self.tx.send(WriteOp::SaveOntology(payload_json));
    }

    pub fn prune_tracks_older_than_days(&self, days: i64) {
        let cutoff = Utc::now().timestamp() - (days.max(1) * 86400);
        let _ = self.tx.send(WriteOp::PruneOlderThan(cutoff));
    }

    pub fn flush(&self) {
        let (ack_tx, ack_rx) = mpsc::sync_channel(1);
        if self.tx.send(WriteOp::Flush(ack_tx)).is_ok() {
            let _ = ack_rx.recv_timeout(Duration::from_secs(3));
        }
    }

    pub fn shutdown(&self) {
        let _ = self.tx.send(WriteOp::Shutdown);
    }

    fn open_reader(&self) -> Result<Connection> {
        let conn = Connection::open(self.db_path.as_path())?;
        conn.busy_timeout(Duration::from_millis(800))?;
        Ok(conn)
    }

    /// FTS5 tam metin araması (tüm geçmiş haber, alarm, EAM, vaka ve siber kayıtlar)
    pub fn search_fts(&self, raw_query: &str, limit: usize) -> Result<Vec<VaultSearchHit>> {
        let sanitized = sanitize_fts_query(raw_query);
        let conn = self.open_reader()?;
        let lim = limit.clamp(1, 100) as i64;
        let mut out = Vec::new();

        if sanitized.is_empty() {
            let mut stmt = conn.prepare(
                "SELECT id, ts_utc, kind, source, admiralty, entity_id, title, substr(body, 1, 140), lat, lon
                 FROM intel_records ORDER BY ts_utc DESC LIMIT ?1",
            )?;
            let rows = stmt.query_map(params![lim], row_to_hit)?;
            for r in rows.flatten() {
                out.push(r);
            }
            return Ok(out);
        }

        let mut stmt = conn.prepare(
            "SELECT r.id, r.ts_utc, r.kind, r.source, r.admiralty, r.entity_id, r.title,
                    substr(r.body, 1, 140), r.lat, r.lon
             FROM intel_fts f
             JOIN intel_records r ON r.id = f.rowid
             WHERE intel_fts MATCH ?1
             ORDER BY r.ts_utc DESC
             LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![sanitized, lim], row_to_hit)?;
        for r in rows.flatten() {
            out.push(r);
        }
        Ok(out)
    }

    /// Belirli bir hedef kimliği (`target_id`) veya çağrı kodu için geçmiş iz noktalarını döndürür.
    pub fn query_track_history(
        &self,
        target_or_callsign: &str,
        limit: usize,
    ) -> Result<Vec<VaultTrackSample>> {
        let conn = self.open_reader()?;
        let lim = limit.clamp(1, 500) as i64;
        let pat = target_or_callsign.trim().to_uppercase();
        let mut stmt = conn.prepare(
            "SELECT ts_utc, domain, target_id, callsign, lat, lon, alt_m, speed_kts, heading_deg, is_military
             FROM track_history
             WHERE UPPER(target_id) = ?1 OR UPPER(callsign) = ?1
             ORDER BY ts_utc DESC
             LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![pat, lim], |row| {
            Ok(VaultTrackSample {
                ts_utc: row.get(0)?,
                domain: row.get(1)?,
                target_id: row.get(2)?,
                callsign: row.get(3)?,
                lat: row.get(4)?,
                lon: row.get(5)?,
                alt_m: row.get(6)?,
                speed_kts: row.get(7)?,
                heading_deg: row.get(8)?,
                is_military: row.get::<_, i64>(9)? != 0,
            })
        })?;
        Ok(rows.flatten().collect())
    }

    pub fn load_all_cases_json(&self) -> Result<Vec<(String, String, String)>> {
        let conn = self.open_reader()?;
        let mut stmt = conn.prepare(
            "SELECT case_id, title, payload_json FROM cases_store ORDER BY updated_utc DESC LIMIT 64",
        )?;
        let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
        Ok(rows.flatten().collect())
    }

    pub fn load_ontology_json(&self) -> Result<Option<String>> {
        let conn = self.open_reader()?;
        let mut stmt = conn.prepare("SELECT payload_json FROM ontology_store WHERE slot = 'main'")?;
        let mut rows = stmt.query([])?;
        if let Some(row) = rows.next()? {
            return Ok(Some(row.get(0)?));
        }
        Ok(None)
    }

    pub fn stats(&self) -> VaultStats {
        let db_size_bytes = fs::metadata(self.db_path.as_path())
            .map(|m| m.len())
            .unwrap_or(0);
        let mut st = VaultStats {
            db_path: self.db_path.display().to_string(),
            db_size_bytes,
            ..Default::default()
        };
        if let Ok(conn) = self.open_reader() {
            st.track_rows = conn
                .query_row("SELECT COUNT(*) FROM track_history", [], |r| r.get::<_, i64>(0))
                .unwrap_or(0)
                .max(0) as u64;
            st.intel_rows = conn
                .query_row("SELECT COUNT(*) FROM intel_records", [], |r| r.get::<_, i64>(0))
                .unwrap_or(0)
                .max(0) as u64;
            st.case_rows = conn
                .query_row("SELECT COUNT(*) FROM cases_store", [], |r| r.get::<_, i64>(0))
                .unwrap_or(0)
                .max(0) as u64;
        }
        st
    }
}

fn row_to_hit(row: &rusqlite::Row<'_>) -> rusqlite::Result<VaultSearchHit> {
    Ok(VaultSearchHit {
        id: row.get(0)?,
        ts_utc: row.get(1)?,
        kind: row.get(2)?,
        source: row.get(3)?,
        admiralty: row.get(4)?,
        entity_id: row.get(5)?,
        title: row.get(6)?,
        snippet: row.get(7)?,
        lat: row.get(8)?,
        lon: row.get(9)?,
    })
}

fn sanitize_fts_query(raw: &str) -> String {
    let tokens: Vec<String> = raw
        .split_whitespace()
        .map(|tok| {
            tok.chars()
                .filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_')
                .collect::<String>()
        })
        .filter(|t| !t.is_empty())
        .map(|t| format!("\"{}\"*", t))
        .collect();
    tokens.join(" ")
}

fn flush_ops(conn: &mut Connection, pending: &mut Vec<WriteOp>) {
    if pending.is_empty() {
        return;
    }
    let Ok(tx) = conn.transaction() else {
        pending.clear();
        return;
    };
    for op in pending.drain(..) {
        match op {
            WriteOp::TrackBatch(batch) => {
                if let Ok(mut stmt) = tx.prepare_cached(
                    "INSERT INTO track_history
                     (ts_utc, domain, target_id, callsign, lat, lon, alt_m, speed_kts, heading_deg, is_military)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                ) {
                    for s in batch {
                        let _ = stmt.execute(params![
                            s.ts_utc,
                            s.domain,
                            s.target_id,
                            s.callsign,
                            s.lat,
                            s.lon,
                            s.alt_m,
                            s.speed_kts,
                            s.heading_deg,
                            i64::from(s.is_military),
                        ]);
                    }
                }
            }
            WriteOp::Intel(r) => {
                let _ = tx.execute(
                    "INSERT OR IGNORE INTO intel_records
                     (ts_utc, kind, source, admiralty, entity_id, title, body, lat, lon, dedup_key)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                    params![
                        r.ts_utc,
                        r.kind,
                        r.source,
                        r.admiralty,
                        r.entity_id,
                        r.title,
                        r.body,
                        r.lat,
                        r.lon,
                        r.dedup_key,
                    ],
                );
            }
            WriteOp::SaveCase {
                case_id,
                title,
                payload_json,
            } => {
                let _ = tx.execute(
                    "INSERT INTO cases_store (case_id, title, updated_utc, payload_json)
                     VALUES (?1, ?2, ?3, ?4)
                     ON CONFLICT(case_id) DO UPDATE SET
                        title = excluded.title,
                        updated_utc = excluded.updated_utc,
                        payload_json = excluded.payload_json",
                    params![case_id, title, Utc::now().timestamp(), payload_json],
                );
            }
            WriteOp::SaveOntology(payload_json) => {
                let _ = tx.execute(
                    "INSERT INTO ontology_store (slot, updated_utc, payload_json)
                     VALUES ('main', ?1, ?2)
                     ON CONFLICT(slot) DO UPDATE SET
                        updated_utc = excluded.updated_utc,
                        payload_json = excluded.payload_json",
                    params![Utc::now().timestamp(), payload_json],
                );
            }
            WriteOp::PruneOlderThan(cutoff) => {
                let _ = tx.execute("DELETE FROM track_history WHERE ts_utc < ?1", params![cutoff]);
            }
            WriteOp::Flush(_) | WriteOp::Shutdown => {}
        }
    }
    let _ = tx.commit();
}

pub fn format_ts_utc(ts: i64) -> String {
    DateTime::<Utc>::from_timestamp(ts, 0)
        .map(|d| d.format("%Y-%m-%d %H:%M UTC").to_string())
        .unwrap_or_else(|| "-".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vault_wal_fts5_tracks_and_case_roundtrip() {
        let dir = std::env::temp_dir().join(format!(
            "argus_vault_test_{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(1)
        ));
        let db = dir.join("test_vault.db");
        let vault = IntelligenceVault::open_at(db.clone()).expect("open vault");

        vault.enqueue_tracks(vec![VaultTrackSample {
            ts_utc: Utc::now().timestamp(),
            domain: "AIR".into(),
            target_id: "ae0411".into(),
            callsign: "FORTE11".into(),
            lat: 43.1,
            lon: 32.5,
            alt_m: Some(16500.0),
            speed_kts: Some(330.0),
            heading_deg: Some(90.0),
            is_military: true,
        }]);
        vault.enqueue_intel(VaultIntelRecord {
            ts_utc: Utc::now().timestamp(),
            kind: "ALERT".into(),
            source: "PoL-Engine".into(),
            admiralty: "A1".into(),
            entity_id: Some("ae0411".into()),
            title: "Incirlik Sortie Surge".into(),
            body: "RQ-4B FORTE11 Black Sea ISR orbit detected near Crimea".into(),
            lat: Some(43.1),
            lon: Some(32.5),
            dedup_key: Some("alert-1".into()),
        });
        vault.save_case_json(
            "CASE-2026-01".into(),
            "Karadeniz ISR".into(),
            "{\"hypotheses\":2}".into(),
        );
        vault.flush();

        let hits = vault.search_fts("FORTE11 Crimea", 10).expect("fts5 search");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].admiralty, "A1");

        let hist = vault
            .query_track_history("FORTE11", 10)
            .expect("track history");
        assert_eq!(hist.len(), 1);
        assert_eq!(hist[0].target_id, "ae0411");

        let cases = vault.load_all_cases_json().expect("cases");
        assert_eq!(cases.len(), 1);
        assert_eq!(cases[0].0, "CASE-2026-01");

        let st = vault.stats();
        assert_eq!(st.track_rows, 1);
        assert_eq!(st.intel_rows, 1);
        assert_eq!(st.case_rows, 1);

        vault.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }
}
