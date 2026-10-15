//! Compatibility facade for flow editor UI-model helpers.
//!
//! Pure flow geometry, state, layout, and interaction cores live in
//! `seaglass-ui-model`. This module preserves legacy `seaglass-types::flow`
//! import paths and adapts runtime pipeline nodes where needed.

pub mod geometry;
pub mod interactions;
#[path = "node/layout.rs"]
pub mod node_layout;
pub mod state;
pub mod types;

// Re-export commonly used types.
pub use types::UiPoint;
