//! SQL service facade — components call these instead of seaglass_sql directly.
//!
//! Imperative shell: wraps SQL autocomplete and template functions.

// Re-export autocomplete compatibility types and functions.
pub use seaglass_sql::autocomplete::{
    apply_suggestion_to_input, generate_suggestions_for_request, parse_sql_context,
    AutocompleteRequest, Suggestion, SuggestionApplication, SuggestionType,
};

// Re-export SQL template functions.
pub use seaglass_sql::{insert_else_clause, insert_when_clause};

// Re-export where_templates module.
pub use seaglass_sql::where_templates;

/// Compatibility wrapper for callers that still pass engine context directly.
#[cfg(test)]
pub fn generate_suggestions(
    context: &seaglass_sql::autocomplete::SqlContext,
    columns: &[String],
    input: &str,
    cursor_pos: u32,
) -> Vec<Suggestion> {
    seaglass_sql::autocomplete::generate_suggestions(context, columns, input, cursor_pos)
}

/// UI/editor facts required to ask the pure SQL autocomplete engine for suggestions.
#[derive(Debug, Clone, Copy)]
pub struct SqlAutocompleteEditorFacts<'a> {
    pub value: &'a str,
    pub cursor_position: usize,
    pub available_columns: &'a [String],
}

/// UI/editor facts required to apply a selected suggestion to the current editor value.
#[derive(Debug, Clone, Copy)]
pub struct SqlAutocompleteSelectionFacts<'a> {
    pub value: &'a str,
    pub cursor_position: usize,
    pub suggestion_text: &'a str,
}

/// Adapter-owned failures while converting web/editor state to engine facts.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SqlAutocompleteAdapterError {
    #[error(
        "SQL autocomplete cursor position {cursor_position} exceeds supported u32 cursor range"
    )]
    CursorPositionTooLarge { cursor_position: usize },
}

/// Generate suggestions for the web editor by translating editor state into pure engine facts.
pub fn generate_editor_suggestions(
    facts: SqlAutocompleteEditorFacts<'_>,
) -> Result<Vec<Suggestion>, SqlAutocompleteAdapterError> {
    let cursor_pos = checked_cursor_position(facts.cursor_position)?;
    let context = parse_sql_context(facts.value, cursor_pos);
    let request = AutocompleteRequest {
        context: &context,
        columns: facts.available_columns,
        input: facts.value,
        cursor_pos,
    };

    Ok(generate_suggestions_for_request(request))
}

/// Apply a selected suggestion for the web editor through adapter-owned cursor conversion.
pub fn apply_editor_suggestion(
    facts: SqlAutocompleteSelectionFacts<'_>,
) -> Result<String, SqlAutocompleteAdapterError> {
    let cursor_pos = checked_cursor_position(facts.cursor_position)?;

    Ok(apply_suggestion_to_input(SuggestionApplication {
        input: facts.value,
        cursor_pos,
        suggestion_text: facts.suggestion_text,
    }))
}

fn checked_cursor_position(cursor_position: usize) -> Result<u32, SqlAutocompleteAdapterError> {
    u32::try_from(cursor_position)
        .map_err(|_| SqlAutocompleteAdapterError::CursorPositionTooLarge { cursor_position })
}

#[cfg(test)]
mod tests {
    use super::{
        apply_editor_suggestion, generate_editor_suggestions, generate_suggestions,
        SqlAutocompleteAdapterError, SqlAutocompleteEditorFacts, SqlAutocompleteSelectionFacts,
    };

    const START_CURSOR: usize = 0;
    const START_CURSOR_U32: u32 = 0;
    const VALUE_INSERT_CURSOR: usize = 6;
    #[cfg(target_pointer_width = "64")]
    const CURSOR_BEYOND_U32: usize = u32::MAX as usize + 1;

    #[test]
    fn compatibility_generate_suggestions_wrapper_preserves_core_api() {
        let available_columns = vec!["name".to_string(), "age".to_string()];
        let suggestions = generate_suggestions(
            &seaglass_sql::autocomplete::SqlContext::ExpectingColumn,
            &available_columns,
            "",
            START_CURSOR_U32,
        );

        assert!(suggestions
            .iter()
            .any(|suggestion| suggestion.display == "name"));
    }

    #[test]
    fn editor_suggestions_adapter_returns_core_column_suggestion() {
        let available_columns = vec!["name".to_string(), "age".to_string()];
        let suggestions = match generate_editor_suggestions(SqlAutocompleteEditorFacts {
            value: "",
            cursor_position: START_CURSOR,
            available_columns: &available_columns,
        }) {
            Ok(suggestions) => suggestions,
            Err(error) => panic!("unexpected adapter error: {error}"),
        };

        assert!(suggestions
            .iter()
            .any(|suggestion| suggestion.display == "name"));
    }

    #[test]
    fn editor_suggestion_adapter_applies_selected_suggestion() {
        let result = match apply_editor_suggestion(SqlAutocompleteSelectionFacts {
            value: "name =",
            cursor_position: VALUE_INSERT_CURSOR,
            suggestion_text: " 'Alice'",
        }) {
            Ok(result) => result,
            Err(error) => panic!("unexpected adapter error: {error}"),
        };

        assert!(result.contains("Alice"));
    }

    #[cfg(target_pointer_width = "64")]
    #[test]
    fn editor_suggestions_adapter_reports_cursor_overflow() {
        let available_columns = vec!["name".to_string()];
        let error = match generate_editor_suggestions(SqlAutocompleteEditorFacts {
            value: "name",
            cursor_position: CURSOR_BEYOND_U32,
            available_columns: &available_columns,
        }) {
            Ok(suggestions) => panic!("expected cursor overflow, got {suggestions:?}"),
            Err(error) => error,
        };

        assert_eq!(
            error,
            SqlAutocompleteAdapterError::CursorPositionTooLarge {
                cursor_position: CURSOR_BEYOND_U32,
            }
        );
    }

    #[cfg(target_pointer_width = "64")]
    #[test]
    fn editor_selection_adapter_reports_cursor_overflow() {
        let error = match apply_editor_suggestion(SqlAutocompleteSelectionFacts {
            value: "name",
            cursor_position: CURSOR_BEYOND_U32,
            suggestion_text: "age",
        }) {
            Ok(result) => panic!("expected cursor overflow, got {result}"),
            Err(error) => error,
        };

        assert_eq!(
            error,
            SqlAutocompleteAdapterError::CursorPositionTooLarge {
                cursor_position: CURSOR_BEYOND_U32,
            }
        );
    }
}
