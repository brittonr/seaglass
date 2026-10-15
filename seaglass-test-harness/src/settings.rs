//! E2E test configuration via Nickel.
//!
//! Follows the same merge pattern as `seaglass-config-nickel::app_config` —
//! compiled-in defaults merged with optional user overrides.

/// Deserialized from Nickel evaluation.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct TestConfig {
    /// URL of the running seaglass web app.
    pub app_url: String,

    /// Base URL of the browser driver API.
    pub driver_url: String,

    /// CSS selector that indicates the app is ready.
    pub ready_selector: String,

    /// Max seconds to wait for WASM initialization.
    pub wasm_init_timeout_secs: u64,

    /// Directory for baseline screenshots (relative to workspace root).
    pub baselines_dir: String,

    /// Directory for captured screenshots (relative to workspace root).
    pub captures_dir: String,

    /// Directory for diff images (relative to workspace root).
    pub diffs_dir: String,

    /// Maximum pixel difference before a visual test fails.
    pub pixel_threshold: u32,

    /// Maximum allowed WASM boot time in seconds. 0 = no limit (default: 0).
    pub boot_time_ceiling_secs: u64,

    /// Number of retry attempts for flaky tests. 0 = no retry (default: 0). Max: 3.
    pub retry_count: u32,
}

impl TestConfig {
    /// WASM init timeout as a `Duration`.
    pub fn wasm_init_timeout(&self) -> std::time::Duration {
        std::time::Duration::from_secs(self.wasm_init_timeout_secs)
    }
}

/// Default config source (compiled in).
const DEFAULTS: &str = include_str!("configs/e2e_defaults.ncl");

/// Nickel contract for `TestConfig` validation.
const CONTRACT: &str = r#"{
  TestConfig = {
    app_url             | String,
    driver_url          | String,
    ready_selector      | String,
    wasm_init_timeout_secs | Number,
    baselines_dir       | String,
    captures_dir        | String,
    diffs_dir           | String,
    pixel_threshold     | Number,
    boot_time_ceiling_secs | Number,
    retry_count         | Number,
    build_profile       | String,
  },
}"#;

/// Load test configuration by merging user overrides with defaults.
///
/// If `user_source` is `None` or empty, returns the compiled-in defaults.
/// If `user_source` is invalid Nickel, returns an error.
pub fn load_test_config(
    user_source: Option<&str>,
) -> Result<TestConfig, seaglass_config_nickel::evaluation_owner::NickelError> {
    let source = match user_source {
        Some(s) if !s.trim().is_empty() => {
            format!(
                "let __defaults__ = {DEFAULTS} in\nlet __user__ = {s} in\n__defaults__ & __user__"
            )
        }
        Some(_) | None => DEFAULTS.to_string(),
    };

    seaglass_config_nickel::evaluation_owner::evaluate_with_contract(
        seaglass_config_nickel::evaluation_owner::ContractSource {
            source: &source,
            contract: CONTRACT,
            type_name: "TestConfig",
        },
    )
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambient_env,
        reason = "the imperative shell captures optional process configuration and passes validated facts into deterministic helpers"
    )
)]
/// Find the workspace root by walking up from the current dir looking for
/// a `Cargo.toml` with `[workspace]`.
fn find_workspace_root() -> Option<std::path::PathBuf> {
    let current_dir = std::env::current_dir().ok()?;
    for ancestor in current_dir.as_path().ancestors() {
        let cargo_toml = ancestor.join("Cargo.toml");
        if !cargo_toml.exists() {
            continue;
        }
        let content = match std::fs::read_to_string(cargo_toml) {
            Ok(content) => content,
            Err(_) => continue,
        };
        if content.contains("[workspace]") {
            return Some(ancestor.to_path_buf());
        }
    }
    None
}

/// Attempt to load user config from `tests/e2e_config.ncl` at the workspace root.
/// Falls back to compiled-in defaults if the file doesn't exist.
/// Resolves relative paths in the config against the workspace root.
pub fn load_test_config_auto(
) -> Result<TestConfig, seaglass_config_nickel::evaluation_owner::NickelError> {
    debug_assert!(!DEFAULTS.trim().is_empty());
    debug_assert!(CONTRACT.contains("TestConfig"));

    let workspace_root = find_workspace_root();

    let user_source = workspace_root.as_ref().and_then(|root| {
        let user_path = root.join("tests/e2e_config.ncl");
        if user_path.exists() {
            std::fs::read_to_string(user_path).ok()
        } else {
            None
        }
    });

    let mut config = load_test_config(user_source.as_deref())?;

    // Resolve relative paths against workspace root so tests work
    // regardless of which directory the test binary runs from.
    if let Some(root) = workspace_root {
        let resolve = |p: &str| -> String {
            let path = std::path::Path::new(p);
            if path.is_relative() {
                root.join(path).to_string_lossy().into_owned()
            } else {
                p.to_owned()
            }
        };
        config.baselines_dir = resolve(&config.baselines_dir);
        config.captures_dir = resolve(&config.captures_dir);
        config.diffs_dir = resolve(&config.diffs_dir);
    }

    Ok(config)
}

#[cfg(test)]
mod tests {
    use super::*;

    const INVALID_PIXEL_THRESHOLD_SOURCE: &str = r#"{ pixel_threshold = "large" }"#;
    const MALFORMED_USER_SOURCE: &str = "let x = in";
    const OVERRIDE_PIXEL_THRESHOLD: u32 = 50;
    const OVERRIDE_WASM_INIT_TIMEOUT_SECS: u64 = 180;

    #[test]
    fn load_with_overrides() {
        let overrides = format!(
            "{{ pixel_threshold = {OVERRIDE_PIXEL_THRESHOLD}, wasm_init_timeout_secs = {OVERRIDE_WASM_INIT_TIMEOUT_SECS} }}"
        );
        let config = load_test_config(Some(&overrides)).unwrap();
        assert_eq!(config.pixel_threshold, OVERRIDE_PIXEL_THRESHOLD);
        assert_eq!(
            config.wasm_init_timeout_secs,
            OVERRIDE_WASM_INIT_TIMEOUT_SECS
        );
    }

    #[test]
    fn rejects_contract_violation() {
        let error = load_test_config(Some(INVALID_PIXEL_THRESHOLD_SOURCE))
            .expect_err("contract violation should fail closed");

        assert!(matches!(
            error,
            seaglass_config_nickel::evaluation_owner::NickelError::ContractViolation { .. }
                | seaglass_config_nickel::evaluation_owner::NickelError::Evaluation { .. }
        ));
    }

    #[test]
    fn rejects_malformed_user_source() {
        let error = load_test_config(Some(MALFORMED_USER_SOURCE))
            .expect_err("malformed Nickel should fail closed");

        assert!(matches!(
            error,
            seaglass_config_nickel::evaluation_owner::NickelError::Evaluation { .. }
        ));
    }
}
