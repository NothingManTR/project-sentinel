//! SQLite WAL + FTS5 şema tanımı ve başlangıç kurulumu.

use rusqlite::Connection;

pub const SCHEMA_SQL: &str = r#"
PRAGMA journal_mode = WAL;
PRAGMA synchronous = NORMAL;
PRAGMA temp_store = MEMORY;
PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS track_history (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    ts_utc      INTEGER NOT NULL,
    domain      TEXT    NOT NULL,
    target_id   TEXT    NOT NULL,
    callsign    TEXT    NOT NULL,
    lat         REAL    NOT NULL,
    lon         REAL    NOT NULL,
    alt_m       REAL,
    speed_kts   REAL,
    heading_deg REAL,
    is_military INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS idx_track_hist_target_ts ON track_history(target_id, ts_utc DESC);
CREATE INDEX IF NOT EXISTS idx_track_hist_ts ON track_history(ts_utc);

CREATE TABLE IF NOT EXISTS intel_records (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    ts_utc      INTEGER NOT NULL,
    kind        TEXT    NOT NULL, -- NEWS, ALERT, EAM, CYBER, PIVOT, NOTE, PLAYBOOK
    source      TEXT    NOT NULL,
    admiralty   TEXT    NOT NULL DEFAULT 'C3',
    entity_id   TEXT,
    title       TEXT    NOT NULL,
    body        TEXT    NOT NULL,
    lat         REAL,
    lon         REAL,
    dedup_key   TEXT    UNIQUE
);
CREATE INDEX IF NOT EXISTS idx_intel_ts ON intel_records(ts_utc DESC);

CREATE VIRTUAL TABLE IF NOT EXISTS intel_fts USING fts5(
    title,
    body,
    source,
    kind,
    entity_id,
    content = 'intel_records',
    content_rowid = 'id'
);

CREATE TRIGGER IF NOT EXISTS intel_records_ai AFTER INSERT ON intel_records BEGIN
    INSERT INTO intel_fts(rowid, title, body, source, kind, entity_id)
    VALUES (new.id, new.title, new.body, new.source, new.kind, COALESCE(new.entity_id, ''));
END;

CREATE TRIGGER IF NOT EXISTS intel_records_ad AFTER DELETE ON intel_records BEGIN
    INSERT INTO intel_fts(intel_fts, rowid, title, body, source, kind, entity_id)
    VALUES ('delete', old.id, old.title, old.body, old.source, old.kind, COALESCE(old.entity_id, ''));
END;

CREATE TABLE IF NOT EXISTS cases_store (
    case_id     TEXT PRIMARY KEY,
    title       TEXT NOT NULL,
    updated_utc INTEGER NOT NULL,
    payload_json TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS ontology_store (
    slot        TEXT PRIMARY KEY,
    updated_utc INTEGER NOT NULL,
    payload_json TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS sweep_snapshots (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    ts_utc      INTEGER NOT NULL,
    velocity    TEXT    NOT NULL,
    tier        TEXT    NOT NULL,
    payload_json TEXT   NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_sweep_ts ON sweep_snapshots(ts_utc DESC);

CREATE TABLE IF NOT EXISTS temporal_baselines (
    stream_key  TEXT PRIMARY KEY,
    samples     INTEGER NOT NULL,
    mean        REAL    NOT NULL,
    m2          REAL    NOT NULL,
    updated_utc INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS convergence_history (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    ts_utc      INTEGER NOT NULL,
    card_id     TEXT    NOT NULL,
    score       INTEGER NOT NULL,
    trend       TEXT    NOT NULL,
    title       TEXT    NOT NULL,
    payload_json TEXT   NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_conv_ts ON convergence_history(ts_utc DESC);
"#;

pub fn init_schema(conn: &Connection) -> anyhow::Result<()> {
    conn.execute_batch(SCHEMA_SQL)?;
    Ok(())
}
