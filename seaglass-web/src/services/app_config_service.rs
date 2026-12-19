//! Imperative shell: load and save app configuration via Nickel.
//!
//! Native: reads ~/.config/seaglass/config.ncl
//! WASM: reads "seaglass-config" key from localStorage

use seaglass_config_nickel::app_config::{AppConfig, ThemeOverrides};

fn default_app_config() -> AppConfig {
    AppConfig {
        theme: ThemeOverrides { name: None },
        keybindings: std::collections::HashMap::new(),
    }
}

/// Load app configuration from platform storage.
///
/// Falls back to defaults on error with a console warning.
pub fn load() -> AppConfig {
    let user_source = read_user_config();
    match seaglass_config_nickel::app_config::load_app_config(user_source.as_deref()) {
        Ok(config) => config,
        Err(e) => {
            log_warning(&format!("Failed to load app config, using defaults: {e}"));
            default_app_config()
        }
    }
}

/// Read user config override text (for display in the config panel).
pub fn load_user_override() -> String {
    read_user_config().unwrap_or_default()
}

/// Save user config source to platform storage.
pub fn save(source: &str) {
    write_user_config(source);
}

/// Read user config source from platform storage.
fn read_user_config() -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        let storage = super::browser_platform::BrowserLocalStorage;
        match super::browser_platform::JsonKeyValueStorage::get_json(&storage, "seaglass-config") {
            Ok(source) => source,
            Err(error) => {
                log_warning(&format!("Failed to read app config: {error}"));
                None
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        let path = dirs::config_dir()?.join("seaglass").join("config.ncl");
        std::fs::read_to_string(path).ok()
    }
}

/// Write user config source to platform storage.
#[allow(dead_code)]
fn write_user_config(source: &str) {
    #[cfg(target_arch = "wasm32")]
    {
        let storage = super::browser_platform::BrowserLocalStorage;
        if let Err(error) = super::browser_platform::JsonKeyValueStorage::set_json(
            &storage,
            "seaglass-config",
            source,
        ) {
            log_warning(&format!("Failed to write app config: {error}"));
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        if let Some(config_dir) = dirs::config_dir() {
            let dir = config_dir.join("seaglass");
            if let Err(error) = std::fs::create_dir_all(&dir) {
                log_warning(&format!("Failed to create config directory: {error}"));
                return;
            }
            if let Err(error) = std::fs::write(dir.join("config.ncl"), source) {
                log_warning(&format!("Failed to write app config: {error}"));
            }
        }
    }
}

fn log_warning(msg: &str) {
    tracing::warn!("{msg}");
}
