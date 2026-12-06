//! M0 technical-validation spikes.
//!
//! Everything in this module is exploratory proof-of-concept code that answers
//! the questions in ROADMAP.md (M0). It is NOT product code: the real
//! implementations arrive in later milestones behind the typed command
//! boundary described in ARCHITECTURE.md. Spikes only ever use synthetic data.

pub mod commands;
pub mod db;
pub mod secret;

use serde::Serialize;

/// Outcome of one spike check, safe to show in the UI (never contains secrets).
#[derive(Debug, Serialize)]
pub struct SpikeReport {
    pub name: &'static str,
    pub ok: bool,
    pub detail: String,
}

impl SpikeReport {
    pub fn from_result(name: &'static str, result: Result<String, String>) -> Self {
        match result {
            Ok(detail) => Self {
                name,
                ok: true,
                detail,
            },
            Err(detail) => Self {
                name,
                ok: false,
                detail,
            },
        }
    }
}
