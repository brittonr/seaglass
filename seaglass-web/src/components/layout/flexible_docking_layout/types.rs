//! Shared types for the flexible docking layout system

use dioxus::prelude::*;

/// State for menu dropdowns - tracks which menu is open and its position
#[derive(Clone, Debug)]
pub struct MenuDropdownState {
    pub menu: String,
    pub x: i32,
    pub y: i32,
}

/// Props for the main FlexibleDockingLayout component
#[derive(Props, Clone, PartialEq)]
pub struct FlexibleDockingLayoutProps {
    /// Additional CSS classes to apply to the root container
    #[props(default = String::new())]
    pub class: String,

    /// Additional inline styles to apply to the root container
    #[props(default = String::new())]
    pub style: String,

    /// Additional CSS classes for zone containers
    #[props(default = String::new())]
    pub zone_class: String,

    /// Additional CSS classes for the content area
    #[props(default = String::new())]
    pub content_class: String,
}
