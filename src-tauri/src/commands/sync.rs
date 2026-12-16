//! `sync_*` commands.

use std::sync::Arc;

use tauri::State;

use crate::mail::sync::SyncEngine;

/// Checks Gmail soon instead of on the timer. Used when the window gains
/// focus or the network comes back.
#[tauri::command]
pub fn sync_now(engine: State<'_, Arc<SyncEngine>>) {
    engine.sync_now();
}
