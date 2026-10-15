//! Imperative shell: theme management via DOM and localStorage.
//!
//! Centralizes reading/writing the `data-theme` attribute and `preferred-theme`
//! localStorage key. Components call these functions instead of using web_sys directly.

use seaglass_ui::components::theme_switcher::Theme;

/// Read the current theme from the body's `data-theme` attribute.
pub fn get_current_theme() -> Theme {
    #[cfg(target_arch = "wasm32")]
    {
        let dom = super::browser_platform::BrowserThemeDom;
        super::browser_platform::ThemeDomAccess::body_theme_css(&dom)
            .map(|value| Theme::from_css_value(&value))
            .unwrap_or(Theme::Light)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        Theme::Light
    }
}

/// Apply a theme by setting the body's `data-theme` attribute and persisting to localStorage.
pub fn apply_theme(theme: Theme) {
    #[cfg(target_arch = "wasm32")]
    {
        let dom = super::browser_platform::BrowserThemeDom;
        if let Err(error) =
            super::browser_platform::apply_theme_with_platform(&dom, theme.css_value())
        {
            log_theme_warning(&error);
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = theme;
    }
}

/// Set or remove the `data-theme` attribute on the document root element.
///
/// Used by the legacy menu theme system which sets attributes on `<html>`
/// rather than `<body>`.
#[allow(dead_code)] // Called from layout menu component via private module
#[cfg_attr(not(target_arch = "wasm32"), allow(unused_variables))]
pub fn set_root_data_theme(attr_value: Option<&str>) {
    #[cfg(target_arch = "wasm32")]
    {
        let dom = super::browser_platform::BrowserThemeDom;
        if let Err(error) = super::browser_platform::set_root_theme_with_platform(&dom, attr_value)
        {
            log_theme_warning(&error);
        }
    }
}

#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn log_theme_warning(message: &str) {
    tracing::warn!("{}", message);
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn native_theme_service_uses_safe_browser_unavailable_fallback() {
        assert_eq!(get_current_theme(), Theme::Light);

        apply_theme(Theme::Dark);

        assert_eq!(get_current_theme(), Theme::Light);
    }
}
