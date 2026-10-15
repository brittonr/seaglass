//! Functional core: CSV data parsing to DataFrame
use polars::prelude::*;

const MIN_CONFIDENCE: f32 = 0.0;
const MAX_CONFIDENCE: f32 = 1.0;
const LARGE_FILE_SCHEMA_INFERENCE_ROWS: usize = 10_000;
const STRICT_TYPE_CONFIDENCE_THRESHOLD: f32 = 0.8;
const ACCURATE_TYPE_CONFIDENCE_THRESHOLD: f32 = 0.6;

fn apply_zero_based_headerless_names(dataframe: &mut DataFrame) -> PolarsResult<()> {
    let names = (0..dataframe.width())
        .map(|index| format!("column_{index}"))
        .collect::<Vec<_>>();
    dataframe.set_column_names(&names)
}

/// Read CSV data to DataFrame with default configuration
pub fn read_csv_to_dataframe(csv_data: &str) -> Result<DataFrame, PolarsError> {
    let config = crate::csv::config::CsvConfig::default();
    let result = read_csv_to_dataframe_with_config(csv_data, &config)?;

    debug_assert!(
        result.width() > 0,
        "successful DataFrame should have at least one column"
    );
    Ok(result)
}

/// Read CSV data to DataFrame with specific delimiter
pub fn read_csv_to_dataframe_with_delimiter(
    csv_data: &str,
    separator_byte: u8,
) -> Result<DataFrame, PolarsError> {
    let config = crate::csv::config::CsvConfig {
        separator_byte,
        ..Default::default()
    };
    read_csv_to_dataframe_with_config(csv_data, &config)
}

/// Read CSV data with automatic format detection
pub fn read_csv_with_auto_detection(
    csv_data: &str,
) -> Result<(DataFrame, crate::csv::config::CsvDetectionResult), PolarsError> {
    let detection_result = crate::delimited::detection::detect_csv_format(csv_data);

    let config = crate::csv::config::CsvConfig {
        separator_byte: detection_result.separator_byte,
        quote_char: detection_result.quote_char,
        has_header: detection_result.has_header,
        ..Default::default()
    };

    let dataframe = read_csv_to_dataframe_with_config(csv_data, &config)?;

    debug_assert!(dataframe.width() > 0, "DataFrame should have columns");
    debug_assert_eq!(
        detection_result.columns_detected,
        dataframe.width(),
        "detected columns should match DataFrame width"
    );

    Ok((dataframe, detection_result))
}

/// Read CSV data to DataFrame with custom configuration
pub fn read_csv_to_dataframe_with_config(
    csv_data: &str,
    config: &crate::csv::config::CsvConfig,
) -> Result<DataFrame, PolarsError> {
    debug_assert!(
        config.separator_byte.is_ascii(),
        "delimiter should be ASCII"
    );

    let cursor = std::io::Cursor::new(csv_data.as_bytes());

    let mut parse_options = crate::delimited::defaults::csv_parse_options()
        .with_separator(config.separator_byte)
        .with_truncate_ragged_lines(config.truncate_ragged_lines);

    // Set quote character if specified
    if let Some(quote_char) = config.quote_char {
        parse_options = parse_options.with_quote_char(Some(quote_char));
    } else {
        parse_options = parse_options.with_quote_char(None);
    }

    // Set null values on parse options
    if !config.null_values.is_empty() {
        let null_values: Vec<PlSmallStr> = config
            .null_values
            .iter()
            .map(|s| s.as_str().into())
            .collect();
        parse_options = parse_options.with_null_values(Some(NullValues::AllColumns(null_values)));
    }

    // Set date parsing
    parse_options = parse_options.with_try_parse_dates(config.try_parse_dates);

    // Set comment prefix
    if let Some(ref comment_prefix) = config.comment_prefix {
        if let Some(first_char) = comment_prefix.chars().next() {
            parse_options =
                parse_options.with_comment_prefix(Some(CommentPrefix::Single(first_char as u8)));
        }
    }

    let reader = crate::delimited::defaults::csv_read_options()
        .with_parse_options(parse_options)
        .with_has_header(config.has_header)
        .with_infer_schema_length(config.schema_inference_rows)
        .into_reader_with_file_handle(cursor);

    // Read the DataFrame
    let mut dataframe = reader.finish()?;
    if !config.has_header {
        apply_zero_based_headerless_names(&mut dataframe)?;
    }

    // Apply type inference if enabled
    if config.enable_type_inference {
        dataframe =
            crate::delimited::conversion::apply_detected_types_to_dataframe(dataframe, config)?;
    }

    debug_assert!(
        dataframe.width() > 0,
        "DataFrame should have at least one column"
    );
    debug_assert!(
        !dataframe.get_column_names().is_empty(),
        "DataFrame should have column names"
    );

    Ok(dataframe)
}

