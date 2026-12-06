//! Local SQLite cache.
//!
//! This database is disposable: the source of truth for personal data is the
//! append-only event log (`events`), which is mirrored to the user's sync
//! folder. `history` and `marks` are materialized from events with
//! commutative, idempotent rules, so events can arrive in any order and from
//! any device and every replica converges to the same state.

use crate::error::Result;
use crate::model::Video;
use parking_lot::Mutex;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Event {
    /// Globally unique: `<ts:013>-<device>-<seq>` for local events.
    pub id: String,
    /// Device id that produced the event (`pmvhaven` for account imports).
    pub d: String,
    /// Hybrid-ish logical clock: unix ms, strictly increasing per device.
    pub t: i64,
    /// Kind: watch | progress | mark | hist_del | hist_clear
    pub k: String,
    /// Subject (video id, or `<mark-kind>:<key>` for marks).
    #[serde(default)]
    pub v: String,
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub x: Value,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryItem {
    pub video: Video,
    pub last_watched: i64,
    pub first_watched: i64,
    pub plays: i64,
    pub position: f64,
    pub duration: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MarkItem {
    pub key: String,
    pub video: Option<Video>,
    pub data: Value,
    pub ts: i64,
}

pub struct Store {
    conn: Mutex<Connection>,
}

const SCHEMA: &str = r#"
PRAGMA journal_mode = WAL;
PRAGMA synchronous = NORMAL;
CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS videos (id TEXT PRIMARY KEY, json TEXT NOT NULL, updated_at INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS events (
  id TEXT PRIMARY KEY, d TEXT NOT NULL, t INTEGER NOT NULL, k TEXT NOT NULL,
  v TEXT NOT NULL DEFAULT '', x TEXT, pushed INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS idx_events_unpushed ON events(pushed, d);
CREATE TABLE IF NOT EXISTS history (
  video_id TEXT PRIMARY KEY, last_watched INTEGER NOT NULL, first_watched INTEGER NOT NULL,
  plays INTEGER NOT NULL DEFAULT 0, position REAL NOT NULL DEFAULT 0, duration REAL NOT NULL DEFAULT 0,
  progress_ts INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS idx_history_last ON history(last_watched DESC);
CREATE TABLE IF NOT EXISTS history_tomb (video_id TEXT PRIMARY KEY, ts INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS marks (
  kind TEXT NOT NULL, key TEXT NOT NULL, on_ INTEGER NOT NULL, data TEXT, ts INTEGER NOT NULL, dev TEXT NOT NULL,
  PRIMARY KEY (kind, key)
);
CREATE TABLE IF NOT EXISTS remote_files (backend TEXT NOT NULL, name TEXT NOT NULL, PRIMARY KEY (backend, name));
"#;

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        let conn = Connection::open(path)?;
        conn.execute_batch(SCHEMA)?;
        Ok(Self { conn: Mutex::new(conn) })
    }

    #[cfg(test)]
    pub fn memory() -> Self {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(SCHEMA).unwrap();
        Self { conn: Mutex::new(conn) }
    }

    /* ----------------------------- settings ----------------------------- */

    pub fn get_setting(&self, key: &str) -> Option<String> {
        self.conn
            .lock()
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| r.get(0))
            .optional()
            .ok()
            .flatten()
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.conn.lock().execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn get_json(&self, key: &str) -> Value {
        self.get_setting(key)
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or(Value::Null)
    }

    pub fn set_json(&self, key: &str, v: &Value) -> Result<()> {
        self.set_setting(key, &v.to_string())
    }

    /* ---------------------------- video cache ---------------------------- */

    pub fn cache_videos(&self, videos: &[Video]) -> Result<()> {
        let mut c = self.conn.lock();
        let tx = c.transaction()?;
        {
            let mut st = tx.prepare_cached(
                "INSERT INTO videos (id, json, updated_at) VALUES (?1, ?2, ?3)
                 ON CONFLICT(id) DO UPDATE SET json = excluded.json, updated_at = excluded.updated_at",
            )?;
            let now = now_ms();
            for v in videos.iter().filter(|v| !v.id.is_empty()) {
                st.execute(params![v.id, serde_json::to_string(v)?, now])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Insert snapshot only when we have nothing better cached.
    fn cache_snapshot(c: &Connection, v: &Video) -> Result<()> {
        if v.id.is_empty() {
            return Ok(());
        }
        c.execute(
            "INSERT OR IGNORE INTO videos (id, json, updated_at) VALUES (?1, ?2, 0)",
            params![v.id, serde_json::to_string(v)?],
        )?;
        Ok(())
    }

    fn video_in(c: &Connection, id: &str) -> Option<Video> {
        c.query_row("SELECT json FROM videos WHERE id = ?1", [id], |r| r.get::<_, String>(0))
            .optional()
            .ok()
            .flatten()
            .and_then(|j| serde_json::from_str(&j).ok())
    }

    /// Ids whose cached record is missing or only a sync snapshot.
    pub fn ids_needing_fetch(&self, ids: &[String]) -> Vec<String> {
        let c = self.conn.lock();
        ids.iter()
            .filter(|id| {
                c.query_row("SELECT updated_at FROM videos WHERE id = ?1", [id.as_str()], |r| r.get::<_, i64>(0))
                    .optional()
                    .ok()
                    .flatten()
                    .map_or(true, |t| t == 0)
            })
            .cloned()
            .collect()
    }

    /* ------------------------------ events ------------------------------ */

    /// Highest clock value this device has used (to keep the clock monotonic).
    pub fn max_ts_for(&self, device: &str) -> i64 {
        self.conn
            .lock()
            .query_row("SELECT COALESCE(MAX(t), 0) FROM events WHERE d = ?1", [device], |r| r.get(0))
            .unwrap_or(0)
    }

    /// Insert + materialize. Returns the number of events that were new.
    pub fn ingest(&self, events: &[Event], pushed: bool) -> Result<usize> {
        let mut c = self.conn.lock();
        let tx = c.transaction()?;
        let mut n = 0;
        for e in events {
            let inserted = tx.execute(
                "INSERT OR IGNORE INTO events (id, d, t, k, v, x, pushed) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![e.id, e.d, e.t, e.k, e.v, (!e.x.is_null()).then(|| e.x.to_string()), pushed as i64],
            )?;
            if inserted > 0 {
                apply(&tx, e)?;
                n += 1;
            }
        }
        tx.commit()?;
        Ok(n)
    }

    pub fn unpushed(&self, device: &str) -> Result<Vec<Event>> {
        let c = self.conn.lock();
        let mut st = c.prepare("SELECT id, d, t, k, v, x FROM events WHERE pushed = 0 AND d = ?1 ORDER BY t")?;
        let rows = st.query_map([device], row_event)?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    }

    pub fn events_by(&self, device: &str) -> Result<Vec<Event>> {
        let c = self.conn.lock();
        let mut st = c.prepare("SELECT id, d, t, k, v, x FROM events WHERE d = ?1 ORDER BY t")?;
        let rows = st.query_map([device], row_event)?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    }

    pub fn all_events(&self) -> Result<Vec<Event>> {
        let c = self.conn.lock();
        let mut st = c.prepare("SELECT id, d, t, k, v, x FROM events ORDER BY t")?;
        let rows = st.query_map([], row_event)?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    }

    pub fn mark_pushed(&self, ids: &[String]) -> Result<()> {
        let mut c = self.conn.lock();
        let tx = c.transaction()?;
        for id in ids {
            tx.execute("UPDATE events SET pushed = 1 WHERE id = ?1", [id])?;
        }
        tx.commit()?;
        Ok(())
    }

    /// After the sync target changes everything must be uploaded again.
    pub fn reset_sync_state(&self) -> Result<()> {
        let c = self.conn.lock();
        c.execute("UPDATE events SET pushed = 0", [])?;
        c.execute("DELETE FROM remote_files", [])?;
        Ok(())
    }

    pub fn event_count(&self) -> i64 {
        self.conn.lock().query_row("SELECT COUNT(*) FROM events", [], |r| r.get(0)).unwrap_or(0)
    }

    pub fn seen_remote(&self, backend: &str) -> Result<std::collections::HashSet<String>> {
        let c = self.conn.lock();
        let mut st = c.prepare("SELECT name FROM remote_files WHERE backend = ?1")?;
        let rows = st.query_map([backend], |r| r.get::<_, String>(0))?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    }

    pub fn set_seen_remote(&self, backend: &str, name: &str) -> Result<()> {
        self.conn
            .lock()
            .execute("INSERT OR IGNORE INTO remote_files (backend, name) VALUES (?1, ?2)", params![backend, name])?;
        Ok(())
    }

    pub fn forget_remote(&self, backend: &str, name: &str) -> Result<()> {
        self.conn
            .lock()
            .execute("DELETE FROM remote_files WHERE backend = ?1 AND name = ?2", params![backend, name])?;
        Ok(())
    }

    /* ------------------------------ history ------------------------------ */

    /// Frequent local position updates (not synced individually).
    pub fn set_position(&self, video_id: &str, position: f64, duration: f64) -> Result<()> {
        let now = now_ms();
        self.conn.lock().execute(
            "INSERT INTO history (video_id, last_watched, first_watched, plays, position, duration, progress_ts)
             VALUES (?1, ?2, ?2, 0, ?3, ?4, ?2)
             ON CONFLICT(video_id) DO UPDATE SET position = excluded.position,
               duration = CASE WHEN excluded.duration > 0 THEN excluded.duration ELSE history.duration END,
               progress_ts = excluded.progress_ts",
            params![video_id, now, position, duration],
        )?;
        Ok(())
    }

    fn clear_ts(c: &Connection) -> i64 {
        c.query_row("SELECT value FROM settings WHERE key = 'hist_clear_ts'", [], |r| r.get::<_, String>(0))
            .optional()
            .ok()
            .flatten()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0)
    }

    pub fn history(&self, limit: u32, offset: u32, query: Option<&str>) -> Result<Vec<HistoryItem>> {
        let c = self.conn.lock();
        let clear = Self::clear_ts(&c);
        let q = query.map(|q| format!("%{}%", q.to_lowercase()));
        let mut st = c.prepare_cached(
            "SELECT h.video_id, h.last_watched, h.first_watched, h.plays, h.position, h.duration, v.json
             FROM history h
             LEFT JOIN history_tomb t ON t.video_id = h.video_id
             LEFT JOIN videos v ON v.id = h.video_id
             WHERE h.last_watched > ?1 AND h.last_watched > COALESCE(t.ts, 0) AND h.plays > 0
               AND (?2 IS NULL OR lower(COALESCE(v.json, '')) LIKE ?2)
             ORDER BY h.last_watched DESC LIMIT ?3 OFFSET ?4",
        )?;
        let rows = st.query_map(params![clear, q, limit, offset], |r| {
            let id: String = r.get(0)?;
            let json: Option<String> = r.get(6)?;
            let video = json
                .and_then(|j| serde_json::from_str::<Video>(&j).ok())
                .unwrap_or_else(|| Video { id: id.clone(), title: "Unavailable video".into(), ..Default::default() });
            Ok(HistoryItem {
                video,
                last_watched: r.get(1)?,
                first_watched: r.get(2)?,
                plays: r.get(3)?,
                position: r.get(4)?,
                duration: r.get(5)?,
            })
        })?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    }

    pub fn history_count(&self) -> i64 {
        let c = self.conn.lock();
        let clear = Self::clear_ts(&c);
        c.query_row(
            "SELECT COUNT(*) FROM history h LEFT JOIN history_tomb t ON t.video_id = h.video_id
             WHERE h.last_watched > ?1 AND h.last_watched > COALESCE(t.ts, 0) AND h.plays > 0",
            [clear],
            |r| r.get(0),
        )
        .unwrap_or(0)
    }

    /// `{ id: [fraction, position] }` for watched badges and resume.
    pub fn progress_map(&self) -> Result<serde_json::Map<String, Value>> {
        let c = self.conn.lock();
        let clear = Self::clear_ts(&c);
        let mut st = c.prepare(
            "SELECT h.video_id, h.position, h.duration FROM history h
             LEFT JOIN history_tomb t ON t.video_id = h.video_id
             WHERE h.last_watched > ?1 AND h.last_watched > COALESCE(t.ts, 0)",
        )?;
        let rows = st.query_map([clear], |r| Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?, r.get::<_, f64>(2)?)))?;
        let mut m = serde_json::Map::new();
        for (id, pos, dur) in rows.flatten() {
            let frac = if dur > 0.0 { (pos / dur).clamp(0.0, 1.0) } else { 0.0 };
            m.insert(id, json!([frac, pos]));
        }
        Ok(m)
    }

    pub fn position(&self, video_id: &str) -> Option<(f64, f64)> {
        self.conn
            .lock()
            .query_row("SELECT position, duration FROM history WHERE video_id = ?1", [video_id], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()
            .ok()
            .flatten()
    }

    /* ------------------------------- marks ------------------------------- */

    pub fn marks(&self, kind: &str) -> Result<Vec<MarkItem>> {
        let c = self.conn.lock();
        let mut st = c.prepare("SELECT key, data, ts FROM marks WHERE kind = ?1 AND on_ = 1 ORDER BY ts DESC")?;
        let rows: Vec<(String, Option<String>, i64)> = st
            .query_map([kind], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .filter_map(|r| r.ok())
            .collect();
        Ok(rows
            .into_iter()
            .map(|(key, data, ts)| MarkItem {
                video: Self::video_in(&c, &key),
                data: data.and_then(|d| serde_json::from_str(&d).ok()).unwrap_or(Value::Null),
                key,
                ts,
            })
            .collect())
    }

    pub fn mark_keys(&self, kind: &str) -> Result<Vec<String>> {
        let c = self.conn.lock();
        let mut st = c.prepare("SELECT key FROM marks WHERE kind = ?1 AND on_ = 1")?;
        let rows = st.query_map([kind], |r| r.get::<_, String>(0))?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    }

    /// Every mark ever seen for `kind`, including ones switched off.
    pub fn mark_known(&self, kind: &str) -> Result<std::collections::HashMap<String, bool>> {
        let c = self.conn.lock();
        let mut st = c.prepare("SELECT key, on_ FROM marks WHERE kind = ?1")?;
        let rows = st.query_map([kind], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)? != 0)))?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    }

    pub fn wipe(&self) -> Result<()> {
        self.conn.lock().execute_batch(
            "DELETE FROM events; DELETE FROM history; DELETE FROM history_tomb; DELETE FROM marks;
             DELETE FROM remote_files; DELETE FROM settings WHERE key = 'hist_clear_ts';",
        )?;
        Ok(())
    }
}

fn row_event(r: &rusqlite::Row) -> rusqlite::Result<Event> {
    let x: Option<String> = r.get(5)?;
    Ok(Event {
        id: r.get(0)?,
        d: r.get(1)?,
        t: r.get(2)?,
        k: r.get(3)?,
        v: r.get(4)?,
        x: x.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null),
    })
}

fn snapshot_of(e: &Event) -> Option<Video> {
    e.x.get("s").and_then(|s| serde_json::from_value::<Video>(s.clone()).ok())
}

/// Materialize one *new* event. Every rule here is order-independent.
fn apply(c: &Connection, e: &Event) -> Result<()> {
    if let Some(v) = snapshot_of(e) {
        Store::cache_snapshot(c, &v)?;
    }
    match e.k.as_str() {
        "watch" => {
            let pos = e.x.get("p").and_then(|p| p.as_f64());
            let dur = e.x.get("dur").and_then(|p| p.as_f64()).unwrap_or(0.0);
            c.execute(
                "INSERT INTO history (video_id, last_watched, first_watched, plays, position, duration, progress_ts)
                 VALUES (?1, ?2, ?2, 1, COALESCE(?3, 0), ?4, CASE WHEN ?3 IS NULL THEN 0 ELSE ?2 END)
                 ON CONFLICT(video_id) DO UPDATE SET
                   last_watched = MAX(history.last_watched, excluded.last_watched),
                   first_watched = MIN(history.first_watched, excluded.first_watched),
                   plays = history.plays + 1,
                   duration = CASE WHEN history.duration > 0 THEN history.duration ELSE excluded.duration END,
                   position = CASE WHEN ?3 IS NOT NULL AND excluded.last_watched > history.progress_ts THEN excluded.position ELSE history.position END,
                   progress_ts = CASE WHEN ?3 IS NOT NULL AND excluded.last_watched > history.progress_ts THEN excluded.last_watched ELSE history.progress_ts END",
                params![e.v, e.t, pos, dur],
            )?;
        }
        "progress" => {
            let pos = e.x.get("p").and_then(|p| p.as_f64()).unwrap_or(0.0);
            let dur = e.x.get("dur").and_then(|p| p.as_f64()).unwrap_or(0.0);
            c.execute(
                "INSERT INTO history (video_id, last_watched, first_watched, plays, position, duration, progress_ts)
                 VALUES (?1, ?2, ?2, 0, ?3, ?4, ?2)
                 ON CONFLICT(video_id) DO UPDATE SET
                   position = CASE WHEN excluded.progress_ts > history.progress_ts THEN excluded.position ELSE history.position END,
                   duration = CASE WHEN excluded.duration > 0 THEN excluded.duration ELSE history.duration END,
                   progress_ts = MAX(history.progress_ts, excluded.progress_ts)",
                params![e.v, e.t, pos, dur],
            )?;
        }
        "mark" => {
            let Some((kind, key)) = e.v.split_once(':') else { return Ok(()) };
            let on = e.x.get("on").and_then(|b| b.as_bool()).unwrap_or(true);
            let data = e.x.get("data").filter(|d| !d.is_null()).map(|d| d.to_string());
            // Last writer wins on (ts, device).
            c.execute(
                "INSERT INTO marks (kind, key, on_, data, ts, dev) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(kind, key) DO UPDATE SET on_ = excluded.on_, data = excluded.data, ts = excluded.ts, dev = excluded.dev
                 WHERE excluded.ts > marks.ts OR (excluded.ts = marks.ts AND excluded.dev > marks.dev)",
                params![kind, key, on as i64, data, e.t, e.d],
            )?;
        }
        "hist_del" => {
            c.execute(
                "INSERT INTO history_tomb (video_id, ts) VALUES (?1, ?2)
                 ON CONFLICT(video_id) DO UPDATE SET ts = MAX(history_tomb.ts, excluded.ts)",
                params![e.v, e.t],
            )?;
        }
        "hist_clear" => {
            let cur = Store::clear_ts(c);
            if e.t > cur {
                c.execute(
                    "INSERT INTO settings (key, value) VALUES ('hist_clear_ts', ?1)
                     ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                    [e.t.to_string()],
                )?;
            }
        }
        _ => {} // Unknown kinds from newer clients are stored and ignored.
    }
    Ok(())
}

pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(id: &str, d: &str, t: i64, k: &str, v: &str, x: Value) -> Event {
        Event { id: id.into(), d: d.into(), t, k: k.into(), v: v.into(), x }
    }

    #[test]
    fn history_converges_regardless_of_order() {
        let evs = vec![
            ev("1", "a", 100, "watch", "v1", json!({"s": {"id": "v1", "title": "One"}})),
            ev("2", "b", 200, "watch", "v1", Value::Null),
            ev("3", "a", 150, "progress", "v1", json!({"p": 30.0, "dur": 60.0})),
            ev("4", "b", 120, "progress", "v1", json!({"p": 10.0, "dur": 60.0})),
            ev("5", "a", 300, "watch", "v2", Value::Null),
            ev("6", "b", 250, "hist_del", "v2", Value::Null),
        ];
        let a = Store::memory();
        a.ingest(&evs, false).unwrap();
        let b = Store::memory();
        let mut rev = evs.clone();
        rev.reverse();
        b.ingest(&rev, false).unwrap();
        // Re-ingesting is a no-op.
        assert_eq!(b.ingest(&evs, false).unwrap(), 0);
        for s in [&a, &b] {
            let h = s.history(10, 0, None).unwrap();
            assert_eq!(h.len(), 2, "v2 watched after its delete stays visible");
            let v1 = h.iter().find(|i| i.video.id == "v1").unwrap();
            assert_eq!(v1.plays, 2);
            assert_eq!(v1.last_watched, 200);
            assert_eq!(v1.position, 30.0);
            assert_eq!(v1.video.title, "One");
        }
    }

    #[test]
    fn tombstones_and_clear_hide_older_watches() {
        let s = Store::memory();
        s.ingest(&[ev("1", "a", 100, "watch", "v1", Value::Null), ev("2", "a", 110, "watch", "v2", Value::Null)], false).unwrap();
        s.ingest(&[ev("3", "b", 105, "hist_del", "v1", Value::Null)], false).unwrap();
        assert_eq!(s.history_count(), 1);
        s.ingest(&[ev("4", "b", 500, "hist_clear", "", Value::Null)], false).unwrap();
        assert_eq!(s.history_count(), 0);
        s.ingest(&[ev("5", "a", 600, "watch", "v1", Value::Null)], false).unwrap();
        assert_eq!(s.history_count(), 1);
    }

    #[test]
    fn marks_are_last_writer_wins() {
        let s = Store::memory();
        s.ingest(&[ev("2", "b", 200, "mark", "fav:v1", json!({"on": false}))], false).unwrap();
        s.ingest(&[ev("1", "a", 100, "mark", "fav:v1", json!({"on": true}))], false).unwrap();
        assert!(s.mark_keys("fav").unwrap().is_empty());
        s.ingest(&[ev("3", "a", 300, "mark", "fav:v1", json!({"on": true}))], false).unwrap();
        assert_eq!(s.mark_keys("fav").unwrap(), vec!["v1"]);
    }
}
