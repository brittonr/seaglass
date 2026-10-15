//! Flexible Docking Layout System
//!
//! A trait-based, decoupled docking layout system for building complex
//! panel-based UIs. The layout system uses trait abstractions to remain
//! independent of specific application services.
//!
//! ## Architecture
//!
//! The layout system consists of several layers:
//!
//! 1. **Traits** (`crate::traits`): Service abstractions and pure facts
//!    - `DockingService`: Layout management and drag-drop
//!    - `PanelCatalog`: Pure panel metadata validation and lookup
//!    - `PanelContentFactory`: Dioxus render adapter compatibility
//!    - `ViewportProvider`: Platform-specific viewport handling
//!    - `PresetStorage`: Layout preset persistence
//!
//! 2. **Components** (this module): Reusable layout components
//!    - `FlexibleDockingLayout`: Main orchestrator
//!    - `FlexibleZone`: Zone container
//!    - `SplitHandle`: Resize handles
//!    - `MenuDropdownOverlay`: Menu system
//!
//! 3. **Types**: Shared type definitions
//!
//! ## Usage
//!
//! To use the layout system, your application must:
//!
//! 1. Implement the required traits (or use provided implementations)
//! 2. Provide implementations via Dioxus context
//! 3. Use the `FlexibleDockingLayout` component
//!
//! ```ignore
//! // 1. Implement traits
//! impl DockingService for MyDockingService { ... }
//! impl PanelContentFactory for MyPanelFactory { ... }
//!
//! // 2. Provide via context
//! fn App() -> Element {
//!     use_context_provider(|| MyDockingService::new());
//!     use_context_provider(|| MyPanelFactory::new());
//!
//!     rsx! {
//!         FlexibleDockingLayout {
//!             class: "my-layout",
//!         }
//!     }
//! }
//! ```

mod panel_header;
mod split_handle;
mod types;
mod viewport;
mod zone;

pub use panel_header::*;
pub use split_handle::*;
pub use types::*;
pub use viewport::*;
pub use zone::*;

// Re-export key traits and pure facts for convenience
pub use crate::traits::{
    DockingError, DockingService, DockingServiceHandle, EmptyPanelFactory, FixedViewportProvider,
    MemoryPresetStorage, NoopPresetStorage, PanelCatalog, PanelCatalogError, PanelCatalogRequest,
    PanelCatalogResult, PanelContentFactory, PanelContentRenderOutcome, PanelInfo, PanelLookup,
    PanelMultiplicity, PresetInfo, PresetStorage, PresetStorageError, SidebarSide, StorageStats,
    StoredPreset, ViewportProvider,
};
