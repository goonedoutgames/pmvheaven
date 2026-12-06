//! Cloud-folder sync.
//!
//! Layout inside the sync folder (`events/`):
//!   `<device>.<ts:013>.<rand>.jsonl`   immutable segment written by one push
//!   `<device>.base.<ts:013>.jsonl`     a device's own compacted history
//! Each line is one [`Event`]. Devices only ever create or delete *their own*
//! files, so two devices can never conflict on a file, and any sync client
//! (Dropbox, Drive, OneDrive, Syncthing, a NAS share…) can carry the folder.

pub mod backend;
pub mod oauth;

use crate::error::{Error, Result};
use crate::secrets::Secrets;
use crate::store::{Event, Store};
use backend::{Backend, RemoteFile};
use oauth::Provider;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;

/// Compact our own segments once there are more than this many.
const COMPACT_AFTER: usize = 24;

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct SyncConfig {
    /// "" | local | dropbox | gdrive
    pub provider: String,
    pub local_path: Option<String>,
    pub dropbox_app_key: Option<String>,
    pub google_client_id: Option<String>,
    pub label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SyncReport {
    pub pulled_files: usize,
    pub new_events: usize,
    pub pushed_events: usize,
    pub compacted: bool,
    pub finished_at: i64,
}

pub fn dropbox_key(cfg: &SyncConfig) -> String {
    cfg.dropbox_app_key
        .clone()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| option_env!("PMV_DROPBOX_APP_KEY").map(str::to_string))
        .unwrap_or_default()
}

pub fn google_client(cfg: &SyncConfig, secrets: &Secrets) -> (String, String) {
    let id = cfg
        .google_client_id
        .clone()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| option_env!("PMV_GOOGLE_CLIENT_ID").map(str::to_string))
        .unwrap_or_default();
    // Google "desktop app" clients ship a non-confidential secret.
    let secret = secrets
        .get_as::<String>("google_client_secret")
        .filter(|s| !s.is_empty())
        .or_else(|| option_env!("PMV_GOOGLE_CLIENT_SECRET").map(str::to_string))
        .unwrap_or_default();
    (id, secret)
}

pub fn backend_for(cfg: &SyncConfig, http: &reqwest::Client, secrets: &Arc<Secrets>) -> Result<Option<Backend>> {
    Ok(match cfg.provider.as_str() {
        "local" => {
            let p = cfg.local_path.clone().ok_or_else(|| Error::msg("No sync folder chosen"))?;
            Some(Backend::Local { root: PathBuf::from(p) })
        }
        "dropbox" => Some(Backend::Dropbox { http: http.clone(), secrets: secrets.clone(), client_id: dropbox_key(cfg) }),
        "gdrive" => {
            let (client_id, client_secret) = google_client(cfg, secrets);
            Some(Backend::Drive { http: http.clone(), secrets: secrets.clone(), client_id, client_secret, folder: Default::default() })
        }
        _ => None,
    })
}

pub fn provider_of(id: &str) -> Option<Provider> {
    match id {
        "dropbox" => Some(Provider::Dropbox),
        "gdrive" => Some(Provider::Google),
        _ => None,
    }
}

fn encode(events: &[Event]) -> Vec<u8> {
    let mut out = Vec::with_capacity(events.len() * 160);
    for e in events {
        if let Ok(line) = serde_json::to_vec(e) {
            out.extend(line);
            out.push(b'\n');
        }
    }
    out
}

pub fn decode(bytes: &[u8]) -> Vec<Event> {
    String::from_utf8_lossy(bytes)
        .lines()
        .filter_map(|l| serde_json::from_str::<Event>(l.trim()).ok())
        .filter(|e| !e.id.is_empty() && !e.d.is_empty())
        .collect()
}

fn own_file(name: &str, device: &str) -> bool {
    name.starts_with(&format!("{device}."))
}

fn is_base(name: &str) -> bool {
    name.split('.').nth(1) == Some("base")
}

