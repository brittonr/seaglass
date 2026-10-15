//! Flow editor geometry, layout, and interaction logic.
//!
//! Functional core: pure types, geometry calculations, layout algorithms,
//! and interaction hit-testing for visual pipeline editing. Runtime node
//! adapters live in compatibility facades such as `seaglass-types`.

pub mod adapter;
#[path = "canvas.rs"]
pub mod canvas_model;
pub mod controls_model;
#[path = "editor/layout.rs"]
pub mod editor_layout;
#[path = "event.rs"]
pub mod event_model;
pub mod geometry;
pub mod interactions;
pub mod navigation;
#[path = "node/layout.rs"]
pub mod node_layout;
pub mod state;
pub mod types;

pub use types::UiPoint;
