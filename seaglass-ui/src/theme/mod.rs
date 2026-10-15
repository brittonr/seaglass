//! Terminal theme constants and CSS utilities
//!
//! This module provides theme-related constants and utilities for the
//! terminal-themed UI components.

/// Terminal color palette (CSS custom property names)
///
/// These reference the canonical variables defined in terminal-theme.css
/// directly, bypassing the dioxus-bridge.css alias layer.
pub mod colors {
    /// Primary accent color
    pub const ACCENT_PRIMARY: &str = "var(--color-accent-primary)";
    /// Secondary accent color
    pub const ACCENT_SECONDARY: &str = "var(--color-accent-secondary)";
    /// Primary background
    pub const BG_PRIMARY: &str = "var(--color-bg-primary)";
    /// Secondary background
    pub const BG_SECONDARY: &str = "var(--color-bg-secondary)";
    /// Tertiary background
    pub const BG_TERTIARY: &str = "var(--color-bg-tertiary)";
    /// Primary text color
    pub const TEXT_PRIMARY: &str = "var(--color-text-primary)";
    /// Secondary text color
    pub const TEXT_SECONDARY: &str = "var(--color-text-secondary)";
    /// Muted text color
    pub const TEXT_MUTED: &str = "var(--color-text-muted)";
    /// Border color
    pub const BORDER: &str = "var(--color-border-primary)";
    /// Success color
    pub const SUCCESS: &str = "var(--color-success)";
    /// Error color
    pub const ERROR: &str = "var(--color-error)";
    /// Warning color
    pub const WARNING: &str = "var(--color-warning)";
}

/// Terminal spacing constants
pub mod spacing {
    /// Extra small spacing (2px)
    pub const XS: &str = "var(--spacing-xs)";
    /// Small spacing (4px)
    pub const SM: &str = "var(--spacing-sm)";
    /// Medium spacing (8px)
    pub const MD: &str = "var(--spacing-md)";
    /// Large spacing (16px)
    pub const LG: &str = "var(--spacing-lg)";
    /// Extra large spacing (24px)
    pub const XL: &str = "var(--spacing-xl)";
}

/// Terminal typography
pub mod typography {
    /// Monospace font family
    pub const FONT_MONO: &str = "var(--font-mono)";
    /// Base font size
    pub const FONT_SIZE_BASE: &str = "var(--font-size-base)";
    /// Small font size
    pub const FONT_SIZE_SM: &str = "var(--font-size-sm)";
    /// Large font size
    pub const FONT_SIZE_LG: &str = "var(--font-size-lg)";
}
