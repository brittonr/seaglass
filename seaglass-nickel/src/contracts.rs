//! Compatibility facade for Seaglass Nickel contract sources.
//!
//! The editable contract owner is `seaglass-config-nickel/src/contracts`.
//! This module re-exports those embedded sources so `seaglass_nickel::contracts`
//! remains stable without carrying hand-maintained mirror files.

pub use seaglass_config_nickel::contracts::{
    APP_CONFIG, COLORS_CONFIG, COMMON, CONFIG_DEFAULTS_CONFIG, DATA_CONSTANTS_CONFIG,
    DIMENSIONS_CONFIG, ERROR_MESSAGES_CONFIG, IO_CONFIG, KEYBINDINGS, MAPPING, PALETTE_CONFIG,
    PIPELINE, REGEX_PATTERNS_CONFIG, SPACING_CONFIG, THEME,
    TRANSFORMATION, UI_CONSTANTS_CONFIG,
};
