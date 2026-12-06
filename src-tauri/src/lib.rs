mod commands;
mod db;
mod error;
mod lifecycle;
mod settings;
mod spikes;

use tauri::Manager;

use spikes::SpikeReport;
use tauri_plugin_notification::NotificationExt;

/// Spike: Credential Manager round trip with a synthetic secret.
#[tauri::command]
fn spike_credential_manager() -> SpikeReport {
    SpikeReport::from_result(
        "credential-manager",
        spikes::secret::roundtrip("spike-account"),
    )
}

/// Spike: SQLite migration + FTS5 availability check.
#[tauri::command]
fn spike_sqlite() -> SpikeReport {
    SpikeReport::from_result("sqlite", spikes::db::check())
}

/// Spike: show a Windows toast with synthetic content.
#[tauri::command]
fn spike_toast(app: tauri::AppHandle) -> SpikeReport {
    let result = app
        .notification()
        .builder()
        .title("Relay spike")
        .body("Synthetic test notification (no real mail).")
        .show()
        .map(|_| "toast request accepted by the plugin (verify it visually)".to_string())
        .map_err(|e| format!("toast: {e}"));
    SpikeReport::from_result("toast", result)
}

/// Spike: toggle close-to-tray at runtime.
#[tauri::command]
fn spike_set_close_to_tray(state: tauri::State<lifecycle::LifecycleState>, enabled: bool) {
    state.set_close_to_tray(enabled);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .manage(lifecycle::LifecycleState::default())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let db = db::Db::open(&data_dir.join("relay.db"))?;
            let initial = tauri::async_runtime::block_on(db.run(|c| settings::load(c)))?;
            app.manage(db);
            commands::settings::apply_native_theme(app.handle(), initial.theme);
            lifecycle::setup_tray(app.handle())
        })
        .on_window_event(lifecycle::on_window_event)
        .invoke_handler(tauri::generate_handler![
            commands::settings::settings_get,
            commands::settings::settings_set_theme,
            spike_credential_manager,
            spike_sqlite,
            spike_toast,
            spike_set_close_to_tray,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
