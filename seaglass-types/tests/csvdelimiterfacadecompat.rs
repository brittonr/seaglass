#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
const SEMICOLON_TEXT: &str = "semicolon";
const SEMICOLON_DISPLAY: &str = "Semicolon (;)";
const INVALID_NAME: &str = "not-a-delimiter";
const INVALID_CHARACTER: &str = "\n";
const CSV_DELIMITER_FACADE_SOURCE: &str = include_str!("../src/csv/delimiter.rs");
const TYPES_ROOT_SOURCE: &str = include_str!("../src/lib.rs");
const OWNER_REEXPORT: &str = "pub use seaglass_data_io::formats::CsvDelimiter;";

#[test]
fn csv_delimiter_facade_stays_reexport_only() {
    let implementation_lines: Vec<&str> = CSV_DELIMITER_FACADE_SOURCE
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("//"))
        .collect();

    assert_eq!(implementation_lines, vec![OWNER_REEXPORT]);
    assert!(TYPES_ROOT_SOURCE.contains("seaglass_data_io::formats::CsvDelimiter"));
}

#[test]
fn legacy_delimiter_facade_is_owner_type() {
    let owner = seaglass_data_io::formats::CsvDelimiter::Semicolon;
    let legacy = owner_to_legacy(owner.clone());

    assert_eq!(
        legacy,
        seaglass_types::csv_delimiter::CsvDelimiter::Semicolon
    );
    assert_eq!(legacy.as_byte(), b';');
    assert_eq!(legacy.display_name(), SEMICOLON_DISPLAY);
}

#[test]
fn owner_and_legacy_parse_successfully() {
    let Ok(owner) = seaglass_data_io::formats::CsvDelimiter::from_string(SEMICOLON_TEXT) else {
        assert!(false, "owner delimiter should parse semicolon");
        return;
    };
    let Ok(legacy) = seaglass_types::csv_delimiter::CsvDelimiter::from_string(SEMICOLON_TEXT)
    else {
        assert!(false, "legacy delimiter should parse semicolon");
        return;
    };

    assert_eq!(owner, seaglass_data_io::formats::CsvDelimiter::Semicolon);
    assert_eq!(legacy, owner);
}

#[test]
fn owner_and_legacy_reject_invalid_names() {
    let owner_error = seaglass_data_io::formats::CsvDelimiter::from_string(INVALID_NAME)
        .expect_err("owner delimiter should reject unknown names");
    let legacy_error = seaglass_types::csv_delimiter::CsvDelimiter::from_string(INVALID_NAME)
        .expect_err("legacy delimiter should reject unknown names");

    assert_eq!(legacy_error, owner_error);
    assert!(legacy_error.contains(INVALID_NAME));
}

#[test]
fn owner_and_legacy_reject_invalid_characters() {
    let owner_error =
        seaglass_data_io::formats::CsvDelimiter::from_string_common(INVALID_CHARACTER)
            .expect_err("owner delimiter should reject newlines");
    let legacy_error =
        seaglass_types::csv_delimiter::CsvDelimiter::from_string_common(INVALID_CHARACTER)
            .expect_err("legacy delimiter should reject newlines");

    assert_eq!(legacy_error, owner_error);
    assert!(legacy_error.contains("Invalid delimiter character"));
}

fn owner_to_legacy(
    delimiter: seaglass_data_io::formats::CsvDelimiter,
) -> seaglass_types::csv_delimiter::CsvDelimiter {
    delimiter
}
