//! Theme switcher web widget adapter.
//!
//! The generic primitive lives in `seaglass-ui`. This module owns the Seaglass web shell behavior:
//! read the current browser theme, render the primitive, and persist/apply changes through
//! `theme_service`.

use dioxus::prelude::*;
use seaglass_ui::components::theme_switcher::ThemeSwitcherPrimitive;

#[cfg(test)]
pub use seaglass_ui::components::theme_switcher::{Theme, THEME_SWITCHER_CSS};

#[component]
pub fn ThemeSwitcher() -> Element {
    let mut current_theme = use_signal(crate::services::theme_service::get_current_theme);

    rsx! {
        ThemeSwitcherPrimitive {
            selected_theme: current_theme(),
            on_theme_change: move |theme| {
                current_theme.set(theme);
                crate::services::theme_service::apply_theme(theme);
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn web_theme_switcher_adapter_exports_compatibility_items() {
        assert_component_signature(ThemeSwitcher);
        assert_eq!(Theme::Light.label(), "LIGHT");
        assert!(THEME_SWITCHER_CSS.contains(".met-theme-button"));
    }

    fn assert_component_signature(_component: fn() -> Element) {}
}
