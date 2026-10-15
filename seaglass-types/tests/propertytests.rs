#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use proptest::prelude::*;
const REGEX_PATTERN: &str = "\\d+";
const REGEX_DIGIT_PATTERN: &str = "\\d";

fn assert_semver_parse_ok(
    input: &str,
    result: &Result<seaglass_types::parsed::SemVer, seaglass_types::parsed::ParseError>,
) -> Result<(), proptest::test_runner::TestCaseError> {
    prop_assert!(
        result.is_ok(),
        "expected semver `{input}` to parse successfully"
    );
    Ok(())
}

fn assert_semver_json_ok(
    result: &Result<String, serde_json::Error>,
) -> Result<(), proptest::test_runner::TestCaseError> {
    prop_assert!(result.is_ok(), "expected semver serialization to succeed");
    Ok(())
}

fn assert_semver_from_json_ok(
    result: &Result<seaglass_types::parsed::SemVer, serde_json::Error>,
) -> Result<(), proptest::test_runner::TestCaseError> {
    prop_assert!(result.is_ok(), "expected semver deserialization to succeed");
    Ok(())
}

fn assert_column_ref_ok(
    input: &str,
    result: &Result<seaglass_types::parsed::ColumnRef, seaglass_types::parsed::ParseError>,
) -> Result<(), proptest::test_runner::TestCaseError> {
    prop_assert!(
        result.is_ok(),
        "expected column ref `{input}` to build successfully"
    );
    Ok(())
}

fn assert_regex_replace_ok(
    result: &Result<String, seaglass_types::regex_utils::RegexError>,
) -> Result<(), proptest::test_runner::TestCaseError> {
    prop_assert!(result.is_ok(), "expected regex replacement to succeed");
    Ok(())
}

fn assert_regex_extract_ok(
    result: &Result<Vec<String>, seaglass_types::regex_utils::RegexError>,
) -> Result<(), proptest::test_runner::TestCaseError> {
    prop_assert!(result.is_ok(), "expected regex extraction to succeed");
    Ok(())
}

// --- SemVer round-trip ---

proptest! {
    #[test]
    fn semver_display_parse_round_trip(major in 0u32..1000, minor in 0u32..1000) {
        let v = seaglass_types::parsed::SemVer::new(major, minor);
        let s = v.to_string();
        let parsed = s.parse::<seaglass_types::parsed::SemVer>();
        assert_semver_parse_ok(&s, &parsed)?;
        prop_assert_eq!(parsed.ok(), Some(v));
    }

    #[test]
    fn semver_three_part_round_trip(
        major in 0u32..1000,
        minor in 0u32..1000,
        patch in 0u32..1000,
    ) {
        let v = seaglass_types::parsed::SemVer::with_patch(major, minor, patch);
        let s = v.to_string();
        let parsed = s.parse::<seaglass_types::parsed::SemVer>();
        assert_semver_parse_ok(&s, &parsed)?;
        prop_assert_eq!(parsed.ok(), Some(v));
    }

    #[test]
    fn semver_serde_round_trip(major in 0u32..100, minor in 0u32..100) {
        let v = seaglass_types::parsed::SemVer::new(major, minor);
        let json = serde_json::to_string(&v);
        assert_semver_json_ok(&json)?;
        let json = match json {
            Ok(json) => json,
            Err(_) => return Ok(()),
        };
        let deserialized: Result<seaglass_types::parsed::SemVer, _> = serde_json::from_str(&json);
        assert_semver_from_json_ok(&deserialized)?;
        prop_assert_eq!(deserialized.ok(), Some(v));
    }
}

// --- ColumnRef ---

proptest! {
    #[test]
    fn column_ref_nonempty_succeeds(s in "[a-zA-Z_][a-zA-Z0-9_]{0,20}") {
        let column_ref = seaglass_types::parsed::ColumnRef::new(&s);
        assert_column_ref_ok(&s, &column_ref)?;
        let parsed_column_ref = column_ref.ok();
        prop_assert_eq!(parsed_column_ref.as_ref().map(seaglass_types::parsed::ColumnRef::as_str), Some(s.trim()));
    }

    #[test]
    fn column_ref_rejects_empty(s in "\\s*") {
        prop_assert!(seaglass_types::parsed::ColumnRef::new(&s).is_err());
    }
}

// --- Regex utils ---

proptest! {
    #[test]
    fn validate_pattern_agrees_with_compile(pattern in "[a-z.+*?]{1,10}") {
        let validated = seaglass_types::regex_utils::validate_pattern(&pattern);
        let compiled = seaglass_types::regex_utils::compile_user_regex(&pattern);
        prop_assert_eq!(validated.is_ok(), compiled.is_ok());
    }

    #[test]
    fn replace_all_preserves_non_matching(
        value in "[a-z]{5,15}",
        replacement in "[A-Z]{1,5}",
    ) {
        let result = seaglass_types::regex_utils::replace_all(seaglass_types::regex_utils::PatternReplacementInput {
            value: &value,
            pattern: REGEX_PATTERN,
            replacement: &replacement,
        });
        assert_regex_replace_ok(&result)?;
        prop_assert_eq!(result.ok(), Some(value));
    }

    #[test]
    fn extract_all_matches_count(s in "[a-z]{3}[0-9][a-z]{3}[0-9][a-z]{3}") {
        let matches = seaglass_types::regex_utils::extract_all_matches(seaglass_types::regex_utils::PatternInput {
            value: &s,
            pattern: REGEX_DIGIT_PATTERN,
        });
        assert_regex_extract_ok(&matches)?;
        prop_assert_eq!(matches.ok().map(|matches| matches.len()), Some(2));
    }
}
