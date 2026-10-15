#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambiguous_params,
        tigerstyle::assertion_density,
        reason = "display helpers preserve existing public frontend API during split; targeted cleanup follows separately"
    )
)]

//! Pure display model helpers for Seaglass frontends.
//!
//! This crate owns table, flow, status, style, menu, formatting, and related
//! display helpers that do not execute pipelines or persist documents.

pub mod column_management_core;
pub mod column_management_logic;
pub mod column_profile_logic;
pub mod column_type_logic;
pub mod dataframe_format;
pub mod empty_state_logic;
pub mod export_config_editor_model;
pub mod flow_logic;
pub mod format_helpers;
pub mod history_display;
pub mod input_validators;
pub mod menu_logic;
pub mod node_templates;
pub mod status_bar_logic;
pub mod style_builders;
pub mod table_logic;
pub mod table_ops;
pub mod table_sort_logic;
#[path = "tag/color/logic.rs"]
pub mod tag_color_logic;
pub mod transformation_ui_model;
pub mod validation_editor_models;
pub mod validation_summary;

mod numeric_casts;
