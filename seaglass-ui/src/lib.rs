#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle),
    register_tool(octet)
)]
#![allow(clippy::module_name_repetitions)]
//! Seaglass UI Component Library
//!
//! Terminal-themed, accessible UI components for Dioxus applications.
//!
//! # FCIS Architecture
//!
//! - **Functional core**: `theme` (constants, CSS utilities), `traits` (service abstractions),
//!   pure data types and enums within components
//! - **Imperative shell**: `components` and `primitives` (Dioxus rendering, event handling,
//!   DOM manipulation), `layout` (viewport state management)
//!
//! ## Modules
//!
//! - **components**: UI components (Button, Card, Alert, etc.) — imperative shell (rendering)
//! - **primitives**: Terminal-themed wrappers around dioxus-primitives — imperative shell
//! - **layout**: Flexible docking layout system — imperative shell
//! - **traits**: Service abstractions for decoupled components — functional core
//! - **theme**: Terminal theme constants and CSS utilities — functional core

pub mod components;
pub mod layout;
pub mod primitives;
pub mod theme;
pub mod traits;

/// Reusable component family owner module.
pub mod component_owner {
    pub use met_widgets::searchable_select_core::{
        filter_options, preferred_enter_selection, should_show_dropdown,
    };
    pub use crate::components::*;
}

/// Terminal primitive owner module.
pub mod primitive_owner {
    pub use crate::primitives::*;
}

/// Docking/layout component owner module.
pub mod layout_owner {
    pub use crate::layout::*;
}

/// Service trait owner module.
pub mod trait_owner {
    pub use crate::traits::*;
}

/// Theme fact owner module.
pub mod theme_owner {
    pub use crate::theme::*;
}

/// Re-export commonly used components
///
/// Note: For components with name collisions (tooltip, button),
/// import from the specific module (components:: or primitives::)
pub mod prelude {
    // Components - basic UI elements
    pub use crate::components::{
        Alert, AlertProps, AlertVariant, Badge, BadgeProps, BadgeSize, BadgeVariant, Button,
        ButtonGroup, ButtonProps, Card, CardBody, CardFooter, CardHeader, CardProps, Icon,
        IconProps, LoadingOverlay, SearchableSelect, SearchableSelectProps, Spinner, SpinnerSize,
        SpinnerVariant, Stack, StackDirection, StackSpacing,
    };

    // Primitives - terminal-themed accessible components
    pub use crate::primitives::{
        ButtonSize, ButtonVariant, InputSize, TabItem, TerminalAccordion, TerminalButton,
        TerminalCheckbox, TerminalDialog, TerminalInput, TerminalRadioGroup, TerminalSelect,
        TerminalSwitch, TerminalTabs, TerminalTextarea,
    };
}

