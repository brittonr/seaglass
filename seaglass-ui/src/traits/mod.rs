//! Trait Abstractions for Decoupled UI Components
//!
//! This module provides trait definitions that allow layout and other complex
//! UI components to be decoupled from concrete service implementations.
//!
//! ## Architecture
//!
//! The traits follow a dependency injection pattern where:
//! - Components depend on trait interfaces, not concrete types
//! - Applications provide implementations via Dioxus context
//! - Mock implementations enable testing without full application stack
//!
//! ## Key Traits
//!
//! - [`DockingService`]: Panel drag initiation and active-panel selection
//! - [`PanelCatalog`]: Pure panel metadata validation and lookup
//! - [`PanelContentFactory`]: Dioxus render adapter compatibility by panel ID
//! - [`ViewportProvider`]: Pure viewport facts from explicit dimensions
//! - [`PresetStorage`]: Layout preset persistence

mod docks;
mod catalogs;
mod contents;
mod presets;
mod viewports;

pub use docks::*;
pub use catalogs::*;
pub use contents::*;
pub use presets::*;
pub use viewports::*;

