//! Pure UI components for Seaglass
//!
//! This module contains reusable UI components that are not tied to
//! any application-specific state management.

pub mod alerts;
pub mod badges;
pub mod buttons;
pub mod cards;
pub mod charts;
pub mod dividers;
pub mod fields;
pub mod forms;
pub mod grids;
pub mod hotkeys;
pub mod icons;
pub mod indicators;
pub mod inputs;
pub mod loaders;
pub mod menus;
pub mod panel;
pub mod parameters;
pub mod popovers;
pub mod search;
pub mod selects;
pub mod spinners;
pub mod stacks;
pub mod studio;
pub mod tables;
pub mod themes;
pub mod toasts;
pub mod tooltips;

// Re-exports for convenience
pub use alerts::*;
pub use badges::*;
pub use buttons::*;
pub use cards::*;
pub use hotkeys::{
    default_shortcuts, Shortcut, ShortcutSection, ShortcutsOverlay, ShortcutsOverlayProps,
};
pub use icons::*;
pub use menus::{ContextMenu, ContextMenuItem, ContextMenuProps};
pub use search::*;
pub use spinners::{LoadingOverlay, Spinner, SpinnerSize, SpinnerVariant};
pub use stacks::*;
pub use studio::{
    StudioAttestationSummaryDto, StudioAutocompleteEntry, StudioCellDiagnosticDto,
    StudioCellPinDto, StudioLivePreviewDto, StudioPreviewColumnDto, StudioPreviewRowDto,
    StudioProcessPortsPanel, StudioProcessPortsPanelProps, StudioProvenanceEdgeDto,
    StudioProviderColumnDto, StudioProviderEndpointDto, StudioProviderEntryDto,
    StudioStreamingTelemetryDto, StudioWorkbenchState,
};
pub use themes::{
    Theme, ThemeSwitcher, ThemeSwitcherPrimitive, ThemeSwitcherPrimitiveProps, THEME_SWITCHER_CSS,
};
pub use toasts::{ToastContainer, ToastNotification};
pub use tooltips::*;
