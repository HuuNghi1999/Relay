use serde::Serialize;
use ts_rs::TS;

use crate::error::AppError;
use crate::startup;

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StartupStatus {
    /// False for a development build and outside Windows.
    pub available: bool,
    pub enabled: bool,
}

fn status() -> StartupStatus {
    StartupStatus {
        available: startup::AVAILABLE,
        enabled: startup::enabled(),
    }
}

#[tauri::command]
pub fn startup_get() -> StartupStatus {
    status()
}

#[tauri::command]
pub fn startup_set(enabled: bool) -> Result<StartupStatus, AppError> {
    startup::set_enabled(enabled)?;
    Ok(status())
}
