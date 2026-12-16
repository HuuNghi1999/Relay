//! Application settings: domain types and the SQLite repository.

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::AppError;

const THEME_KEY: &str = "theme";
const LAYOUT_KEY: &str = "inbox_layout";
const HIDDEN_KEY: &str = "inbox_hidden_categories";
const IMAGES_KEY: &str = "load_remote_images";
const UNDO_KEY: &str = "undo_send_seconds";
const AFTER_SAVE_KEY: &str = "after_save_attachment";
const CACHE_LIMIT_KEY: &str = "cache_limit_mb";
const SYNC_INTERVAL_KEY: &str = "sync_interval_seconds";
const NOTIFY_KEY: &str = "notifications";
const CLOSE_TO_TRAY_KEY: &str = "close_to_tray";
/// How often Gmail is asked for changes, in seconds.
pub const SYNC_INTERVAL_CHOICES: [u32; 5] = [10, 30, 60, 120, 300];
/// Megabytes the local mail copy may take. 0 keeps nothing.
pub const CACHE_LIMIT_CHOICES: [u32; 5] = [0, 100, 250, 500, 1000];
/// The delays offered; 0 sends at once.
pub const UNDO_SEND_CHOICES: [u32; 4] = [0, 5, 10, 30];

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

/// What a notification for new mail shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum NotifyMode {
    /// Sender and subject.
    Full,
    /// Only how many messages and for which account.
    Private,
    Off,
}

impl NotifyMode {
    fn as_str(self) -> &'static str {
        match self {
            NotifyMode::Full => "full",
            NotifyMode::Private => "private",
            NotifyMode::Off => "off",
        }
    }

    fn parse(value: &str) -> Option<Self> {
        match value {
            "full" => Some(NotifyMode::Full),
            "private" => Some(NotifyMode::Private),
            "off" => Some(NotifyMode::Off),
            _ => None,
        }
    }
}

/// What happens once an attachment has been saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum AfterSave {
    /// Open the folder with the file selected (Windows Explorer).
    Show,
    /// Only open the folder, with whatever program handles folders.
    Folder,
    Nothing,
}

impl AfterSave {
    fn as_str(self) -> &'static str {
        match self {
            AfterSave::Show => "show",
            AfterSave::Folder => "folder",
            AfterSave::Nothing => "nothing",
        }
    }

    fn parse(value: &str) -> Option<Self> {
        match value {
            "show" => Some(AfterSave::Show),
            "folder" => Some(AfterSave::Folder),
            "nothing" => Some(AfterSave::Nothing),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum InboxLayout {
    /// Tabs: Primary, Promotions and so on.
    Categories,
    /// Every Inbox conversation in one list.
    Single,
}

impl InboxLayout {
    fn as_str(self) -> &'static str {
        match self {
            InboxLayout::Categories => "categories",
            InboxLayout::Single => "single",
        }
    }

    fn parse(value: &str) -> Option<Self> {
        match value {
            "categories" => Some(InboxLayout::Categories),
            "single" => Some(InboxLayout::Single),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum InboxCategory {
    Primary,
    Promotions,
    Social,
    Updates,
    Forums,
}

impl InboxCategory {
    /// Every tab that can be hidden; Primary always shows.
    pub const OPTIONAL: [InboxCategory; 4] = [
        InboxCategory::Promotions,
        InboxCategory::Social,
        InboxCategory::Updates,
        InboxCategory::Forums,
    ];

    /// Also the name Gmail's `category:` search uses.
    pub fn as_str(self) -> &'static str {
        match self {
            InboxCategory::Primary => "primary",
            InboxCategory::Promotions => "promotions",
            InboxCategory::Social => "social",
            InboxCategory::Updates => "updates",
            InboxCategory::Forums => "forums",
        }
    }
}

/// Keeps only tabs that may be hidden, each once, in tab order.
fn hideable(hidden: impl Fn(InboxCategory) -> bool) -> Vec<InboxCategory> {
    InboxCategory::OPTIONAL
        .into_iter()
        .filter(|c| hidden(*c))
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Settings {
    pub theme: Theme,
    pub inbox_layout: InboxLayout,
    pub hidden_categories: Vec<InboxCategory>,
    /// Off by default: loading tells the sender the message was opened.
    pub load_remote_images: bool,
    /// How long a message is held so that sending can be undone.
    pub undo_send_seconds: u32,
    pub after_save: AfterSave,
    pub cache_limit_mb: u32,
    pub sync_interval_seconds: u32,
    pub notifications: NotifyMode,
    /// Closing the window hides it to the tray instead of quitting.
    pub close_to_tray: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::System,
            inbox_layout: InboxLayout::Categories,
            hidden_categories: Vec::new(),
            load_remote_images: false,
            undo_send_seconds: 10,
            after_save: AfterSave::Show,
            cache_limit_mb: 500,
            sync_interval_seconds: 60,
            notifications: NotifyMode::Full,
            close_to_tray: true,
        }
    }
}

fn read(conn: &Connection, key: &str) -> Result<Option<String>, AppError> {
    Ok(conn
        .query_row(
            "SELECT value FROM app_settings WHERE key = ?1",
            [key],
            |r| r.get(0),
        )
        .optional()?)
}

fn write(conn: &Connection, key: &str, value: &str) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO app_settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [key, value],
    )?;
    Ok(())
}

