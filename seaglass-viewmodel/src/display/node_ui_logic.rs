//! Pure business logic for node UI components.
//!
//! Functional core: testable logic extracted from node UI components.
//! Tiger Style: Keep UI logic separate from rendering.

use seaglass_kernel::pipeline::InputSource;
use seaglass_types::pipeline::NodeExecutionState;

/// Button display state for a node
#[derive(Debug, Clone, PartialEq)]
pub struct NodeButtonState {
    /// Text to display on the button
    pub text: &'static str,
    /// Whether the button is disabled
    pub disabled: bool,
    /// CSS class for the button
    pub css_class: &'static str,
    /// Whether to show the button at all
    pub visible: bool,
}

impl Default for NodeButtonState {
    fn default() -> Self {
        Self {
            text: "Process Data",
            disabled: false,
            css_class: "btn btn-primary btn-sm",
            visible: true,
        }
    }
}

/// Inputs used to determine node button display state.
pub struct NodeButtonStateInput<'a> {
    pub execution_state: &'a NodeExecutionState,
    pub has_transformations: bool,
    pub has_enabled_transformations: bool,
    pub has_input: bool,
    pub is_dirty: bool,
}

/// Determine the button state based on node execution state and configuration.
///
/// This pure function extracts the UI logic from the NodeComp component
/// to make it testable without Dioxus dependencies.
pub fn determine_button_state(input: NodeButtonStateInput<'_>) -> NodeButtonState {
    match (
        input.execution_state,
        input.has_transformations,
        input.has_enabled_transformations,
        input.has_input,
    ) {
        // Running state
        (NodeExecutionState::Running, _, _, _) => NodeButtonState {
            text: "Processing...",
            disabled: true,
            css_class: "btn-apply running",
            visible: true,
        },
        // Error state
        (NodeExecutionState::Error(_), _, _, _) => NodeButtonState {
            text: "Retry Processing",
            disabled: false,
            css_class: "btn-apply error",
            visible: true,
        },
        // Completed but dirty (transformations changed)
        (NodeExecutionState::Completed, _, _, _) if input.is_dirty => NodeButtonState {
            text: "Update Results",
            disabled: false,
            css_class: "btn-apply update",
            visible: true,
        },
        // Completed and clean
        (NodeExecutionState::Completed, _, _, _) => NodeButtonState {
            text: "Processed \u{2713}",
            disabled: false,
            css_class: "btn btn-success btn-sm",
            visible: true,
        },
        // Cached
        (NodeExecutionState::Cached, _, _, _) => NodeButtonState {
            text: "Using Cache",
            disabled: false,
            css_class: "btn btn-secondary btn-sm",
            visible: true,
        },
        // Ready to process: has input and enabled transformations
        (_, _, true, true) => NodeButtonState {
            text: "Process Data",
            disabled: false,
            css_class: "btn btn-primary btn-sm",
            visible: true,
        },
        // No valid state to show button
        _ => NodeButtonState {
            text: "",
            disabled: true,
            css_class: "btn btn-secondary btn-sm disabled",
            visible: false,
        },
    }
}

/// Format a node name, providing a default if empty.
pub fn format_node_name(name: &str, node_index: u64) -> String {
    if name.is_empty() {
        format!("Node {}", node_index.saturating_add(1))
    } else {
        name.to_string()
    }
}

/// Determine if a node is selected based on its ID and the selected ID.
pub fn is_node_selected(node_id: Option<&String>, selected_id: Option<&String>) -> bool {
    match (node_id, selected_id) {
        (Some(nid), Some(sid)) => nid == sid,
        _ => false,
    }
}

/// Source that supplied column facts for available-column selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnFactSource {
    Input,
    Output,
    Original,
}

/// Error returned when available-column facts are malformed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AvailableColumnFactsError {
    EmptyColumnName { source: ColumnFactSource },
}

/// Narrow facts used to compute available columns from multiple sources.
pub struct AvailableColumnFacts<'a> {
    pub input_columns: Option<&'a [String]>,
    pub output_columns: Option<&'a [String]>,
    pub original_columns: &'a [String],
    pub file_loaded: bool,
}

