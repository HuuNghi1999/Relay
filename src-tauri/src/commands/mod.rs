//! Typed Tauri command boundary. One module per command group
//! (`settings_*`, later `accounts_*`, `mail_*`, ...). Commands validate input,
//! delegate to repositories/services, and return `AppError` on failure.

pub mod accounts;
pub mod cache;
pub mod mail;
pub mod settings;
pub mod startup;
pub mod sync;