/// Loads settings, using defaults for anything unset. An unrecognized stored
/// value (e.g. written by a newer build) falls back to the default instead of
/// blocking startup.
pub fn load(conn: &Connection) -> Result<Settings, AppError> {
    let defaults = Settings::default();
    let theme = read(conn, THEME_KEY)?
        .as_deref()
        .and_then(Theme::parse)
        .unwrap_or(defaults.theme);
    let inbox_layout = read(conn, LAYOUT_KEY)?
        .as_deref()
        .and_then(InboxLayout::parse)
        .unwrap_or(defaults.inbox_layout);
    let hidden_categories = match read(conn, HIDDEN_KEY)? {
        Some(stored) => hideable(|c| stored.split(',').any(|name| name == c.as_str())),
        None => defaults.hidden_categories,
    };
    // Anything but an exact "true" keeps images blocked.
    let load_remote_images = read(conn, IMAGES_KEY)?.as_deref() == Some("true");
    let undo_send_seconds = read(conn, UNDO_KEY)?
        .and_then(|v| v.parse().ok())
        .filter(|v| UNDO_SEND_CHOICES.contains(v))
        .unwrap_or(defaults.undo_send_seconds);
    let after_save = read(conn, AFTER_SAVE_KEY)?
        .as_deref()
        .and_then(AfterSave::parse)
        .unwrap_or(defaults.after_save);
    let cache_limit_mb = read(conn, CACHE_LIMIT_KEY)?
        .and_then(|v| v.parse().ok())
        .filter(|v| CACHE_LIMIT_CHOICES.contains(v))
        .unwrap_or(defaults.cache_limit_mb);
    let sync_interval_seconds = read(conn, SYNC_INTERVAL_KEY)?
        .and_then(|v| v.parse().ok())
        .filter(|v| SYNC_INTERVAL_CHOICES.contains(v))
        .unwrap_or(defaults.sync_interval_seconds);
    let notifications = read(conn, NOTIFY_KEY)?
        .as_deref()
        .and_then(NotifyMode::parse)
        .unwrap_or(defaults.notifications);
    // Anything but an exact "false" keeps closing to the tray.
    let close_to_tray = read(conn, CLOSE_TO_TRAY_KEY)?.as_deref() != Some("false");
    Ok(Settings {
        theme,
        inbox_layout,
        hidden_categories,
        load_remote_images,
        undo_send_seconds,
        after_save,
        cache_limit_mb,
        sync_interval_seconds,
        notifications,
        close_to_tray,
    })
}

pub fn save_theme(conn: &Connection, theme: Theme) -> Result<(), AppError> {
    write(conn, THEME_KEY, theme.as_str())
}

pub fn save_inbox_layout(conn: &Connection, layout: InboxLayout) -> Result<(), AppError> {
    write(conn, LAYOUT_KEY, layout.as_str())
}

pub fn save_hidden_categories(conn: &Connection, hidden: &[InboxCategory]) -> Result<(), AppError> {
    let names: Vec<&str> = hideable(|c| hidden.contains(&c))
        .into_iter()
        .map(InboxCategory::as_str)
        .collect();
    write(conn, HIDDEN_KEY, &names.join(","))
}

pub fn save_load_remote_images(conn: &Connection, load: bool) -> Result<(), AppError> {
    write(conn, IMAGES_KEY, if load { "true" } else { "false" })
}

pub fn save_after_save(conn: &Connection, choice: AfterSave) -> Result<(), AppError> {
    write(conn, AFTER_SAVE_KEY, choice.as_str())
}

pub fn save_cache_limit_mb(conn: &Connection, megabytes: u32) -> Result<(), AppError> {
    if !CACHE_LIMIT_CHOICES.contains(&megabytes) {
        return Err(AppError::InvalidInput("Unknown cache size."));
    }
    write(conn, CACHE_LIMIT_KEY, &megabytes.to_string())
}

pub fn save_sync_interval(conn: &Connection, seconds: u32) -> Result<(), AppError> {
    if !SYNC_INTERVAL_CHOICES.contains(&seconds) {
        return Err(AppError::InvalidInput("Unknown check interval."));
    }
    write(conn, SYNC_INTERVAL_KEY, &seconds.to_string())
}

pub fn save_notifications(conn: &Connection, mode: NotifyMode) -> Result<(), AppError> {
    write(conn, NOTIFY_KEY, mode.as_str())
}

pub fn save_close_to_tray(conn: &Connection, enabled: bool) -> Result<(), AppError> {
    write(
        conn,
        CLOSE_TO_TRAY_KEY,
        if enabled { "true" } else { "false" },
    )
}

