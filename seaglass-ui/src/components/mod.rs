//! Pure UI components for Seaglass
//!
//! This module contains reusable UI components that are not tied to
//! any application-specific state management.

pub mod alert;
pub mod badge;
pub mod button;
pub mod card;
pub mod context_menu;
pub mod data_table;
pub mod divider;
pub mod form;
pub mod form_field;
pub mod grid;
pub mod icon;
pub mod input;
pub mod loader;
pub mod panel;
pub mod parameter_input;
pub mod popover;
pub mod searchable_select;
pub mod searchable_select_core;
pub mod select;
pub mod shortcuts_overlay;
pub mod spinner;
pub mod stack;
pub mod status_badge;
pub mod theme_switcher;
pub mod toast;
pub mod tooltip;

// Re-exports for convenience
pub use alert::*;
pub use badge::*;
pub use button::*;
pub use card::*;
pub use context_menu::{ContextMenu, ContextMenuItem, ContextMenuProps};
pub use icon::*;
pub use searchable_select::*;
pub use shortcuts_overlay::{
    default_shortcuts, Shortcut, ShortcutSection, ShortcutsOverlay, ShortcutsOverlayProps,
};
pub use spinner::{LoadingOverlay, Spinner, SpinnerSize, SpinnerVariant};
pub use stack::*;
pub use theme_switcher::{
    Theme, ThemeSwitcher, ThemeSwitcherPrimitive, ThemeSwitcherPrimitiveProps, THEME_SWITCHER_CSS,
};
pub use toast::{ToastContainer, ToastNotification};
pub use tooltip::*;
