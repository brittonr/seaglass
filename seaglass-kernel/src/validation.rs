//! Validation-domain vocabulary shared by core, UI, and reporting crates.

use alloc::collections::BTreeSet;
use alloc::string::String;

mod scanner;

/// Deterministic column-name set extracted from validation/query text.
pub type WhereClauseColumnSet = BTreeSet<String>;

/// Extract candidate columns for compatibility with existing display callers.
///
/// Dependency guards must use [`checked_where_clause_columns`] instead: a
/// partial set is not sufficient evidence that a column is unused.
pub fn extract_where_clause_columns(where_clause: &str) -> WhereClauseColumnSet {
    scanner::scan_columns(where_clause).0
}

/// Extract dependencies only when every token can be classified safely.
///
/// This is intentionally a conservative lexical scan rather than a SQL parser.
/// Unsupported syntax or incomplete quoting must prevent mutation of *any*
/// column, not accidentally report that a referenced column is unused.
pub fn checked_where_clause_columns(where_clause: &str) -> Option<WhereClauseColumnSet> {
    let (columns, is_complete) = scanner::scan_columns(where_clause);
    is_complete.then_some(columns)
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
    use super::{checked_where_clause_columns, extract_where_clause_columns, Severity};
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

    #[test]
    fn compact_operators_and_qualified_function_arguments_retain_columns() {
        let columns = checked_where_clause_columns(
            "COALESCE(t.amount,0)>=1e2 AND \"t\".\"status\"='ok' AND `customer_id`!=0 AND \"a\"\"b\"=1 AND `q``u`.`v``w`=2 AND \"t\"\"q\".\"am\"\"ount\"=3",
        )
        .expect("supported compact expression");
        assert!(columns.contains("t.amount"));
        assert!(columns.contains("t.status"));
        assert!(columns.contains("customer_id"));
        assert!(columns.contains("a\"b"));
        assert!(columns.contains("q`u.v`w"));
        assert!(columns.contains("t\"q.am\"ount"));
        assert!(!columns.contains("amount"));
        assert!(!columns.contains("status"));
        assert_eq!(columns.len(), 6);
    }

    #[test]
    fn comments_do_not_contribute_columns_or_break_qualified_names() {
        let columns = checked_where_clause_columns(
            "t /* amount > 100 /* status */ active */ . \"amount\" > 1 -- status = 2\nAND active = 1 /* 'unterminated quote */",
        )
        .expect("comments between tokens");
        assert_eq!(
            columns,
            ["t.amount".to_string(), "active".to_string()]
                .into_iter()
                .collect()
        );
    }

    #[test]
    fn quoted_literals_do_not_create_column_references() {
        let columns = checked_where_clause_columns(
            "status='amount>=10' AND note='it''s amount' AND label='\"amount\"'",
        )
        .expect("quoted literals");
        assert!(columns.contains("status"));
        assert!(columns.contains("note"));
        assert!(columns.contains("label"));

        assert!(!columns.contains("amount"));
    }

    #[test]
    fn execution_supported_operators_and_literals_have_exact_dependencies() {
        for (clause, expected) in [
            ("name ~ '^A'", &["name"][..]),
            ("name || suffix = 'ab'", &["name", "suffix"]),
            ("score > .5", &["score"]),
            (r"path = 'C:\'", &["path"]),
            ("t.name ~ '^A' AND t.score > .5", &["t.name", "t.score"]),
            ("name !~ '^A'", &["name"]),
            ("amount::DOUBLE > 0", &["amount"]),
            ("escape > 0 AND status LIKE 'A%' ESCAPE '!'", &["escape", "status"]),
            ("status LIKE escape", &["status", "escape"]),
            ("amount BETWEEN 1 AND 3 AND status IS NOT NULL", &["amount", "status"]),
            ("Δ.σ > .5 AND \"名\" = 1e+2", &["Δ.σ", "名"]),
        ] {
            assert_eq!(
                checked_where_clause_columns(clause),
                Some(expected.iter().map(|name| (*name).to_string()).collect()),
                "{clause}"
            );
        }
    }

    #[test]
    fn similar_to_dependencies_preserve_unquoted_identifier_names() {
        for (clause, expected) in [
            ("email SIMILAR TO '^.+@.+$'", &["email"][..]),
            ("email NOT SIMILAR TO 'A%'", &["email"]),
            ("email SIMILAR /* comment */ TO 'A%'", &["email"]),
            ("TO SIMILAR TO 'x' AND SIMILAR = 'y'", &["TO", "SIMILAR"]),
            ("SIMILAR SIMILAR TO 'x'", &["SIMILAR"]),
            ("email SIMILAR TO 'x' AND TO = 1", &["email", "TO"]),
            ("email.SIMILAR = 1 AND email.TO = 2", &["email.SIMILAR", "email.TO"]),
            ("TO = 1 AND SIMILAR = 2", &["TO", "SIMILAR"]),
            ("\"TO\" = 1 AND \"SIMILAR\" = 2", &["TO", "SIMILAR"]),
            ("t.SIMILAR SIMILAR /* operator */ TO t.TO", &["t.SIMILAR", "t.TO"]),
        ] {
            assert_eq!(
                checked_where_clause_columns(clause),
                Some(expected.iter().map(|name| (*name).to_string()).collect()),
                "{clause}"
            );
        }
        for clause in [
            "email SIMILAR",
            "email SIMILAR something",
            "email SIMILAR (",
            "email SIMILAR TO",
            "email SIMILAR /* comment */ 'x'",
        ] {
            assert!(checked_where_clause_columns(clause).is_none(), "{clause}");
        }
    }

    #[test]
    fn rejected_clauses_retain_only_the_scanned_partial_dependencies() {
        for (clause, expected) in [
            ("known \"unclosed", &["known"][..]),
            ("t. /* unclosed", &["t"]),
            ("amount ? 10 AND other=1", &["amount", "other"]),
            ("\"a\"\"b\"=1 AND tail /* unclosed", &["a\"b", "tail"]),
            ("schema. 'literal'", &["schema"]),
        ] {
            assert!(checked_where_clause_columns(clause).is_none(), "{clause}");
            assert_eq!(
                extract_where_clause_columns(clause),
                expected.iter().map(|name| (*name).to_string()).collect(),
                "{clause}"
            );
        }
    }

    #[test]
    fn unsupported_or_unterminated_expression_is_not_trusted() {
        for clause in [
            "amount ? 10",
            "status='unclosed",
            "amount >>> 10",
            "table.",
            "amount /* unclosed",
            "name ~",
            "name ~= '^A'",
            "name ~ | suffix",
            "name | suffix",
            "name ||| suffix",
            "name ~~ '^A'",
            "name ~ ~ '^A'",
            "name ~* '^A'",
            "name !~",
            "name !~* '^A'",
            "name !~~ '^A'",
            "amount::",
            "amount:DOUBLE > 0",
            "amount:::DOUBLE > 0",
            "amount::'DOUBLE' > 0",
            "amount::123 > 0",
            r"path = 'C:\",
            "amount /* outer /* unclosed outer",
            "amount -- ignored\nAND `unclosed",
            "t. /* comment */",
        ] {
            assert!(checked_where_clause_columns(clause).is_none(), "{clause}");
        }
    }
}
