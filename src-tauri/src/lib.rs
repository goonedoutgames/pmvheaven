mod account;
mod commands;
mod error;
mod import_v2;
mod model;
mod pmv;
mod proxy;
mod secrets;
mod state;
mod store;
mod sync;

use state::AppState;
use std::sync::Arc;
use std::time::Duration;
use tauri::Manager;

/// Background loop: sync shortly after local changes, and periodically to
/// pick up other devices' changes. Account reconciliation runs less often.
fn spawn_background(st: Arc<AppState>) {
    tauri::async_runtime::spawn(async move {
        // Startup: account first (it may import history), then the folder.
        if st.pmv.signed_in() {
            let _ = st.pmv.refresh_account().await;
            if let Err(e) = account::sync(&st).await {
                log::warn!("account sync: {e}");
            }
        }
        let mut last_account = std::time::Instant::now();
        loop {
            if let Err(e) = st.sync_now().await {
                log::warn!("sync: {e}");
            }
            tokio::select! {
                _ = st.sync_kick.notified() => {
                    // Debounce bursts of local events into one segment.
                    tokio::time::sleep(Duration::from_secs(20)).await;
                }
                _ = tokio::time::sleep(Duration::from_secs(300)) => {}
            }
            if st.pmv.signed_in() && last_account.elapsed() > Duration::from_secs(1800) {
                last_account = std::time::Instant::now();
                if let Err(e) = account::sync(&st).await {
                    log::warn!("account sync: {e}");
                }
            }
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let _ = env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info,pmvheaven_lib=debug")).try_init();

    let mut builder = tauri::Builder::default();
    #[cfg(desktop)]
    {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }));
        builder = builder.plugin(tauri_plugin_window_state::Builder::default().build());
    }

    builder
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let secrets = Arc::new(secrets::Secrets::open(&data_dir));
            let store = Arc::new(store::Store::open(&data_dir.join("pmvheaven_v3.db"))?);
            let http = pmv::Pmv::build_http();
            // Media + cloud transfers must not have a total timeout.
            let http_long = reqwest::Client::builder()
                .user_agent(pmv::UA)
                .connect_timeout(Duration::from_secs(12))
                .read_timeout(Duration::from_secs(60))
                .pool_max_idle_per_host(16)
                .build()?;
            let pmv = Arc::new(pmv::Pmv::new(http, secrets.clone()));
            let proxy = tauri::async_runtime::block_on(proxy::start(http_long.clone()))?;
            log::info!("media proxy at {}", proxy.base.split('/').take(3).collect::<Vec<_>>().join("/"));
            let st = Arc::new(AppState::new(store.clone(), secrets, pmv, http_long, proxy.base, data_dir.clone()));

            // One-time import of the v2 library.
            let v2 = data_dir.join("pmvheaven_v2.db");
            if v2.exists() && store.get_setting("v2_imported").is_none() {
                match import_v2::import(&st, &v2) {
                    Ok(r) => {
                        log::info!("imported v2 library: {r:?}");
                        let _ = store.set_setting("v2_imported", "1");
                    }
                    Err(e) => log::warn!("v2 import failed: {e}"),
                }
            }

            app.manage(st.clone());
            spawn_background(st);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::auth_sign_in,
            commands::auth_sign_out,
            commands::auth_refresh,
            commands::account_sync,
            commands::videos_list,
            commands::videos_search,
            commands::videos_from,
            commands::video_get,
            commands::videos_bulk,
            commands::api,
            commands::video_rate,
            commands::play_started,
            commands::play_progress,
            commands::resume_position,
            commands::history_list,
            commands::history_remove,
            commands::history_clear,
            commands::progress_map,
            commands::marks_list,
            commands::mark_keys,
            commands::mark_set,
            commands::library_stats,
            commands::sync_info,
            commands::sync_now,
            commands::sync_set_keys,
            commands::sync_connect,
            commands::import_v2,
            commands::v2_session,
            commands::export_library,
            commands::import_library,
            commands::reset_local,
            commands::open_external,
            commands::check_update,
        ])
        .run(tauri::generate_context!())
        .expect("error while running PMVHeaven");
}
