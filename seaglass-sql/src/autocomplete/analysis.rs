//! SQL context parsing
//!
//! This module analyzes SQL input to determine the current context for autocomplete.

type SqlContext = crate::autocomplete::types::SqlContext;

/// Parse SQL input to determine the current context for autocomplete suggestions.
/// Tiger Style: Main function under 40 lines, delegates to focused helpers.
pub fn parse_sql_context(input: &str, cursor_pos: u32) -> SqlContext {
    let pos = super::cursor::byte_index(input, cursor_pos);
    let up_to_cursor = &input[..pos];

    // Check special contexts first (early returns)
    if let Some(quote) = check_string_context(up_to_cursor) {
        return SqlContext::InString(quote);
    }

    if check_array_context(up_to_cursor) {
        return SqlContext::InArray;
    }

    // Tokenize and analyze
    let tokens = crate::autocomplete::lexer::tokenize_sql(up_to_cursor);

    if tokens.is_empty() {
        return SqlContext::ExpectingColumn;
    }

    // Check if input ends with whitespace after a complete condition
    let has_trailing_whitespace = up_to_cursor.ends_with(' ') || up_to_cursor.ends_with('\t');
    if has_trailing_whitespace && is_complete_condition(&tokens) {
        return SqlContext::ExpectingLogicalOperator;
    }

    // Analyze based on last tokens
    analyze_last_tokens(&tokens)
}

/// Check if cursor is inside a quoted string.
/// Returns Some(quote_char) if in string, None otherwise.
fn check_string_context(up_to_cursor: &str) -> Option<char> {
    debug_assert!(up_to_cursor.is_char_boundary(up_to_cursor.len()));

    let mut in_string = None;
    let mut is_escaped = false;

    for ch in up_to_cursor.chars() {
        if is_escaped {
            is_escaped = false;
            continue;
        }
        match ch {
            '\\' => is_escaped = true,
            '\'' | '"' => {
                if let Some(quote) = in_string {
                    if quote == ch {
                        in_string = None;
                    }
                } else {
                    in_string = Some(ch);
                }
            }
            _ => {}
        }
    }
    debug_assert!(matches!(in_string, None | Some('\'') | Some('"')));
    in_string
}

/// Check if cursor is inside array brackets.
fn check_array_context(up_to_cursor: &str) -> bool {
    let mut bracket_depth: i32 = 0;
    for ch in up_to_cursor.chars() {
        match ch {
            '[' => bracket_depth += 1,
            ']' => bracket_depth = bracket_depth.saturating_sub(1),
            _ => {}
        }
    }
    bracket_depth > 0
}

/// Check if token represents a valid value (identifier, string, bool, or number).
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "token classification invokes non-const parsing helpers"
    )
)]
fn is_value_token(token: &str) -> bool {
    crate::autocomplete::lexer::is_valid_identifier(token)
        || crate::autocomplete::lexer::is_quoted_string(token)
        || token == "true"
        || token == "false"
        || token.parse::<f64>().is_ok()
}

/// Check if tokens form a complete condition pattern (column operator value).
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "condition classification invokes non-const token helpers"
    )
)]
fn is_complete_condition(tokens: &[String]) -> bool {
    if tokens.len() < 3 {
        return false;
    }
    let last_idx = tokens.len().saturating_sub(1);
    let third_last = &tokens[last_idx.saturating_sub(2)];
    let second_last = &tokens[last_idx.saturating_sub(1)];
    let last = &tokens[last_idx];

    crate::autocomplete::lexer::is_valid_identifier(third_last)
        && crate::autocomplete::lexer::is_comparison_operator(second_last)
        && is_value_token(last)
}

/// Analyze the last tokens to determine SQL context.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "context analysis uses non-const slice and token APIs"
    )
)]
fn analyze_last_tokens(tokens: &[String]) -> SqlContext {
    let Some(last_token) = tokens.last() else {
        return SqlContext::ExpectingColumn;
    };
    let second_last = tokens.len().checked_sub(2).and_then(|i| tokens.get(i));
    let third_last = tokens.len().checked_sub(3).and_then(|i| tokens.get(i));

    match last_token.as_str() {
        "AND" | "OR" | "NOT" => SqlContext::ExpectingColumn,
        "=" | "!=" | "<" | ">" | "<=" | ">=" | "MATCHES" | "IN" => SqlContext::ExpectingValue,
        _ => analyze_token_context(last_token, second_last, third_last),
    }
}

/// Analyze context based on token patterns when last token is not a keyword/operator.
fn analyze_token_context(
    last_token: &str,
    second_last: Option<&String>,
    third_last: Option<&String>,
) -> SqlContext {
    if completed_condition(last_token, second_last, third_last) {
        return SqlContext::ExpectingLogicalOperator;
    }
    if second_last.is_some_and(|token| crate::autocomplete::lexer::is_comparison_operator(token)) {
        return SqlContext::ExpectingValue;
    }
    classify_standalone_token(last_token)
}

fn completed_condition(
    last_token: &str,
    second_last: Option<&String>,
    third_last: Option<&String>,
) -> bool {
    if third_last.is_none() {
        return false;
    }
    let Some(operator) = second_last else {
        return false;
    };
    if !crate::autocomplete::lexer::is_comparison_operator(operator) {
        return false;
    }
    is_value_token(last_token)
}

fn classify_standalone_token(last_token: &str) -> SqlContext {
    if crate::autocomplete::lexer::is_valid_identifier(last_token) {
        SqlContext::ExpectingOperator
    } else if is_value_token(last_token) {
        SqlContext::ExpectingLogicalOperator
    } else {
        SqlContext::ExpectingColumn
    }
}
