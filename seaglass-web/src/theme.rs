//! Theme management for the Seaglass application
//!
//! Mixed: `init_theme`, `create_default_theme_colors`, and `*_from_state` functions
//! are functional core (pure); `ThemeProvider` component and radio-based functions
//! are imperative shell.

use dioxus::prelude::*;
use dioxus_radio::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ThemeColors {
    pub primary: String,
    pub secondary: String,
    pub background: String,
    pub text: String,
    pub border: String,
    pub shadow: String,
    pub highlight: String,
    pub apply_button: String,
    pub apply_button_text: String,
    pub selected_row: String,
    pub selected_column: String,
    pub selected_cell: Option<String>,
    pub background_darker: Option<String>,
    pub background_lighter: Option<String>,
    pub background_elevated: Option<String>,
    pub text_muted: Option<String>,
    pub primary_dark: Option<String>,
    pub accent: Option<String>,
    pub accent_dark: Option<String>,
    pub error: Option<String>,
    pub error_dark: Option<String>,
    pub success: Option<String>,
    pub warning: Option<String>,
    pub primary_rgb: Option<String>,
    pub accent_rgb: Option<String>,
    pub hover_background: Option<String>,
    pub hover_cell: Option<String>,
    pub surface: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Theme {
    pub name: String,
    pub colors: ThemeColors,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct ThemeConfig {
    pub themes: Vec<Theme>,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct ThemeState {
    pub themes: Vec<Theme>,
    pub current_theme_index: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ThemeChannel {
    Cycle,
}

impl RadioChannel<ThemeState> for ThemeChannel {}

/// Create default theme colors for fallback scenarios
fn create_default_theme_colors() -> ThemeColors {
    // USGC-inspired palette: dark-blue, dark-green, gold accents
    ThemeColors {
        primary: "#1a3b73".to_string(),
        secondary: "#c5a44e".to_string(),
        background: "#FFFFFF".to_string(),
        text: "#000000".to_string(),
        border: "#000000".to_string(),
        shadow: "none".to_string(),
        highlight: "#1a3b73".to_string(),
        apply_button: "#137752".to_string(),
        apply_button_text: "#FFFFFF".to_string(),
        selected_row: "rgba(26, 59, 115, 0.08)".to_string(),
        selected_column: "rgba(26, 59, 115, 0.12)".to_string(),
        selected_cell: Some("#1a3b73".to_string()),
        background_darker: Some("#f6f6f6".to_string()),
        background_lighter: Some("#fafafa".to_string()),
        background_elevated: Some("#ffffff".to_string()),
        text_muted: Some("#999999".to_string()),
        primary_dark: Some("#132d57".to_string()),
        accent: Some("#c5a44e".to_string()),
        accent_dark: Some("#a6893f".to_string()),
        error: Some("#b91c1c".to_string()),
        error_dark: Some("#991b1b".to_string()),
        success: Some("#137752".to_string()),
        warning: Some("#c5a44e".to_string()),
        primary_rgb: Some("26, 59, 115".to_string()),
        accent_rgb: Some("197, 164, 78".to_string()),
        hover_background: Some("#f6f6f6".to_string()),
        hover_cell: Some("#eeeeee".to_string()),
        surface: Some("#f6f6f6".to_string()),
    }
}

/// Functional core: initialize theme state from embedded Nickel config.
/// Returns the theme state and any warnings encountered during evaluation.
/// The caller in the imperative shell is responsible for logging warnings.
pub fn init_theme() -> (ThemeState, Vec<String>) {
    let mut warnings = Vec::new();
    let config: ThemeConfig = seaglass_config_nickel::evaluate_theme_str(include_str!("theme.ncl"))
        .unwrap_or_else(|e| {
            warnings.push(format!(
                "Failed to load theme configuration: {e}. Using default theme."
            ));
            // Provide a minimal fallback theme
            ThemeConfig {
                themes: vec![Theme {
                    name: "Default".to_string(),
                    colors: create_default_theme_colors(),
                }],
            }
        });
    let mut themes = config.themes;
    if themes.is_empty() {
        warnings.push(
            "Theme configuration did not define any themes. Using default theme.".to_string(),
        );
        themes.push(Theme {
            name: "Default".to_string(),
            colors: create_default_theme_colors(),
        });
    }
    let state = ThemeState {
        themes,
        current_theme_index: 0,
    };
    debug_assert!(!state.themes.is_empty());
    debug_assert!(state.current_theme_index < state.themes.len());
    (state, warnings)
}

#[component]
pub fn ThemeProvider(children: Element) -> Element {
    let theme_radio = use_radio::<ThemeState, ThemeChannel>(ThemeChannel::Cycle);
    // Single read with destructuring to avoid holding onto full state
    let _current_theme = {
        let theme_state = theme_radio.read();
        theme_state
            .themes
            .get(theme_state.current_theme_index)
            .cloned()
            .unwrap_or_else(|| {
                // Fallback to first theme or create a default one
                theme_state.themes.first().cloned().unwrap_or(Theme {
                    name: "Fallback".to_string(),
                    colors: create_default_theme_colors(),
                })
            })
    };

    rsx! {
        // Removed CSS variable injection - no CSS
        /*
        style { {format!(r#"
            :root {{
                --color-primary: {primary};
                --color-secondary: {secondary};
                --color-background: {background};
                --color-text: {text};
                --color-border: {border};
                --color-shadow: {shadow};
                --color-highlight: {highlight};
                --color-apply-button: {apply_button};
                --color-apply-button-text: {apply_button_text};
                --color-selected-row: {selected_row};
                --color-selected-column: {selected_column};
                --color-selected-cell: {selected_cell};
                --color-background-darker: {background_darker};
                --color-background-lighter: {background_lighter};
                --color-background-elevated: {background_elevated};
                --color-text-muted: {text_muted};
                --color-primary-dark: {primary_dark};
                --color-accent: {accent};
                --color-accent-dark: {accent_dark};
                --color-error: {error};
                --color-error-dark: {error_dark};
                --color-success: {success};
                --color-warning: {warning};
                --color-primary-rgb: {primary_rgb};
                --color-accent-rgb: {accent_rgb};
                --color-border-heavy: {border};
                --color-hover-background: {hover_background};
                --color-hover-cell: {hover_cell};
                --color-text-secondary: {text_secondary};
                --color-text-dim: {text_dim};
                --color-info: {info};
                --color-info-bg: {info_bg};
                --color-info-border: {info_border};
                --color-info-text: {info_text};
                --color-success-bg: {success_bg};
                --color-error-bg: {error_bg};
                --color-warning-bg: {warning_bg};
                --color-primary-bg: {primary_bg};
                --color-secondary-bg: {secondary_bg};
                --color-background-secondary: {background_secondary};
                --color-input-bg: {input_bg};
                --color-panel: {panel};
                --color-hover: {hover};
                --color-active: {active};
                --color-surface: {surface};
            }}
            .btn-apply {{
                background-color: var(--color-apply-button);
                color: var(--color-apply-button-text);
                border: 1px solid var(--color-border);
                padding: 5px 10px;
                cursor: pointer;
                transition: all 0.2s ease-in-out;
            }}
            .btn-apply:hover {{
                opacity: 0.8;
            }}
        "#,
            primary = current_theme.colors.primary,
            secondary = current_theme.colors.secondary,
            background = current_theme.colors.background,
            text = current_theme.colors.text,
            border = current_theme.colors.border,
            shadow = current_theme.colors.shadow,
            highlight = current_theme.colors.highlight,
            apply_button = current_theme.colors.apply_button,
            apply_button_text = current_theme.colors.apply_button_text,
            selected_row = current_theme.colors.selected_row,
            selected_column = current_theme.colors.selected_column,
            selected_cell = current_theme.colors.selected_cell.as_ref().unwrap_or(&"#FF8500".to_string()),
            background_darker = current_theme.colors.background_darker.as_ref().unwrap_or(&"#f5f5f5".to_string()),
            background_lighter = current_theme.colors.background_lighter.as_ref().unwrap_or(&"#fafafa".to_string()),
            background_elevated = current_theme.colors.background_elevated.as_ref().unwrap_or(&current_theme.colors.background),
            text_muted = current_theme.colors.text_muted.as_ref().unwrap_or(&"#666666".to_string()),
            primary_dark = current_theme.colors.primary_dark.as_ref().unwrap_or(&"#cc5200".to_string()),
            accent = current_theme.colors.accent.as_ref().unwrap_or(&"#FFE66D".to_string()),
            accent_dark = current_theme.colors.accent_dark.as_ref().unwrap_or(&"#ccb354".to_string()),
            error = current_theme.colors.error.as_ref().unwrap_or(&"#FF1744".to_string()),
            error_dark = current_theme.colors.error_dark.as_ref().unwrap_or(&"#cc1236".to_string()),
            success = current_theme.colors.success.as_ref().unwrap_or(&"#4ECDC4".to_string()),
            warning = current_theme.colors.warning.as_ref().unwrap_or(&"#FF6600".to_string()),
            primary_rgb = current_theme.colors.primary_rgb.as_ref().unwrap_or(&"255, 102, 0".to_string()),
            accent_rgb = current_theme.colors.accent_rgb.as_ref().unwrap_or(&"255, 230, 109".to_string()),
            hover_background = current_theme.colors.hover_background.as_ref().unwrap_or(&"#f0f0f0".to_string()),
            hover_cell = current_theme.colors.hover_cell.as_ref().unwrap_or(&"#d0d0d0".to_string()),
            text_secondary = current_theme.colors.text_muted.as_ref().unwrap_or(&"#666666".to_string()),
            text_dim = current_theme.colors.text_muted.as_ref().unwrap_or(&"#999999".to_string()),
            info = current_theme.colors.accent.as_ref().unwrap_or(&"#4ECDC4".to_string()),
            info_bg = "rgba(78, 205, 196, 0.1)",
            info_border = current_theme.colors.accent.as_ref().unwrap_or(&"#4ECDC4".to_string()),
            info_text = current_theme.colors.accent.as_ref().unwrap_or(&"#4ECDC4".to_string()),
            success_bg = "rgba(78, 205, 196, 0.1)",
            error_bg = "rgba(255, 23, 68, 0.1)",
            warning_bg = "rgba(255, 102, 0, 0.1)",
            primary_bg = "rgba(255, 102, 0, 0.1)",
            secondary_bg = current_theme.colors.background_lighter.as_ref().unwrap_or(&"#fafafa".to_string()),
            background_secondary = current_theme.colors.secondary,
            input_bg = current_theme.colors.background,
            panel = current_theme.colors.background_elevated.as_ref().unwrap_or(&current_theme.colors.background),
            hover = current_theme.colors.hover_background.as_ref().unwrap_or(&"#f0f0f0".to_string()),
            active = current_theme.colors.primary,
            surface = current_theme.colors.surface.as_ref().unwrap_or(&"#F0F0F0".to_string())
        )} }
        */
        div {
            class: "provider provider--theme",
            {children}
        }
    }
}

// pub fn cycle_theme(theme_radio: &mut Radio<ThemeState, ThemeChannel>) {
//     let mut theme_state = theme_radio.write();
//     theme_state.current_theme_index =
//         (theme_state.current_theme_index + 1) % theme_state.themes.len();
// }
