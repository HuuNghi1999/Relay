//! Secret handling (SECURITY.md §3): a redacting wrapper plus the OS-backed
//! store. Secrets are never written to SQLite, logs, or the frontend.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use keyring_core::CredentialStore;
use zeroize::Zeroizing;

const SERVICE: &str = "relay-desktop";

/// Windows Credential Manager misbehaves under concurrent access from several
/// threads (a just-written credential can read back as missing), so every
/// access in the process goes through this lock.
pub(crate) static CREDENTIAL_LOCK: Mutex<()> = Mutex::new(());

fn serialized() -> MutexGuard<'static, ()> {
    // The guarded data is (), so a poisoned lock is still safe to use.
    CREDENTIAL_LOCK
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

/// A token or code. `Debug` is redacted, there is no `Display` or `Serialize`,
/// and the memory is zeroed on drop.
#[derive(Clone)]
pub struct Secret(Zeroizing<String>);

impl Secret {
    pub fn new(value: impl Into<String>) -> Self {
        Self(Zeroizing::new(value.into()))
    }

    /// Deliberately verbose name so every use is easy to review.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(***)")
    }
}

/// Failure talking to the credential store. Never contains secret material.
#[derive(Debug, PartialEq, Eq)]
pub struct SecretError(pub String);

impl std::fmt::Display for SecretError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "credential store error: {}", self.0)
    }
}

impl std::error::Error for SecretError {}

pub trait SecretStore: Send + Sync {
    fn set(&self, reference: &str, secret: &Secret) -> Result<(), SecretError>;
    /// `None` when nothing is stored under `reference`.
    fn get(&self, reference: &str) -> Result<Option<Secret>, SecretError>;
    /// Idempotent: deleting something absent succeeds.
    fn delete(&self, reference: &str) -> Result<(), SecretError>;
}

/// Windows Credential Manager with `Local` persistence (no profile roaming).
pub struct CredentialManager {
    store: Arc<CredentialStore>,
    service: &'static str,
}

impl CredentialManager {
    pub fn new() -> Result<Self, SecretError> {
        Self::with_service(SERVICE)
    }

    fn with_service(service: &'static str) -> Result<Self, SecretError> {
        let store = windows_native_keyring_store::Store::new().map_err(safe)?;
        Ok(Self { store, service })
    }

    fn entry(&self, reference: &str) -> Result<keyring_core::Entry, SecretError> {
        let modifiers = HashMap::from([("persistence", "Local")]);
        self.store
            .build(self.service, reference, Some(&modifiers))
            .map_err(safe)
    }
}

/// Uses `Display` only: the `Debug` form of some keyring errors embeds the
/// stored bytes.
fn safe(e: keyring_core::Error) -> SecretError {
    SecretError(e.to_string())
}

impl SecretStore for CredentialManager {
    fn set(&self, reference: &str, secret: &Secret) -> Result<(), SecretError> {
        let _guard = serialized();
        self.entry(reference)?
            .set_password(secret.expose())
            .map_err(safe)
    }

    fn get(&self, reference: &str) -> Result<Option<Secret>, SecretError> {
        let _guard = serialized();
        match self.entry(reference)?.get_password() {
            Ok(value) => Ok(Some(Secret::new(value))),
            Err(keyring_core::Error::NoEntry) => Ok(None),
            Err(e) => Err(safe(e)),
        }
    }

    fn delete(&self, reference: &str) -> Result<(), SecretError> {
        let _guard = serialized();
        match self.entry(reference)?.delete_credential() {
            Ok(()) | Err(keyring_core::Error::NoEntry) => Ok(()),
            Err(e) => Err(safe(e)),
        }
    }
}

/// In-memory store for tests.
#[cfg(test)]
#[derive(Default)]
pub struct MemorySecretStore(Mutex<HashMap<String, Secret>>);

#[cfg(test)]
impl SecretStore for MemorySecretStore {
    fn set(&self, reference: &str, secret: &Secret) -> Result<(), SecretError> {
        self.0
            .lock()
            .unwrap()
            .insert(reference.into(), secret.clone());
        Ok(())
    }

    fn get(&self, reference: &str) -> Result<Option<Secret>, SecretError> {
        Ok(self.0.lock().unwrap().get(reference).cloned())
    }

    fn delete(&self, reference: &str) -> Result<(), SecretError> {
        self.0.lock().unwrap().remove(reference);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_output_never_contains_the_secret() {
        let text = format!("{:?}", Secret::new("super-sensitive-value"));
        assert_eq!(text, "Secret(***)");
    }

    /// Touches the real Windows Credential Manager with synthetic values.
    #[test]
    fn credential_manager_roundtrip_is_isolated_per_reference() {
        let store = CredentialManager::with_service("relay-desktop.test").unwrap();
        let (a, b) = ("unit-test-a", "unit-test-b");

        store.set(a, &Secret::new("synthetic-a")).unwrap();
        store.set(b, &Secret::new("synthetic-b")).unwrap();
        assert_eq!(store.get(a).unwrap().unwrap().expose(), "synthetic-a");

        store.delete(a).unwrap();
        assert!(store.get(a).unwrap().is_none());
        assert_eq!(store.get(b).unwrap().unwrap().expose(), "synthetic-b");

        store.delete(b).unwrap();
        store.delete(b).unwrap(); // idempotent
    }
}
