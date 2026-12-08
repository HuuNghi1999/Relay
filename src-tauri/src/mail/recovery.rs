//! The one exception to "nothing from mail on disk" (OPEN_QUESTIONS.md, M4):
//! a message that could not be saved to Gmail Drafts is kept here, encrypted,
//! until Gmail has it.

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::error::AppError;

const EXTENSION: &str = "draft";

/// Encrypts for the current user only.
pub trait Seal: Send + Sync {
    fn seal(&self, plain: &[u8]) -> Option<Vec<u8>>;
    fn open(&self, sealed: &[u8]) -> Option<Vec<u8>>;
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    pub account_id: i64,
    pub client_id: String,
    pub draft_key: String,
    pub kind: String,
    pub to: String,
    pub cc: String,
    pub bcc: String,
    pub subject: String,
    pub body: String,
    pub reply_to: Option<(String, String)>,
    /// The Gmail draft this replaces, if one was made before saving failed.
    pub draft_id: Option<String>,
    pub thread_id: Option<String>,
    pub in_reply_to: Option<String>,
    pub references: Vec<String>,
}

/// One file per message, named `<account>.<draft key>.draft`.
pub struct RecoveryStore {
    dir: PathBuf,
    seal: Box<dyn Seal>,
}

fn storage(e: std::io::Error) -> AppError {
    AppError::Storage(format!("draft copy: {}", e.kind()))
}

/// Keys become file names, so nothing else is accepted.
fn safe_key(key: &str) -> bool {
    !key.is_empty() && key.len() <= 64 && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

impl RecoveryStore {
    pub fn new(dir: PathBuf, seal: Box<dyn Seal>) -> Self {
        Self { dir, seal }
    }

    pub fn write(&self, kept: &Kept) -> Result<(), AppError> {
        if !safe_key(&kept.draft_key) {
            return Err(AppError::InvalidInput("Invalid draft identifier."));
        }
        let plain = Zeroizing::new(
            serde_json::to_vec(kept).map_err(|_| AppError::Internal("draft copy".into()))?,
        );
        let sealed = self
            .seal
            .seal(&plain)
            .ok_or_else(|| AppError::Storage("draft copy not encrypted".into()))?;
        fs::create_dir_all(&self.dir).map_err(storage)?;
        let path = self.dir.join(format!(
            "{}.{}.{EXTENSION}",
            kept.account_id, kept.draft_key
        ));
        // Written aside first, so an interrupted write keeps the older copy.
        let partial = path.with_extension("tmp");
        fs::write(&partial, sealed).map_err(storage)?;
        fs::rename(&partial, &path).map_err(storage)
    }

    /// Files with their account and key.
    fn files(&self) -> Vec<(PathBuf, i64, String)> {
        let Ok(entries) = fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        let mut files: Vec<_> = entries
            .flatten()
            .filter_map(|entry| {
                let path = entry.path();
                if path.extension()? != EXTENSION {
                    return None;
                }
                let (account, key) = path.file_stem()?.to_str()?.split_once('.')?;
                let (account, key) = (account.parse().ok()?, key.to_owned());
                Some((path, account, key))
            })
            .collect();
        files.sort();
        files
    }

    pub fn remove(&self, draft_key: &str) {
        for (path, _, key) in self.files() {
            if key == draft_key {
                let _ = fs::remove_file(path);
            }
        }
    }

    pub fn forget(&self, account_id: i64) {
        for (path, account, _) in self.files() {
            if account == account_id {
                let _ = fs::remove_file(path);
            }
        }
    }

    /// The first copy that can still be read. Unreadable files are left alone.
    pub fn first(&self) -> Option<Kept> {
        self.files().into_iter().find_map(|(path, account, key)| {
            let plain = Zeroizing::new(self.seal.open(&fs::read(path).ok()?)?);
            let kept: Kept = serde_json::from_slice(&plain).ok()?;
            (kept.account_id == account && kept.draft_key == key).then_some(kept)
        })
    }
}

/// Windows data protection: only this Windows user can decrypt.
#[cfg(windows)]
pub struct Dpapi;

#[cfg(windows)]
mod dpapi {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
    };

    pub fn run(input: &[u8], protect: bool) -> Option<Vec<u8>> {
        let source = CRYPT_INTEGER_BLOB {
            cbData: u32::try_from(input.len()).ok()?,
            pbData: input.as_ptr().cast_mut(),
        };
        let mut output = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: std::ptr::null_mut(),
        };
        // SAFETY: `source` points at `input` for the whole call and is only
        // read. Windows allocates `output`, which is copied and then freed.
        unsafe {
            let ok = if protect {
                CryptProtectData(
                    &source,
                    std::ptr::null(),
                    std::ptr::null(),
                    std::ptr::null(),
                    std::ptr::null(),
                    CRYPTPROTECT_UI_FORBIDDEN,
                    &mut output,
                )
            } else {
                CryptUnprotectData(
                    &source,
                    std::ptr::null_mut(),
                    std::ptr::null(),
                    std::ptr::null(),
                    std::ptr::null(),
                    CRYPTPROTECT_UI_FORBIDDEN,
                    &mut output,
                )
            };
            if ok == 0 || output.pbData.is_null() {
                return None;
            }
            let result = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
            LocalFree(output.pbData.cast());
            Some(result)
        }
    }
}

#[cfg(windows)]
impl Seal for Dpapi {
    fn seal(&self, plain: &[u8]) -> Option<Vec<u8>> {
        dpapi::run(plain, true)
    }

    fn open(&self, sealed: &[u8]) -> Option<Vec<u8>> {
        dpapi::run(sealed, false)
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn windows_encrypts_the_copy_and_gives_it_back() {
        let secret = b"a private draft";
        let sealed = Dpapi.seal(secret).unwrap();
        assert!(!sealed.windows(secret.len()).any(|w| w == secret));
        assert_eq!(Dpapi.open(&sealed).unwrap(), secret);
        assert!(Dpapi.open(b"not sealed").is_none());
    }
}
