#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use polars::prelude::*;
use seaglass_data_io::formats::CsvDelimiter;
use seaglass_pipeline::executor::data_format::*;
use seaglass_pipeline::executor::data_loading::{
    load_json_from_bytes, DataFormat, DataLoadConfig, DataLoader, PolarsDataLoader,
};
#[path = "support/output_path.rs"]
mod output_path;
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

const CSV_FILE_NAME: &str = "test.csv";
const JSON_FILE_NAME: &str = "test.json";
const JSON_ARRAY_FILE_NAME: &str = "array.json";
const JSON_ROUNDTRIP_FILE_NAME: &str = "roundtrip.json";
const NAME_COLUMN: &str = "name";
const AGE_COLUMN: &str = "age";
const SCORE_COLUMN: &str = "score";
const CITY_COLUMN: &str = "city";
const POPULATION_COLUMN: &str = "pop";
const COLUMN_A: &str = "a";
const COLUMN_B: &str = "b";
const COLUMN_X: &str = "x";
const ALICE_NAME: &str = "Alice";
const BOB_NAME: &str = "Bob";
const CHARLIE_NAME: &str = "Charlie";
const NYC_CITY: &str = "NYC";
const LA_CITY: &str = "LA";
const CHICAGO_CITY: &str = "Chicago";
const X_TEXT: &str = "x";
const Y_TEXT: &str = "y";
const Z_TEXT: &str = "z";
const CSV_ALICE_TEXT: &str = "Alice";
const CSV_BOB_TEXT: &str = "Bob";
const JSON_ARRAY_OPEN: char = '[';
const JSON_ARRAY_CLOSE: char = ']';
const ROW_XML_TAG: &str = "<row>";
const XML_SPECIAL_INPUT: &str = "a < b & c > d";
const XML_SPECIAL_ESCAPED: &str = "a &lt; b &amp; c &gt; d";
const XML_PLAIN_TEXT: &str = "no special";
const NULL_TEXT: &str = "null";
const SEMICOLON_DELIMITER_TEXT: &str = ";";
const LEADING_WHITESPACE_JSON: &str = "  \n  [{\"x\": 1}]";
const EMPTY_JSON_ARRAY: &[u8] = b"[]";
const NDJSON_SAMPLE: &str = r#"{"name":"Alice","age":30}
{"name":"Bob","age":25}
"#;
const JSON_ARRAY_SAMPLE: &str = r#"[{"name":"Alice","age":30},{"name":"Bob","age":25}]"#;
const ALICE_AGE: i32 = 30;
const BOB_AGE: i32 = 25;
const CHARLIE_AGE: i32 = 40;
const SINGLE_AGE: i32 = 30;
const FIRST_I32: i32 = 1;
const SECOND_I32: i32 = 2;
const THIRD_I32: i32 = 3;
const SCORE_SAMPLE: f64 = 95.5;
const NYC_POPULATION: i64 = 8_000_000;
const LA_POPULATION: i64 = 4_000_000;
const CHICAGO_POPULATION: i64 = 2_700_000;
const EXPECTED_TWO_ROWS: usize = 2;
const EXPECTED_THREE_ROWS: usize = 3;
const EXPECTED_ONE_ROW: usize = 1;
const EXPECTED_ZERO_ROWS: usize = 0;
const EXPECTED_TWO_COLUMNS: usize = 2;

fn ok_or_return<T, E>(result: Result<T, E>, context: &str) -> Option<T> {
    assert!(result.is_ok(), "{context}");
    result.ok()
}

fn temp_dir_or_return(context: &str) -> Option<TempDir> {
    output_path::temp_dir_or_return(output_path::RelativeTempDir {
        prefix: "data-format-",
        context,
    })
}

fn read_string_or_return(path: &Path, context: &str) -> Option<String> {
    ok_or_return(fs::read_to_string(path), context)
}

fn json_load_config() -> DataLoadConfig {
    DataLoadConfig {
        format: DataFormat::Json,
        has_header: true,
        excel_sheet_name: None,
    }
}

