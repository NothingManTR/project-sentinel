use crate::types::{Domain, TargetTrack};
use chrono::{DateTime, TimeZone, Utc};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::fmt::Write as FmtWrite;
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Seek, SeekFrom, Write as IoWrite};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompactTrackPoint {
    pub id: String,
    pub callsign: String,
    pub domain: Domain,
    pub lat: f32,
    pub lon: f32,
    pub alt_m: f32,
    pub spd_kts: f32,
    pub hdg_deg: f32,
    pub is_military: bool,
}

impl Default for CompactTrackPoint {
    fn default() -> Self {
        Self {
            id: String::new(),
            callsign: String::new(),
            domain: Domain::Air,
            lat: 0.0,
            lon: 0.0,
            alt_m: 0.0,
            spd_kts: 0.0,
            hdg_deg: 0.0,
            is_military: false,
        }
    }
}

fn finite_f32(v: f64) -> f32 {
    if v.is_finite() { v as f32 } else { 0.0 }
}

impl CompactTrackPoint {
    pub fn from_track(t: &TargetTrack) -> Self {
        Self {
            id: t.id.clone(),
            callsign: t.callsign.clone(),
            domain: t.domain,
            lat: finite_f32(t.geo.lat),
            lon: finite_f32(t.geo.lon),
            alt_m: finite_f32(t.geo.alt_m.unwrap_or(0.0)),
            spd_kts: finite_f32(t.speed_kts.unwrap_or(0.0)),
            hdg_deg: finite_f32(t.heading_deg.unwrap_or(0.0)),
            is_military: t.is_military,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DvrSnapshot {
    pub timestamp: DateTime<Utc>,
    pub tracks: Vec<CompactTrackPoint>,
    pub conflict_count: usize,
    pub alert_summary: String,
}

impl Default for DvrSnapshot {
    fn default() -> Self {
        Self {
            timestamp: Utc
                .timestamp_opt(0, 0)
                .single()
                .unwrap_or_else(Utc::now),
            tracks: Vec::new(),
            conflict_count: 0,
            alert_summary: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DvrTimeline {
    pub snapshots: VecDeque<DvrSnapshot>,
    pub replay_offset_mins: u32,
    pub last_recorded_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub is_playing: bool,
    #[serde(default = "default_play_speed")]
    pub play_speed: u8,
    #[serde(default)]
    pub active_archive: Option<String>,
    #[serde(default)]
    pub show_track_history: bool,
}

fn default_play_speed() -> u8 {
    1
}

impl Default for DvrTimeline {
    fn default() -> Self {
        Self {
            snapshots: VecDeque::new(),
            replay_offset_mins: 0,
            last_recorded_at: None,
            is_playing: false,
            play_speed: 1,
            active_archive: None,
            show_track_history: false,
        }
    }
}

impl DvrTimeline {
    pub fn record_if_due(&mut self, state: &crate::state::AppState) {
        self.record_if_due_in(state, Path::new("recordings"));
    }

    pub fn record_if_due_in(&mut self, state: &crate::state::AppState, dir: &Path) {
        let now = Utc::now();
        if let Some(last) = self.last_recorded_at {
            if now >= last && (now - last).num_seconds() < 60 {
                return;
            }
        }

        const MAX_DVR_TRACKS_PER_SNAP: usize = 1000;
        const MAX_LIVE_DVR_SNAPSHOTS: usize = 180;
        let mut tracks = Vec::with_capacity(state.targets.len().min(MAX_DVR_TRACKS_PER_SNAP));
        for t in state.targets.iter().filter(|t| t.is_military) {
            if tracks.len() >= MAX_DVR_TRACKS_PER_SNAP {
                break;
            }
            tracks.push(CompactTrackPoint::from_track(t));
        }
        if tracks.len() < MAX_DVR_TRACKS_PER_SNAP {
            for t in state.targets.iter().filter(|t| !t.is_military) {
                if tracks.len() >= MAX_DVR_TRACKS_PER_SNAP {
                    break;
                }
                tracks.push(CompactTrackPoint::from_track(t));
            }
        }

        let alert_summary = state
            .alerts
            .iter()
            .rev()
            .take(3)
            .map(|a| a.message.as_str())
            .collect::<Vec<_>>()
            .join(" | ");

        let snap = DvrSnapshot {
            timestamp: now,
            tracks,
            conflict_count: state.acled_events.len(),
            alert_summary,
        };

        // Arsiv inceleme modunda degilsek RAM halka tamponunu guncelle (maks 180 kare = 3 saat)
        if self.active_archive.is_none() {
            while self.snapshots.len() >= MAX_LIVE_DVR_SNAPSHOTS {
                self.snapshots.pop_front();
            }
            self.snapshots.push_back(snap.clone());
        }
        self.last_recorded_at = Some(now);

        let _ = append_snapshot_jsonl(dir, &snap);
    }

    pub fn max_offset_mins(&self) -> u32 {
        if let (Some(oldest), Some(newest)) = (self.snapshots.front(), self.snapshots.back()) {
            let span = (newest.timestamp - oldest.timestamp)
                .num_minutes()
                .unsigned_abs()
                .min(1440) as u32;
            span.max(self.snapshots.len().saturating_sub(1).min(1440) as u32)
                .clamp(60, 1440)
        } else {
            60
        }
    }

    pub fn active_snapshot(&self) -> Option<&DvrSnapshot> {
        if self.replay_offset_mins == 0 && self.active_archive.is_none() {
            return None;
        }
        if self.snapshots.is_empty() {
            return None;
        }
        let newest = self.snapshots.back()?;
        let oldest = self.snapshots.front()?;
        let span_secs = (newest.timestamp - oldest.timestamp).num_seconds().abs();

        if span_secs >= 60 {
            let target_ts = newest.timestamp - chrono::Duration::minutes(self.replay_offset_mins as i64);
            let mut best: Option<&DvrSnapshot> = None;
            let mut best_diff = i64::MAX;
            for snap in &self.snapshots {
                let diff = (snap.timestamp - target_ts).num_seconds().abs();
                if diff < best_diff {
                    best_diff = diff;
                    best = Some(snap);
                }
            }
            best
        } else {
            let idx = self
                .snapshots
                .len()
                .saturating_sub(1 + self.replay_offset_mins as usize);
            self.snapshots.get(idx)
        }
    }

    pub fn step_offset(&mut self, delta_mins: i32) {
        self.step_offset_in(delta_mins, Path::new("recordings"));
    }

    pub fn step_offset_in(&mut self, delta_mins: i32, dir: &Path) {
        if delta_mins == 0 {
            self.replay_offset_mins = 0;
            self.is_playing = false;
            if self.active_archive.is_some() {
                self.active_archive = None;
                let _ = self.load_recent_from_dir(dir, 180);
            }
        } else {
            let max_m = self.max_offset_mins() as i64;
            self.replay_offset_mins =
                (self.replay_offset_mins as i64 - delta_mins as i64).clamp(0, max_m) as u32;
            if self.replay_offset_mins == 0 {
                self.is_playing = false;
            }
        }
    }

    pub fn toggle_play(&mut self) {
        if self.snapshots.is_empty() {
            self.is_playing = false;
            return;
        }
        self.is_playing = !self.is_playing;
        if self.is_playing && self.replay_offset_mins == 0 {
            let span = self.max_offset_mins().min(60);
            self.replay_offset_mins = span.max(1);
        }
    }

    pub fn cycle_speed(&mut self) {
        self.play_speed = match self.play_speed {
            1 => 5,
            5 => 10,
            _ => 1,
        };
    }

    /// Otomatik oynatma adimi: geriden CANLI'ya dogru ilerler.
    pub fn advance_playback(&mut self) -> bool {
        if !self.is_playing || self.snapshots.is_empty() {
            return false;
        }
        let step = (self.play_speed.max(1)) as u32;
        if self.replay_offset_mins <= step {
            self.replay_offset_mins = 0;
            self.is_playing = false;
        } else {
            self.replay_offset_mins -= step;
        }
        true
    }

    /// Secili hedef ID'si icin yuklu DVR karelerindeki tum rota noktalarini (lon, lat) cikarir.
    pub fn extract_track_history(&self, target_id: &str) -> Vec<(f64, f64)> {
        let mut pts: Vec<(f64, f64)> = Vec::new();
        for snap in &self.snapshots {
            if let Some(tp) = snap.tracks.iter().find(|t| t.id == target_id) {
                if !tp.lon.is_finite() || !tp.lat.is_finite() {
                    continue;
                }
                let pt = (tp.lon as f64, tp.lat as f64);
                let should_push = match pts.last() {
                    Some(&(lx, ly)) => (lx - pt.0).abs() > 0.0005 || (ly - pt.1).abs() > 0.0005,
                    None => true,
                };
                if should_push {
                    pts.push(pt);
                }
            }
        }
        pts
    }

    /// `recordings/` dizinindeki `timeline_*.jsonl` arsiv dosyalarini yeninden eskiye listeler.
    pub fn list_archive_files(dir: &Path) -> Vec<String> {
        let mut out = Vec::new();
        if let Ok(rd) = fs::read_dir(dir) {
            for ent in rd.flatten() {
                let name = ent.file_name().to_string_lossy().to_string();
                if name.starts_with("timeline_") && name.ends_with(".jsonl") {
                    out.push(name);
                }
            }
        }
        out.sort();
        out.reverse();
        out
    }

    /// Belirli bir JSONL arsiv dosyasindan yalnizca dosya kuyrugundan (tail-seek) son `max_snapshots` kaydi RAM'e yukler.
    /// 350+ MB gunluk arsivlerde bile tum dosyayi RAM'e okumadan < 16 MB kuyruk taramasi yapar!
    pub fn load_jsonl_file(&mut self, path: &Path, max_snapshots: usize) -> std::io::Result<usize> {
        if max_snapshots == 0 {
            self.snapshots.clear();
            return Ok(0);
        }
        let mut file = File::open(path)?;
        let file_len = file.metadata()?.len();
        // Kare basina ~320 KB ortalama; dev dosyalarda en fazla 20 MB kuyruk oku
        let tail_budget = (max_snapshots.max(1) as u64)
            .saturating_mul(320_000)
            .clamp(2 * 1024 * 1024, 20 * 1024 * 1024);

        let skipped_head = if file_len > tail_budget {
            file.seek(SeekFrom::End(-(tail_budget as i64)))?;
            true
        } else {
            false
        };

        let mut reader = BufReader::with_capacity(64 * 1024, file);
        let mut raw_line = Vec::with_capacity(64 * 1024);
        if skipped_head {
            // Ilk yarim satiri (cok-baytli UTF-8 ortasina denk gelse bile) guvenle atla
            let _ = reader.read_until(b'\n', &mut raw_line)?;
            raw_line.clear();
        }

        let mut loaded: VecDeque<DvrSnapshot> = VecDeque::with_capacity(max_snapshots.min(128));
        loop {
            raw_line.clear();
            let n = reader.read_until(b'\n', &mut raw_line)?;
            if n == 0 {
                break;
            }
            let Ok(text) = std::str::from_utf8(&raw_line) else {
                continue;
            };
            let trimmed = text.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Ok(snap) = serde_json::from_str::<DvrSnapshot>(trimmed) {
                if loaded.len() >= max_snapshots {
                    loaded.pop_front();
                }
                loaded.push_back(snap);
            }
        }
        let count = loaded.len();
        self.snapshots = loaded;
        if let Some(last) = self.snapshots.back() {
            self.last_recorded_at = Some(last.timestamp);
        }
        Ok(count)
    }

    /// Acilista bugunun (veya en guncel) `timeline_*.jsonl` dosyasindan son kareleri yukler.
    pub fn load_recent_from_dir(&mut self, dir: &Path, max_snapshots: usize) -> usize {
        let today = format!("timeline_{}.jsonl", Utc::now().format("%Y%m%d"));
        let today_path = dir.join(&today);
        if today_path.exists() {
            if let Ok(n) = self.load_jsonl_file(&today_path, max_snapshots) {
                return n;
            }
        }
        if let Some(latest) = Self::list_archive_files(dir).first() {
            if let Ok(n) = self.load_jsonl_file(&dir.join(latest), max_snapshots) {
                return n;
            }
        }
        0
    }

    /// Arsiv dosyalari arasinda dongusel gecis yapar (CANLI -> arsiv_0 -> arsiv_1 -> CANLI).
    pub fn cycle_archive_in(&mut self, dir: &Path) -> Option<String> {
        let files = Self::list_archive_files(dir);
        if files.is_empty() {
            return None;
        }
        let start_idx = match &self.active_archive {
            None => Some(0),
            Some(cur) => {
                let pos = files.iter().position(|f| f == cur);
                match pos {
                    Some(i) if i + 1 < files.len() => Some(i + 1),
                    _ => None,
                }
            }
        };
        if let Some(start) = start_idx {
            for fname in &files[start..] {
                if let Ok(loaded) = self.load_jsonl_file(&dir.join(fname), 360) {
                    if loaded > 0 {
                        self.active_archive = Some(fname.clone());
                        self.replay_offset_mins = self.max_offset_mins().min(60);
                        self.is_playing = false;
                        return Some(fname.clone());
                    }
                }
            }
        }
        self.active_archive = None;
        self.replay_offset_mins = 0;
        self.is_playing = false;
        let _ = self.load_recent_from_dir(dir, 180);
        None
    }
}

fn push_json_str(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn push_json_f32(out: &mut String, v: f32) {
    if v.is_finite() {
        let _ = write!(out, "{:.4}", v);
    } else {
        out.push_str("0.0");
    }
}

fn domain_variant_name(d: Domain) -> &'static str {
    match d {
        Domain::Air => "Air",
        Domain::Sea => "Sea",
        Domain::Space => "Space",
        Domain::News => "News",
        Domain::Cyber => "Cyber",
        Domain::Geo => "Geo",
        Domain::Conflict => "Conflict",
    }
}

fn snapshot_to_json_line(snap: &DvrSnapshot) -> String {
    let mut out = String::with_capacity(256 + snap.tracks.len() * 96);
    out.push_str("{\"timestamp\":");
    push_json_str(&mut out, &snap.timestamp.to_rfc3339());
    let _ = write!(out, ",\"conflict_count\":{}", snap.conflict_count);
    out.push_str(",\"alert_summary\":");
    push_json_str(&mut out, &snap.alert_summary);
    out.push_str(",\"tracks\":[");
    for (i, t) in snap.tracks.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str("{\"id\":");
        push_json_str(&mut out, &t.id);
        out.push_str(",\"callsign\":");
        push_json_str(&mut out, &t.callsign);
        out.push_str(",\"domain\":");
        push_json_str(&mut out, domain_variant_name(t.domain));
        out.push_str(",\"lat\":");
        push_json_f32(&mut out, t.lat);
        out.push_str(",\"lon\":");
        push_json_f32(&mut out, t.lon);
        out.push_str(",\"alt_m\":");
        push_json_f32(&mut out, t.alt_m);
        out.push_str(",\"spd_kts\":");
        push_json_f32(&mut out, t.spd_kts);
        out.push_str(",\"hdg_deg\":");
        push_json_f32(&mut out, t.hdg_deg);
        let _ = write!(out, ",\"is_military\":{}", t.is_military);
        out.push('}');
    }
    out.push_str("]}");
    out
}

fn append_snapshot_jsonl(dir: &Path, snap: &DvrSnapshot) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    let filename = format!("timeline_{}.jsonl", snap.timestamp.format("%Y%m%d"));
    let path = dir.join(filename);
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    let line = snapshot_to_json_line(snap);
    writeln!(file, "{}", line)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AppConfig;
    use crate::state::AppState;
    use crate::types::GeoPoint;

    #[test]
    fn test_dvr_step_and_active_snapshot() {
        let mut dvr = DvrTimeline::default();
        let base = Utc::now();
        for mins_ago in [30i64, 15, 5, 0] {
            dvr.snapshots.push_back(DvrSnapshot {
                timestamp: base - chrono::Duration::minutes(mins_ago),
                tracks: vec![CompactTrackPoint {
                    id: format!("T{}", mins_ago),
                    callsign: format!("CS{}", mins_ago),
                    domain: Domain::Air,
                    lat: 41.0,
                    lon: 29.0,
                    alt_m: 1000.0,
                    spd_kts: 250.0,
                    hdg_deg: 90.0,
                    is_military: true,
                }],
                conflict_count: mins_ago as usize,
                alert_summary: String::new(),
            });
        }

        assert!(dvr.active_snapshot().is_none());

        dvr.step_offset(-15);
        assert_eq!(dvr.replay_offset_mins, 15);
        let snap15 = dvr.active_snapshot().expect("snapshot at -15m");
        assert_eq!(snap15.conflict_count, 15);

        dvr.step_offset(-5);
        assert_eq!(dvr.replay_offset_mins, 20);

        dvr.step_offset(-50);
        assert_eq!(dvr.replay_offset_mins, 60);

        dvr.step_offset(0);
        assert_eq!(dvr.replay_offset_mins, 0);
        assert!(dvr.active_snapshot().is_none());
    }

    #[test]
    fn test_dvr_record_if_due_prioritizes_military_and_writes_jsonl() {
        let tmp_dir = std::env::temp_dir().join("argus_osint_test_dvr");
        let _ = fs::remove_dir_all(&tmp_dir);

        let mut st = AppState::new(AppConfig::default());
        for i in 0..5 {
            st.upsert_target(TargetTrack {
                id: format!("CIV{}", i),
                callsign: format!("THY{}", i),
                domain: Domain::Air,
                geo: GeoPoint::new(41.0, 29.0, Some(9000.0)),
                alt_geom: None,
                speed_kts: Some(450.0),
                heading_deg: Some(90.0),
                vertical_rate_fpm: None,
                squawk: None,
                is_military: false,
                operator_country: None,
                operator_branch: None,
                airframe_or_vessel_class: None,
                origin: None,
                destination: None,
                vessel_type: None,
                info: String::new(),
                last_seen: Utc::now(),
            });
        }
        st.upsert_target(TargetTrack {
            id: "MIL1".to_string(),
            callsign: "TUAF01".to_string(),
            domain: Domain::Air,
            geo: GeoPoint::new(40.5, 29.5, Some(10000.0)),
            alt_geom: None,
            speed_kts: Some(500.0),
            heading_deg: Some(180.0),
            vertical_rate_fpm: None,
            squawk: None,
            is_military: true,
            operator_country: None,
            operator_branch: None,
            airframe_or_vessel_class: None,
            origin: None,
            destination: None,
            vessel_type: None,
            info: String::new(),
            last_seen: Utc::now(),
        });

        let mut dvr = DvrTimeline::default();
        dvr.record_if_due_in(&st, &tmp_dir);
        assert_eq!(dvr.snapshots.len(), 1);
        assert_eq!(dvr.snapshots[0].tracks.len(), 6);
        assert!(dvr.snapshots[0].tracks[0].is_military);
        assert_eq!(dvr.snapshots[0].tracks[0].id, "MIL1");

        // Immediate second call (< 60s) should skip
        dvr.record_if_due_in(&st, &tmp_dir);
        assert_eq!(dvr.snapshots.len(), 1);

        let filename = format!("timeline_{}.jsonl", dvr.snapshots[0].timestamp.format("%Y%m%d"));
        let jsonl = fs::read_to_string(tmp_dir.join(&filename)).expect("jsonl file");
        assert!(jsonl.contains("\"id\":\"MIL1\""));
        assert!(jsonl.contains("\"is_military\":true"));

        // Reload from disk & verify track history + playback
        let mut reloaded = DvrTimeline::default();
        let n = reloaded.load_recent_from_dir(&tmp_dir, 60);
        assert_eq!(n, 1);
        let hist = reloaded.extract_track_history("MIL1");
        assert_eq!(hist.len(), 1);
        assert!((hist[0].1 - 40.5).abs() < 0.01);

        reloaded.toggle_play();
        assert!(reloaded.is_playing);
        reloaded.cycle_speed();
        assert_eq!(reloaded.play_speed, 5);
        assert!(reloaded.advance_playback());

        let _ = fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_dvr_load_jsonl_handles_invalid_utf8_and_zero_max() {
        let tmp_dir = std::env::temp_dir().join("argus_osint_test_dvr_utf8");
        let _ = fs::remove_dir_all(&tmp_dir);
        fs::create_dir_all(&tmp_dir).unwrap();
        let path = tmp_dir.join("timeline_20261121.jsonl");

        let valid_snap = DvrSnapshot {
            timestamp: Utc::now(),
            tracks: vec![],
            conflict_count: 3,
            alert_summary: "İstanbul Boğazı geçişi".to_string(),
        };
        let valid_line = snapshot_to_json_line(&valid_snap);
        let mut bytes = Vec::new();
        // Simulated mid-UTF-8 / corrupted line followed by a valid line
        bytes.extend_from_slice(&[0xFF, 0xFE, b'b', b'a', b'd', b'\n']);
        bytes.extend_from_slice(valid_line.as_bytes());
        bytes.push(b'\n');
        fs::write(&path, &bytes).unwrap();

        let mut dvr = DvrTimeline::default();
        assert_eq!(dvr.load_jsonl_file(&path, 0).unwrap(), 0);
        assert!(dvr.snapshots.is_empty());

        assert_eq!(dvr.load_jsonl_file(&path, 10).unwrap(), 1);
        assert_eq!(dvr.snapshots[0].conflict_count, 3);
        assert_eq!(dvr.snapshots[0].alert_summary, "İstanbul Boğazı geçişi");

        // Overflow-safe extreme delta_mins
        dvr.step_offset(i32::MIN);
        assert_eq!(dvr.replay_offset_mins, dvr.max_offset_mins());

        // cycle_archive_in skips empty/corrupt archive and loads valid one
        fs::write(tmp_dir.join("timeline_20261122.jsonl"), "not-json\n").unwrap();
        let mut cyc = DvrTimeline::default();
        assert_eq!(
            cyc.cycle_archive_in(&tmp_dir).as_deref(),
            Some("timeline_20261121.jsonl")
        );
        assert_eq!(cyc.snapshots.len(), 1);
        assert!(cyc.cycle_archive_in(&tmp_dir).is_none());
        assert!(cyc.active_archive.is_none());

        let _ = fs::remove_dir_all(&tmp_dir);
    }
}
