//! Shared application state and the local event writer.

use crate::error::Result;
use crate::model::Video;
use crate::pmv::Pmv;
use crate::secrets::Secrets;
use crate::store::{now_ms, Event, Store};
use crate::sync::{self, SyncConfig, SyncReport};
use parking_lot::Mutex;
use serde::Serialize;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tokio::sync::Notify;

pub struct AppState {
    pub store: Arc<Store>,
    pub secrets: Arc<Secrets>,
    pub pmv: Arc<Pmv>,
    /// Client without a total timeout (cloud uploads/downloads).
    pub http_long: reqwest::Client,
    pub proxy_base: String,
    pub device: String,
    pub device_name: String,
    pub data_dir: PathBuf,
    clock: Mutex<i64>,
    seq: AtomicU64,
    pub sync_lock: tokio::sync::Mutex<()>,
    pub sync_kick: Notify,
    pub sync_status: Mutex<SyncStatus>,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SyncStatus {
    pub running: bool,
    pub last: Option<SyncReport>,
    pub error: Option<String>,
    pub label: Option<String>,
}

impl AppState {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        store: Arc<Store>,
        secrets: Arc<Secrets>,
        pmv: Arc<Pmv>,
        http_long: reqwest::Client,
        proxy_base: String,
        data_dir: PathBuf,
    ) -> Self {
        let device = match store.get_setting("device_id") {
            Some(d) => d,
            None => {
                let d = format!("{:012x}", rand::random::<u64>() & 0xffff_ffff_ffff);
                let _ = store.set_setting("device_id", &d);
                d
            }
        };
        let device_name = std::env::var("COMPUTERNAME")
            .or_else(|_| std::env::var("HOSTNAME"))
            .unwrap_or_else(|_| "This device".into());
        let clock = store.max_ts_for(&device);
        Self {
            store,
            secrets,
            pmv,
            http_long,
            proxy_base,
            device,
            device_name,
            data_dir,
            clock: Mutex::new(clock),
            seq: AtomicU64::new(0),
            sync_lock: tokio::sync::Mutex::new(()),
            sync_kick: Notify::new(),
            sync_status: Mutex::new(SyncStatus::default()),
        }
    }

    /// Monotonic per-device clock in unix ms.
    pub fn tick(&self) -> i64 {
        let mut c = self.clock.lock();
        *c = (*c + 1).max(now_ms());
        *c
    }

    pub fn new_event(&self, k: &str, v: &str, x: Value) -> Event {
        let t = self.tick();
        let n = self.seq.fetch_add(1, Ordering::Relaxed);
        Event { id: format!("{t:013}-{}-{n}", self.device), d: self.device.clone(), t, k: k.into(), v: v.into(), x }
    }

    /// Record local events and schedule a sync.
    pub fn emit(&self, events: Vec<Event>) -> Result<()> {
        if events.is_empty() {
            return Ok(());
        }
        self.store.ingest(&events, false)?;
        self.sync_kick.notify_one();
        Ok(())
    }

    pub fn snapshot(v: &Video) -> Value {
        // Compact snapshot so history renders offline on other devices.
        json!({
            "id": v.id, "title": v.title, "uploader": v.uploader, "thumbnailUrl": v.thumbnail_url,
            "thumbnailSm": v.thumbnail_sm, "durationSeconds": v.duration_seconds, "aspectRatio": v.aspect_ratio,
            "previewUrl": v.preview_url,
        })
    }

    pub fn sync_config(&self) -> SyncConfig {
        serde_json::from_value(self.store.get_json("sync")).unwrap_or_default()
    }

    pub fn set_sync_config(&self, cfg: &SyncConfig) -> Result<()> {
        self.store.set_json("sync", &serde_json::to_value(cfg)?)
    }

    pub async fn sync_now(&self) -> Result<Option<SyncReport>> {
        let cfg = self.sync_config();
        let Some(backend) = sync::backend_for(&cfg, &self.http_long, &self.secrets)? else {
            return Ok(None);
        };
        let _g = self.sync_lock.lock().await;
        self.sync_status.lock().running = true;
        let res = sync::run(&self.store, &backend, &self.device).await;
        let mut st = self.sync_status.lock();
        st.running = false;
        match res {
            Ok(r) => {
                st.last = Some(r.clone());
                st.error = None;
                st.label = cfg.label.clone();
                Ok(Some(r))
            }
            Err(e) => {
                st.error = Some(e.to_string());
                Err(e)
            }
        }
    }
}
