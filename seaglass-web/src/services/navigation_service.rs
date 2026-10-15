//! Platform-specific navigation and dialog services.
//!
//! Wraps browser APIs for opening external URLs and showing dialogs.
//! Components call these instead of using `js_sys::eval` directly.

#[cfg(any(target_arch = "wasm32", test))]
const SAFE_EXTERNAL_SCHEMES: [&str; 2] = ["https://", "http://"];
#[cfg(any(target_arch = "wasm32", test))]
const EXTERNAL_WINDOW_FEATURES: &str = "noopener,noreferrer";

/// Return true when an external URL uses a browser-navigation scheme Seaglass allows.
#[cfg(any(target_arch = "wasm32", test))]
pub fn is_allowed_external_url(url: &str) -> bool {
    let trimmed = url.trim_start();
    SAFE_EXTERNAL_SCHEMES
        .iter()
        .any(|scheme| trimmed.starts_with(scheme))
}

/// Window feature string used for new external tabs.
#[cfg(any(target_arch = "wasm32", test))]
pub fn external_window_features() -> &'static str {
    EXTERNAL_WINDOW_FEATURES
}

/// Open a URL in a new browser tab.
#[cfg(target_arch = "wasm32")]
pub fn open_external_url(url: &str) {
    if !is_allowed_external_url(url) {
        tracing::warn!("blocked external navigation with unsupported URL scheme");
        return;
    }

    if let Some(window) = web_sys::window() {
        let _ =
            window.open_with_url_and_target_and_features(url, "_blank", external_window_features());
    }
}

/// Open a URL in a new browser tab (no-op on non-WASM targets).
#[cfg(not(target_arch = "wasm32"))]
pub fn open_external_url(_url: &str) {}

/// Show the application about dialog.
#[cfg(target_arch = "wasm32")]
pub fn show_about_dialog() {
    if let Some(window) = web_sys::window() {
        let _ = window
            .alert_with_message("Seaglass\nData transformation pipeline editor\n\nVersion 0.1.0");
    }
}

/// Show the application about dialog (no-op on non-WASM targets).
#[cfg(not(target_arch = "wasm32"))]
pub fn show_about_dialog() {}

#[cfg(test)]
mod tests {
    use super::{external_window_features, is_allowed_external_url};

    #[test]
    fn allows_http_and_https_external_urls() {
        assert!(is_allowed_external_url(
            "https://github.com/brittonr/seaglass"
        ));
        assert!(is_allowed_external_url("http://localhost:8080/docs"));
        assert!(is_allowed_external_url("  https://example.com"));
    }

    #[test]
    fn rejects_script_data_file_and_relative_urls() {
        assert!(!is_allowed_external_url("javascript:alert(1)"));
        assert!(!is_allowed_external_url("data:text/html,<h1>x</h1>"));
        assert!(!is_allowed_external_url("file:///etc/passwd"));
        assert!(!is_allowed_external_url("/relative/path"));
        assert!(!is_allowed_external_url("//example.com/schemeless"));
    }

    #[test]
    fn navigation_owner_preserves_url_policy() {
        assert!(crate::navigation_owner::is_allowed_external_url(
            "https://example.com"
        ));
        assert!(!crate::navigation_owner::is_allowed_external_url(
            "javascript:alert(1)"
        ));
    }

    #[test]
    fn external_tabs_are_opener_and_referrer_isolated() {
        let features = external_window_features();
        assert!(features.contains("noopener"));
        assert!(features.contains("noreferrer"));
    }
}
