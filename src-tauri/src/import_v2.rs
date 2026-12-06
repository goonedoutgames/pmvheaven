//! One-time import of the v2 (Dioxus) database: history, favorites, watch later.

use crate::error::Result;
use crate::model::Video;
use crate::state::AppState;
use crate::store::Event;
use rusqlite::{Connection, OpenFlags};
use serde::Serialize;
use serde_json::json;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    pub history: usize,
    pub favorites: usize,
    pub watch_later: usize,
}

fn video_from_row(r: &rusqlite::Row) -> rusqlite::Result<Video> {
    let tags: Option<String> = r.get("tags")?;
    Ok(Video {
        id: r.get("id")?,
        title: r.get::<_, Option<String>>("title")?.unwrap_or_default(),
        uploader: r
            .get::<_, Option<String>>("uploader_username")?
            .filter(|s| !s.is_empty())
            .or(r.get::<_, Option<String>>("uploader")?)
            .unwrap_or_default(),
        thumbnail_url: r.get::<_, Option<String>>("thumbnail_url")?.unwrap_or_default(),
        preview_url: r.get("preview_url")?,
        views: r.get::<_, Option<i64>>("views")?.unwrap_or(0) as u64,
        duration_seconds: r.get::<_, Option<i64>>("duration_seconds")?.unwrap_or(0) as u32,
        aspect_ratio: r.get::<_, Option<f64>>("aspect_ratio")?.unwrap_or(16.0 / 9.0),
        likes: r.get::<_, Option<i64>>("likes")?.unwrap_or(0) as u64,
        dislikes: r.get::<_, Option<i64>>("dislikes")?.unwrap_or(0) as u64,
        rating: r.get::<_, Option<f64>>("rating")?.unwrap_or(0.0),
        tags: tags.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default(),
        upload_date: r.get::<_, Option<String>>("upload_date")?.unwrap_or_default(),
        ..Default::default()
    })
}

pub fn import(st: &AppState, path: &Path) -> Result<ImportReport> {
    let c = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
    let mut rep = ImportReport::default();

    let videos: Vec<Video> = {
        let mut s = c.prepare("SELECT * FROM videos")?;
        let rows = s.query_map([], video_from_row)?;
        rows.filter_map(|r| r.ok()).collect()
    };
    st.store.cache_videos(&videos)?;

    let mut events = vec![];
    {
        let mut s = c.prepare("SELECT h.video_id, h.watched_at, h.progress, v.duration_seconds FROM watch_history h LEFT JOIN videos v ON v.id = h.video_id")?;
        let rows = s.query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, Option<f64>>(2)?, r.get::<_, Option<i64>>(3)?))
        })?;
        for (id, at, frac, dur) in rows.flatten() {
            let dur = dur.unwrap_or(0) as f64;
            let mut x = json!({ "src": "v2" });
            if let Some(f) = frac.filter(|f| *f > 0.0 && dur > 0.0) {
                x["p"] = json!(f * dur);
                x["dur"] = json!(dur);
            }
            events.push(Event { id: format!("v2-w-{id}-{at}"), d: st.device.clone(), t: at, k: "watch".into(), v: id, x });
        }
    }
    rep.history = st.store.ingest(&events, false)?;

    for (table, kind) in [("favorites", "fav"), ("watch_later", "wl")] {
        let mut s = c.prepare(&format!("SELECT video_id, added_at FROM {table}"))?;
        let rows = s.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?;
        let evs: Vec<Event> = rows
            .flatten()
            .map(|(id, at)| Event {
                id: format!("v2-{kind}-{id}"),
                d: st.device.clone(),
                t: at,
                k: "mark".into(),
                v: format!("{kind}:{id}"),
                x: json!({ "on": true }),
            })
            .collect();
        let n = st.store.ingest(&evs, false)?;
        if kind == "fav" {
            rep.favorites = n;
        } else {
            rep.watch_later = n;
        }
    }
    st.sync_kick.notify_one();
    Ok(rep)
}

/// v2 kept the play queue and the last-playing video as JSON files beside its
/// database (snake_case `VideoSummary`), not in SQLite.
#[derive(serde::Deserialize, Default)]
#[serde(default)]
struct V2Summary {
    id: String,
    title: String,
    uploader: String,
    uploader_username: String,
    thumbnail_url: String,
    preview_url: Option<String>,
    views: u64,
    duration_seconds: u32,
    aspect_ratio: f64,
    likes: u64,
    dislikes: u64,
    rating: f64,
    tags: Vec<String>,
    upload_date: String,
}

impl From<V2Summary> for Video {
    fn from(s: V2Summary) -> Self {
        Video {
            id: s.id,
            title: s.title,
            uploader: if s.uploader_username.is_empty() { s.uploader } else { s.uploader_username },
            thumbnail_url: s.thumbnail_url,
            preview_url: s.preview_url,
            views: s.views,
            duration_seconds: s.duration_seconds,
            aspect_ratio: if s.aspect_ratio > 0.0 { s.aspect_ratio } else { 16.0 / 9.0 },
            likes: s.likes,
            dislikes: s.dislikes,
            rating: s.rating,
            tags: s.tags,
            upload_date: s.upload_date,
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, Serialize, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct V2Session {
    pub queue: Vec<Video>,
    pub current: Option<Video>,
    pub at: f64,
}

/// Read v2's `queue.json` and `now_playing.json` from `dir`. Missing or
/// unreadable files just yield an empty session.
pub fn read_session(dir: &Path) -> V2Session {
    #[derive(serde::Deserialize, Default)]
    #[serde(default)]
    struct Queue {
        items: Vec<V2Summary>,
    }
    #[derive(serde::Deserialize, Default)]
    #[serde(default)]
    struct Playable {
        summary: V2Summary,
    }
    #[derive(serde::Deserialize, Default)]
    #[serde(default)]
    struct NowPlaying {
        video: Option<Playable>,
        at: f64,
    }
    fn read<T: serde::de::DeserializeOwned + Default>(p: &Path) -> T {
        std::fs::read_to_string(p).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }
    let q: Queue = read(&dir.join("queue.json"));
    let np: NowPlaying = read(&dir.join("now_playing.json"));
    V2Session {
        queue: q.items.into_iter().filter(|v| !v.id.is_empty()).map(Video::from).collect(),
        current: np.video.map(|p| Video::from(p.summary)).filter(|v| !v.id.is_empty()),
        at: np.at.max(0.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_v2_queue_and_now_playing() {
        let dir = std::env::temp_dir().join(format!("pmvh-v2s-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("queue.json"),
            r#"{"items":[{"id":"a","title":"A","uploader":"x","uploader_username":"xu","duration_seconds":90,"aspect_ratio":1.5,"tags":["t"]},{"id":""}]}"#,
        )
        .unwrap();
        std::fs::write(dir.join("now_playing.json"), r#"{"video":{"summary":{"id":"b","title":"B"},"video_url":"u"},"at":12.5}"#).unwrap();
        let s = read_session(&dir);
        assert_eq!(s.queue.len(), 1);
        assert_eq!(s.queue[0].uploader, "xu");
        assert_eq!(s.queue[0].duration_seconds, 90);
        assert_eq!(s.current.as_ref().map(|v| v.id.as_str()), Some("b"));
        assert_eq!(s.at, 12.5);
        let empty = read_session(&dir.join("missing"));
        assert!(empty.queue.is_empty() && empty.current.is_none());
        std::fs::remove_dir_all(&dir).ok();
    }
}
