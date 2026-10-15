//! SQL tokenization and lexer utilities
//!
//! This module handles tokenizing SQL input and validating identifiers.

/// Tokenize SQL input into individual tokens
pub fn tokenize_sql(input: &str) -> Vec<String> {
    debug_assert!(input.is_char_boundary(input.len()));

    // Estimate ~1 token per 5 characters as a rough SQL heuristic
    let mut tokens = Vec::with_capacity(input.len().saturating_add(4) / 5);
    // Pre-allocate with reasonable capacity for SQL tokens (usually 10-20 chars)
    let mut current_token = String::with_capacity(20);
    let mut in_string = None;
    let chars = input.chars().peekable();

    for ch in chars {
        match ch {
            '\'' | '"' => {
                if in_string.is_none() {
                    in_string = Some(ch);
                    current_token.push(ch);
                } else if in_string == Some(ch) {
                    current_token.push(ch);
                    tokens.push(current_token.clone());
                    current_token.clear();
                    in_string = None;
                } else {
                    current_token.push(ch);
                }
            }
            ' ' | '\t' | '\n' | '\r' if in_string.is_none() => {
                if !current_token.is_empty() {
                    tokens.push(current_token.clone());
                    current_token.clear();
                }
            }
            _ => {
                current_token.push(ch);
            }
        }
    }

    if !current_token.is_empty() {
        tokens.push(current_token);
    }

    debug_assert!(tokens.iter().all(|token| !token.is_empty()));
    tokens
}

/// Check if a string is a valid SQL identifier
pub fn is_valid_identifier(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_alphanumeric() || c == '_')
}

/// Check if a string is a quoted string value
pub fn is_quoted_string(s: &str) -> bool {
    (s.starts_with('\'') && s.ends_with('\'')) || (s.starts_with('"') && s.ends_with('"'))
}

/// Check if a string is a comparison operator
pub fn is_comparison_operator(s: &str) -> bool {
    matches!(s, "=" | "!=" | "<" | ">" | "<=" | ">=" | "MATCHES" | "IN")
}
