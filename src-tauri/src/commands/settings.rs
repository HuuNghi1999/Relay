//! `settings_*` commands.

use rusqlite::Connection;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::db::Db;
use crate::error::AppError;
use crate::settings::{self, InboxCategory, InboxLayout, Settings, Theme};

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

/// Saves one change, then tells every window about the result.
pub(super) async fn save(
    app: &AppHandle,
    db: &Db,
    change: impl FnOnce(&Connection) -> Result<(), AppError> + Send + 'static,
) -> Result<Settings, AppError> {
    let updated = db
        .run(move |conn| {
            change(conn)?;
            settings::load(conn)
        })
        .await?;
    app.emit(SETTINGS_CHANGED_EVENT, &updated)
        .map_err(|e| AppError::Internal(format!("emit failed: {e}")))?;
    Ok(updated)
}

#[tauri::command]
pub async fn settings_set_theme(
    app: AppHandle,
    db: State<'_, Db>,
    theme: Theme,
) -> Result<Settings, AppError> {
    let updated = save(&app, &db, move |c| settings::save_theme(c, theme)).await?;
    apply_native_theme(&app, theme);
    Ok(updated)
}

#[tauri::command]
pub async fn settings_set_inbox_layout(
    app: AppHandle,
    db: State<'_, Db>,
    layout: InboxLayout,
) -> Result<Settings, AppError> {
    save(&app, &db, move |c| settings::save_inbox_layout(c, layout)).await
}

#[tauri::command]
pub async fn settings_set_hidden_categories(
    app: AppHandle,
    db: State<'_, Db>,
    hidden: Vec<InboxCategory>,
) -> Result<Settings, AppError> {
    save(&app, &db, move |c| {
        settings::save_hidden_categories(c, &hidden)
    })
    .await
}

#[tauri::command]
pub async fn settings_set_undo_send(
    app: AppHandle,
    db: State<'_, Db>,
    seconds: u32,
) -> Result<Settings, AppError> {
    save(&app, &db, move |c| {
        settings::save_undo_send_seconds(c, seconds)
    })
    .await
}

/// Saves the cache size limit; the cache itself is told by `cache_set_limit`.
pub(super) async fn save_cache_limit(
    app: &AppHandle,
    db: &Db,
    megabytes: u32,
) -> Result<Settings, AppError> {
    save(app, db, move |c| {
        settings::save_cache_limit_mb(c, megabytes)
    })
    .await
}

#[tauri::command]
pub async fn settings_set_sync_interval(
    app: AppHandle,
    db: State<'_, Db>,
    seconds: u32,
) -> Result<Settings, AppError> {
    save(&app, &db, move |c| settings::save_sync_interval(c, seconds)).await
}

#[tauri::command]
pub async fn settings_set_notifications(
    app: AppHandle,
    db: State<'_, Db>,
    mode: settings::NotifyMode,
) -> Result<Settings, AppError> {
    save(&app, &db, move |c| settings::save_notifications(c, mode)).await
}

#[tauri::command]
pub async fn settings_set_close_to_tray(
    app: AppHandle,
    db: State<'_, Db>,
    lifecycle: State<'_, crate::lifecycle::LifecycleState>,
    enabled: bool,
) -> Result<Settings, AppError> {
    let updated = save(&app, &db, move |c| settings::save_close_to_tray(c, enabled)).await?;
    lifecycle.set_close_to_tray(updated.close_to_tray);
    Ok(updated)
}

#[tauri::command]
pub async fn settings_set_after_save(
    app: AppHandle,
    db: State<'_, Db>,
    choice: settings::AfterSave,
) -> Result<Settings, AppError> {
    save(&app, &db, move |c| settings::save_after_save(c, choice)).await
}

#[tauri::command]
pub async fn settings_set_load_remote_images(
    app: AppHandle,
    db: State<'_, Db>,
    load: bool,
) -> Result<Settings, AppError> {
    save(&app, &db, move |c| {
        settings::save_load_remote_images(c, load)
    })
    .await
}
