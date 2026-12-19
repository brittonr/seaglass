//! Terminal color palette (CSS custom property names).
//!
//! These reference the canonical variables defined in terminal-theme.css
//! directly, bypassing the dioxus-bridge.css alias layer.

pub mod feedback;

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
