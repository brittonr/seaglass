//! App configuration via Nickel with merge-based overrides.
//!
//! Functional core: evaluates user config merged with defaults.
//! No I/O — callers provide the user config string.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

fn default_keybindings() -> HashMap<String, String> {
    HashMap::new()
}

fn none_string() -> Option<String> {
    None
}

/// Application configuration — theme and keybinding overrides.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AppConfig {
    /// Theme overrides.
    #[serde(default)]
    pub theme: ThemeOverrides,

    /// Keybinding overrides.
    #[serde(default = "default_keybindings")]
    pub keybindings: HashMap<String, String>,
}

/// Theme override fields.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ThemeOverrides {
    /// Theme name (e.g., "Dark", "Light").
    #[serde(default = "none_string")]
    pub name: Option<String>,
}

/// Default config source (compiled in).
const DEFAULTS: &str = include_str!("configs/app_config_defaults.ncl");

/// Load app configuration by merging user overrides with defaults.
///
/// If `user_source` is None or empty, returns the compiled-in defaults.
/// If `user_source` is invalid Nickel, returns an error.
pub fn load_app_config(user_source: Option<&str>) -> Result<AppConfig, crate::NickelError> {
    let source = match user_source {
        Some(s) if !s.trim().is_empty() => {
            // Merge: defaults & user overrides. User values win.
            format!(
                "let __defaults__ = {DEFAULTS} in\nlet __user__ = {s} in\n__defaults__ & __user__"
            )
        }
        _ => DEFAULTS.to_string(),
    };

    crate::evaluate_with_contract(&source, crate::contracts::APP_CONFIG, "AppConfig")
}
