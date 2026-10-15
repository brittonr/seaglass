#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::excessive_file_length,
        tigerstyle::underscore_in_module_filename,
        tigerstyle::non_trait_imports,
        tigerstyle::renamed_imports,
        tigerstyle::numeric_units,
        tigerstyle::path_segment_repetition,
        reason = "SQL integration tests import concrete parser/Polars facade types and preserve rail filenames"
    )
)]
use seaglass_sql::autocomplete::{
    apply_suggestion_to_input, filter_by_token, generate_suggestions,
    generate_suggestions_for_request, get_current_token, AutocompleteRequest, SqlContext,
    Suggestion, SuggestionApplication, SuggestionType,
};

const START_CURSOR: u32 = 0;
const TOKEN_CURSOR: u32 = 1;
const SELECT_NAME_CURSOR: u32 = 9;
const VALUE_INSERT_CURSOR: u32 = 6;
const SUGGESTION_LIMIT: usize = 10;
const MANY_COLUMNS_COUNT: usize = 20;
const OVERFLOW_CURSOR: u32 = u32::MAX;
const MULTIBYTE_MIDDLE_CURSOR: u32 = 1;

#[test]
fn get_current_token_at_end() {
    let token = get_current_token("SELECT na", SELECT_NAME_CURSOR);
    assert_eq!(token, "na");
}

#[test]
fn get_current_token_empty_input() {
    let token = get_current_token("", START_CURSOR);
    assert_eq!(token, "");
}

#[test]
fn generate_column_suggestions_returns_columns() {
    let cols = vec!["name".to_string(), "age".to_string(), "city".to_string()];
    let suggestions = generate_suggestions(&SqlContext::ExpectingColumn, &cols, "n", TOKEN_CURSOR);
    let names: Vec<&str> = suggestions.iter().map(|s| s.display.as_str()).collect();
    assert!(names.contains(&"name"));
}

#[test]
fn generate_operator_suggestions_not_empty() {
    let suggestions = generate_suggestions(&SqlContext::ExpectingOperator, &[], "", START_CURSOR);
    assert!(!suggestions.is_empty());
}

#[test]
fn filter_by_token_narrows_results() {
    let suggestions = vec![
        Suggestion {
            text: "name".into(),
            display: "name".into(),
            description: String::new(),
            suggestion_type: SuggestionType::Column,
        },
        Suggestion {
            text: "age".into(),
            display: "age".into(),
            description: String::new(),
            suggestion_type: SuggestionType::Column,
        },
    ];
    let filtered = filter_by_token(suggestions, "na");
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].display, "name");
}

#[test]
fn filter_by_empty_token_returns_all() {
    let suggestions = vec![
        Suggestion {
            text: "a".into(),
            display: "a".into(),
            description: String::new(),
            suggestion_type: SuggestionType::Column,
        },
        Suggestion {
            text: "b".into(),
            display: "b".into(),
            description: String::new(),
            suggestion_type: SuggestionType::Column,
        },
    ];
    let filtered = filter_by_token(suggestions, "");
    assert_eq!(filtered.len(), 2);
}

#[test]
fn apply_suggestion_inserts_at_cursor() {
    let result = apply_suggestion_to_input(SuggestionApplication {
        input: "name =",
        cursor_pos: VALUE_INSERT_CURSOR,
        suggestion_text: " 'Alice'",
    });
    assert!(result.contains("Alice"));
}

#[test]
fn suggestions_truncated_to_10() {
    let cols: Vec<String> = (0..MANY_COLUMNS_COUNT)
        .map(|i| format!("col_{i}"))
        .collect();
    let suggestions = generate_suggestions(&SqlContext::ExpectingColumn, &cols, "", START_CURSOR);
    assert!(suggestions.len() <= SUGGESTION_LIMIT);
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn request_core_surface_returns_column_suggestion() {
    let columns = vec!["name".to_string(), "age".to_string()];
    let request = AutocompleteRequest {
        context: &SqlContext::ExpectingColumn,
        columns: &columns,
        input: "n",
        cursor_pos: TOKEN_CURSOR,
    };

    let suggestions = generate_suggestions_for_request(request);

    assert!(suggestions
        .iter()
        .any(|suggestion| suggestion.display == "name"));
}

#[test]
fn request_core_surface_rejects_unsupported_token_without_backend() {
    let columns = vec!["name".to_string()];
    let request = AutocompleteRequest {
        context: &SqlContext::ExpectingColumn,
        columns: &columns,
        input: "$$",
        cursor_pos: TOKEN_CURSOR,
    };

    let suggestions = generate_suggestions_for_request(request);

    assert!(suggestions.is_empty());
}

#[test]
fn request_core_surface_handles_missing_columns() {
    let columns = Vec::new();
    let request = AutocompleteRequest {
        context: &SqlContext::ExpectingColumn,
        columns: &columns,
        input: "x",
        cursor_pos: TOKEN_CURSOR,
    };

    let suggestions = generate_suggestions_for_request(request);

    assert!(suggestions.is_empty());
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn request_core_surface_clamps_malformed_cursor() {
    let columns = vec!["éclair".to_string()];
    let request = AutocompleteRequest {
        context: &SqlContext::ExpectingColumn,
        columns: &columns,
        input: "é",
        cursor_pos: MULTIBYTE_MIDDLE_CURSOR,
    };

    let suggestions = generate_suggestions_for_request(request);

    assert!(suggestions
        .iter()
        .any(|suggestion| suggestion.display == "éclair"));
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn request_core_surface_clamps_overflow_cursor() {
    let columns = vec!["name".to_string()];
    let request = AutocompleteRequest {
        context: &SqlContext::ExpectingColumn,
        columns: &columns,
        input: "na",
        cursor_pos: OVERFLOW_CURSOR,
    };

    let suggestions = generate_suggestions_for_request(request);

    assert!(suggestions
        .iter()
        .any(|suggestion| suggestion.display == "name"));
}
