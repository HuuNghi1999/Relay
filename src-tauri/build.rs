use std::path::Path;

/// Google OAuth client values that may be supplied through `.env.local`.
const OAUTH_KEYS: [&str; 2] = ["RELAY_GOOGLE_CLIENT_ID", "RELAY_GOOGLE_CLIENT_SECRET"];

/// Makes values from the git-ignored `.env.local` visible to `option_env!`.
/// A real environment variable wins over the file. Values are never printed
/// except in the `rustc-env` directive Cargo consumes.
fn load_local_env() {
    println!("cargo:rerun-if-changed=.env.local");
    for key in OAUTH_KEYS {
        println!("cargo:rerun-if-env-changed={key}");
    }
    let Ok(text) = std::fs::read_to_string(Path::new(".env.local")) else {
        return;
    };
    for line in text.lines() {
        // Tolerate a UTF-8 byte order mark added by some editors.
        let line = line.trim_start_matches('\u{feff}').trim();
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let (key, value) = (key.trim(), value.trim().trim_matches('"'));
        if OAUTH_KEYS.contains(&key) && !value.is_empty() && std::env::var_os(key).is_none() {
            println!("cargo:rustc-env={key}={value}");
        }
    }
}

fn main() {
    // The icons are built into the program, and Cargo would not notice a change.
    println!("cargo:rerun-if-changed=icons");
    load_local_env();
    tauri_build::build()
}
