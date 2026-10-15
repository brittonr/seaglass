#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::numeric_units,
        reason = "data I/O split test uses fixture row counts and delimiter names"
    )
)]
use polars::prelude::DataType;
const CSV_CONTENT: &str = "name,score\nAlice,42\n";
const MALFORMED_CSV_CONTENT: &str = "name,score\nAlice,42,extra\n";
const HEADERLESS_CSV_CONTENT: &str = "Alice,42\nBob,99\n";
const MIXED_INFERENCE_CSV_CONTENT: &str = "value\n1\ntext\n";
const EMPTY_CSV_CONTENT: &str = "";
const EXCEL_FIXTURE: &[u8] = include_bytes!("../fixtures/simple.xlsx");
const SCORE_COLUMN: &str = "score";
const MIXED_VALUE_COLUMN: &str = "value";
const EXPECTED_ROW_COUNT: usize = 1;
const HEADERLESS_ROW_COUNT: usize = 2;
const EXPECTED_COLUMN_COUNT: usize = 2;
const INVALID_DELIMITER: u8 = b'\n';
const DEFAULT_DELIMITER: u8 = b',';
const DEFAULT_QUOTE: Option<u8> = Some(b'"');
const DEFAULT_SCHEMA_INFERENCE_ROWS: Option<usize> = Some(1_000);
const SINGLE_SCHEMA_INFERENCE_ROW: Option<usize> = Some(1);
const DEFAULT_TYPE_CONFIDENCE_THRESHOLD: f32 = 0.7;
const HEADERLESS_COLUMN_ZERO: &str = "column_0";
const HEADERLESS_COLUMN_ONE: &str = "column_1";

fn csv_config_with(
    truncate_ragged_lines: bool,
    separator_byte: u8,
) -> seaglass_data_io::csv::CsvConfig {
    seaglass_data_io::csv::CsvConfig {
        separator_byte,
        quote_char: DEFAULT_QUOTE,
        has_header: true,
        null_values: vec![String::new()],
        truncate_ragged_lines,
        schema_inference_rows: DEFAULT_SCHEMA_INFERENCE_ROWS,
        try_parse_dates: true,
        comment_prefix: None,
        enable_type_inference: false,
        type_inference_rows: None,
        type_confidence_threshold: DEFAULT_TYPE_CONFIDENCE_THRESHOLD,
    }
}

#[test]
fn csv_parser_reads_simple_data() -> Result<(), Box<dyn std::error::Error>> {
    let dataframe = seaglass_data_io::csv::read_csv_to_dataframe(CSV_CONTENT)?;

    assert_eq!(dataframe.height(), EXPECTED_ROW_COUNT);
    assert_eq!(dataframe.width(), EXPECTED_COLUMN_COUNT);
    assert!(dataframe.column(SCORE_COLUMN).is_ok());
    Ok(())
}

#[test]
fn headerless_csv_uses_zero_based_generated_column_names() -> Result<(), Box<dyn std::error::Error>>
{
    let mut config = csv_config_with(true, DEFAULT_DELIMITER);
    config.has_header = false;
    config.try_parse_dates = false;

    let dataframe =
        seaglass_data_io::csv::read_csv_to_dataframe_with_config(HEADERLESS_CSV_CONTENT, &config)?;

    assert_eq!(dataframe.height(), HEADERLESS_ROW_COUNT);
    assert_eq!(
        dataframe.get_column_names(),
        &[HEADERLESS_COLUMN_ZERO, HEADERLESS_COLUMN_ONE]
    );
    Ok(())
}

#[test]
fn empty_csv_input_fails_closed() {
    let result = seaglass_data_io::csv::read_csv_to_dataframe(EMPTY_CSV_CONTENT);

    assert!(result.is_err());
}

#[test]
fn schema_inference_row_limit_is_applied() {
    let mut config = csv_config_with(false, DEFAULT_DELIMITER);
    config.schema_inference_rows = SINGLE_SCHEMA_INFERENCE_ROW;
    config.try_parse_dates = false;

    let result = seaglass_data_io::csv::read_csv_to_dataframe_with_config(
        MIXED_INFERENCE_CSV_CONTENT,
        &config,
    );

    assert!(result.is_err());
}

#[test]
fn full_schema_inference_accepts_mixed_values_as_text() -> Result<(), Box<dyn std::error::Error>> {
    let mut config = csv_config_with(false, DEFAULT_DELIMITER);
    config.schema_inference_rows = None;
    config.try_parse_dates = false;

    let dataframe = seaglass_data_io::csv::read_csv_to_dataframe_with_config(
        MIXED_INFERENCE_CSV_CONTENT,
        &config,
    )?;

    assert_eq!(
        dataframe.column(MIXED_VALUE_COLUMN)?.dtype(),
        &DataType::String
    );
    Ok(())
}

#[test]
fn excel_buffer_reader_reads_simple_workbook() -> Result<(), Box<dyn std::error::Error>> {
    let dataframe = seaglass_data_io::excel::read_excel_from_buffer(EXCEL_FIXTURE)?;

    assert_eq!(dataframe.height(), EXPECTED_ROW_COUNT);
    assert_eq!(dataframe.width(), EXPECTED_COLUMN_COUNT);
    assert!(dataframe.column(SCORE_COLUMN).is_ok());
    Ok(())
}

#[test]
fn data_format_detection_identifies_csv() -> Result<(), Box<dyn std::error::Error>> {
    let format = seaglass_data_io::file_formats::FileFormat::from_filename("scores.csv")?;

    assert_eq!(format, seaglass_data_io::file_formats::FileFormat::Csv);
    Ok(())
}

#[test]
fn malformed_csv_returns_error_when_ragged_lines_are_strict() {
    let config = csv_config_with(false, DEFAULT_DELIMITER);

    let result =
        seaglass_data_io::csv::read_csv_to_dataframe_with_config(MALFORMED_CSV_CONTENT, &config);

    assert!(result.is_err());
}

#[test]
fn unsupported_data_extension_returns_error() {
    let result = seaglass_data_io::file_formats::FileFormat::from_filename("scores.unknown");

    assert!(result.is_err());
}

#[test]
fn unsafe_relative_path_returns_error() {
    let result = seaglass_data_io::path_utils::safe_join("/tmp/seaglass", "../escape.csv");

    assert!(result.is_err());
}

#[test]
fn invalid_delimiter_config_returns_error() {
    let config = csv_config_with(true, INVALID_DELIMITER);

    let result = seaglass_data_io::csv::validate_csv_config(&config);

    assert!(result.is_err());
}

#[test]
fn sink_owner_delimiter_accepts_named_pipe() {
    let result = seaglass_data_io::sink::CsvDelimiter::from_string("pipe");
    let Ok(delimiter) = result else {
        assert!(false, "named pipe separator_byte should be accepted");
        return;
    };

    assert_eq!(delimiter, seaglass_data_io::sink::CsvDelimiter::Pipe);
}

#[test]
fn sink_owner_delimiter_rejects_newline() {
    let result = seaglass_data_io::sink::CsvDelimiter::from_string("\n");

    assert!(result.is_err());
}
