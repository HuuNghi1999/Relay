//! Development-only commands used by the Diagnostics view. Compiled out of
//! release builds (see `lib.rs`).

use tauri_plugin_notification::NotificationExt;

use super::SpikeReport;
use crate::lifecycle;

/// Spike: Credential Manager round trip with a synthetic secret.
#[tauri::command]
pub fn spike_credential_manager() -> SpikeReport {
    SpikeReport::from_result(
        "credential-manager",
        super::secret::roundtrip("spike-account"),
    )
}

/// Spike: SQLite migration + FTS5 availability check.
#[tauri::command]
pub fn spike_sqlite() -> SpikeReport {
    SpikeReport::from_result("sqlite", super::db::check())
}

/// Spike: show a Windows toast with synthetic content.
#[tauri::command]
pub fn spike_toast(app: tauri::AppHandle) -> SpikeReport {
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
pub fn spike_set_close_to_tray(state: tauri::State<lifecycle::LifecycleState>, enabled: bool) {
    state.set_close_to_tray(enabled);
}
