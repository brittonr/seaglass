//! SQL identifier extraction helper for native transformation lineage tracing.

const MAX_SQL_IDENTIFIERS: usize = 1_024;
const SQL_KEYWORDS: &[&str] = &[
    "SELECT", "FROM", "WHERE", "AS", "AND", "OR", "NOT", "NULL", "IS", "IN", "CASE", "WHEN",
    "THEN", "ELSE", "END", "CAST", "COALESCE", "TRUE", "FALSE", "UPPER", "LOWER", "TRIM", "SUM",
    "AVG", "MIN", "MAX", "COUNT", "ROUND", "ABS", "CONCAT", "SUBSTR", "LENGTH", "IF",
];

struct IdentifierScanner {
    current: String,
    out: Vec<String>,
}

impl IdentifierScanner {
    const fn new() -> Self {
        Self {
            current: String::new(),
            out: Vec::new(),
        }
    }

    fn flush(&mut self) {
        if self.current.is_empty() {
            return;
        }
        let token = core::mem::take(&mut self.current);
        let has_leading_digit = token.chars().next().is_some_and(|ch| ch.is_ascii_digit());
        if has_leading_digit || self.out.len() >= MAX_SQL_IDENTIFIERS {
            return;
        }
        let upper = token.to_ascii_uppercase();
        if !SQL_KEYWORDS.contains(&upper.as_str()) {
            self.out.push(token);
        }
    }
}

pub(crate) fn extract_sql_identifiers(expression: &str) -> Vec<String> {
    debug_assert!(MAX_SQL_IDENTIFIERS > 0);
    debug_assert_ne!(SQL_KEYWORDS.len(), 0);
    let mut scanner = IdentifierScanner::new();
    let mut is_in_single_quote = false;
    for ch in expression.chars() {
        if ch == '\'' {
            is_in_single_quote = !is_in_single_quote;
            scanner.flush();
            continue;
        }
        if is_in_single_quote {
            continue;
        }
        if ch.is_ascii_alphanumeric() || ch == '_' {
            scanner.current.push(ch);
        } else {
            scanner.flush();
        }
    }
    scanner.flush();
    scanner.out
}
