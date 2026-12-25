//! DevForge Rust Edition backend library.

pub mod commands;
pub mod context;
pub mod error;
pub mod platform;
pub mod services;
pub mod storage;
pub mod types;
pub mod utils;

use std::sync::Arc;

use serde::Serialize;
use tauri::Emitter;

pub use context::AppContext;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    pub os: String,
    pub arch: String,
}

#[tauri::command]
fn app_info() -> AppInfo {
    AppInfo {
        name: "DevForge".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let ctx = match AppContext::new(types::default_data_dir()) {
        Ok(ctx) => Arc::new(ctx),
        Err(err) => {
            eprintln!("failed to initialise DevForge: {err}");
            std::process::exit(1);
        }
    };

    tauri::Builder::default()
        .manage(ctx.clone())
        .setup(move |app| {
            // Forward queue progress/snapshot events to the frontend.
            let handle = app.handle().clone();
            let mut events = ctx.subscribe_queue();
            tauri::async_runtime::spawn(async move {
                loop {
                    match events.recv().await {
                        Ok(event) => {
                            let _ = handle.emit("queue:event", &event);
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(skipped)) => {
                            tracing::warn!("queue event listener lagged by {skipped} events");
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                    }
                }
            });

            // Start the serialized install queue worker.
            let worker_ctx = ctx.clone();
            tauri::async_runtime::spawn(async move {
                worker_ctx.run_queue().await;
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_info,
            commands::system_health,
            commands::dashboard_summary,
            commands::discovery_search,
            commands::discovery_refresh,
            commands::discovery_get_package,
            commands::profiles_list,
            commands::profile_get,
            commands::profile_plan,
            commands::install_plan,
            commands::install_execute,
            commands::install_package,
            commands::install_cancel,
            commands::install_retry,
            commands::install_uninstall,
            commands::install_verify,
            commands::verification_history,
            commands::queue_snapshot,
            commands::queue_enqueue,
            commands::queue_pause,
            commands::queue_resume,
            commands::queue_cancel,
            commands::queue_retry,
            commands::queue_retry_all_failed,
            commands::queue_remove,
            commands::queue_reorder,
            commands::queue_clear_finished,
            commands::installed_list,
            commands::updates_list,
            commands::detection_detect,
            commands::detection_detect_all,
            commands::environment_preview,
            commands::environment_apply,
            commands::environment_revert,
            commands::environment_list_backups,
            commands::environment_get_path,
            commands::environment_get_variable,
            commands::environment_set_variable,
            commands::environment_remove_variable,
            commands::settings_get,
            commands::settings_update,
            commands::settings_reset,
            commands::projects_list,
            commands::project_get,
            commands::project_scan,
            commands::project_create,
            commands::project_delete,
            commands::project_pin_version,
            commands::project_unpin_version,
            commands::project_plan,
            commands::project_activation_preview,
            commands::project_generate_scripts,
            commands::history_list,
            commands::history_clear,
        ])
        .run(tauri::generate_context!())
        .expect("error while running DevForge");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_info_reports_identity() {
        let info = app_info();
        assert_eq!(info.name, "DevForge");
        assert_eq!(info.version, env!("CARGO_PKG_VERSION"));
        assert!(!info.os.is_empty());
    }
}
