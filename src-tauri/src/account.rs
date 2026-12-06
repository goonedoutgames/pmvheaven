//! Two-way reconciliation between the PMVHaven account and the local event log.
//!
//! Imported items become events with *deterministic* ids, so several devices
//! importing the same account history produce identical events that dedupe.

use crate::error::Result;
use crate::model::{self, Video};
use crate::state::AppState;
use crate::store::Event;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AccountSyncReport {
    pub history_imported: usize,
    pub favorites_imported: usize,
    pub watch_later_imported: usize,
    pub pushed_to_site: usize,
}

fn parse_ts(s: &str) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(s).ok().map(|d| d.timestamp_millis())
}

fn det_event(st: &AppState, id: String, t: i64, k: &str, v: &str, x: Value) -> Event {
    Event { id, d: st.device.clone(), t, k: k.into(), v: v.into(), x }
}

async fn fetch_all(st: &AppState, path: &str, cap_pages: u32) -> Vec<Video> {
    let mut out = vec![];
    for page in 1..=cap_pages {
        let q = vec![("page".to_string(), page.to_string()), ("limit".to_string(), "100".to_string())];
        match st.pmv.list(path, q, true).await {
            Ok(p) => {
                let done = !p.has_next || p.items.is_empty();
                out.extend(p.items);
                if done {
                    break;
                }
            }
            Err(e) => {
                log::warn!("account sync: {path} failed: {e}");
                break;
            }
        }
    }
    out
}

pub async fn sync(st: &AppState) -> Result<AccountSyncReport> {
    let mut rep = AccountSyncReport::default();
    if !st.pmv.signed_in() {
        return Ok(rep);
    }

    /* ---------------- watch history (from the session payload) ---------------- */
    let session = st.pmv.session_payload().await?;
    let user = session.get("user").cloned().unwrap_or(Value::Null);
    let mut progress: HashMap<String, (f64, f64)> = HashMap::new();
    for p in user["watchProgress"].as_array().into_iter().flatten() {
        let id = model::s(p, &["videoId"]);
        if !id.is_empty() {
            progress.insert(id, (model::num(p, "progress"), model::num(p, "duration")));
        }
    }
    let mut events = vec![];
    let mut ids = vec![];
    for h in user["watchHistory"].as_array().into_iter().flatten() {
        let id = model::s(h, &["videoId"]);
        let Some(t) = parse_ts(&model::s(h, &["watchedAt"])) else { continue };
        if id.is_empty() {
            continue;
        }
        let mut x = json!({ "src": "pmvhaven" });
        if let Some((pos, dur)) = progress.get(&id) {
            // The site stores progress in seconds here (percent on writes).
            let pos = if *dur > 0.0 && *pos <= 100.0 && *pos > *dur { pos / 100.0 * dur } else { *pos };
            x["p"] = json!(pos);
            x["dur"] = json!(dur);
        }
        events.push(det_event(st, format!("pmv-w-{id}-{t}"), t, "watch", &id, x));
        ids.push(id);
    }
    // Metadata for anything we've never seen.
    let need = st.store.ids_needing_fetch(&ids);
    if !need.is_empty() {
        let vids = st.pmv.bulk(&need).await?;
        st.store.cache_videos(&vids)?;
    }
    rep.history_imported = st.store.ingest(&events, false)?;

    /* ---------------- favorites + watch later (two-way) ---------------- */
    for (kind, path, counter) in [("fav", "/user/favorites", 0usize), ("wl", "/user/watch-later", 1usize)] {
        let remote = fetch_all(st, path, 20).await;
        st.store.cache_videos(&remote)?;
        let remote_ids: HashSet<String> = remote.iter().map(|v| v.id.clone()).collect();
        let known = st.store.mark_known(kind)?;
        let mut evs = vec![];
        for v in &remote {
            if !known.contains_key(&v.id) {
                // Deterministic id; an old timestamp so explicit local actions win.
                evs.push(det_event(
                    st,
                    format!("pmv-{kind}-{}", v.id),
                    1,
                    "mark",
                    &format!("{kind}:{}", v.id),
                    json!({ "on": true, "s": AppState::snapshot(v) }),
                ));
            }
        }
        let n = st.store.ingest(&evs, false)?;
        if counter == 0 {
            rep.favorites_imported = n;
        } else {
            rep.watch_later_imported = n;
        }
        // Push local-only items up to the site.
        for (id, on) in known {
            if on && !remote_ids.contains(&id) && st.pmv.set_flag(&id, kind, true).await.is_ok() {
                rep.pushed_to_site += 1;
            }
        }
    }
    if rep.history_imported + rep.favorites_imported + rep.watch_later_imported > 0 {
        st.sync_kick.notify_one();
    }
    Ok(rep)
}
