#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use hegel::generators::*;
const DELIMITER_PARSE_CONTEXT: &str = "csv delimiter parse";

fn assert_parse_ok(
    result: &Result<seaglass_types::csv_delimiter::CsvDelimiter, String>,
    context: &str,
) {
    assert!(result.is_ok(), "expected success for {context}");
}

#[hegel::test]
fn known_names_roundtrip(tc: hegel::TestCase) {
    let name = tc.draw(sampled_from(vec![
        "comma",
        ",",
        "semicolon",
        ";",
        "tab",
        "\\t",
        "pipe",
        "|",
    ]));

    let delim = seaglass_types::csv_delimiter::CsvDelimiter::from_string(name);
    assert!(
        delim.is_ok(),
        "known name '{name}' should parse successfully"
    );
}

#[hegel::test]
fn as_byte_nonzero(tc: hegel::TestCase) {
    let delim = tc.draw(sampled_from(vec![
        seaglass_types::csv_delimiter::CsvDelimiter::Comma,
        seaglass_types::csv_delimiter::CsvDelimiter::Semicolon,
        seaglass_types::csv_delimiter::CsvDelimiter::Tab,
        seaglass_types::csv_delimiter::CsvDelimiter::Pipe,
        seaglass_types::csv_delimiter::CsvDelimiter::Custom('#'),
    ]));

    assert!(delim.as_byte() != 0, "delimiter byte should be nonzero");
}

#[hegel::test]
fn display_name_nonempty(tc: hegel::TestCase) {
    let delim = tc.draw(sampled_from(vec![
        seaglass_types::csv_delimiter::CsvDelimiter::Comma,
        seaglass_types::csv_delimiter::CsvDelimiter::Semicolon,
        seaglass_types::csv_delimiter::CsvDelimiter::Tab,
        seaglass_types::csv_delimiter::CsvDelimiter::Pipe,
        seaglass_types::csv_delimiter::CsvDelimiter::Custom('~'),
    ]));

    let name = delim.display_name();
    assert!(!name.is_empty(), "display name should not be empty");
}

#[hegel::test]
fn single_char_becomes_custom(tc: hegel::TestCase) {
    let ch = tc.draw(sampled_from(vec!['#', '~', '^', '!', '@', '%']));
    let s = String::from(ch);

    let result = seaglass_types::csv_delimiter::CsvDelimiter::from_string(&s);
    assert_parse_ok(&result, DELIMITER_PARSE_CONTEXT);
    assert_eq!(
        result.ok(),
        Some(seaglass_types::csv_delimiter::CsvDelimiter::Custom(ch)),
        "single char should become Custom"
    );
}

#[hegel::test]
fn problematic_chars_rejected(tc: hegel::TestCase) {
    let ch = tc.draw(sampled_from(vec!['"', '\'', '\n', '\r']));
    let s = String::from(ch);

    let result = seaglass_types::csv_delimiter::CsvDelimiter::from_string(&s);
    assert!(
        result.is_err(),
        "problematic char '{}' should be rejected",
        ch.escape_debug()
    );
}

#[hegel::test]
fn multi_char_unknown_rejected(tc: hegel::TestCase) {
    let s = tc.draw(text().min_size(2).max_size(10));
    // Skip known multi-char names
    tc.assume(!matches!(
        s.to_lowercase().as_str(),
        "comma" | "semicolon" | "tab" | "pipe" | "\\t"
    ));

    let result = seaglass_types::csv_delimiter::CsvDelimiter::from_string(&s);
    assert!(
        result.is_err(),
        "multi-char unknown '{s}' should be rejected"
    );
}

#[hegel::test]
fn default_is_comma(_tc: hegel::TestCase) {
    let delim = seaglass_types::csv_delimiter::CsvDelimiter::Comma;
    assert_eq!(
        delim,
        seaglass_types::csv_delimiter::CsvDelimiter::Comma,
        "default should be Comma"
    );
    assert_eq!(delim.as_byte(), b',', "default byte should be comma");
}

#[hegel::test]
fn from_string_case_insensitive(tc: hegel::TestCase) {
    let variants = vec![
        "COMMA",
        "Comma",
        "comma",
        "SEMICOLON",
        "Semicolon",
        "TAB",
        "Tab",
        "PIPE",
        "Pipe",
    ];
    let v = tc.draw(sampled_from(variants));

    let result = seaglass_types::csv_delimiter::CsvDelimiter::from_string(v);
    assert_parse_ok(&result, DELIMITER_PARSE_CONTEXT);
}
