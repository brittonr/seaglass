use super::*;

#[test]
fn expand_returns_actual_regex() {
    let expanded = expand_pattern(":email");
    assert!(expanded.contains('@'));
    assert_ne!(expanded, ":email");
}

#[test]
fn expand_regular_pattern_unchanged() {
    let pattern = r"\d+";
    assert_eq!(expand_pattern(pattern), pattern);
}

#[test]
fn iso_date_matches() -> TestResult {
    assert!(ok_value(
        matches_pattern(PatternInput {
            value: "2026-03-27",
            pattern: ":date",
        }),
        "failed to match iso date",
    )?);
    assert!(!ok_value(
        matches_pattern(PatternInput {
            value: "March 27, 2026",
            pattern: ":date",
        }),
        "failed to reject non-iso date",
    )?);
    Ok(())
}

#[test]
fn ipv4_matches() -> TestResult {
    assert!(ok_value(
        matches_pattern(PatternInput {
            value: "192.168.1.1",
            pattern: ":ipv4",
        }),
        "failed to match ipv4",
    )?);
    assert!(!ok_value(
        matches_pattern(PatternInput {
            value: "999.999.999.999",
            pattern: ":ipv4",
        }),
        "failed to reject invalid ipv4",
    )?);
    Ok(())
}

#[test]
fn identifier_matches() -> TestResult {
    assert!(ok_value(
        matches_pattern(PatternInput {
            value: "my_var_1",
            pattern: ":identifier",
        }),
        "failed to match identifier",
    )?);
    assert!(!ok_value(
        matches_pattern(PatternInput {
            value: "1invalid",
            pattern: ":identifier",
        }),
        "failed to reject invalid identifier",
    )?);
    Ok(())
}