/// One full pull → push → (maybe) compact cycle.
pub async fn run(store: &Store, backend: &Backend, device: &str) -> Result<SyncReport> {
    let bid = backend.id();
    let mut report = SyncReport::default();
    let files = backend.list().await?;
    let seen = store.seen_remote(bid)?;

    // Pull: bases first so a fresh replica materializes from compact files.
    let mut todo: Vec<&RemoteFile> = files.iter().filter(|f| !seen.contains(&f.name)).collect();
    todo.sort_by_key(|f| (!is_base(&f.name), f.name.clone()));
    for f in todo {
        match backend.get(f).await {
            Ok(bytes) => {
                let evs = decode(&bytes);
                report.new_events += store.ingest(&evs, true)?;
                // Our own events from the folder are already uploaded.
                if own_file(&f.name, device) {
                    store.mark_pushed(&evs.iter().map(|e| e.id.clone()).collect::<Vec<_>>())?;
                }
                store.set_seen_remote(bid, &f.name)?;
                report.pulled_files += 1;
            }
            Err(e) => log::warn!("sync: failed to read {}: {e}", f.name),
        }
    }

    // Push our unsent events as one new segment.
    let pending = store.unpushed(device)?;
    let mut new_names = vec![];
    if !pending.is_empty() {
        let name = format!("{device}.{:013}.{:04x}.jsonl", pending[0].t, rand::random::<u16>());
        backend.put(&name, encode(&pending)).await?;
        store.mark_pushed(&pending.iter().map(|e| e.id.clone()).collect::<Vec<_>>())?;
        store.set_seen_remote(bid, &name)?;
        report.pushed_events = pending.len();
        new_names.push(name);
    }

    // Compact our own files into one base.
    let own: Vec<&RemoteFile> = files.iter().filter(|f| own_file(&f.name, device)).collect();
    if own.len() + new_names.len() > COMPACT_AFTER {
        let all = store.events_by(device)?;
        let name = format!("{device}.base.{:013}.jsonl", crate::store::now_ms());
        backend.put(&name, encode(&all)).await?;
        store.set_seen_remote(bid, &name)?;
        // Re-list so the just-pushed segment is deleted too.
        for f in backend.list().await? {
            if own_file(&f.name, device) && f.name != name {
                if let Err(e) = backend.delete(&f).await {
                    log::warn!("sync: could not delete {}: {e}", f.name);
                } else {
                    store.forget_remote(bid, &f.name)?;
                }
            }
        }
        report.compacted = true;
    }

    report.finished_at = crate::store::now_ms();
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn tmpdir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("pmvh-sync-{tag}-{}", rand::random::<u32>()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn watch(store: &Store, dev: &str, t: i64, vid: &str) {
        let e = Event { id: format!("{t:013}-{dev}"), d: dev.into(), t, k: "watch".into(), v: vid.into(), x: json!({}) };
        store.ingest(&[e], false).unwrap();
    }

    #[tokio::test]
    async fn two_devices_converge_through_local_folder() {
        let root = tmpdir("conv");
        let backend = Backend::Local { root: root.clone() };
        let a = Store::memory();
        let b = Store::memory();
        watch(&a, "devA", 100, "v1");
        watch(&b, "devB", 200, "v2");
        run(&a, &backend, "devA").await.unwrap();
        run(&b, &backend, "devB").await.unwrap();
        let r = run(&a, &backend, "devA").await.unwrap();
        assert_eq!(r.new_events, 1);
        assert_eq!(a.history_count(), 2);
        assert_eq!(b.history_count(), 2);
        // Nothing left to push.
        assert_eq!(run(&b, &backend, "devB").await.unwrap().pushed_events, 0);
        let _ = std::fs::remove_dir_all(root);
    }

    #[tokio::test]
    async fn compaction_keeps_data_for_fresh_replica() {
        let root = tmpdir("compact");
        let backend = Backend::Local { root: root.clone() };
        let a = Store::memory();
        for i in 0..(COMPACT_AFTER as i64 + 3) {
            watch(&a, "devA", 1000 + i, &format!("v{i}"));
            run(&a, &backend, "devA").await.unwrap();
        }
        let names: Vec<String> = backend.list().await.unwrap().into_iter().map(|f| f.name).collect();
        assert!(names.iter().any(|n| is_base(n)));
        assert!(names.len() < COMPACT_AFTER);
        let fresh = Store::memory();
        run(&fresh, &backend, "devC").await.unwrap();
        assert_eq!(fresh.history_count(), COMPACT_AFTER as i64 + 3);
        let _ = std::fs::remove_dir_all(root);
    }
}