/// Compute available columns from table facts (input > output > original).
///
/// This compatibility helper returns an empty documented state when facts are invalid.
pub fn compute_available_columns(input: AvailableColumnFacts<'_>) -> Vec<String> {
    match compute_available_columns_checked(input) {
        Ok(columns) => columns,
        Err(_) => Vec::new(),
    }
}

/// Compute available columns from table facts and report malformed facts explicitly.
pub fn compute_available_columns_checked(
    input: AvailableColumnFacts<'_>,
) -> Result<Vec<String>, AvailableColumnFactsError> {
    if let Some(columns) = first_usable_column_facts(input.input_columns, ColumnFactSource::Input)?
    {
        return Ok(columns);
    }

    if let Some(columns) =
        first_usable_column_facts(input.output_columns, ColumnFactSource::Output)?
    {
        return Ok(columns);
    }

    if input.file_loaded {
        validate_column_names(input.original_columns, ColumnFactSource::Original)?;
        return Ok(input.original_columns.to_vec());
    }

    Ok(Vec::new())
}

fn first_usable_column_facts(
    columns: Option<&[String]>,
    source: ColumnFactSource,
) -> Result<Option<Vec<String>>, AvailableColumnFactsError> {
    let Some(columns) = columns else {
        return Ok(None);
    };

    validate_column_names(columns, source)?;
    if columns.is_empty() {
        return Ok(None);
    }

    Ok(Some(columns.to_vec()))
}

fn validate_column_names(
    columns: &[String],
    source: ColumnFactSource,
) -> Result<(), AvailableColumnFactsError> {
    if columns.iter().any(String::is_empty) {
        return Err(AvailableColumnFactsError::EmptyColumnName { source });
    }

    Ok(())
}

