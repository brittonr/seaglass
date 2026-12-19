#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use polars::prelude::*;
use seaglass_data_io::formats::CsvDelimiter;
use seaglass_pipeline::executor::data_format::*;
use seaglass_pipeline::executor::data_loading::{
    DataFormat, DataLoadConfig, DataLoader, PolarsDataLoader, load_json_from_bytes,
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
const ALICE_NAME: &str = "Alice";
const BOB_NAME: &str = "Bob";
const CHARLIE_NAME: &str = "Charlie";
const NYC_CITY: &str = "NYC";
const LA_CITY: &str = "LA";
const CHICAGO_CITY: &str = "Chicago";
const X_TEXT: &str = "x";
const Y_TEXT: &str = "y";
const Z_TEXT: &str = "z";
const JSON_ARRAY_OPEN: char = '[';
const JSON_ARRAY_CLOSE: char = ']';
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
        csv_delimiter: b',',
        excel_sheet_name: None,
        json_row_pointer: None,
        json_column_paths: None,
        xml_row_path: None,
        xml_column_paths: None,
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
    let mut dataframe = df!(
        " =header" => ["=SUM(1,2)", "benign"],
        "-age" => [-3_i32, 4_i32]
    )
    .expect("CSV frame");
    let Some(output_path) =
        output_path::authority_from_path_or_return(&path, "csv output path should be relative")
    else {
        return;
    };
    let exported = write_csv_file(&mut dataframe, &output_path).expect("CSV file should write");
    assert_eq!(
        exported.csv_formula_policy,
        Some(seaglass_platform_core::download::payload::CsvFormulaPolicy::Escape)
    );
    let mut reader = csv::Reader::from_path(&path).expect("CSV file should open");
    assert_eq!(
        reader.headers().expect("CSV headers"),
        &csv::StringRecord::from(vec!["' =header", "'-age"])
    );
    assert_eq!(
        dataframe
            .get_column_names()
            .iter()
            .map(|name| name.as_str())
            .collect::<Vec<_>>(),
        vec![" =header", "-age"]
    );
    let rows = reader
        .records()
        .collect::<Result<Vec<_>, _>>()
        .expect("CSV file should decode");
    assert_eq!(rows[0].get(0), Some("'=SUM(1,2)"));
    assert_eq!(rows[0].get(1), Some("-3"));
    assert_eq!(rows[1].get(0), Some("benign"));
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
fn native_json_sink_shape_follows_output_extension() {
    let Some(dir) = temp_dir_or_return("JSON shape tempdir should build") else {
        return;
    };
    for (extension, lines) in [("json", false), ("jsonl", true), ("ndjson", true)] {
        let path = dir.path().join(format!("shape.{extension}"));
        let output_path = output_path::authority_from_path_or_return(&path, "relative JSON output")
            .expect("relative output path should validate");
        let mut frame = df!("name" => ["alice", "bob"], "count" => [1i64, 2i64])
            .expect("source frame should build");
        write_dataframe_to_file(&mut frame, DataFrameWriteTarget::new(&output_path, "json"))
            .expect("pipeline JSON sink should write");
        let bytes = fs::read(&path).expect("JSON output should be readable");
        if lines {
            let records: Vec<_> = bytes
                .split(|byte| *byte == b'\n')
                .filter(|line| !line.is_empty())
                .collect();
            assert_eq!(records.len(), 2, "one JSON object per row in {extension}");
            for record in records {
                let value: serde_json::Value =
                    serde_json::from_slice(record).expect("valid JSON row");
                assert!(value.is_object(), "{extension} row must be an object");
            }
        } else {
            let value: serde_json::Value =
                serde_json::from_slice(&bytes).expect("valid JSON document");
            assert!(value.is_array(), ".json must remain a JSON array");
        }
        let read_back = load_json_from_bytes(&bytes).expect("JSON sink bytes should import");
        assert_eq!(read_back.height(), 2);
        assert_eq!(
            read_back.column("name").unwrap().str().unwrap().get(1),
            Some("bob")
        );
    }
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
fn dataframe_to_csv_with_delimiter_uses_explicit_separator() {
    let Some(mut dataframe) = single_row_name_age_dataframe() else {
        return;
    };
    let Some(csv_export) = ok_or_return(
        dataframe_to_csv_with_delimiter(&mut dataframe, CsvDelimiter::Semicolon),
        "name-age dataframe should serialize with semicolon delimiter",
    ) else {
        return;
    };
    assert_eq!(
        csv_export.csv_formula_policy,
        Some(seaglass_platform_core::download::payload::CsvFormulaPolicy::Escape)
    );
    let row = csv::ReaderBuilder::new()
        .delimiter(b';')
        .from_reader(csv_export.content.as_bytes())
        .records()
        .next()
        .expect("single row")
        .expect("semicolon CSV should decode");
    assert_eq!(row.get(0), Some(ALICE_NAME));
    assert_eq!(row.get(1), Some("30"));
}

#[test]
fn xml_export_preserves_string_cells_and_nulls() {
    let mut dataframe = df!(
        "z_text" => [Some("é<&'\"\r\n🦀"), Some("]]> &#13;"), None],
        "a_empty" => [Some(""), None, Some("last")],
    )
    .expect("XML source dataframe should build");
    let xml = dataframe_to_xml(&mut dataframe).expect("XML should export");
    let restored = seaglass_data_io::markup::read_generated_xml_to_dataframe(&xml)
        .expect("native XML output should be readable as a generated dataset");

    assert!(restored.equals_missing(&dataframe));
}

#[test]
fn xml_sink_rejects_forbidden_text_before_publication() {
    let directory = temp_dir_or_return("XML sink directory should build")
        .expect("XML sink directory should be available");
    let target = directory.path().join("invalid.xml");
    let authority = output_path::authority_from_path_or_return(
        &target,
        "XML target should be contained in the output root",
    )
    .expect("XML target should have output authority");
    for character in ['\0', '\u{b}', '\u{fffe}', '\u{ffff}'] {
        let mut dataframe = df!("value" => [format!("é<&\r{character}tail")])
            .expect("invalid XML text is still a valid dataframe string");
        let result = write_dataframe_to_file(
            &mut dataframe,
            DataFrameWriteTarget::new(&authority, "xml"),
        );

        assert!(result.is_err(), "XML 1.0 must reject {character:?}");
        assert!(!target.exists(), "rejected XML must not be published");
    }
}

#[test]
fn xml_export_renders_typed_scalars_as_nullable_strings() {
    let mut dataframe = df!(
        "flag" => [Some(true), None],
        "integer" => [i64::MIN, i64::MAX],
        "float" => [0.1_f32, -0.0_f32],
    )
    .expect("typed XML source dataframe should build");
    let expected = df!(
        "flag" => [Some("true"), None],
        "integer" => ["-9223372036854775808", "9223372036854775807"],
        "float" => ["0.1", "-0"],
    )
    .expect("expected XML string dataframe should build");
    let xml = dataframe_to_xml(&mut dataframe).expect("typed XML should export");
    let restored = seaglass_data_io::markup::read_generated_xml_to_dataframe(&xml)
        .expect("typed native XML output should be readable as strings");

    assert!(restored.equals_missing(&expected));
}
