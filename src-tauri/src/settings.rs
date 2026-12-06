//! Application settings: domain types and the SQLite repository.

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::AppError;

const THEME_KEY: &str = "theme";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Theme {
    Light,
    Dark,
    System,
}

impl Theme {
    fn as_str(self) -> &'static str {
        match self {
            Theme::Light => "light",
            Theme::Dark => "dark",
            Theme::System => "system",
        }
    }

    fn parse(value: &str) -> Option<Self> {
        match value {
            "light" => Some(Theme::Light),
            "dark" => Some(Theme::Dark),
            "system" => Some(Theme::System),
            _ => None,
        }
    }

    /// The native window theme to force, or `None` to follow Windows.
    pub fn native(self) -> Option<tauri::Theme> {
        match self {
            Theme::Light => Some(tauri::Theme::Light),
            Theme::Dark => Some(tauri::Theme::Dark),
            Theme::System => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct Settings {
    pub theme: Theme,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::System,
        }
    }
}

/// Loads settings, using defaults for anything unset. An unrecognized stored
/// value (e.g. written by a newer build) falls back to the default instead of
/// blocking startup.
pub fn load(conn: &Connection) -> Result<Settings, AppError> {
    let stored: Option<String> = conn
        .query_row(
            "SELECT value FROM app_settings WHERE key = ?1",
            [THEME_KEY],
            |r| r.get(0),
        )
        .optional()?;
    let theme = stored
        .as_deref()
        .and_then(Theme::parse)
        .unwrap_or(Settings::default().theme);
    Ok(Settings { theme })
}

pub fn save_theme(conn: &Connection, theme: Theme) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO app_settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [THEME_KEY, theme.as_str()],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::migrations;

    fn conn() -> Connection {
        let mut c = Connection::open_in_memory().unwrap();
        migrations::run(&mut c).unwrap();
        c
    }

    #[test]
    fn defaults_to_system_theme() {
        assert_eq!(load(&conn()).unwrap().theme, Theme::System);
    }

    #[test]
    fn saved_theme_is_loaded_and_can_be_changed() {
        let c = conn();
        save_theme(&c, Theme::Dark).unwrap();
        assert_eq!(load(&c).unwrap().theme, Theme::Dark);
        save_theme(&c, Theme::Light).unwrap();
        assert_eq!(load(&c).unwrap().theme, Theme::Light);
        let rows: i64 = c
            .query_row("SELECT count(*) FROM app_settings", [], |r| r.get(0))
            .unwrap();
        assert_eq!(rows, 1, "updating must not duplicate the row");
    }

    #[test]
    fn unrecognized_stored_value_falls_back_to_default() {
        let c = conn();
        c.execute("INSERT INTO app_settings VALUES ('theme', 'solarized')", [])
            .unwrap();
        assert_eq!(load(&c).unwrap().theme, Theme::System);
    }

    #[test]
    fn theme_maps_to_native_window_theme() {
        assert_eq!(Theme::Light.native(), Some(tauri::Theme::Light));
        assert_eq!(Theme::Dark.native(), Some(tauri::Theme::Dark));
        assert_eq!(Theme::System.native(), None);
    }

    #[test]
    fn theme_serializes_lowercase() {
        assert_eq!(serde_json::to_string(&Theme::Dark).unwrap(), "\"dark\"");
        assert!(serde_json::from_str::<Theme>("\"solarized\"").is_err());
    }
}
