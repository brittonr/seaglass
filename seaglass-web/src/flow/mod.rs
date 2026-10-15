//! Flow module for visual pipeline editor
//!
//! Pure logic (types, layout, interactions, state) lives in seaglass-flow crate.
//! Dioxus-dependent code (events, rendering, components) stays here.

pub mod components;
pub mod events;
pub mod rendering;

// Re-export pure logic from the UI model owner crate.
pub use seaglass_ui_model::flow::interactions;
pub use seaglass_ui_model::flow::state;
pub use seaglass_ui_model::flow::types;

// Re-export commonly used types
