//! Custom hooks for Dioxus components
//!
//! Imperative shell: hooks manage state and side effects via Dioxus signals and radio.
//!
//! This module provides reusable hooks that consolidate common patterns
//! and reduce boilerplate across the application.

mod use_column_panel_state;
mod use_pipeline_radios;

pub use use_column_panel_state::use_column_panel_state;
// ColumnPanelState struct is returned by use_column_panel_state() but type inference
// makes the explicit re-export unnecessary for callers
pub use use_pipeline_radios::{
    use_node_data_radios, use_pipeline_radios, use_pipeline_radios_mut,
    use_pipeline_radios_with_channel,
};
