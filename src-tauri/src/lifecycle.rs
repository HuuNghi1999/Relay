//! Window/tray lifecycle: close-to-tray vs. real Quit (PRODUCT.md rules 8-9).

use std::sync::atomic::{AtomicBool, Ordering};

use tauri::image::Image;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Window, WindowEvent};

use crate::badge;

/// Shared lifecycle flags. Close-to-tray defaults to on (open question #8
/// in OPEN_QUESTIONS.md; the product text says "by default").
pub struct LifecycleState {
    close_to_tray: AtomicBool,
}

impl Default for LifecycleState {
    fn default() -> Self {
        Self {
            close_to_tray: AtomicBool::new(true),
        }
    }
}

impl LifecycleState {
    pub fn set_close_to_tray(&self, enabled: bool) {
        self.close_to_tray.store(enabled, Ordering::Relaxed);
    }

    pub fn close_to_tray(&self) -> bool {
        self.close_to_tray.load(Ordering::Relaxed)
    }
}

const MENU_OPEN: &str = "open";
const MENU_QUIT: &str = "quit";
const TRAY_ID: &str = "main";

/// Paints the unread count onto the tray icon.
pub fn set_unread(app: &AppHandle, count: u32) {
    let (Some(tray), Some(icon)) = (app.tray_by_id(TRAY_ID), app.default_window_icon()) else {
        return;
    };
    let (width, height) = (icon.width(), icon.height());
    let badged = badge::draw(icon.rgba(), width, height, count);
    // A failure leaves the old icon, which is all that can be done.
    let _ = tray.set_icon(Some(Image::new_owned(badged, width, height)));
    let _ = tray.set_tooltip(Some(badge::tooltip(count)));
}

pub fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

pub fn setup_tray(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let open = MenuItem::with_id(app, MENU_OPEN, "Open Relay", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, MENU_QUIT, "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &quit])?;

    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip("Relay")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            MENU_OPEN => show_main_window(app),
            // Real shutdown: stops the process, unlike closing the window.
            MENU_QUIT => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

pub fn on_window_event(window: &Window, event: &WindowEvent) {
    if let WindowEvent::CloseRequested { api, .. } = event {
        let state = window.state::<LifecycleState>();
        if state.close_to_tray() {
            api.prevent_close();
            let _ = window.hide();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_to_tray_is_on_by_default_and_toggleable() {
        let state = LifecycleState::default();
        assert!(state.close_to_tray());
        state.set_close_to_tray(false);
        assert!(!state.close_to_tray());
    }
}