fn csv_path(dir: &TempDir) -> PathBuf {
    dir.path().join(CSV_FILE_NAME)
}

fn json_path(dir: &TempDir) -> PathBuf {
    dir.path().join(JSON_FILE_NAME)
}

fn json_array_path(dir: &TempDir) -> PathBuf {
    dir.path().join(JSON_ARRAY_FILE_NAME)
}

fn roundtrip_json_path(dir: &TempDir) -> PathBuf {
    dir.path().join(JSON_ROUNDTRIP_FILE_NAME)
}

fn name_age_dataframe() -> Option<DataFrame> {
    ok_or_return(
        df!(
            NAME_COLUMN => &[ALICE_NAME, BOB_NAME],
            AGE_COLUMN => &[ALICE_AGE, BOB_AGE],
        ),
        "name-age dataframe should build",
    )
}

fn single_name_score_dataframe() -> Option<DataFrame> {
    ok_or_return(
        df!(
            NAME_COLUMN => &[ALICE_NAME],
            SCORE_COLUMN => &[SCORE_SAMPLE],
        ),
        "name-score dataframe should build",
    )
}

fn json_array_dataframe() -> Option<DataFrame> {
    ok_or_return(
        df!(
            NAME_COLUMN => &[ALICE_NAME, BOB_NAME, CHARLIE_NAME],
            AGE_COLUMN => &[ALICE_AGE, BOB_AGE, CHARLIE_AGE],
        ),
        "json-array dataframe should build",
    )
}

fn city_population_dataframe() -> Option<DataFrame> {
    ok_or_return(
        df!(
            CITY_COLUMN => &[NYC_CITY, LA_CITY, CHICAGO_CITY],
            POPULATION_COLUMN => &[NYC_POPULATION, LA_POPULATION, CHICAGO_POPULATION],
        ),
        "city-population dataframe should build",
    )
}

fn xyz_dataframe() -> Option<DataFrame> {
    ok_or_return(
        df!(
            COLUMN_A => &[FIRST_I32, SECOND_I32, THIRD_I32],
            COLUMN_B => &[X_TEXT, Y_TEXT, Z_TEXT],
        ),
        "xyz dataframe should build",
    )
}

fn single_x_dataframe() -> Option<DataFrame> {
    ok_or_return(
        df!(COLUMN_X => &[FIRST_I32, SECOND_I32, THIRD_I32]),
        "x dataframe should build",
    )
}

fn single_row_name_age_dataframe() -> Option<DataFrame> {
    ok_or_return(
        df!(
            NAME_COLUMN => &[ALICE_NAME],
            AGE_COLUMN => &[SINGLE_AGE],
        ),
        "single-row name-age dataframe should build",
    )
}

struct StringColumnRequest<'a> {
    dataframe: &'a DataFrame,
    column_name: &'a str,
    context: &'a str,
}

fn string_column_values(request: StringColumnRequest<'_>) -> Option<Vec<String>> {
    let column = ok_or_return(
        request.dataframe.column(request.column_name),
        request.context,
    )?;
    let strings = ok_or_return(column.str(), request.context)?;
    Some(strings.iter().flatten().map(str::to_string).collect())
}

#[test]
fn write_csv_and_read_back() {
    let Some(dir) = temp_dir_or_return("temp dir should build") else {
        return;
    };
    let path = csv_path(&dir);
    let Some(mut dataframe) = name_age_dataframe() else {
        return;
    };
    let Some(output_path) =
        output_path::authority_from_path_or_return(&path, "csv output path should be relative")
    else {
        return;
    };
    let write_result = write_csv_file(&mut dataframe, &output_path);
    assert!(write_result.is_ok(), "csv file should write");
    assert!(path.exists());
    let Some(content) = read_string_or_return(&path, "csv file should read") else {
        return;
    };
    assert!(content.contains(CSV_ALICE_TEXT));
    assert!(content.contains(CSV_BOB_TEXT));
}

