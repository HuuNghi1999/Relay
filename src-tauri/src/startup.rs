//! "Open Relay when Windows starts": a value under the current user's Run key.
//! The registry is the only record, so the setting shows what Windows will do.

use crate::error::AppError;

/// Passed by the Run entry so the window stays in the tray.
pub const HIDDEN_FLAG: &str = "--hidden";

/// A development build needs the Vite server, so it cannot start on its own.
pub const AVAILABLE: bool = cfg!(all(windows, not(debug_assertions)));

/// The command Windows runs at sign-in.
fn command_line(exe: &str) -> String {
    format!("\"{exe}\" {HIDDEN_FLAG}")
}

#[cfg(windows)]
mod registry {
    use std::ptr;

    use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows_sys::Win32::System::Registry::{
        HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
    };

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }

    pub fn exists(key: &str, name: &str) -> bool {
        let (key, name) = (wide(key), wide(name));
        // SAFETY: both strings end in a null and no data is asked for.
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                RRF_RT_REG_SZ,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
            )
        };
        status == ERROR_SUCCESS
    }

    pub fn set(key: &str, name: &str, value: &str) -> bool {
        let (key, name, value) = (wide(key), wide(name), wide(value));
        let Ok(bytes) = u32::try_from(value.len() * 2) else {
            return false;
        };
        // SAFETY: the strings end in a null and `bytes` is the size of `value`.
        let status = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                REG_SZ,
                value.as_ptr().cast(),
                bytes,
            )
        };
        status == ERROR_SUCCESS
    }

    pub fn remove(key: &str, name: &str) -> bool {
        let (key, name) = (wide(key), wide(name));
        // SAFETY: both strings end in a null.
        let status = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()) };
        status == ERROR_SUCCESS || status == ERROR_FILE_NOT_FOUND
    }

    #[cfg(test)]
    pub fn delete_key(key: &str) {
        let key = wide(key);
        // SAFETY: the string ends in a null.
        unsafe {
            windows_sys::Win32::System::Registry::RegDeleteKeyW(HKEY_CURRENT_USER, key.as_ptr())
        };
    }
}

#[cfg(windows)]
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
#[cfg(windows)]
const VALUE: &str = "Relay";

pub fn enabled() -> bool {
    #[cfg(windows)]
    {
        AVAILABLE && registry::exists(RUN, VALUE)
    }
    #[cfg(not(windows))]
    {
        false
    }
}

pub fn set_enabled(enabled: bool) -> Result<(), AppError> {
    if !AVAILABLE {
        return Err(AppError::InvalidInput(
            "Only the installed app can open when Windows starts.",
        ));
    }
    #[cfg(windows)]
    {
        let done = if enabled {
            std::env::current_exe()
                .ok()
                .and_then(|path| path.to_str().map(command_line))
                .is_some_and(|line| registry::set(RUN, VALUE, &line))
        } else {
            registry::remove(RUN, VALUE)
        };
        if done {
            return Ok(());
        }
    }
    let _ = enabled;
    Err(AppError::InvalidInput("Windows did not save the choice."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_path_is_quoted_and_starts_hidden() {
        assert_eq!(
            command_line(r"C:\Program Files\Relay\relay.exe"),
            r#""C:\Program Files\Relay\relay.exe" --hidden"#
        );
    }

    #[cfg(windows)]
    #[test]
    fn a_run_value_can_be_written_read_and_removed() {
        // A scratch key, so the list of programs Windows starts is never touched.
        let key = format!(r"Software\RelayTest-{}", std::process::id());
        assert!(!registry::exists(&key, "Relay"));
        assert!(registry::set(&key, "Relay", "value"));
        assert!(registry::exists(&key, "Relay"));
        assert!(registry::remove(&key, "Relay"));
        assert!(!registry::exists(&key, "Relay"));
        assert!(registry::remove(&key, "Relay"), "removing twice is fine");
        registry::delete_key(&key);
    }
}
