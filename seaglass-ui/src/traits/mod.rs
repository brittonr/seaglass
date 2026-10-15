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
//! - [`DockingService`]: Layout management and drag-drop operations
//! - [`PanelCatalog`]: Pure panel metadata validation and lookup
//! - [`PanelContentFactory`]: Dioxus render adapter compatibility by panel ID
//! - [`ViewportProvider`]: Pure viewport facts from explicit dimensions
//! - [`PresetStorage`]: Layout preset persistence

mod docking;
mod panel_catalog;
mod panel_content;
mod preset_storage;
mod viewport;

pub use docking::*;
pub use panel_catalog::*;
pub use panel_content::*;
pub use preset_storage::*;
pub use viewport::*;

/// Compatibility alias for the Dioxus signal-backed viewport adapter.
///
/// New code should import [`crate::layout::SignalViewportProvider`]. This alias keeps
/// older `crate::traits` imports compiling while the implementation remains layout-owned.
#[deprecated(
    since = "0.1.0",
    note = "use seaglass_ui::layout::SignalViewportProvider; traits only own portable viewport facts"
)]
pub use crate::layout::SignalViewportProvider;

/// Compatibility re-export for legacy helper imports from `seaglass_ui::traits`.
///
/// New code should import [`crate::layout::get_legacy_viewport_dimensions`] only when
/// preserving the old trait-helper fallback behavior is required. Browser reads stay
/// in the layout shell adapter.
#[deprecated(
    since = "0.1.0",
    note = "use seaglass_ui::layout viewport helpers; traits only own portable viewport facts"
)]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::renamed_imports,
        reason = "the public compatibility alias preserves the original function item and legacy traits path"
    )
)]
pub use crate::layout::get_legacy_viewport_dimensions as get_viewport_dimensions;

/// Compatibility re-export for the browser viewport provider.
///
/// New code should import [`crate::layout::WebViewportProvider`]. This keeps the old
/// `seaglass_ui::traits::WebViewportProvider` path available on WASM without browser
/// reads living in the pure trait module.
#[cfg(target_arch = "wasm32")]
#[deprecated(
    since = "0.1.0",
    note = "use seaglass_ui::layout::WebViewportProvider; traits only own portable viewport facts"
)]
pub use crate::layout::WebViewportProvider;
