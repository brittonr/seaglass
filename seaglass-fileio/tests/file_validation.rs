#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use std::fmt::Debug;

use seaglass_fileio::file_validation::*;

fn ok_or_return<T, E>(result: Result<T, E>, context: &str) -> Option<T>
where
    E: Debug,
{
    match result {
        Ok(value) => Some(value),
        Err(error) => {
            assert!(false, "{context}: {error:?}");
            None
        }
    }
}

// --- validate_file_extension ---

#[test]
fn extension_csv() {
    let Some(file_type) = ok_or_return(
        validate_file_extension("data.csv"),
        "validate csv extension",
    ) else {
        return;
    };
    assert_eq!(file_type, FileType::Csv);
}

#[test]
fn extension_json() {
    let Some(file_type) = ok_or_return(
        validate_file_extension("data.json"),
        "validate json extension",
    ) else {
        return;
    };
    assert_eq!(file_type, FileType::Json);
}

#[test]
fn extension_parquet() {
    let Some(file_type) = ok_or_return(
        validate_file_extension("data.parquet"),
        "validate parquet extension",
    ) else {
        return;
    };
    assert_eq!(file_type, FileType::Parquet);
}

#[test]
fn extension_xlsx() {
    let Some(file_type) = ok_or_return(
        validate_file_extension("sheet.xlsx"),
        "validate xlsx extension",
    ) else {
        return;
    };
    assert_eq!(file_type, FileType::Excel);
}

#[test]
fn extension_unknown_fails() {
    assert!(validate_file_extension("file.xyz").is_err());
}

#[test]
fn extension_missing_fails() {
    assert!(validate_file_extension("noext").is_err());
}

#[test]
fn extension_case_insensitive() {
    let Some(file_type) = ok_or_return(
        validate_file_extension("DATA.CSV"),
        "validate uppercase csv extension",
    ) else {
        return;
    };
    assert_eq!(file_type, FileType::Csv);
}

// --- validate_file_path ---

#[test]
fn path_empty_fails() {
    assert!(validate_file_path("").is_err());
    assert!(validate_file_path("   ").is_err());
}

#[test]
fn path_null_char_fails() {
    assert!(validate_file_path("bad\0path").is_err());
}

#[test]
fn path_too_long_fails() {
    let long = "a".repeat(300);
    assert!(validate_file_path(&long).is_err());
}

#[test]
fn path_valid_passes() {
    assert!(validate_file_path("/tmp/data.csv").is_ok());
}

// --- validate_file_size ---

#[test]
fn size_within_limit() {
    assert!(validate_file_size(FileSizeBytes(1024), FileSizeLimitMebibytes(1)).is_ok());
}

#[test]
fn size_exceeds_limit() {
    assert!(validate_file_size(FileSizeBytes(2_000_000), FileSizeLimitMebibytes(1)).is_err());
}

// --- format_file_error ---

#[test]
fn error_with_filename() {
    let msg = format_file_error("read failed", Some("data.csv"));
    assert!(msg.contains("data.csv"));
    assert!(msg.contains("read failed"));
}

#[test]
fn error_without_filename() {
    let msg = format_file_error("something broke", None);
    assert!(msg.contains("something broke"));
}

// --- get_file_display_name ---

#[test]
fn display_name_extracts_filename() {
    assert_eq!(get_file_display_name("/long/path/to/file.csv"), "file.csv");
}

#[test]
fn display_name_bare_filename() {
    assert_eq!(get_file_display_name("file.csv"), "file.csv");
}

// --- FileType methods ---

#[test]
fn file_type_extension() {
    assert_eq!(FileType::Csv.extension(), "csv");
    assert_eq!(FileType::Json.extension(), "json");
}

#[test]
fn file_type_mime() {
    assert_eq!(FileType::Csv.mime_type(), "text/csv");
    assert_eq!(FileType::Json.mime_type(), "application/json");
}
