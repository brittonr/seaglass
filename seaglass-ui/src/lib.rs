#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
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
    pub use crate::components::searchable_select_core::{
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
    /// Compatibility name for the component button variant.
    pub type UiButtonVariant = crate::components::ButtonVariant;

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

#[cfg(test)]
mod compatibility_tests {
    const MATCHING_QUERY: &str = "trim";
    const MISSING_QUERY: &str = "missing";
    const EXACT_OPTION: &str = "Trim";

    fn options() -> Vec<String> {
        vec!["Trim".to_string(), "UpperCase".to_string()]
    }

    #[test]
    fn searchable_select_owner_filters_matching_options() {
        let result = crate::component_owner::filter_options(&options(), MATCHING_QUERY);

        assert_eq!(result, vec![EXACT_OPTION.to_string()]);
    }

    #[test]
    fn searchable_select_owner_rejects_missing_options_with_empty_result() {
        let result = crate::component_owner::filter_options(&options(), MISSING_QUERY);

        assert!(result.is_empty());
    }

    #[test]
    fn searchable_select_owner_exposes_dropdown_visibility_decision() {
        assert!(crate::component_owner::should_show_dropdown(true, false));
        assert!(!crate::component_owner::should_show_dropdown(true, true));
    }

    #[test]
    fn searchable_select_prelude_exports_remain_available() {
        assert_component_signature(crate::prelude::SearchableSelect);
        assert_props_type::<crate::prelude::SearchableSelectProps>();
    }

    #[test]
    fn searchable_select_component_exports_remain_available() {
        assert_component_signature(crate::components::SearchableSelect);
        assert_props_type::<crate::components::SearchableSelectProps>();
    }

    #[test]
    fn terminal_dialog_prelude_export_remains_available() {
        assert_dialog_component_signature(crate::prelude::TerminalDialog);
        assert_props_type::<crate::primitives::dialog::TerminalDialogProps>();
    }

    #[test]
    fn terminal_tabs_prelude_export_remains_available() {
        assert_tabs_component_signature(crate::prelude::TerminalTabs);
        assert_props_type::<crate::prelude::TabItem>();
        assert_props_type::<crate::primitive_owner::TabItem>();
    }

    fn assert_component_signature(
        _component: fn(crate::components::SearchableSelectProps) -> dioxus::prelude::Element,
    ) {
    }

    fn assert_dialog_component_signature(
        _component: fn(crate::primitives::dialog::TerminalDialogProps) -> dioxus::prelude::Element,
    ) {
    }

    fn assert_tabs_component_signature(
        _component: fn(crate::primitives::tabs::TerminalTabsProps) -> dioxus::prelude::Element,
    ) {
    }

    fn assert_props_type<T>() {
        assert!(std::mem::size_of::<T>() > 0);
    }
}
