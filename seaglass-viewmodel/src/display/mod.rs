//! Pure display logic for UI components.
//!
//! Functional core: testable business logic extracted from UI rendering.
//! No framework dependencies — consumed by any frontend.

// Type re-export modules — components import domain types from here
pub mod demo_mode_logic;
pub mod domain_types;
pub mod pipeline_config_types;
pub mod transformation_registry_types;
pub mod validation_service_types;

pub mod agent_panel_logic;
pub mod aggregation_logic;
pub mod column_panel_logic;
pub mod column_profile_logic;
pub mod column_type_logic;
pub mod docking_display;
pub mod empty_state_logic;
pub mod error_panel_logic;
pub mod execution_decision_display;
pub mod export_logic;
pub mod file_picker_logic;
pub mod flow_logic;
pub mod format_helpers;
pub mod history_display;
pub mod import_export_types;
pub mod input_validators;
pub mod mapping_display;
pub mod menu_logic;
pub mod nickel_highlight;
pub mod node_identity_logic;
pub mod node_ui_logic;
pub mod parameter_validation;
pub mod pipeline_queries;
pub mod pipeline_run_logic;
pub mod rule_builder_state;
pub mod sql_query_editor_logic;
pub mod state_construction;
pub mod status_bar_logic;
pub mod style_builders;
pub mod table_keys;
pub mod table_logic;
pub mod table_ops;
pub mod table_sort_logic;
pub mod tag_color_logic;
pub mod transformation_helpers;
pub mod transformation_params_logic;
pub mod transformation_validation;
pub mod ui_display_helpers;
pub mod validation_display;
pub mod validation_editor_logic;
pub mod validation_editor_models;
pub mod validation_export_logic;
pub mod validation_form_logic;
pub mod validation_results_logic;
pub mod validation_summary;
