//! Reusable docking zone components and viewport providers.
//!
//! The layout shell renders `Zone`, `ZoneWithContent`, `ZoneContent`,
//! `PanelTabs`, `PanelHeader`, and `SplitHandleComponent`. Applications own
//! the docking tree and pass their concrete `DockingService` and
//! `PanelContentFactory` implementations as component properties.
//!
//! `DockingService` exposes drag initiation and selection via `PanelSelection`;
//! catalog lookup, content rendering, preset storage, and viewport facts are
//! separate traits in [`crate::traits`]. Browser and application services are
//! not provided by this crate.

mod handles;
mod headers;
mod viewports;
mod zones;

pub use handles::*;
pub use headers::*;
pub use viewports::*;
pub use zones::*;

// Re-export key traits and pure facts for convenience
pub use crate::traits::{
    DockingError, DockingService, EmptyPanelFactory, FixedViewportProvider, MemoryPresetStorage,
    NoopPresetStorage, PanelCatalog, PanelCatalogError, PanelCatalogRequest, PanelCatalogResult,
    PanelContentFactory, PanelContentFactoryExt, PanelContentRenderOutcome, PanelInfo, PanelLookup,
    PanelMultiplicity, PanelSelection, PresetInfo, PresetNames, PresetStorage, PresetStorageError,
    PresetStorageExt, StorageStats, StoredPreset, ViewportDimensions, ViewportProvider,
    ViewportProviderExt,
};
