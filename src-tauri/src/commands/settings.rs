//! `settings_*` commands.

use tauri::{AppHandle, Emitter, Manager, State};

use crate::db::Db;
use crate::error::AppError;
use crate::settings::{self, Settings, Theme};

/// Emitted to all windows after any settings change.
pub const SETTINGS_CHANGED_EVENT: &str = "settings://changed";

/// Forces (or releases, for System) the native window theme so the title bar
/// matches the chosen app theme.
pub fn apply_native_theme(app: &AppHandle, theme: Theme) {
    for window in app.webview_windows().values() {
        // Cosmetic only: a failure here must not fail the settings change.
        let _ = window.set_theme(theme.native());
    }
}

#[tauri::command]
pub async fn settings_get(db: State<'_, Db>) -> Result<Settings, AppError> {
    db.run(|conn| settings::load(conn)).await
}

#[tauri::command]
pub async fn settings_set_theme(
    app: AppHandle,
    db: State<'_, Db>,
    theme: Theme,
) -> Result<Settings, AppError> {
    let updated = db
        .run(move |conn| {
            settings::save_theme(conn, theme)?;
            settings::load(conn)
        })
        .await?;
    apply_native_theme(&app, theme);
    app.emit(SETTINGS_CHANGED_EVENT, &updated)
        .map_err(|e| AppError::Internal(format!("emit failed: {e}")))?;
    Ok(updated)
}
