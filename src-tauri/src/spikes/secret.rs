//! Spike: Windows Credential Manager round trip via `keyring-core`.
//!
//! Uses a synthetic secret only. Credentials are written with `Local`
//! persistence: the crate default is `Enterprise`, which can roam with a
//! domain profile and is not what we want for OAuth refresh tokens.

use std::collections::HashMap;
use std::sync::Once;

use keyring_core::Entry;

const SERVICE: &str = "relay-desktop.spike";

static INIT: Once = Once::new();

fn ensure_store() -> Result<(), String> {
    let mut result = Ok(());
    INIT.call_once(|| match windows_native_keyring_store::Store::new() {
        Ok(store) => keyring_core::set_default_store(store),
        Err(e) => result = Err(format!("credential store unavailable: {e}")),
    });
    result
}

fn entry(user: &str) -> Result<Entry, String> {
    let mods = HashMap::from([("persistence", "Local")]);
    Entry::new_with_modifiers(SERVICE, user, &mods).map_err(|e| format!("entry: {e}"))
}

/// Writes, reads back, and deletes a synthetic secret. Returns a short
/// description of what happened; never echoes the secret.
pub fn roundtrip(user: &str) -> Result<String, String> {
    let _guard = crate::secrets::CREDENTIAL_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    ensure_store()?;
    let secret = format!("synthetic-secret-{user}");
    let e = entry(user)?;

    e.set_password(&secret).map_err(|e| format!("write: {e}"))?;
    let read = e.get_password().map_err(|e| format!("read: {e}"))?;
    if read != secret {
        return Err("read value did not match written value".into());
    }
    e.delete_credential().map_err(|e| format!("delete: {e}"))?;
    match e.get_password() {
        Err(keyring_core::Error::NoEntry) => {}
        Err(other) => return Err(format!("post-delete read: {other}")),
        Ok(_) => return Err("credential still present after delete".into()),
    }
    Ok("write/read/delete OK in Windows Credential Manager (Local persistence)".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credential_manager_roundtrip() {
        let out = roundtrip("unit-test").expect("roundtrip");
        assert!(out.contains("OK"));
    }

    #[test]
    fn report_never_contains_secret() {
        let out = roundtrip("unit-test-redaction").expect("roundtrip");
        assert!(!out.contains("synthetic-secret"));
    }
}
