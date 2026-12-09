//! Files waiting to go out with a message being written. The bytes stay in
//! Rust memory (wiped when dropped); the page only ever sees names and sizes.

use std::sync::atomic::{AtomicU64, Ordering};

use zeroize::Zeroizing;

use super::filename::safe_file_name;
use crate::error::AppError;

pub const MAX_FILES: usize = 20;
/// Gmail refuses messages above 25 MB, and base64 makes them a third larger.
pub const MAX_TOTAL: usize = 25 * 1024 * 1024;

static NEXT: AtomicU64 = AtomicU64::new(1);

pub struct Staged {
    pub id: String,
    pub name: String,
    pub mime: String,
    pub bytes: Zeroizing<Vec<u8>>,
}

/// What the page is told about a staged file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StagedInfo {
    pub id: String,
    pub name: String,
    pub size: u64,
}

/// A content type from an untrusted source, or the generic one.
pub fn plain_mime(value: &str) -> String {
    let ok = value.len() <= 100
        && value.split_once('/').is_some_and(|(kind, sub)| {
            let token = |s: &str| {
                !s.is_empty()
                    && s.chars()
                        .all(|c| c.is_ascii_alphanumeric() || "+-._".contains(c))
            };
            token(kind) && token(sub)
        });
    if ok {
        value.to_ascii_lowercase()
    } else {
        "application/octet-stream".into()
    }
}

impl Staged {
    pub fn new(name: &str, mime: &str, bytes: Vec<u8>) -> Self {
        Self {
            id: format!("f{}", NEXT.fetch_add(1, Ordering::Relaxed)),
            name: safe_file_name(name),
            mime: plain_mime(mime),
            bytes: Zeroizing::new(bytes),
        }
    }

    pub fn info(&self) -> StagedInfo {
        StagedInfo {
            id: self.id.clone(),
            name: self.name.clone(),
            size: self.bytes.len() as u64,
        }
    }
}

pub fn infos(files: &[Staged]) -> Vec<StagedInfo> {
    files.iter().map(Staged::info).collect()
}

/// Whether `count` more files of `bytes` in all can still go with the message.
pub fn fits(files: &[Staged], count: usize, bytes: usize) -> Result<(), AppError> {
    if files.len() + count > MAX_FILES {
        return Err(AppError::InvalidInput("Too many attachments."));
    }
    let held: usize = files.iter().map(|f| f.bytes.len()).sum();
    if held.saturating_add(bytes) > MAX_TOTAL {
        return Err(AppError::InvalidInput("Attachments can be 25 MB in all."));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn untrusted_content_types_fall_back_to_the_generic_one() {
        assert_eq!(plain_mime("Application/PDF"), "application/pdf");
        for bad in ["", "text", "a/b\r\nBcc: x@y.z", "a/b; name=x", "x/y z"] {
            assert_eq!(plain_mime(bad), "application/octet-stream", "{bad:?}");
        }
    }

    #[test]
    fn limits_count_files_and_bytes() {
        let one = Staged::new("a.txt", "text/plain", vec![0; 10]);
        assert!(fits(std::slice::from_ref(&one), 1, 10).is_ok());
        assert!(fits(std::slice::from_ref(&one), 1, MAX_TOTAL).is_err());
        assert!(fits(&[], MAX_FILES + 1, 0).is_err());
        assert_eq!(one.info().size, 10);
    }

    #[test]
    fn names_are_cleaned_and_ids_differ() {
        let a = Staged::new("..\\x\\a.txt", "", vec![]);
        let b = Staged::new("a.txt", "", vec![]);
        assert_eq!(a.name, "a.txt");
        assert_ne!(a.id, b.id);
    }
}
