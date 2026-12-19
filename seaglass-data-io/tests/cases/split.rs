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
fn csv_comments_require_the_full_ascii_prefix() -> Result<(), Box<dyn std::error::Error>> {
    let mut config = csv_config_with(false, DEFAULT_DELIMITER);
    config.comment_prefix = Some("//".into());
    let input = "// metadata,ignore\nkind,value\n/path,1\n// ignore,0\nkeep,2\n";
    let dataframe = seaglass_data_io::csv::read_csv_to_dataframe_with_config(input, &config)?;

    assert_eq!(dataframe.shape(), (2, 2));
    let kinds = dataframe.column("kind")?.str()?;
    let values = dataframe.column("value")?.i64()?;
    assert_eq!([kinds.get(0), kinds.get(1)], [Some("/path"), Some("keep")]);
    assert_eq!([values.get(0), values.get(1)], [Some(1), Some(2)]);
    Ok(())
}

#[test]
fn csv_unicode_comment_prefix_preserves_shared_leading_text()
-> Result<(), Box<dyn std::error::Error>> {
    let mut config = csv_config_with(false, DEFAULT_DELIMITER);
    config.comment_prefix = Some("é#".into());
    let input = "é# metadata,ignore\nkind,value\néclair,1\né# ignore,0\nkeep,2\n";
    let dataframe = seaglass_data_io::csv::read_csv_to_dataframe_with_config(input, &config)?;

    assert_eq!(dataframe.shape(), (2, 2));
    let kinds = dataframe.column("kind")?.str()?;
    let values = dataframe.column("value")?.i64()?;
    assert_eq!([kinds.get(0), kinds.get(1)], [Some("éclair"), Some("keep")]);
    assert_eq!([values.get(0), values.get(1)], [Some(1), Some(2)]);
    Ok(())
}

