//! App configuration via Nickel with merge-based overrides.
//!
//! Functional core: evaluates user config merged with defaults.
//! No I/O — callers provide the user config string.

fn default_keybindings() -> std::collections::HashMap<String, String> {
    std::collections::HashMap::new()
}

fn none_string() -> Option<String> {
    None
}

/// Application configuration — theme and keybinding overrides.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, Default)]
pub struct AppConfig {
    /// Theme overrides.
    #[serde(default)]
    pub theme: ThemeOverrides,

    /// Keybinding overrides.
    #[serde(default = "default_keybindings")]
    pub keybindings: std::collections::HashMap<String, String>,
}

/// Theme override fields.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, Default)]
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
pub fn load_app_config(
    user_source: Option<&str>,
) -> Result<AppConfig, seaglass_nickel_eval::NickelError> {
    let source = match user_source {
        Some(s) if !s.trim().is_empty() => {
            // Merge: defaults & user overrides. User values win.
            format!(
                "let __defaults__ = {DEFAULTS} in\nlet __user__ = {s} in\n__defaults__ & __user__"
            )
        }
        Some(_) | None => DEFAULTS.to_string(),
    };

    crate::evaluation_owner::evaluate_with_contract(crate::evaluation_owner::ContractSource {
        source: &source,
        contract: crate::contracts::APP_CONFIG,
        type_name: "AppConfig",
    })
}
