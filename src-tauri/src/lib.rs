mod accounts;
mod badge;
mod commands;
mod db;
mod error;
mod gmail;
mod lifecycle;
mod mail;
mod notify;
mod oauth;
mod secrets;
mod settings;
// M0 spikes are development-only: neither the module nor its commands exist in release builds.
#[cfg(debug_assertions)]
mod spikes;
mod startup;

use std::sync::Arc;

use tauri::Manager;

use accounts::service::AccountService;
use gmail::GmailClient;
use mail::MailService;
use oauth::client::{OAuthClient, OAuthConfig};
use secrets::CredentialManager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default()
        // Registered first: a second copy must leave before it syncs or notifies.
        // It hands over to the running one, which shows its window, unless it
        // was Windows starting Relay, which stays quiet.
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if !args.iter().any(|arg| arg == startup::HIDDEN_FLAG) {
                lifecycle::show_main_window(app);
            }
        }))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        // Only Rust opens the dialog; no capability gives the page access to it.
        .plugin(tauri_plugin_dialog::init())
        .manage(lifecycle::LifecycleState::default())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let db = db::Db::open(&data_dir.join("relay.db"))?;
            let initial = tauri::async_runtime::block_on(db.run(|c| settings::load(c)))?;
            app.manage(db.clone());
            // Files opened from mail do not outlive the run.
            if let Ok(cache) = app.path().app_cache_dir() {
                commands::mail::purge_opened(&cache.join("opened"), std::time::Duration::ZERO);
            }

            let oauth = match OAuthConfig::from_build_env() {
                Some(config) => Some(OAuthClient::new(config)?),
                None => None,
            };
            let sync_db = db.clone();
            #[cfg(windows)]
            let cache_db = db.clone();
            let accounts = Arc::new(AccountService::new(
                db,
                Arc::new(CredentialManager::new()?),
                oauth,
            ));
            app.manage(Arc::clone(&accounts));
            let mail = MailService::new(Arc::clone(&accounts), GmailClient::new()?);
            #[cfg(windows)]
            let mail = mail.with_recovery(mail::recovery::RecoveryStore::new(
                data_dir.join("drafts"),
                Box::new(mail::recovery::Dpapi),
            ));
            #[cfg(windows)]
            let mail = match mail::cache::Vault::load_or_create(
                &data_dir.join("cache.key"),
                &mail::recovery::Dpapi,
            )
            .and_then(|loaded| {
                let limit = u64::from(initial.cache_limit_mb) * 1024 * 1024;
                let cache = Arc::new(mail::cache::LocalCache::new(cache_db, loaded.vault, limit)?);
                Ok((cache, loaded.fresh))
            }) {
                Ok((cache, fresh)) => {
                    let loading = Arc::clone(&cache);
                    tauri::async_runtime::spawn(async move {
                        // A new key cannot open older entries, so they go.
                        if fresh {
                            let _ = loading.clear().await;
                        }
                        let _ = loading.load().await;
                    });
                    mail.with_cache(cache)
                }
                // Without a protected key nothing is kept.
                Err(_) => mail,
            };
            let mail = Arc::new(mail);
            app.manage(Arc::clone(&mail));
            // Background sync: asks Gmail what changed, account by account.
            let engine = mail::sync::SyncEngine::new(
                mail,
                Arc::new(notify::TauriSink::new(app.handle().clone())),
            );
            app.manage(Arc::clone(&engine));
            tauri::async_runtime::spawn(engine.run(sync_db));
            // Surface expired or revoked consent soon after launch.
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                // Offline here is fine: statuses simply stay as they were.
                if accounts.verify_all().await.is_ok() {
                    let _ = commands::accounts::emit_changed(&handle, &accounts).await;
                }
            });
            app.state::<lifecycle::LifecycleState>()
                .set_close_to_tray(initial.close_to_tray);
            commands::settings::apply_native_theme(app.handle(), initial.theme);
            lifecycle::setup_tray(app.handle())?;
            // The window starts hidden; started with Windows, it stays in the tray.
            if !std::env::args().any(|arg| arg == startup::HIDDEN_FLAG) {
                lifecycle::show_main_window(app.handle());
            }
            Ok(())
        })
        .on_window_event(lifecycle::on_window_event);

    #[cfg(debug_assertions)]
    let builder = builder.invoke_handler(tauri::generate_handler![
        commands::accounts::accounts_list,
        commands::accounts::accounts_connect,
        commands::accounts::accounts_reconnect,
        commands::accounts::accounts_cancel_connect,
        commands::accounts::accounts_remove,
        commands::accounts::accounts_set_default_sender,
        commands::accounts::accounts_set_include_in_all_inboxes,
        commands::accounts::accounts_verify,
        commands::mail::mail_threads_list,
        commands::mail::mail_thread_get,
        commands::mail::mail_thread_act,
        commands::mail::mail_thread_labels,
        commands::mail::mail_thread_set_category,
        commands::mail::mail_compose_prefill,
        commands::mail::mail_send,
        commands::mail::mail_draft_save,
        commands::mail::mail_draft_discard,
        commands::mail::mail_draft_open,
        commands::mail::mail_draft_recover,
        commands::mail::mail_attachment_save,
        commands::mail::mail_attachment_open,
        commands::mail::mail_file_attach,
        commands::mail::mail_file_remove,
        commands::mail::mail_draft_release,
        commands::mail::mail_info,
        commands::mail::mail_contacts,
        commands::mail::mail_category_counts,
        commands::mail::mail_open_link,
        commands::settings::settings_get,
        commands::settings::settings_set_theme,
        commands::settings::settings_set_inbox_layout,
        commands::settings::settings_set_hidden_categories,
        commands::settings::settings_set_load_remote_images,
        commands::settings::settings_set_undo_send,
        commands::settings::settings_set_after_save,
        commands::settings::settings_set_sync_interval,
        commands::settings::settings_set_notifications,
        commands::settings::settings_set_close_to_tray,
        commands::cache::cache_status,
        commands::cache::cache_clear,
        commands::cache::cache_set_limit,
        commands::sync::sync_now,
        commands::startup::startup_get,
        commands::startup::startup_set,
        spikes::commands::spike_credential_manager,
        spikes::commands::spike_sqlite,
        spikes::commands::spike_toast,
        spikes::commands::spike_set_close_to_tray,
    ]);
    #[cfg(not(debug_assertions))]
    let builder = builder.invoke_handler(tauri::generate_handler![
        commands::accounts::accounts_list,
        commands::accounts::accounts_connect,
        commands::accounts::accounts_reconnect,
        commands::accounts::accounts_cancel_connect,
        commands::accounts::accounts_remove,
        commands::accounts::accounts_set_default_sender,
        commands::accounts::accounts_set_include_in_all_inboxes,
        commands::accounts::accounts_verify,
        commands::mail::mail_threads_list,
        commands::mail::mail_thread_get,
        commands::mail::mail_thread_act,
        commands::mail::mail_thread_labels,
        commands::mail::mail_thread_set_category,
        commands::mail::mail_compose_prefill,
        commands::mail::mail_send,
        commands::mail::mail_draft_save,
        commands::mail::mail_draft_discard,
        commands::mail::mail_draft_open,
        commands::mail::mail_draft_recover,
        commands::mail::mail_attachment_save,
        commands::mail::mail_attachment_open,
        commands::mail::mail_file_attach,
        commands::mail::mail_file_remove,
        commands::mail::mail_draft_release,
        commands::mail::mail_info,
        commands::mail::mail_contacts,
        commands::mail::mail_category_counts,
        commands::mail::mail_open_link,
        commands::settings::settings_get,
        commands::settings::settings_set_theme,
        commands::settings::settings_set_inbox_layout,
        commands::settings::settings_set_hidden_categories,
        commands::settings::settings_set_load_remote_images,
        commands::settings::settings_set_undo_send,
        commands::settings::settings_set_after_save,
        commands::settings::settings_set_sync_interval,
        commands::settings::settings_set_notifications,
        commands::settings::settings_set_close_to_tray,
        commands::cache::cache_status,
        commands::cache::cache_clear,
        commands::cache::cache_set_limit,
        commands::sync::sync_now,
        commands::startup::startup_get,
        commands::startup::startup_set,
    ]);

    builder
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