/// Validate CSV configuration
pub fn validate_csv_config(
    config: &crate::csv::config::CsvConfig,
) -> Result<(), crate::errors::CsvConfigError> {
    debug_assert!(
        config.type_confidence_threshold.is_finite(),
        "confidence must be finite"
    );
    debug_assert!(
        config.schema_inference_rows.is_none_or(|rows| rows > 0),
        "schema inference rows should be non-zero when configured"
    );

    if !config.separator_byte.is_ascii() || config.separator_byte.is_ascii_control() {
        return Err(crate::errors::CsvConfigError::InvalidConfig(format!(
            "Invalid delimiter: {} (must be printable ASCII)",
            config.separator_byte
        )));
    }

    // Check quote character if specified
    if let Some(quote_char) = config.quote_char {
        if !quote_char.is_ascii() || quote_char.is_ascii_control() {
            return Err(crate::errors::CsvConfigError::InvalidConfig(format!(
                "Invalid quote character: {quote_char} (must be printable ASCII)"
            )));
        }

        // Quote character should not be the same as delimiter
        if quote_char == config.separator_byte {
            return Err(crate::errors::CsvConfigError::InvalidConfig(
                "Quote character cannot be the same as delimiter".to_string(),
            ));
        }
    }

    // Check confidence threshold
    if !(MIN_CONFIDENCE..=MAX_CONFIDENCE).contains(&config.type_confidence_threshold) {
        return Err(crate::errors::CsvConfigError::InvalidConfig(
            "Type confidence threshold must be between 0.0 and 1.0".to_string(),
        ));
    }

    // Check schema inference rows
    if let Some(rows) = config.schema_inference_rows {
        if rows == 0 {
            return Err(crate::errors::CsvConfigError::InvalidConfig(
                "Schema inference rows must be greater than 0".to_string(),
            ));
        }
    }

    Ok(())
}

/// Create optimized CSV configuration for large files
pub fn create_optimized_config_for_large_files() -> crate::csv::config::CsvConfig {
    crate::csv::config::CsvConfig {
        separator_byte: b',',
        quote_char: Some(b'"'),
        has_header: true,
        null_values: vec!["".to_string(), "NULL".to_string(), "null".to_string()],
        truncate_ragged_lines: true,
        schema_inference_rows: Some(LARGE_FILE_SCHEMA_INFERENCE_ROWS), // More rows for better inference
        try_parse_dates: false,                                        // Disable for performance
        comment_prefix: None,
        enable_type_inference: false, // Disable for performance
        type_inference_rows: None,
        type_confidence_threshold: STRICT_TYPE_CONFIDENCE_THRESHOLD, // Higher threshold for confidence
    }
}

/// Create configuration optimized for accuracy over performance
pub fn create_accuracy_optimized_config() -> crate::csv::config::CsvConfig {
    crate::csv::config::CsvConfig {
        separator_byte: b',',
        quote_char: Some(b'"'),
        has_header: true,
        null_values: vec![
            "".to_string(),
            "NULL".to_string(),
            "null".to_string(),
            "N/A".to_string(),
            "n/a".to_string(),
        ],
        truncate_ragged_lines: false, // Strict parsing
        schema_inference_rows: None,  // Analyze all rows
        try_parse_dates: true,
        comment_prefix: None,
        enable_type_inference: true,
        type_inference_rows: None, // Analyze all rows
        type_confidence_threshold: ACCURATE_TYPE_CONFIDENCE_THRESHOLD, // Lower threshold for better detection
    }
}
