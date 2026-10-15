//! Shared Nickel syntax utilities.
//!
//! Functional core: pure string transforms used across serialize and
//! contract_gen modules. No I/O, no external dependencies.

/// Nickel keywords that cannot be used as bare field names.
pub const NICKEL_KEYWORDS: &[&str] = &[
    "if",
    "then",
    "else",
    "let",
    "in",
    "fun",
    "import",
    "match",
    "null",
    "true",
    "false",
    "type",
    "default",
    "doc",
    "force",
    "optional",
    "priority",
    "not_exported",
    "merge",
];

/// Escape a string for use inside Nickel double-quoted strings.
///
/// Handles backslashes and double quotes.
pub fn escape_nickel_string(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

/// Check whether a string is a valid bare Nickel identifier.
///
/// Returns false for empty strings, keywords, strings starting with
/// non-alphabetic/non-underscore characters, or strings containing
/// characters other than ASCII alphanumeric and underscores.
pub fn is_nickel_identifier(s: &str) -> bool {
    if s.is_empty() || NICKEL_KEYWORDS.contains(&s) {
        return false;
    }
    let mut chars = s.chars();
    let first = match chars.next() {
        Some(c) => c,
        None => return false,
    };
    if !first.is_ascii_alphabetic() && first != '_' {
        return false;
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Emit a field name — quote it if it's a keyword or contains non-identifier chars.
///
/// Bare identifiers are emitted as-is. Everything else gets double-quoted
/// with interior escaping.
pub fn escape_field_name(name: &str) -> String {
    if is_nickel_identifier(name) {
        name.to_string()
    } else {
        format!("\"{}\"", escape_nickel_string(name))
    }
}

/// Emit a Nickel record key to the output buffer.
///
/// Same logic as `escape_field_name` but writes directly to a `String`.
pub fn emit_key(key: &str, out: &mut String) {
    if is_nickel_identifier(key) {
        out.push_str(key);
    } else {
        out.push('"');
        out.push_str(&escape_nickel_string(key));
        out.push('"');
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bare_identifier() {
        assert!(is_nickel_identifier("foo"));
        assert!(is_nickel_identifier("foo_bar"));
        assert!(is_nickel_identifier("_private"));
        assert!(is_nickel_identifier("x1"));
    }

    #[test]
    fn keywords_are_not_identifiers() {
        for kw in NICKEL_KEYWORDS {
            assert!(
                !is_nickel_identifier(kw),
                "{kw} should not be a bare identifier"
            );
        }
    }

    #[test]
    fn non_identifiers() {
        assert!(!is_nickel_identifier(""));
        assert!(!is_nickel_identifier("1abc"));
        assert!(!is_nickel_identifier("foo-bar"));
        assert!(!is_nickel_identifier("foo bar"));
        assert!(!is_nickel_identifier("foo.bar"));
    }

    #[test]
    fn escape_string_basics() {
        assert_eq!(escape_nickel_string("hello"), "hello");
        assert_eq!(escape_nickel_string(r#"say "hi""#), r#"say \"hi\""#);
        assert_eq!(escape_nickel_string(r"a\b"), r"a\\b");
    }

    #[test]
    fn field_name_escaping() {
        assert_eq!(escape_field_name("foo"), "foo");
        assert_eq!(escape_field_name("type"), "\"type\"");
        assert_eq!(escape_field_name("foo-bar"), "\"foo-bar\"");
        assert_eq!(escape_field_name(""), "\"\"");
    }

    #[test]
    fn emit_key_bare() {
        let mut out = String::new();
        emit_key("column", &mut out);
        assert_eq!(out, "column");
    }

    #[test]
    fn emit_key_quoted() {
        let mut out = String::new();
        emit_key("type", &mut out);
        assert_eq!(out, "\"type\"");
    }
}
