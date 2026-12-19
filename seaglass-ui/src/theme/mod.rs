//! Terminal theme constants and CSS utilities
//!
//! This module provides theme-related constants and utilities for the
//! terminal-themed UI components.

pub mod colors;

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
