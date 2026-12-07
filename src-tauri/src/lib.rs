// Wired in by the account service (M2 step E); remove these allows then.
#[allow(dead_code)]
mod accounts;
mod commands;
mod db;
mod error;
mod lifecycle;
#[allow(dead_code)]
mod oauth;
#[allow(dead_code)]
mod secrets;
mod settings;
// M0 spikes are development-only: neither the module nor its commands exist in release builds.
#[cfg(debug_assertions)]
mod spikes;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .manage(lifecycle::LifecycleState::default())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let db = db::Db::open(&data_dir.join("relay.db"))?;
            let initial = tauri::async_runtime::block_on(db.run(|c| settings::load(c)))?;
            app.manage(db);
            commands::settings::apply_native_theme(app.handle(), initial.theme);
            lifecycle::setup_tray(app.handle())
        })
        .on_window_event(lifecycle::on_window_event);

    #[cfg(debug_assertions)]
    let builder = builder.invoke_handler(tauri::generate_handler![
        commands::settings::settings_get,
        commands::settings::settings_set_theme,
        spikes::commands::spike_credential_manager,
        spikes::commands::spike_sqlite,
        spikes::commands::spike_toast,
        spikes::commands::spike_set_close_to_tray,
    ]);
    #[cfg(not(debug_assertions))]
    let builder = builder.invoke_handler(tauri::generate_handler![
        commands::settings::settings_get,
        commands::settings::settings_set_theme,
    ]);

    builder
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