pub fn save_undo_send_seconds(conn: &Connection, seconds: u32) -> Result<(), AppError> {
    if !UNDO_SEND_CHOICES.contains(&seconds) {
        return Err(AppError::InvalidInput("Unknown Undo Send delay."));
    }
    write(conn, UNDO_KEY, &seconds.to_string())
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
    fn inbox_defaults_to_category_tabs_with_none_hidden() {
        let settings = load(&conn()).unwrap();
        assert_eq!(settings.inbox_layout, InboxLayout::Categories);
        assert!(settings.hidden_categories.is_empty());
    }

    #[test]
    fn inbox_choices_are_saved_and_primary_can_never_be_hidden() {
        use InboxCategory::{Forums, Primary, Social};
        let c = conn();
        save_inbox_layout(&c, InboxLayout::Single).unwrap();
        save_hidden_categories(&c, &[Forums, Primary, Social, Forums]).unwrap();
        let settings = load(&c).unwrap();
        assert_eq!(settings.inbox_layout, InboxLayout::Single);
        assert_eq!(settings.hidden_categories, vec![Social, Forums]);
        save_hidden_categories(&c, &[]).unwrap();
        assert!(load(&c).unwrap().hidden_categories.is_empty());
    }

    #[test]
    fn remote_images_stay_blocked_unless_turned_on() {
        let c = conn();
        assert!(!load(&c).unwrap().load_remote_images);
        save_load_remote_images(&c, true).unwrap();
        assert!(load(&c).unwrap().load_remote_images);
        save_load_remote_images(&c, false).unwrap();
        assert!(!load(&c).unwrap().load_remote_images);
        write(&c, IMAGES_KEY, "yes").unwrap();
        assert!(!load(&c).unwrap().load_remote_images);
    }

    #[test]
    fn background_settings_have_safe_defaults_and_refuse_unknown_values() {
        let c = conn();
        let s = load(&c).unwrap();
        assert_eq!(s.sync_interval_seconds, 60);
        assert_eq!(s.notifications, NotifyMode::Full);
        assert!(s.close_to_tray);
        save_sync_interval(&c, 10).unwrap();
        assert_eq!(load(&c).unwrap().sync_interval_seconds, 10);
        assert!(save_sync_interval(&c, 5).is_err());
        save_sync_interval(&c, 300).unwrap();
        assert!(save_sync_interval(&c, 1).is_err());
        save_notifications(&c, NotifyMode::Private).unwrap();
        save_close_to_tray(&c, false).unwrap();
        let s = load(&c).unwrap();
        assert_eq!(
            (s.sync_interval_seconds, s.notifications, s.close_to_tray),
            (300, NotifyMode::Private, false)
        );
        write(&c, NOTIFY_KEY, "shout").unwrap();
        write(&c, SYNC_INTERVAL_KEY, "2").unwrap();
        write(&c, CLOSE_TO_TRAY_KEY, "maybe").unwrap();
        let s = load(&c).unwrap();
        assert_eq!(
            (s.sync_interval_seconds, s.notifications, s.close_to_tray),
            (60, NotifyMode::Full, true)
        );
    }

    #[test]
    fn the_cache_limit_defaults_to_500_mb_and_accepts_only_the_choices() {
        let c = conn();
        assert_eq!(load(&c).unwrap().cache_limit_mb, 500);
        save_cache_limit_mb(&c, 0).unwrap();
        assert_eq!(load(&c).unwrap().cache_limit_mb, 0);
        save_cache_limit_mb(&c, 1000).unwrap();
        assert_eq!(load(&c).unwrap().cache_limit_mb, 1000);
        assert!(save_cache_limit_mb(&c, 12345).is_err());
        write(&c, CACHE_LIMIT_KEY, "999999").unwrap();
        assert_eq!(load(&c).unwrap().cache_limit_mb, 500);
    }

    #[test]
    fn after_saving_defaults_to_showing_the_file_and_ignores_unknown_values() {
        let c = conn();
        assert_eq!(load(&c).unwrap().after_save, AfterSave::Show);
        save_after_save(&c, AfterSave::Folder).unwrap();
        assert_eq!(load(&c).unwrap().after_save, AfterSave::Folder);
        save_after_save(&c, AfterSave::Nothing).unwrap();
        assert_eq!(load(&c).unwrap().after_save, AfterSave::Nothing);
        write(&c, AFTER_SAVE_KEY, "run-a-program").unwrap();
        assert_eq!(load(&c).unwrap().after_save, AfterSave::Show);
    }

    #[test]
    fn undo_send_defaults_to_ten_seconds_and_accepts_only_the_choices() {
        let c = conn();
        assert_eq!(load(&c).unwrap().undo_send_seconds, 10);
        save_undo_send_seconds(&c, 0).unwrap();
        assert_eq!(load(&c).unwrap().undo_send_seconds, 0);
        assert!(save_undo_send_seconds(&c, 7).is_err());
        write(&c, UNDO_KEY, "999").unwrap();
        assert_eq!(load(&c).unwrap().undo_send_seconds, 10);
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