#[test]
fn empty_csv_comment_prefix_keeps_data_rows() -> Result<(), Box<dyn std::error::Error>> {
    let mut config = csv_config_with(false, DEFAULT_DELIMITER);
    config.comment_prefix = Some(String::new());
    let dataframe = seaglass_data_io::csv::read_csv_to_dataframe_with_config(CSV_CONTENT, &config)?;

    assert_eq!(
        dataframe.shape(),
        (EXPECTED_ROW_COUNT, EXPECTED_COLUMN_COUNT)
    );
    assert_eq!(dataframe.column("name")?.str()?.get(0), Some("Alice"));
    assert_eq!(dataframe.column(SCORE_COLUMN)?.i64()?.get(0), Some(42));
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
fn oversized_csv_schema_samples_preserve_mixed_values() -> Result<(), Box<dyn std::error::Error>> {
    let mut config = csv_config_with(false, DEFAULT_DELIMITER);
    config.schema_inference_rows = Some(usize::MAX);
    config.try_parse_dates = false;

    let dataframe = seaglass_data_io::csv::read_csv_to_dataframe_with_config(
        MIXED_INFERENCE_CSV_CONTENT,
        &config,
    )?;
    let values = dataframe.column(MIXED_VALUE_COLUMN)?.str()?;

    assert!(
        values
            .iter()
            .eq(MIXED_INFERENCE_CSV_CONTENT.lines().skip(1).map(Some))
    );
    Ok(())
}

#[test]
fn advanced_type_inference_preserves_text_beyond_early_numeric_rows()
-> Result<(), Box<dyn std::error::Error>> {
    for (numeric_rows, type_rows, trailing_date_rows) in [(50, Some(100), 400), (100, None, 0)] {
        let mut config = csv_config_with(false, DEFAULT_DELIMITER);
        config.schema_inference_rows = None;
        config.type_inference_rows = type_rows;
        config.enable_type_inference = true;
        config.try_parse_dates = false;
        let input = format!(
            "value\n{}{}{}",
            "00042\n".repeat(numeric_rows),
            "late\n".repeat(numeric_rows),
            "2026-10-27\n".repeat(trailing_date_rows)
        );

        let dataframe = seaglass_data_io::csv::read_csv_to_dataframe_with_config(&input, &config)?;
        let values = dataframe.column(MIXED_VALUE_COLUMN)?.str()?;

        assert!(
            values.iter().eq(input.lines().skip(1).map(Some)),
            "advanced inference must preserve all rows with sample limit {type_rows:?}"
        );
    }
    Ok(())
}

#[test]
fn advanced_csv_inference_rejects_lossy_numeric_casts() {
    let mut config = csv_config_with(false, DEFAULT_DELIMITER);
    config.schema_inference_rows = None;
    config.enable_type_inference = true;
    config.try_parse_dates = false;

    for (numeric, type_rows) in [("2", None), ("2.5", Some(7))] {
        config.type_inference_rows = type_rows;
        let input = format!(
            "value\n{}{}",
            format!("{numeric}\n").repeat(7),
            "sentinel-text\n".repeat(3)
        );

        assert!(
            seaglass_data_io::csv::read_csv_to_dataframe_with_config(&input, &config).is_err(),
            "numeric inference must reject unconvertible cells, including those beyond its sample"
        );
    }
}

#[test]
fn advanced_csv_inference_converts_boolean_vocabulary_and_preserves_nulls()
-> Result<(), Box<dyn std::error::Error>> {
    let mut config = csv_config_with(false, DEFAULT_DELIMITER);
    config.schema_inference_rows = None;
    config.enable_type_inference = true;
    config.try_parse_dates = false;
    config.null_values.push("NULL".to_owned());
    let input = "flag,row\n  YeS  ,1\nNO,2\nTrUe,3\nFaLsE,4\n1,5\n0,6\n,7\nNULL,8\n";

    let dataframe = seaglass_data_io::csv::read_csv_to_dataframe_with_config(input, &config)?;
    assert!(dataframe.column("flag")?.bool()?.iter().eq([
        Some(true),
        Some(false),
        Some(true),
        Some(false),
        Some(true),
        Some(false),
        None,
        None,
    ]));
    assert!(dataframe.column("row")?.i64()?.iter().eq((1..=8).map(Some)));
    Ok(())
}

#[test]
fn advanced_csv_inference_rejects_unrecognized_boolean_values() {
    let mut config = csv_config_with(false, DEFAULT_DELIMITER);
    config.schema_inference_rows = None;
    config.enable_type_inference = true;
    config.try_parse_dates = false;
    let input = format!("flag\n{}{}", "yes\n".repeat(7), "sentinel-text\n".repeat(3));

    for type_rows in [None, Some(7)] {
        config.type_inference_rows = type_rows;
        assert!(
            seaglass_data_io::csv::read_csv_to_dataframe_with_config(&input, &config).is_err(),
            "boolean inference must reject unrecognized values, including those beyond its sample"
        );
    }
}

#[test]
fn advanced_csv_inference_trims_selected_scalars_without_trimming_text()
-> Result<(), Box<dyn std::error::Error>> {
    let mut config = csv_config_with(false, DEFAULT_DELIMITER);
    config.schema_inference_rows = None;
    config.enable_type_inference = true;
    config.try_parse_dates = false;
    let input = concat!(
        "integer,float,date,datetime,label\n",
        "\" 2 \",\" 2.5 \",\" 1970-01-02 \",\" 1970-01-01T00:00:01.25 \",\" raw text \"\n",
        "\"\u{2003}-3\u{a0}\",\"\u{2003}-3.25\u{a0}\",\"\u{2003}1970-01-03\u{a0}\",",
        "\"\u{2003}1970-01-01T00:00:02.125\u{a0}\",\"\u{2003}保留\u{a0}\"\n",
        ",,,,tail\n",
    );

    let dataframe = seaglass_data_io::csv::read_csv_to_dataframe_with_config(input, &config)?;
    assert!(
        dataframe
            .column("integer")?
            .i64()?
            .iter()
            .eq([Some(2), Some(-3), None])
    );
    assert!(
        dataframe
            .column("float")?
            .f64()?
            .iter()
            .eq([Some(2.5), Some(-3.25), None])
    );
    assert_eq!(dataframe.column("date")?.dtype(), &DataType::Date);
    assert!(
        dataframe
            .column("date")?
            .cast(&DataType::Int32)?
            .i32()?
            .iter()
            .eq([Some(1), Some(2), None,])
    );
    assert_eq!(
        dataframe.column("datetime")?.dtype(),
        &DataType::Datetime(polars::prelude::TimeUnit::Microseconds, None)
    );
    assert!(
        dataframe
            .column("datetime")?
            .cast(&DataType::Int64)?
            .i64()?
            .iter()
            .eq([Some(1_250_000), Some(2_125_000), None,])
    );
    assert!(dataframe.column("label")?.str()?.iter().eq([
        Some(" raw text "),
        Some("\u{2003}保留\u{a0}"),
        Some("tail"),
    ]));
    Ok(())
}

#[test]
fn trimmed_scalar_casts_reject_invalid_and_nonnull_whitespace_values() {
    let mut config = csv_config_with(false, DEFAULT_DELIMITER);
    config.schema_inference_rows = None;
    config.enable_type_inference = true;
    config.try_parse_dates = false;
    for scalar in ["2", "2.5", "1970-01-01", "1970-01-01T00:00:01.25"] {
        for invalid in [" sentinel-text ", " \u{2003}\t "] {
            let input = format!(
                "value,identity\n{}\"{invalid}\",invalid\n",
                format!("\" {scalar} \",kept\n").repeat(7)
            );
            for type_rows in [None, Some(7)] {
                config.type_inference_rows = type_rows;
                assert!(
                    seaglass_data_io::csv::read_csv_to_dataframe_with_config(&input, &config)
                        .is_err(),
                    "trimming must not discard an unconvertible non-null value for {scalar}"
                );
            }
        }
    }
}

#[test]
fn advanced_csv_inference_preserves_nul_containing_text() -> Result<(), Box<dyn std::error::Error>>
{
    let mut config = csv_config_with(false, DEFAULT_DELIMITER);
    config.schema_inference_rows = None;
    config.enable_type_inference = true;
    config.try_parse_dates = false;
    let input = "value\n\"left\0right\"\n\0\nZoë\0雪\n";

    let dataframe = seaglass_data_io::csv::read_csv_to_dataframe_with_config(input, &config)?;
    let values = dataframe.column(MIXED_VALUE_COLUMN)?.str()?;

    assert!(
        values
            .iter()
            .eq([Some("left\0right"), Some("\0"), Some("Zoë\0雪")])
    );
    Ok(())
}

#[test]
fn advanced_csv_inference_preserves_datetime_prefixed_text()
-> Result<(), Box<dyn std::error::Error>> {
    let mut config = csv_config_with(false, DEFAULT_DELIMITER);
    config.schema_inference_rows = None;
    config.enable_type_inference = true;
    config.try_parse_dates = false;
    config.type_confidence_threshold = 1.0;
    for (datetime, text) in [
        ("2026-10-27T12:34:56", "2026-10-27T12:34:56invoice"),
        ("2026-10-27 12:34:56", "2026-10-27 12:34:56log"),
        ("10/27/2026 12:34:56", "10/27/2026 12:34:56note"),
        ("27-10-2026 12:34:56", "27-10-2026 12:34:56\0tail"),
    ] {
        let input = format!("value\n{datetime}\n{text}\n");
        let dataframe = seaglass_data_io::csv::read_csv_to_dataframe_with_config(&input, &config)?;
        let values = dataframe.column(MIXED_VALUE_COLUMN)?.str()?;

        assert!(values.iter().eq([Some(datetime), Some(text)]));
    }
    Ok(())
}

#[test]
fn advanced_csv_inference_converts_complete_fractional_datetimes()
-> Result<(), Box<dyn std::error::Error>> {
    const FIRST_TIMESTAMP_MICROS: i64 = 1_250_000;
    const SECOND_TIMESTAMP_MICROS: i64 = 2_125_000;
    let mut config = csv_config_with(false, DEFAULT_DELIMITER);
    config.schema_inference_rows = None;
    config.enable_type_inference = true;
    config.try_parse_dates = false;
    let input = "value\n1970-01-01T00:00:01.25\n1970-01-01T00:00:02.125\n";

    let dataframe = seaglass_data_io::csv::read_csv_to_dataframe_with_config(input, &config)?;
    let micros = dataframe
        .column(MIXED_VALUE_COLUMN)?
        .cast(&DataType::Int64)?;

    assert!(
        micros
            .i64()?
            .iter()
            .eq([Some(FIRST_TIMESTAMP_MICROS), Some(SECOND_TIMESTAMP_MICROS)])
    );
    Ok(())
}

#[test]
fn advanced_csv_inference_preserves_unicode_date_digits_as_text()
-> Result<(), Box<dyn std::error::Error>> {
    let mut config = csv_config_with(false, DEFAULT_DELIMITER);
    config.schema_inference_rows = None;
    config.enable_type_inference = true;
    config.try_parse_dates = false;
    config.type_confidence_threshold = 1.0;
    for (ascii, text) in [
        ("2026-10-27", "٢٠٢٦-١٠-٢٧"),
        ("2026-10-27", "2026-１０-27"),
        ("2026-10-27T12:34:56", "2026-10-27T१२:34:56"),
        ("1970-01-01T00:00:01.125", "1970-01-01T00:00:01.١٢٥"),
        ("2026-10-27T12:34:56", "2026-10-27T12:34:56+٠٢:٠٠"),
    ] {
        let input = format!("value\n{ascii}\n{text}\n");
        let dataframe = seaglass_data_io::csv::read_csv_to_dataframe_with_config(&input, &config)?;
        let values = dataframe.column(MIXED_VALUE_COLUMN)?.str()?;

        assert!(values.iter().eq([Some(ascii), Some(text)]));
    }
    Ok(())
}

#[test]
fn advanced_csv_inference_converts_ascii_dates() -> Result<(), Box<dyn std::error::Error>> {
    const FIRST_DATE_DAYS: i64 = 1;
    const SECOND_DATE_DAYS: i64 = 2;
    let mut config = csv_config_with(false, DEFAULT_DELIMITER);
    config.schema_inference_rows = None;
    config.enable_type_inference = true;
    config.try_parse_dates = false;
    let input = "value\n1970-01-02\n1970-01-03\n";

    let dataframe = seaglass_data_io::csv::read_csv_to_dataframe_with_config(input, &config)?;
    let days = dataframe
        .column(MIXED_VALUE_COLUMN)?
        .cast(&DataType::Int64)?;

    assert!(
        days.i64()?
            .iter()
            .eq([Some(FIRST_DATE_DAYS), Some(SECOND_DATE_DAYS)])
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
fn validated_tab_delimiter_preserves_quoted_tsv_data() -> Result<(), Box<dyn std::error::Error>> {
    let config = csv_config_with(false, b'\t');
    seaglass_data_io::csv::validate_csv_config(&config)?;
    let input = "name\tnote\tscore\nAda\t\"red\tblue\"\t42\nGrace\tplain\t99\n";
    let dataframe = seaglass_data_io::csv::read_csv_to_dataframe_with_config(input, &config)?;

    assert_eq!(dataframe.shape(), (2, 3));
    assert_eq!(
        dataframe.get_column_names(),
        &["name", "note", SCORE_COLUMN]
    );
    let names = dataframe.column("name")?.str()?;
    let notes = dataframe.column("note")?.str()?;
    let scores = dataframe.column(SCORE_COLUMN)?.i64()?;
    assert_eq!([names.get(0), names.get(1)], [Some("Ada"), Some("Grace")]);
    assert_eq!(
        [notes.get(0), notes.get(1)],
        [Some("red\tblue"), Some("plain")]
    );
    assert_eq!([scores.get(0), scores.get(1)], [Some(42), Some(99)]);
    Ok(())
}

#[test]
fn invalid_delimiter_config_returns_error() {
    for separator_byte in [
        b'\0',
        INVALID_DELIMITER,
        b'\r',
        b'\x0b',
        b'\x1f',
        b'\x7f',
        b'\x80',
    ] {
        let config = csv_config_with(true, separator_byte);

        let result = seaglass_data_io::csv::validate_csv_config(&config);

        assert!(
            result.is_err(),
            "delimiter byte {separator_byte:#04x} must be rejected"
        );
    }
}

#[test]
fn non_finite_csv_type_confidence_returns_errors() {
    for threshold in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let mut config = csv_config_with(false, DEFAULT_DELIMITER);
        config.type_confidence_threshold = threshold;

        let result = seaglass_data_io::csv::validate_csv_config(&config);

        assert!(
            result.is_err(),
            "{threshold:?} must return a validation error"
        );
    }
}

#[test]
fn zero_csv_schema_inference_rows_returns_error() {
    let mut config = csv_config_with(false, DEFAULT_DELIMITER);
    config.schema_inference_rows = Some(0);

    let result = seaglass_data_io::csv::validate_csv_config(&config);

    assert!(result.is_err());
}

#[test]
fn configured_csv_reader_returns_errors_for_invalid_settings() {
    let invalid_configs = [
        seaglass_data_io::csv::CsvConfig {
            separator_byte: u8::MAX,
            ..csv_config_with(false, DEFAULT_DELIMITER)
        },
        seaglass_data_io::csv::CsvConfig {
            quote_char: Some(DEFAULT_DELIMITER),
            ..csv_config_with(false, DEFAULT_DELIMITER)
        },
        seaglass_data_io::csv::CsvConfig {
            type_confidence_threshold: f32::NAN,
            enable_type_inference: true,
            ..csv_config_with(false, DEFAULT_DELIMITER)
        },
        seaglass_data_io::csv::CsvConfig {
            schema_inference_rows: Some(0),
            ..csv_config_with(false, DEFAULT_DELIMITER)
        },
    ];

    for config in invalid_configs {
        let result = seaglass_data_io::csv::read_csv_to_dataframe_with_config(CSV_CONTENT, &config);

        assert!(
            matches!(result, Err(polars::prelude::PolarsError::ComputeError(_))),
            "invalid reader settings must return a compute error: {config:?}"
        );
    }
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

#[test]
fn sink_owner_delimiter_keeps_custom_character_case() {
    let result = seaglass_data_io::sink::CsvDelimiter::from_string("X");
    let Ok(delimiter) = result else {
        assert!(false, "a single custom character should be accepted");
        return;
    };

    assert_eq!(delimiter, seaglass_data_io::sink::CsvDelimiter::Custom('X'));
}
