//! Dimension constants and hand-written additions.
//!
//! Generated values come from `configs/dimensions.ncl`.
//! Hand-written constants for layout, virtual table, and floating panels live here.

// Re-export all generated dimension constants
pub use super::generated::dimensions::*;

// Panel size constraints (additional granularity beyond generated)
/// Minimum width for right sidebar panels (percentage)
pub const MIN_RIGHT_PANEL_WIDTH_PCT: f64 = 15.0;
/// Minimum height for bottom panel (percentage)
pub const MIN_BOTTOM_PANEL_HEIGHT_PCT: f64 = 15.0;
/// Maximum height for bottom panel (percentage)
pub const MAX_BOTTOM_PANEL_HEIGHT_PCT: f64 = 50.0;

// Virtual table defaults
/// Default viewport height before DOM measurement completes
pub const DEFAULT_VIEWPORT_HEIGHT: f64 = 600.0;
/// Minimum scrollbar thumb height in pixels
pub const MIN_SCROLLBAR_THUMB_PX: f64 = 20.0;

// Floating panel constraints
/// Minimum floating panel width in pixels
pub const MIN_FLOATING_PANEL_WIDTH: f64 = 200.0;
/// Minimum floating panel height in pixels
pub const MIN_FLOATING_PANEL_HEIGHT: f64 = 150.0;
