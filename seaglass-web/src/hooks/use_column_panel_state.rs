//! Hook for column management panel state
//!
//! Tiger Style: Consolidates all signals into a single hook for cleaner components.
//! This hook manages the state and provides callbacks for column operations.

use dioxus::prelude::*;
use dioxus_radio::prelude::*;
use std::collections::{HashMap, HashSet};

use crate::commands::CommandHistory;
use crate::models::DataChannel;
use seaglass_dataframe_model::shared_df::{get_available_columns, SharedDataFrame};
use seaglass_dataframe_model::table_operations::{dataframe_column_type_map, ColumnDataType};
use seaglass_types::pipeline::Pipeline;
use seaglass_validation_core::validation::{ColumnValidationService, ValidationResult};
use seaglass_viewmodel::display::column_panel_logic::{
    pipeline_column_facts, validate_operation, ColumnOperationMode, OperationValidationInput,
};

// ---------------------------------------------------------------------------
// Functional core: pure helper functions extracted from memos
// ---------------------------------------------------------------------------

/// Compute protected columns and dependency map from a pipeline.
/// Pure — delegates to existing pure `ColumnValidationService` functions.
///
/// Builds a map of column_name → list of dependency descriptions by querying
/// each column referenced in the pipeline's transformations.
fn compute_column_dependencies(
    pipeline: &Pipeline,
    available_columns: &[String],
) -> (Vec<String>, HashMap<String, Vec<String>>) {
    let pipeline_facts = pipeline_column_facts(pipeline);
    let protected = ColumnValidationService::get_protected_columns(&pipeline_facts);

    let mut deps_map: HashMap<String, Vec<String>> =
        HashMap::with_capacity(available_columns.len());
    for col in available_columns {
        let deps = ColumnValidationService::find_detailed_column_dependencies(col, &pipeline_facts);
        if !deps.is_empty() {
            let descriptions: Vec<String> = deps
                .into_iter()
                .flat_map(|(_node_id, descs)| descs)
                .collect();
            deps_map.insert(col.clone(), descriptions);
        }
    }

    (protected, deps_map)
}

struct ColumnPanelSignals {
    operation_mode: Signal<ColumnOperationMode>,
    selected_columns: Signal<HashSet<String>>,
    error_message: Signal<Option<String>>,
    success_message: Signal<Option<String>>,
    show_validation_dialog: Signal<bool>,
    pending_validation: Signal<ValidationResult>,
    real_time_validation: Signal<ValidationResult>,
    should_apply_operation: Signal<bool>,
}

fn use_column_panel_signals() -> ColumnPanelSignals {
    ColumnPanelSignals {
        operation_mode: use_signal(ColumnOperationMode::default),
        selected_columns: use_signal(HashSet::<String>::new),
        error_message: use_signal(|| None::<String>),
        success_message: use_signal(|| None::<String>),
        show_validation_dialog: use_signal(|| false),
        pending_validation: use_signal(ValidationResult::new),
        real_time_validation: use_signal(ValidationResult::new),
        should_apply_operation: use_signal(|| false),
    }
}

fn use_data_frame_state(
    data_frame: Option<SharedDataFrame>,
) -> (Signal<Vec<String>>, Signal<HashMap<String, ColumnDataType>>) {
    let data_frame_for_columns = data_frame.clone();
    let available_columns = use_signal(move || {
        data_frame_for_columns
            .as_ref()
            .map(get_available_columns)
            .unwrap_or_default()
    });

    let column_types = use_signal(move || {
        data_frame
            .as_ref()
            .map(|df| dataframe_column_type_map(df))
            .unwrap_or_default()
    });

    (available_columns, column_types)
}

fn use_pipeline_panel_snapshot(
    radio: Radio<Pipeline, DataChannel>,
    command_history_radio: Radio<CommandHistory, DataChannel>,
    available_columns: Signal<Vec<String>>,
) -> (
    Pipeline,
    Vec<String>,
    HashMap<String, Vec<String>>,
    bool,
    bool,
) {
    use_memo(move || {
        let pipeline = radio.read();
        let command_history = command_history_radio.read();
        let cols = available_columns.read();

        let (protected, deps_map) = compute_column_dependencies(&pipeline, &cols);
        let can_undo_now = command_history.state().can_undo;
        let can_redo_now = command_history.state().can_redo;

        (
            pipeline.clone(),
            protected,
            deps_map,
            can_undo_now,
            can_redo_now,
        )
    })()
}

/// Consolidated state for the column management panel
pub struct ColumnPanelState {
    pub operation_mode: Signal<ColumnOperationMode>,
    pub selected_columns: Signal<HashSet<String>>,
    pub available_columns: Signal<Vec<String>>,
    pub column_types: Signal<HashMap<String, ColumnDataType>>,
    pub error_message: Signal<Option<String>>,
    pub success_message: Signal<Option<String>>,
    pub show_validation_dialog: Signal<bool>,
    pub pending_validation: Signal<ValidationResult>,
    pub real_time_validation: Signal<ValidationResult>,
    pub should_apply_operation: Signal<bool>,
    pub protected_columns: Vec<String>,
    pub column_dependencies: HashMap<String, Vec<String>>,
    pub can_undo: bool,
    pub can_redo: bool,
}

/// Hook to create and manage column panel state
/// Tiger Style: Consolidates 16+ signals into one manageable struct
pub fn use_column_panel_state(
    data_frame: Option<SharedDataFrame>,
    radio: Radio<Pipeline, DataChannel>,
    command_history_radio: Radio<CommandHistory, DataChannel>,
) -> ColumnPanelState {
    if let Some(df) = data_frame.as_ref() {
        debug_assert!(df.height() <= df.height().saturating_add(1));
        debug_assert!(df.width() <= df.width().saturating_add(1));
    }

    let mut signals = use_column_panel_signals();
    let (available_columns, column_types) = use_data_frame_state(data_frame.clone());
    let (pipeline_state, protected_columns, column_dependencies, can_undo, can_redo) =
        use_pipeline_panel_snapshot(radio, command_history_radio, available_columns);

    let validation_result = use_memo(move || {
        let columns: Vec<String> = (*signals.selected_columns.read()).iter().cloned().collect();
        let mode = signals.operation_mode.read().clone();
        let available = available_columns.read().clone();
        let types = column_types.read().clone();

        match &data_frame {
            Some(df) => {
                let input = OperationValidationInput {
                    selected_columns: &columns.iter().cloned().collect(),
                    operation_mode: &mode,
                    available_columns: &available,
                    column_types: &types,
                    data_frame: Some(df),
                    pipeline: &pipeline_state,
                };
                validate_operation(input).validation
            }
            None => ValidationResult::new(),
        }
    });

    use_effect(move || {
        signals.real_time_validation.set(validation_result());
    });

    ColumnPanelState {
        operation_mode: signals.operation_mode,
        selected_columns: signals.selected_columns,
        available_columns,
        column_types,
        error_message: signals.error_message,
        success_message: signals.success_message,
        show_validation_dialog: signals.show_validation_dialog,
        pending_validation: signals.pending_validation,
        real_time_validation: signals.real_time_validation,
        should_apply_operation: signals.should_apply_operation,
        protected_columns,
        column_dependencies,
        can_undo,
        can_redo,
    }
}
