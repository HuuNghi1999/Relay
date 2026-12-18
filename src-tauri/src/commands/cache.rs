//! `cache_*` commands: what is kept on this device, and clearing it.
//! Clearing never touches Gmail.

use std::sync::Arc;

use serde::Serialize;
use tauri::{AppHandle, State};
use ts_rs::TS;

use super::settings;
use crate::error::AppError;
use crate::mail::MailService;

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CacheStatus {
    /// False when this device cannot keep mail protected.
    pub available: bool,
    #[ts(type = "number")]
    pub threads: u64,
    #[ts(type = "number")]
    pub bytes: u64,
    /// Size limit in megabytes; 0 means nothing is kept.
    pub limit_mb: u32,
}

#[tauri::command]
pub async fn cache_status(service: State<'_, Arc<MailService>>) -> Result<CacheStatus, AppError> {
    let Some(cache) = service.local_cache() else {
        return Ok(CacheStatus {
            available: false,
            threads: 0,
            bytes: 0,
            limit_mb: 0,
        });
    };
    let stats = cache.stats().await?;
    Ok(CacheStatus {
        available: true,
        threads: stats.threads,
        bytes: stats.bytes,
        limit_mb: u32::try_from(cache.limit_bytes() / (1024 * 1024)).unwrap_or(u32::MAX),
    })
}

/// Removes every local copy. Mail in Gmail is not touched.
#[tauri::command]
pub async fn cache_clear(service: State<'_, Arc<MailService>>) -> Result<(), AppError> {
    match service.local_cache() {
        Some(cache) => cache.clear().await,
        None => Ok(()),
    }
}

/// Saves the size limit and applies it at once (0 turns the cache off).
#[tauri::command]
pub async fn cache_set_limit(
    app: AppHandle,
    db: State<'_, crate::db::Db>,
    service: State<'_, Arc<MailService>>,
    megabytes: u32,
) -> Result<crate::settings::Settings, AppError> {
    let updated = settings::save_cache_limit(&app, &db, megabytes).await?;
    if let Some(cache) = service.local_cache() {
        cache.set_limit(u64::from(megabytes) * 1024 * 1024).await?;
    }
    Ok(updated)
}