/// Get a human-readable display name for an InputSource.
/// Pure function: no I/O.
pub fn input_source_display_name(source: &InputSource) -> &'static str {
    match source {
        InputSource::File => "File",
        InputSource::Original => "Original",
        InputSource::Node(_) => "Node Output",
        InputSource::NodeUnmatched(_) => "Node Unmatched",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INPUT_COLUMN: &str = "input_col";
    const OUTPUT_COLUMN: &str = "output_col";
    const ORIGINAL_COLUMN: &str = "original_col";
    const PROCESS_DATA_TEXT: &str = "Process Data";
    const PROCESSING_TEXT: &str = "Processing...";
    const RETRY_TEXT: &str = "Retry Processing";
    const READY_CLASS: &str = "btn btn-primary btn-sm";
    const DISABLED_CLASS: &str = "btn btn-secondary btn-sm disabled";
    const RUNNING_CLASS: &str = "btn-apply running";
    const ERROR_CLASS: &str = "btn-apply error";
    const EXECUTION_ERROR: &str = "boom";

    fn column_names(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_string()).collect()
    }

    fn button_state_input(
        execution_state: &NodeExecutionState,
        has_enabled_transformations: bool,
        has_input: bool,
        is_dirty: bool,
    ) -> NodeButtonStateInput<'_> {
        NodeButtonStateInput {
            execution_state,
            has_transformations: has_enabled_transformations,
            has_enabled_transformations,
            has_input,
            is_dirty,
        }
    }

    #[test]
    fn determine_button_state_enables_ready_node() {
        let execution_state = NodeExecutionState::Idle;

        let state = determine_button_state(button_state_input(&execution_state, true, true, false));

        assert_eq!(state.text, PROCESS_DATA_TEXT);
        assert!(!state.disabled);
        assert!(state.visible);
        assert_eq!(state.css_class, READY_CLASS);
    }

    #[test]
    fn determine_button_state_disables_running_node() {
        let execution_state = NodeExecutionState::Running;

        let state = determine_button_state(button_state_input(&execution_state, true, true, false));

        assert_eq!(state.text, PROCESSING_TEXT);
        assert!(state.disabled);
        assert!(state.visible);
        assert_eq!(state.css_class, RUNNING_CLASS);
    }

    #[test]
    fn determine_button_state_allows_error_retry() {
        let execution_state = NodeExecutionState::Error(EXECUTION_ERROR.to_string());

        let state = determine_button_state(button_state_input(&execution_state, true, true, false));

        assert_eq!(state.text, RETRY_TEXT);
        assert!(!state.disabled);
        assert!(state.visible);
        assert_eq!(state.css_class, ERROR_CLASS);
    }

    #[test]
    fn determine_button_state_hides_missing_input() {
        let execution_state = NodeExecutionState::Idle;

        let state =
            determine_button_state(button_state_input(&execution_state, true, false, false));

        assert!(state.text.is_empty());
        assert!(state.disabled);
        assert!(!state.visible);
        assert_eq!(state.css_class, DISABLED_CLASS);
    }

    #[test]
    fn compute_available_columns_prefers_input_facts() {
        let input_columns = column_names(&[INPUT_COLUMN]);
        let output_columns = column_names(&[OUTPUT_COLUMN]);
        let original_columns = column_names(&[ORIGINAL_COLUMN]);

        let columns = compute_available_columns(AvailableColumnFacts {
            input_columns: Some(input_columns.as_slice()),
            output_columns: Some(output_columns.as_slice()),
            original_columns: original_columns.as_slice(),
            file_loaded: true,
        });

        assert_eq!(columns, vec![INPUT_COLUMN.to_string()]);
    }

    #[test]
    fn compute_available_columns_falls_back_to_output_facts() {
        let input_columns = Vec::new();
        let output_columns = column_names(&[OUTPUT_COLUMN]);
        let original_columns = column_names(&[ORIGINAL_COLUMN]);

        let columns = compute_available_columns(AvailableColumnFacts {
            input_columns: Some(input_columns.as_slice()),
            output_columns: Some(output_columns.as_slice()),
            original_columns: original_columns.as_slice(),
            file_loaded: true,
        });

        assert_eq!(columns, vec![OUTPUT_COLUMN.to_string()]);
    }

    #[test]
    fn compute_available_columns_returns_original_facts_when_file_loaded() {
        let original_columns = column_names(&[ORIGINAL_COLUMN]);

        let columns = compute_available_columns(AvailableColumnFacts {
            input_columns: None,
            output_columns: None,
            original_columns: original_columns.as_slice(),
            file_loaded: true,
        });

        assert_eq!(columns, vec![ORIGINAL_COLUMN.to_string()]);
    }

    #[test]
    fn compute_available_columns_returns_empty_without_loaded_file_or_sources() {
        let original_columns = Vec::new();

        let columns = compute_available_columns(AvailableColumnFacts {
            input_columns: None,
            output_columns: None,
            original_columns: original_columns.as_slice(),
            file_loaded: false,
        });

        assert!(columns.is_empty());
    }

    #[test]
    fn compute_available_columns_checked_rejects_empty_output_column_name() {
        let output_columns = column_names(&[""]);
        let original_columns = column_names(&[ORIGINAL_COLUMN]);

        let result = compute_available_columns_checked(AvailableColumnFacts {
            input_columns: None,
            output_columns: Some(output_columns.as_slice()),
            original_columns: original_columns.as_slice(),
            file_loaded: true,
        });

        assert!(matches!(
            result,
            Err(AvailableColumnFactsError::EmptyColumnName {
                source: ColumnFactSource::Output
            })
        ));
    }

    #[test]
    fn compute_available_columns_hides_invalid_facts_as_empty_state() {
        let output_columns = column_names(&[""]);
        let original_columns = column_names(&[ORIGINAL_COLUMN]);

        let columns = compute_available_columns(AvailableColumnFacts {
            input_columns: None,
            output_columns: Some(output_columns.as_slice()),
            original_columns: original_columns.as_slice(),
            file_loaded: true,
        });

        assert!(columns.is_empty());
    }
}