#[test]
fn write_json_and_read_back() {
    let Some(dir) = temp_dir_or_return("temp dir should build") else {
        return;
    };
    let path = json_path(&dir);
    let Some(mut dataframe) = single_name_score_dataframe() else {
        return;
    };
    let Some(output_path) =
        output_path::authority_from_path_or_return(&path, "json output path should be relative")
    else {
        return;
    };
    let write_result = write_json_file(&mut dataframe, &output_path);
    assert!(write_result.is_ok(), "json file should write");
    assert!(path.exists());
    let Some(content) = read_string_or_return(&path, "json file should read") else {
        return;
    };
    assert!(content.contains(ALICE_NAME));
    let trimmed = content.trim();
    assert!(
        trimmed.starts_with(JSON_ARRAY_OPEN),
        "JSON output should be an array, got: {content}"
    );
}

#[test]
fn write_json_produces_valid_json_array() {
    let Some(dir) = temp_dir_or_return("temp dir should build") else {
        return;
    };
    let path = json_array_path(&dir);
    let Some(mut dataframe) = json_array_dataframe() else {
        return;
    };
    let Some(output_path) =
        output_path::authority_from_path_or_return(&path, "json output path should be relative")
    else {
        return;
    };
    let write_result = write_json_file(&mut dataframe, &output_path);
    assert!(write_result.is_ok(), "json array file should write");
    let Some(content) = read_string_or_return(&path, "json array file should read") else {
        return;
    };
    let trimmed = content.trim();
    assert!(
        trimmed.starts_with(JSON_ARRAY_OPEN),
        "Expected JSON array, got: {trimmed}"
    );
    assert!(
        trimmed.ends_with(JSON_ARRAY_CLOSE),
        "Expected JSON array, got: {trimmed}"
    );
}

#[test]
fn json_roundtrip_write_then_read() {
    let Some(mut dataframe) = name_age_dataframe() else {
        return;
    };

    let Some(json_text) = ok_or_return(
        dataframe_to_json(&mut dataframe),
        "json string should serialize",
    ) else {
        return;
    };
    let Some(read_dataframe) = ok_or_return(
        load_json_from_bytes(json_text.as_bytes()),
        "json bytes should roundtrip into dataframe",
    ) else {
        return;
    };
    assert_eq!(read_dataframe.height(), EXPECTED_TWO_ROWS);
    assert_eq!(read_dataframe.width(), EXPECTED_TWO_COLUMNS);

    let Some(names) = string_column_values(StringColumnRequest {
        dataframe: &read_dataframe,
        column_name: NAME_COLUMN,
        context: "roundtrip names should read",
    }) else {
        return;
    };
    assert_eq!(names, vec![ALICE_NAME.to_string(), BOB_NAME.to_string()]);
}

#[test]
fn json_roundtrip_via_file() {
    let Some(dir) = temp_dir_or_return("temp dir should build") else {
        return;
    };
    let path = roundtrip_json_path(&dir);
    let Some(mut dataframe) = city_population_dataframe() else {
        return;
    };

    let Some(output_path) =
        output_path::authority_from_path_or_return(&path, "json output path should be relative")
    else {
        return;
    };
    let write_result = write_json_file(&mut dataframe, &output_path);
    assert!(write_result.is_ok(), "roundtrip json file should write");

    let loader = PolarsDataLoader;
    let path_string = path.to_string_lossy().into_owned();
    let Some(read_dataframe) = ok_or_return(
        loader.load_data_from_path(&path_string, &json_load_config()),
        "roundtrip json file should load",
    ) else {
        return;
    };

    assert_eq!(read_dataframe.height(), EXPECTED_THREE_ROWS);
    assert_eq!(read_dataframe.width(), EXPECTED_TWO_COLUMNS);
}

#[test]
fn ndjson_read_autodetect() {
    let Some(dataframe) = ok_or_return(
        load_json_from_bytes(NDJSON_SAMPLE.as_bytes()),
        "ndjson sample should autodetect",
    ) else {
        return;
    };
    assert_eq!(dataframe.height(), EXPECTED_TWO_ROWS);
    assert_eq!(dataframe.width(), EXPECTED_TWO_COLUMNS);
}

