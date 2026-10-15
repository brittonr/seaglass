//! Suggestion generation for SQL autocomplete
//!
//! This module handles generating autocomplete suggestions based on SQL context.

#[path = "options.rs"]
mod options;

type AutocompleteRequest<'a> = crate::autocomplete::types::AutocompleteRequest<'a>;
type SqlContext = crate::autocomplete::types::SqlContext;
type Suggestion = crate::autocomplete::types::Suggestion;
type SuggestionType = crate::autocomplete::types::SuggestionType;

const MAX_SUGGESTIONS: usize = 10;

/// Generate autocomplete suggestions from backend-neutral request facts.
pub fn generate_suggestions_for_request(request: AutocompleteRequest<'_>) -> Vec<Suggestion> {
    generate_suggestions(
        request.context,
        request.columns,
        request.input,
        request.cursor_pos,
    )
}

/// Generate autocomplete suggestions based on SQL context.
/// Tiger Style: Main function under 35 lines, delegates to focused helpers.
pub fn generate_suggestions(
    context: &SqlContext,
    columns: &[String],
    input: &str,
    cursor_pos: u32,
) -> Vec<Suggestion> {
    let current_token = get_current_token(input, cursor_pos);
    debug_assert!(current_token.len() <= input.len());

    let mut suggestions = match context {
        SqlContext::ExpectingColumn => generate_column_suggestions(columns, &current_token),
        SqlContext::ExpectingOperator => {
            filter_by_token(options::comparison_operators(), &current_token)
        }
        SqlContext::ExpectingValue => {
            let request = ValueSuggestionRequest {
                current_token: &current_token,
                full_input: input,
            };
            let sugg = generate_value_suggestions(columns, request);
            filter_by_token(sugg, &current_token)
        }
        SqlContext::ExpectingLogicalOperator => {
            filter_by_token(options::logical_operators(), &current_token)
        }
        SqlContext::InArray => options::array_elements(),
        _ => vec![],
    };

    // Tiger Style: Fixed limit on output size
    suggestions.truncate(MAX_SUGGESTIONS);
    debug_assert!(suggestions.len() <= MAX_SUGGESTIONS);
    suggestions
}

/// Get the current token being typed at cursor position
pub fn get_current_token(input: &str, cursor_pos: u32) -> String {
    let pos = super::cursor::byte_index(input, cursor_pos);
    let up_to_cursor = &input[..pos];
    let tokens = crate::autocomplete::lexer::tokenize_sql(up_to_cursor);

    if let Some(last_token) = tokens.last() {
        // Check if cursor is at the end of the last token
        if up_to_cursor.ends_with(last_token) {
            last_token.clone()
        } else {
            // Cursor might be in the middle of typing
            String::new()
        }
    } else {
        String::new()
    }
}

/// Filter suggestions by case-insensitive token matching.
pub fn filter_by_token(suggestions: Vec<Suggestion>, current_token: &str) -> Vec<Suggestion> {
    if current_token.is_empty() {
        return suggestions;
    }
    let lower_token = current_token.to_lowercase();
    suggestions
        .into_iter()
        .filter(|s| s.display.to_lowercase().contains(&lower_token))
        .collect()
}

/// Generate column suggestions with optional NOT operator.
fn generate_column_suggestions(columns: &[String], current_token: &str) -> Vec<Suggestion> {
    let lower_token = current_token.to_lowercase();
    let mut suggestions: Vec<Suggestion> = columns
        .iter()
        .filter(|col| col.to_lowercase().contains(&lower_token))
        .map(|col| Suggestion {
            text: col.clone(),
            display: col.clone(),
            description: "Column".to_string(),
            suggestion_type: SuggestionType::Column,
        })
        .collect();
    debug_assert!(suggestions.len() <= columns.len());

    // Add NOT operator if at start or after logical operator
    if "not".contains(&lower_token) || current_token.is_empty() {
        suggestions.push(Suggestion {
            text: "NOT ".to_string(),
            display: "NOT".to_string(),
            description: "Logical NOT".to_string(),
            suggestion_type: SuggestionType::LogicalOperator,
        });
    }
    debug_assert!(suggestions.len() <= columns.len().saturating_add(1));
    suggestions
}

struct ValueSuggestionRequest<'a> {
    current_token: &'a str,
    full_input: &'a str,
}

/// Generate value suggestions (boolean, columns, regex patterns).
fn generate_value_suggestions(
    columns: &[String],
    request: ValueSuggestionRequest<'_>,
) -> Vec<Suggestion> {
    debug_assert!(request
        .current_token
        .is_char_boundary(request.current_token.len()));
    debug_assert!(request
        .full_input
        .is_char_boundary(request.full_input.len()));

    let current_token = request.current_token;
    let mut suggestions = vec![
        Suggestion {
            text: "true".to_string(),
            display: "true".to_string(),
            description: "Boolean true".to_string(),
            suggestion_type: SuggestionType::Keyword,
        },
        Suggestion {
            text: "false".to_string(),
            display: "false".to_string(),
            description: "Boolean false".to_string(),
            suggestion_type: SuggestionType::Keyword,
        },
    ];

    // Add column names for cross-column comparisons
    let lower_token = current_token.to_lowercase();
    suggestions.extend(
        columns
            .iter()
            .filter(|col| col.to_lowercase().contains(&lower_token))
            .map(|col| Suggestion {
                text: col.clone(),
                display: col.clone(),
                description: "Column (cross-column comparison)".to_string(),
                suggestion_type: SuggestionType::Column,
            }),
    );

    // Add regex patterns if after MATCHES
    if request.full_input.contains("MATCHES") {
        suggestions.extend(options::regex_patterns());
    }

    // Add string value hint if needed
    if let Some(hint) = string_value_hint(current_token, columns) {
        suggestions.insert(0, hint);
    }

    suggestions
}

/// Return a quoted string suggestion if token looks like text but isn't quoted.
fn string_value_hint(current_token: &str, columns: &[String]) -> Option<Suggestion> {
    if current_token.is_empty() || current_token.starts_with('\'') || current_token.starts_with('"')
    {
        return None;
    }

    // Check if the current token looks like it should be a string (contains letters)
    // and is not a known column name
    if current_token.chars().any(|c| c.is_alphabetic())
        && !columns.iter().any(|col| col == current_token)
    {
        return Some(Suggestion {
            text: format!("'{current_token}'"),
            display: format!("'{current_token}'"),
            description: "String value (quoted)".to_string(),
            suggestion_type: SuggestionType::Value,
        });
    }

    None
}

/// Explicit facts required to apply one autocomplete suggestion.
pub struct SuggestionApplication<'a> {
    pub input: &'a str,
    pub cursor_pos: u32,
    pub suggestion_text: &'a str,
}

/// Apply a suggestion to the current input.
pub fn apply_suggestion_to_input(request: SuggestionApplication<'_>) -> String {
    let input = request.input;
    let pos = super::cursor::byte_index(input, request.cursor_pos);
    let current_token = get_current_token(input, request.cursor_pos);
    let token_start = if current_token.is_empty() {
        pos
    } else {
        input[..pos].rfind(&current_token).unwrap_or(pos)
    };

    let mut result = String::new();
    result.push_str(&input[..token_start]);
    result.push_str(request.suggestion_text);

    // Add remaining input after cursor
    if pos < input.len() {
        result.push_str(&input[pos..]);
    }

    result
}
