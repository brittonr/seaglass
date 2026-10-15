//! @generated from configs/colors.ncl — do not edit manually.
//! Re-generate with: cargo run --bin seaglass-codegen

pub const VALIDATION_ERROR: &str = "#FF5733";
pub const VALIDATION_ERROR_RGB: &str = "255, 87, 51";
pub const VALIDATION_ERROR_DARK: &str = "#CC462A";

pub const VALIDATION_WARNING: &str = "#FF6600";
pub const VALIDATION_WARNING_RGB: &str = "255, 102, 0";
pub const VALIDATION_WARNING_DARK: &str = "#CC5200";

pub const VALIDATION_SUCCESS: &str = "#4ECDC4";
pub const VALIDATION_SUCCESS_RGB: &str = "78, 205, 196";
pub const VALIDATION_SUCCESS_DARK: &str = "#3EA49C";

pub const VALIDATION_INFO: &str = "#4169E1";
pub const VALIDATION_INFO_RGB: &str = "65, 105, 225";
pub const VALIDATION_INFO_DARK: &str = "#3457B5";

pub const SEVERITY_CRITICAL: &str = "#8B0000";
pub const SEVERITY_HIGH: &str = "#FF0000";
pub const SEVERITY_MEDIUM: &str = "#FF8C00";
pub const SEVERITY_LOW: &str = "#FFD700";

pub const PRIMARY: &str = "#FF6600";
pub const PRIMARY_RGB: &str = "255, 102, 0";
pub const PRIMARY_DARK: &str = "#CC5200";
pub const PRIMARY_LIGHT: &str = "#FF8533";

pub const SECONDARY: &str = "#FFE66D";
pub const SECONDARY_RGB: &str = "255, 230, 109";
pub const SECONDARY_DARK: &str = "#CCB354";
pub const SECONDARY_LIGHT: &str = "#FFF0A3";

pub const BACKGROUND: &str = "#FFFFFF";
pub const BACKGROUND_DARKER: &str = "#F5F5F5";
pub const BACKGROUND_LIGHTER: &str = "#FAFAFA";
pub const BACKGROUND_ELEVATED: &str = "#FFFFFF";
pub const BACKGROUND_SECONDARY: &str = "#F0F0F0";

pub const TEXT: &str = "#333333";
pub const TEXT_MUTED_COLOR: &str = "#666666";
pub const TEXT_SECONDARY: &str = "#666666";
pub const TEXT_DIM: &str = "#999999";
pub const TEXT_LIGHT: &str = "#FFFFFF";

pub const BORDER: &str = "#CCCCCC";
pub const BORDER_LIGHT: &str = "#E0E0E0";
pub const BORDER_DARK: &str = "#999999";
pub const BORDER_FOCUS: &str = "#FF6600";

pub const SHADOW: &str = "rgba(0, 0, 0, 0.1)";
pub const SHADOW_STRONG: &str = "rgba(0, 0, 0, 0.2)";
pub const SHADOW_LIGHT: &str = "rgba(0, 0, 0, 0.05)";

pub const HOVER_BACKGROUND: &str = "#F0F0F0";
pub const HOVER_CELL: &str = "#D0D0D0";
pub const ACTIVE_BACKGROUND: &str = "#E0E0E0";
pub const SELECTED_ROW: &str = "rgba(255, 102, 0, 0.1)";
pub const SELECTED_COLUMN: &str = "rgba(255, 102, 0, 0.2)";
pub const SELECTED_CELL: &str = "#FF8500";

pub const BUTTON_PRIMARY: &str = "#FF6600";
pub const BUTTON_PRIMARY_HOVER: &str = "#FF8533";
pub const BUTTON_PRIMARY_ACTIVE: &str = "#CC5200";
pub const BUTTON_TEXT: &str = "#FFFFFF";

pub const ERROR_BG: &str = "rgba(255, 23, 68, 0.1)";
pub const WARNING_BG: &str = "rgba(255, 102, 0, 0.1)";
pub const SUCCESS_BG: &str = "rgba(78, 205, 196, 0.1)";
pub const INFO_BG: &str = "rgba(65, 105, 225, 0.1)";

pub const PANEL: &str = "#FFFFFF";
pub const SURFACE: &str = "#F0F0F0";
pub const INPUT_BG: &str = "#FFFFFF";

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::type_accumulation,
        reason = "generated CSS variable namespace preserves stable downstream constant paths"
    )
)]
pub mod css_vars {
    pub const PRIMARY: &str = "var(--color-primary)";
    pub const SECONDARY: &str = "var(--color-secondary)";
    pub const BACKGROUND: &str = "var(--color-background)";
    pub const TEXT: &str = "var(--color-text)";
    pub const BORDER: &str = "var(--color-border)";
    pub const SHADOW: &str = "var(--color-shadow)";
    pub const HIGHLIGHT: &str = "var(--color-highlight)";
    pub const ERROR: &str = "var(--color-error)";
    pub const WARNING: &str = "var(--color-warning)";
    pub const SUCCESS: &str = "var(--color-success)";
    pub const INFO: &str = "var(--color-info)";
    pub const TEXT_SECONDARY: &str = "var(--color-text-secondary)";
    pub const TEXT_MUTED_COLOR: &str = "var(--color-text-muted)";
    pub const HOVER_BACKGROUND: &str = "var(--color-hover-background)";
    pub const ACTIVE: &str = "var(--color-active)";
    pub const SURFACE: &str = "var(--color-surface)";
}
