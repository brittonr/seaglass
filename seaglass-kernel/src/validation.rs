//! Validation-domain vocabulary shared by core, UI, and reporting crates.

use alloc::collections::BTreeSet;
use alloc::string::{String, ToString};

const WHERE_OPERATORS: &[&str] = &[
    "=", "!=", "<", ">", "<=", ">=", "AND", "OR", "NOT", "IN", "MATCHES",
];
const BOOLEAN_LITERALS: &[&str] = &["true", "false"];
const TOKEN_TRIM_CHARACTERS: &[char] = &['(', ')', ','];
const BACKTICK_DELIMITER: char = '`';
const SINGLE_QUOTE_DELIMITER: char = '\'';
const DOUBLE_QUOTE_DELIMITER: char = '"';
const DISALLOWED_NUL_CHARACTER: char = '\0';

/// Deterministic column-name set extracted from validation/query text.
pub type WhereClauseColumnSet = BTreeSet<String>;

/// Extract candidate column names from a validation WHERE/expression clause.
///
/// This is a pure compatibility parser for validation dependency checks. It
/// accepts only the clause text, ignores operators and literal facts, strips
/// simple backtick wrappers, and returns a deterministic set.
pub fn extract_where_clause_columns(where_clause: &str) -> WhereClauseColumnSet {
    debug_assert!(
        !where_clause.contains(DISALLOWED_NUL_CHARACTER),
        "where clauses should not contain NUL bytes"
    );

    let mut columns = WhereClauseColumnSet::new();
    let mut quoted_literal = None;

    for token in where_clause.split_whitespace() {
        if let Some(delimiter) = quoted_literal {
            if token_ends_quoted_literal(token, delimiter) {
                quoted_literal = None;
            }
            continue;
        }

        if let Some(delimiter) = token_opening_quote(token) {
            if !token_ends_quoted_literal(token, delimiter) {
                quoted_literal = Some(delimiter);
            }
            continue;
        }

        collect_column_token(token, &mut columns);
    }

    debug_assert!(
        columns.iter().all(|column| !column.is_empty()),
        "extracted column names should not be empty"
    );
    columns
}

fn collect_column_token(token: &str, columns: &mut WhereClauseColumnSet) {
    if is_skipped_where_token(token) {
        return;
    }

    let clean_token = clean_where_column_token(token);
    if clean_token.is_empty() {
        return;
    }
    if is_skipped_where_token(clean_token) {
        return;
    }
    if !has_column_name_character(clean_token) {
        return;
    }

    columns.insert(clean_token.to_string());
}

fn clean_where_column_token(token: &str) -> &str {
    let trimmed_token = trim_token_edges(token);
    strip_wrapping_backticks(trimmed_token)
}

fn trim_token_edges(token: &str) -> &str {
    token.trim_matches(|character| TOKEN_TRIM_CHARACTERS.contains(&character))
}

fn strip_wrapping_backticks(token: &str) -> &str {
    let Some(trimmed_prefix) = token.strip_prefix(BACKTICK_DELIMITER) else {
        return token;
    };
    let Some(trimmed_token) = trimmed_prefix.strip_suffix(BACKTICK_DELIMITER) else {
        return token;
    };
    trimmed_token
}

fn token_opening_quote(token: &str) -> Option<char> {
    trim_token_edges(token)
        .chars()
        .next()
        .filter(|character| is_quote_delimiter(*character))
}

fn token_ends_quoted_literal(token: &str, delimiter: char) -> bool {
    trim_token_edges(token).ends_with(delimiter)
}

const fn is_quote_delimiter(character: char) -> bool {
    character == SINGLE_QUOTE_DELIMITER || character == DOUBLE_QUOTE_DELIMITER
}

fn is_skipped_where_token(token: &str) -> bool {
    if is_where_operator(token) {
        return true;
    }
    if token_opening_quote(token).is_some() {
        return true;
    }
    if token.parse::<f64>().is_ok() {
        return true;
    }
    is_boolean_literal(token)
}

fn is_where_operator(token: &str) -> bool {
    WHERE_OPERATORS
        .iter()
        .any(|operator| token.eq_ignore_ascii_case(operator))
}

