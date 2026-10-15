//! Color constants and utility functions.
//!
//! Constant values are generated from `configs/colors.ncl`.
//! Hand-written utility functions live here.

// Re-export all generated color constants
pub use super::generated::colors::*;

/// Amber/orange hex values that indicate a "warning" severity.
/// Used by `classify_validation_severity` to distinguish warnings from errors.
pub const VALIDATION_WARNING_HEX_AMBER: &str = "#f59e0b";
pub const VALIDATION_WARNING_HEX_ORANGE: &str = "#f5a623";

/// Default color for newly created validation tags.
pub const DEFAULT_TAG_COLOR: &str = "#FF0000";

/// Utility function to convert hex color to rgba
pub fn hex_to_rgba(hex: &str, alpha: f32) -> String {
    let hex = hex.trim_start_matches('#');
    if hex.len() != 6 {
        return format!("rgba(0, 0, 0, {alpha})");
    }

    let red = u8::from_str_radix(&hex[0..2], 16).unwrap_or(0);
    let green = u8::from_str_radix(&hex[2..4], 16).unwrap_or(0);
    let blue = u8::from_str_radix(&hex[4..6], 16).unwrap_or(0);

    format!("rgba({red}, {green}, {blue}, {alpha})")
}

/// Get appropriate text color for a given background
pub fn get_contrast_text_color(bg_hex: &str) -> &'static str {
    let hex = bg_hex.trim_start_matches('#');
    if hex.len() != 6 {
        return TEXT;
    }

    let red = u8::from_str_radix(&hex[0..2], 16).unwrap_or(0) as f32;
    let green = u8::from_str_radix(&hex[2..4], 16).unwrap_or(0) as f32;
    let blue = u8::from_str_radix(&hex[4..6], 16).unwrap_or(0) as f32;

    // Calculate relative luminance
    let luminance = (0.299 * red + 0.587 * green + 0.114 * blue) / 255.0;

    if luminance > 0.5 {
        TEXT
    } else {
        TEXT_LIGHT
    }
}
