#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use seaglass_types::regex_utils::*;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn ok_value<T, E: core::fmt::Display>(
    result: Result<T, E>,
    context: &str,
) -> Result<T, std::io::Error> {
    result.map_err(|error| std::io::Error::other(format!("{context}: {error}")))
}

fn assert_ok<T, E>(result: &Result<T, E>, context: &str) {
    assert!(result.is_ok(), "expected success for {context}");
}

// --- compile_user_regex ---

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "Rust test harness entry points cannot be const functions"
    )
)]
#[test]
fn compile_valid_pattern() {
    let result = compile_user_regex(r"\d+");
    assert_ok(&result, "compile valid pattern");
    let regex = match result {
        Ok(regex) => regex,
        Err(_) => return,
    };
    assert!(regex.is_match("123"));
    assert!(!regex.is_match("abc"));
}

#[test]
fn compile_invalid_pattern_returns_error() -> TestResult {
    let result = compile_user_regex("[invalid");
    assert!(result.is_err());
    let err = result
        .err()
        .ok_or_else(|| std::io::Error::other("expected invalid pattern to fail"))?;
    assert!(matches!(err, RegexError::CompilationError(_)));
    Ok(())
}

// --- validate_pattern ---

#[test]
fn validate_good_pattern_ok() {
    assert!(validate_pattern(r"^hello$").is_ok());
    assert!(compile_user_regex(r"^hello$").is_ok());
}

#[test]
fn validate_bad_pattern_err() -> TestResult {
    let err = validate_pattern(r"(unclosed")
        .err()
        .ok_or_else(|| std::io::Error::other("expected invalid pattern to fail validation"))?;
    assert!(matches!(err, RegexError::CompilationError(_)));
    assert!(format!("{err}").contains("unclosed"));
    Ok(())
}

// --- matches_pattern ---

#[test]
fn matches_pattern_positive() {
    let positive_result = matches_pattern(PatternInput {
        value: "hello",
        pattern: "^h",
    });
    assert_ok(&positive_result, "match positive pattern");
    assert_eq!(positive_result.ok(), Some(true));

    let negative_result = matches_pattern(PatternInput {
        value: "hello",
        pattern: "^z",
    });
    assert_ok(&negative_result, "match negative branch");
    assert_eq!(negative_result.ok(), Some(false));
}

#[test]
fn matches_pattern_negative() {
    let result = matches_pattern(PatternInput {
        value: "hello",
        pattern: "^z",
    });
    assert_ok(&result, "match negative pattern");
    assert_eq!(result.ok(), Some(false));
}

// --- extract_match ---

#[test]
fn extract_first_match() {
    let result = extract_match(PatternInput {
        value: "abc123def",
        pattern: r"\d+",
    });
    assert_ok(&result, "extract first match");
    assert_eq!(result.ok(), Some(Some("123".to_string())));
}

#[test]
fn extract_match_none() {
    let result = extract_match(PatternInput {
        value: "abcdef",
        pattern: r"\d+",
    });
    assert_ok(&result, "extract missing match");
    assert_eq!(result.ok(), Some(None));
}

// --- extract_all_matches ---

#[test]
fn extract_all_matches_multiple() {
    let result = extract_all_matches(PatternInput {
        value: "a1b2c3",
        pattern: r"\d",
    });
    assert_ok(&result, "extract all matches");
    assert_eq!(result.ok(), Some(vec!["1".into(), "2".into(), "3".into()]));
}

#[test]
fn extract_all_matches_empty() {
    let result = extract_all_matches(PatternInput {
        value: "abc",
        pattern: r"\d",
    });
    assert_ok(&result, "extract empty match set");
    assert_eq!(result.ok(), Some(Vec::<String>::new()));
}

// --- extract_groups ---

#[test]
fn extract_groups_captures() -> TestResult {
    let result = extract_groups(PatternInput {
        value: "2026-03-27",
        pattern: r"(\d{4})-(\d{2})-(\d{2})",
    });
    assert_ok(&result, "extract capture groups");
    let captured_groups = result
        .ok()
        .flatten()
        .ok_or_else(|| std::io::Error::other("expected capture groups for matching date"))?;
    assert_eq!(captured_groups, vec!["2026", "03", "27"]);
    assert_eq!(captured_groups.len(), 3);
    assert_eq!(captured_groups[1], "03");
    Ok(())
}

#[test]
fn extract_groups_no_match() {
    let result = extract_groups(PatternInput {
        value: "not-a-date",
        pattern: r"(\d{4})-(\d{2})-(\d{2})",
    });
    assert_ok(&result, "extract capture groups for non-match");
    assert_eq!(result.ok(), Some(None));
}

// --- replace_all ---

#[test]
fn replace_all_basic() {
    let result = replace_all(PatternReplacementInput {
        value: "foo bar foo",
        pattern: "foo",
        replacement: "baz",
    });
    assert_ok(&result, "replace literal matches");
    assert_eq!(result.ok().as_deref(), Some("baz bar baz"));
}

#[test]
fn replace_all_regex_pattern() {
    let result = replace_all(PatternReplacementInput {
        value: "abc123def456",
        pattern: r"\d+",
        replacement: "X",
    });
    assert_ok(&result, "replace regex matches");
    assert_eq!(result.ok().as_deref(), Some("abcXdefX"));
}

// --- predefined patterns ---

#[test]
fn predefined_email_exists() {
    let pattern = get_predefined_pattern("email");
    assert!(pattern.is_some());
}

#[test]
fn predefined_unknown_returns_none() {
    assert_eq!(get_predefined_pattern("nonexistent"), None);
}

#[test]
fn predefined_case_insensitive() {
    assert!(get_predefined_pattern("EMAIL").is_some());
    assert!(get_predefined_pattern("Email").is_some());
}

// --- validate_with_predefined ---

#[test]
fn validate_with_predefined_email() {
    let valid_result = validate_with_predefined(PredefinedPatternInput {
        value: "user@example.com",
        pattern_name: "email",
    });
    assert_ok(&valid_result, "validate predefined email");
    assert_eq!(valid_result.ok(), Some(true));

    let invalid_result = validate_with_predefined(PredefinedPatternInput {
        value: "not-an-email",
        pattern_name: "email",
    });
    assert_ok(&invalid_result, "validate invalid predefined email");
    assert_eq!(invalid_result.ok(), Some(false));
}

#[test]
fn validate_with_predefined_unknown_pattern() -> TestResult {
    let err = validate_with_predefined(PredefinedPatternInput {
        value: "value",
        pattern_name: "nonexistent",
    })
    .err()
    .ok_or_else(|| std::io::Error::other("expected unknown predefined pattern to fail"))?;
    assert!(matches!(err, RegexError::InvalidPattern(_)));
    assert!(format!("{err}").contains("nonexistent"));
    Ok(())
}

// --- compile_pattern with predefined shortcut ---

#[test]
fn compile_pattern_predefined_shortcut() -> TestResult {
    let re = ok_value(
        compile_pattern(":email"),
        "failed to compile predefined shortcut",
    )?;
    assert!(re.is_match("test@example.com"));
    assert!(!re.is_match("bad"));
    Ok(())
}

#[test]
fn compile_pattern_unknown_shortcut_uses_literal() -> TestResult {
    let re = ok_value(
        compile_pattern(":nonexistent"),
        "failed to compile unknown shortcut as literal",
    )?;
    assert!(re.is_match(":nonexistent"));
    assert!(!re.is_match("nonexistent"));
    Ok(())
}

#[path = "regexutils/predefined.rs"]
mod predefined;
