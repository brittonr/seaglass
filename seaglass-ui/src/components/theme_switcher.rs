//! Compatibility re-exports for the Meteorite theme switcher.

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::renamed_imports,
        reason = "the public compatibility re-exports preserve established Theme and ThemeParseError names"
    )
)]
pub use met_widgets::theme_switcher::{
    THEME_BUTTON_ACTIVE_CLASS, THEME_BUTTON_CLASS, THEME_SWITCHER_CSS, THEME_SWITCHER_TEST_ID,
    ThemeButtonModel, ThemeMode as Theme, ThemeModeParseError as ThemeParseError, ThemeSwitcher,
    ThemeSwitcherPrimitive, ThemeSwitcherPrimitiveProps, theme_button_models,
};

pub const THEME_COUNT: usize = met_widgets::theme_switcher::THEME_MODE_COUNT;

#[cfg(test)]
mod tests {
    use super::*;
    use dioxus::prelude::Element;

    #[test]
    fn compatibility_exports_remain_available() {
        assert_theme_switcher_signature(ThemeSwitcher);
        assert_primitive_signature(ThemeSwitcherPrimitive);
        assert_props_type::<ThemeSwitcherPrimitiveProps>();

        assert_eq!(Theme::Light.css_value(), "terminal");
        assert_eq!(THEME_SWITCHER_TEST_ID, "theme-switcher");
        assert_eq!(THEME_COUNT, met_widgets::theme_switcher::THEME_MODE_COUNT);
    }

    fn assert_theme_switcher_signature(_component: fn() -> Element) {}

    fn assert_primitive_signature(_component: fn(ThemeSwitcherPrimitiveProps) -> Element) {}

    fn assert_props_type<T>() {
        assert!(std::mem::size_of::<T>() > 0);
    }
}
