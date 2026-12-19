//! Embedded Nickel contracts for Seaglass configuration types.
//!
//! Contracts are Nickel's schema validation mechanism. They enforce structural
//! and value constraints during evaluation, before any Rust deserialization.

/// Strict authored pipeline contract source.
pub const PIPELINE: &str = include_str!("contracts/pipeline.ncl");

/// Mapping document contract source.
pub const MAPPING: &str = include_str!("contracts/mapping.ncl");

/// Common enum contracts (OutputMode, ValidationMode, FileFormat).
pub const COMMON: &str = include_str!("contracts/common.ncl");

/// IoConfig contract source.
pub const IO_CONFIG: &str = include_str!("contracts/io_config.ncl");

/// Transformation contract source.
pub const TRANSFORMATION: &str = include_str!("contracts/transformation.ncl");

/// KeyBindings contract source.
pub const KEYBINDINGS: &str = include_str!("contracts/keybindings.ncl");

/// Theme contract source.
pub const THEME: &str = include_str!("contracts/theme.ncl");

/// Colors config contract source.
pub const COLORS_CONFIG: &str = include_str!("contracts/colors_config.ncl");

/// Spacing config contract source.
pub const SPACING_CONFIG: &str = include_str!("contracts/spacing_config.ncl");

/// Dimensions config contract source.
pub const DIMENSIONS_CONFIG: &str = include_str!("contracts/dimensions_config.ncl");

/// Config defaults contract source.
pub const CONFIG_DEFAULTS_CONFIG: &str = include_str!("contracts/config_defaults_config.ncl");

/// Regex patterns config contract source.
pub const REGEX_PATTERNS_CONFIG: &str = include_str!("contracts/regex_patterns_config.ncl");

/// Error messages config contract source.
pub const ERROR_MESSAGES_CONFIG: &str = include_str!("contracts/error_messages_config.ncl");

/// UI constants config contract source.
pub const UI_CONSTANTS_CONFIG: &str = include_str!("contracts/ui_constants_config.ncl");

/// Data constants config contract source.
pub const DATA_CONSTANTS_CONFIG: &str = include_str!("contracts/data_constants_config.ncl");

/// Sample validations config contract source.
pub const SAMPLE_VALIDATIONS_CONFIG: &str = include_str!("contracts/sample_validations_config.ncl");

/// Palette config contract source.
pub const PALETTE_CONFIG: &str = include_str!("contracts/palette_config.ncl");

/// App config contract source — user-overridable settings.
pub const APP_CONFIG: &str = include_str!("contracts/app_config.ncl");
