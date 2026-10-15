//! Pure transformation helper functions for UI rendering.
//!
//! Functional core: business logic for transformation display and manipulation
//! without Dioxus or framework dependencies.

use seaglass_types::pipeline::{OutputMode, Transformation};
use std::collections::HashMap;

/// Generate unique key for transformation UI components.
/// Pure function: no I/O, no side effects.
pub fn make_key(node_id: &str, t: &Transformation) -> String {
    format!("{}_{}_{}", node_id, t.type_name, t.index)
}

/// Details extracted from a transformation for rendering
#[derive(Clone, Debug, PartialEq)]
pub struct TransformationDetails {
    pub initial_column: Option<String>,
    pub is_enabled: bool,
    pub type_name: String,
    pub transformation_params: Option<HashMap<String, String>>,
    pub where_clause: Option<String>,
}

/// Extract details from a transformation for rendering
pub fn extract_transformation_details(transformation: &Transformation) -> TransformationDetails {
    TransformationDetails {
        initial_column: Some(transformation.column.clone()),
        is_enabled: transformation.enabled,
        type_name: transformation.type_name.to_string(),
        transformation_params: transformation.params.clone(),
        where_clause: transformation.where_clause.clone(),
    }
}

/// Determine if the transformation type should show column editor
pub fn should_show_column_editor(type_name: &str) -> bool {
    !matches!(
        type_name,
        "Filter"
            | "Sort"
            | "Deduplicate"
            | "ComputedColumn"
            | "ConditionalTransform"
            | "ConditionalCast"
            | "ConditionalNull"
    )
}

/// Get CSS class for validation state
pub fn get_validation_class(has_error: bool) -> &'static str {
    if has_error {
        "form-input-error"
    } else {
        ""
    }
}

/// Get CSS class for output mode
pub fn get_output_mode_class(mode: &str) -> &'static str {
    match mode {
        "replace" => "btn-secondary",
        "new_column" => "btn-primary",
        _ => "btn-secondary",
    }
}

/// Named inputs for output-column mode computation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutputColumnChange<'a> {
    pub current_mode: &'a str,
    pub value: &'a str,
}

/// Compute the `OutputMode` when the output column name changes.
/// Pure function: no I/O, no side effects.
pub fn compute_output_mode_for_column_change(change: OutputColumnChange<'_>) -> OutputMode {
    match change.current_mode {
        "replace" => OutputMode::Replace,
        _ => OutputMode::CustomColumn(change.value.to_string()),
    }
}

/// Named inputs for toggling output mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutputModeToggle<'a> {
    pub current_mode: &'a str,
    pub column_name: &'a str,
    pub current_output_column: &'a str,
}

/// Compute the toggled output mode, new mode string, and output column name.
/// Pure function: no I/O, no side effects.
pub fn compute_toggled_output_mode(toggle: OutputModeToggle<'_>) -> (String, String, OutputMode) {
    let new_mode = if toggle.current_mode == "replace" {
        "new_column"
    } else {
        "replace"
    };

    let new_output_column = if !toggle.current_output_column.is_empty() {
        toggle.current_output_column.to_string()
    } else {
        format!("{}_output", toggle.column_name)
    };

    let output_mode = if new_mode == "new_column" {
        OutputMode::CustomColumn(new_output_column.clone())
    } else {
        OutputMode::Replace
    };

    (new_mode.to_string(), new_output_column, output_mode)
}

/// Functional core: compute updated transformation with new column
pub fn with_updated_column(mut transformation: Transformation, column: String) -> Transformation {
    transformation.column = column;
    transformation
}

/// Compute initial output mode state from a Transformation.
/// Returns (mode_string, output_column_name, column_name).
/// Pure function: extracts display values from OutputMode enum.
pub fn compute_initial_output_state(transformation: &Transformation) -> (String, String, String) {
    let (mode_str, output_column) = match &transformation.output_mode {
        OutputMode::Replace => ("replace".to_string(), String::new()),
        OutputMode::NewColumn => (
            "new_column".to_string(),
            format!("{}_output", transformation.column),
        ),
        OutputMode::CustomColumn(name) => ("new_column".to_string(), name.clone()),
    };
    (mode_str, output_column, transformation.column.clone())
}

/// Direction for reordering a transformation in the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReorderDirection {
    Up,
    Down,
}

/// Named inputs for transformation reordering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReorderRequest {
    pub direction: ReorderDirection,
    pub index: u64,
    pub count: u64,
}

/// Compute the new order after moving a transformation up or down.
/// Returns None if the move is out of bounds.
/// Pure function: no I/O, no side effects.
pub fn compute_reorder(request: ReorderRequest) -> Option<Vec<u64>> {
    match request.direction {
        ReorderDirection::Up => {
            if request.index > 0 && request.index < request.count {
                let mut order: Vec<u64> = (0..request.count).collect();
                let index = usize::try_from(request.index).ok()?;
                let previous = index.saturating_sub(1);
                order.swap(previous, index);
                Some(order)
            } else {
                None
            }
        }
        ReorderDirection::Down => {
            if request.index < request.count.saturating_sub(1) {
                let mut order: Vec<u64> = (0..request.count).collect();
                let index = usize::try_from(request.index).ok()?;
                let next = index.saturating_add(1);
                order.swap(index, next);
                Some(order)
            } else {
                None
            }
        }
    }
}

/// Format transformation example params as a JSON string for display.
///
/// Renders a `HashMap<String, String>` as a compact JSON object.
/// Returns `"{}"` for empty maps, never panics.
pub fn format_example_params(params: &HashMap<String, String>) -> String {
    let ordered: std::collections::BTreeMap<_, _> = params
        .iter()
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    serde_json::to_string(&ordered).unwrap_or_else(|_| "{}".to_string())
}
