//! Type definitions for SQL autocomplete component
//!
//! Component-specific types that depend on Dioxus. Pure types live in seaglass-sql.

use dioxus::prelude::*;

/// Props for the SQL autocomplete component.
#[derive(Props, Clone, PartialEq)]
pub struct PropsModel {
    pub value: String,
    pub on_change: EventHandler<String>,
    pub available_columns: Vec<String>,
    pub placeholder: String,
    pub is_disabled: bool,
    pub class: String,
}