fn is_boolean_literal(token: &str) -> bool {
    BOOLEAN_LITERALS
        .iter()
        .any(|literal| token.eq_ignore_ascii_case(literal))
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "Unicode character classification and iteration are not available as const APIs"
    )
)]
fn has_column_name_character(token: &str) -> bool {
    token
        .chars()
        .any(|character| character.is_alphabetic() || character == '_')
}

/// Severity of a validation finding.
///
/// This is domain vocabulary, not presentation state. UI/display crates own
/// colors, icons, labels, and CSS classes for these values.
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize, PartialEq, Eq, Hash)]
pub enum Severity {
    /// Pipeline execution should stop.
    Critical,
    /// Validation fails but execution may continue.
    Error,
    /// Issue noted, not blocking.
    Warning,
    /// Informational, no action needed.
    Info,
}

#[cfg(test)]
mod tests {
    use super::{extract_where_clause_columns, Severity};
    use alloc::string::ToString;

    const REPRESENTATIVE_WHERE_CLAUSE: &str = "amount > 10 AND status != 'ok' OR active = true";
    const LITERAL_WHERE_CLAUSE: &str =
        "amount IN (1, 2, 3) AND status = 'New York' AND active = FALSE";
    const BACKTICK_WHERE_CLAUSE: &str = "`customer_id` >= 10";
    const MALFORMED_WHERE_CLAUSE: &str = ">>> AND OR NOT 123";
    const AMOUNT_COLUMN: &str = "amount";
    const STATUS_COLUMN: &str = "status";
    const ACTIVE_COLUMN: &str = "active";
    const CUSTOMER_ID_COLUMN: &str = "customer_id";

    #[test]
    fn valid_severity_round_trips_through_json() {
        let cases = [
            (Severity::Critical, "\"Critical\""),
            (Severity::Error, "\"Error\""),
            (Severity::Warning, "\"Warning\""),
            (Severity::Info, "\"Info\""),
        ];

        for (severity, expected_json) in cases {
            let encoded = serde_json::to_string(&severity).expect("severity should serialize");
            assert_eq!(encoded, expected_json);

            let decoded: Severity =
                serde_json::from_str(expected_json).expect("severity should deserialize");
            assert_eq!(decoded, severity);
        }
    }

    #[test]
    fn unknown_severity_json_is_rejected() {
        let error = serde_json::from_str::<Severity>("\"fatal\"")
            .expect_err("unknown severity should fail");

        let message = error.to_string();
        assert!(
            message.contains("unknown variant"),
            "unexpected serde error: {message}"
        );
    }

    #[test]
    fn extracts_representative_where_clause_columns() {
        let columns = extract_where_clause_columns(REPRESENTATIVE_WHERE_CLAUSE);

        assert!(columns.contains(AMOUNT_COLUMN));
        assert!(columns.contains(STATUS_COLUMN));
        assert!(columns.contains(ACTIVE_COLUMN));
        assert!(!columns.contains("10"));
        assert!(!columns.contains("ok"));
        assert!(!columns.contains("true"));
    }

    #[test]
    fn ignores_empty_literals_numeric_and_boolean_tokens() {
        let empty_columns = extract_where_clause_columns("");
        let literal_columns = extract_where_clause_columns(LITERAL_WHERE_CLAUSE);

        assert!(empty_columns.is_empty());
        assert!(literal_columns.contains(AMOUNT_COLUMN));
        assert!(literal_columns.contains(STATUS_COLUMN));
        assert!(literal_columns.contains(ACTIVE_COLUMN));
        assert!(!literal_columns.contains("1"));
        assert!(!literal_columns.contains("2"));
        assert!(!literal_columns.contains("3"));
        assert!(!literal_columns.contains("New"));
        assert!(!literal_columns.contains("York"));
        assert!(!literal_columns.contains("FALSE"));
    }

    #[test]
    fn cleans_backtick_names_and_ignores_ambiguous_malformed_tokens() {
        let backtick_columns = extract_where_clause_columns(BACKTICK_WHERE_CLAUSE);
        let malformed_columns = extract_where_clause_columns(MALFORMED_WHERE_CLAUSE);

        assert!(backtick_columns.contains(CUSTOMER_ID_COLUMN));
        assert!(!backtick_columns.contains("`customer_id`"));
        assert!(malformed_columns.is_empty());
    }
}