#[test]
fn json_array_read_autodetect() {
    let Some(dataframe) = ok_or_return(
        load_json_from_bytes(JSON_ARRAY_SAMPLE.as_bytes()),
        "json array sample should autodetect",
    ) else {
        return;
    };
    assert_eq!(dataframe.height(), EXPECTED_TWO_ROWS);
    assert_eq!(dataframe.width(), EXPECTED_TWO_COLUMNS);
}

#[test]
fn json_read_with_leading_whitespace() {
    let Some(dataframe) = ok_or_return(
        load_json_from_bytes(LEADING_WHITESPACE_JSON.as_bytes()),
        "json with leading whitespace should load",
    ) else {
        return;
    };
    assert_eq!(dataframe.height(), EXPECTED_ONE_ROW);
}

#[test]
fn json_read_empty_array() {
    let Some(dataframe) = ok_or_return(
        load_json_from_bytes(EMPTY_JSON_ARRAY),
        "empty json array should load",
    ) else {
        return;
    };
    assert_eq!(dataframe.height(), EXPECTED_ZERO_ROWS);
}

#[test]
fn dataframe_to_json_string_roundtrip() {
    let Some(mut dataframe) = xyz_dataframe() else {
        return;
    };

    let Some(json_text) = ok_or_return(
        dataframe_to_json(&mut dataframe),
        "xyz dataframe should serialize to json",
    ) else {
        return;
    };
    let Some(read_dataframe) = ok_or_return(
        load_json_from_bytes(json_text.as_bytes()),
        "xyz json should deserialize",
    ) else {
        return;
    };

    assert_eq!(read_dataframe.height(), EXPECTED_THREE_ROWS);
    assert_eq!(read_dataframe.width(), EXPECTED_TWO_COLUMNS);
}

#[test]
fn dataframe_to_csv_string() {
    let Some(mut dataframe) = single_x_dataframe() else {
        return;
    };
    let Some(csv_text) = ok_or_return(
        dataframe_to_csv(&mut dataframe),
        "x dataframe should serialize to csv",
    ) else {
        return;
    };
    assert!(csv_text.contains(COLUMN_X));
    assert!(csv_text.contains("1"));
    assert!(csv_text.contains("3"));
}

#[test]
fn dataframe_to_csv_with_delimiter_uses_explicit_separator() {
    let Some(mut dataframe) = single_row_name_age_dataframe() else {
        return;
    };
    let Some(csv_text) = ok_or_return(
        dataframe_to_csv_with_delimiter(&mut dataframe, CsvDelimiter::Semicolon),
        "name-age dataframe should serialize with semicolon delimiter",
    ) else {
        return;
    };

    assert!(csv_text.contains(NAME_COLUMN));
    assert!(csv_text.contains(SEMICOLON_DELIMITER_TEXT));
    assert!(!csv_text.contains(","));
}

#[test]
fn dataframe_to_xml_string() {
    let Some(mut dataframe) = single_row_name_age_dataframe() else {
        return;
    };
    let Some(xml_text) = ok_or_return(
        dataframe_to_xml(&mut dataframe),
        "single-row dataframe should serialize to xml",
    ) else {
        return;
    };
    assert!(xml_text.contains(ROW_XML_TAG));
    assert!(xml_text.contains(ALICE_NAME));
}

#[test]
fn escape_xml_text_special_chars() {
    assert_eq!(escape_xml_text(XML_SPECIAL_INPUT), XML_SPECIAL_ESCAPED);
    assert_eq!(escape_xml_text(XML_PLAIN_TEXT), XML_PLAIN_TEXT);
}

#[test]
fn format_xml_value_null() {
    let result = format_xml_value(AnyValue::Null);
    if !result.is_empty() {
        assert_eq!(result, NULL_TEXT);
    }
}
