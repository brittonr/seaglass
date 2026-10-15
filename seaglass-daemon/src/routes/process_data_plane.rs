//! Data-plane adapters for `POST /process`.
//!
//! The route handler owns Axum extraction, shared-state locking, counters, and
//! response construction. This module owns concrete byte parsing and DataFrame
//! serialization behind explicit request/result types with structured errors.

use seaglass_data_io::file_formats::FileFormat;
use seaglass_data_io::parquet::{
    read_parquet_bytes, write_parquet_bytes, ParquetByteError, ParquetReadOptions,
    ParquetWriteOptions,
};
use seaglass_data_io::services::file_operations::content_parser;
use seaglass_data_io::services::file_operations::csv_config::CsvProcessingConfig;
use seaglass_data_io::services::file_operations::FileExportService;

const DEFAULT_CSV_INFER_SCHEMA_ROW_COUNT: usize = 1_000;
const CSV_DELIMITER: u8 = b',';
const CSV_QUOTE: u8 = b'"';
const CSV_ENCODING: &str = "utf-8";
const CONTENT_TYPE_CSV: &str = "text/csv";
const CONTENT_TYPE_JSON: &str = "application/json";
const CONTENT_TYPE_PARQUET: &str = "application/octet-stream";

#[derive(Debug, Clone, Copy)]
pub struct ParseInputRequest<'a> {
    pub data: &'a [u8],
    pub format: FileFormat,
}

#[derive(Debug)]
pub struct ParsedInput {
    pub dataframe: polars::frame::DataFrame,
}

#[derive(Debug)]
pub struct SerializeOutputRequest<'a> {
    pub dataframe: &'a polars::frame::DataFrame,
    pub format: FileFormat,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutputPayload {
    Text {
        content_type: &'static str,
        body: String,
    },
    Bytes {
        content_type: &'static str,
        body: Vec<u8>,
    },
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ProcessDataPlaneError {
    #[error("data parsing failed: {reason}")]
    DataParsing { reason: String },
    #[error("serialization failed: {reason}")]
    Serialization { reason: String },
    #[error("unsupported process data-plane format: {format:?}")]
    UnsupportedFormat { format: FileFormat },
}

pub fn parse_input(request: ParseInputRequest<'_>) -> Result<ParsedInput, ProcessDataPlaneError> {
    let dataframe = match request.format {
        FileFormat::Csv => parse_csv(request.data)?,
        FileFormat::Json => parse_json(request.data)?,
        FileFormat::Parquet => parse_parquet(request.data)?,
        other => return Err(ProcessDataPlaneError::UnsupportedFormat { format: other }),
    };
    Ok(ParsedInput { dataframe })
}

pub fn serialize_output(
    request: SerializeOutputRequest<'_>,
) -> Result<OutputPayload, ProcessDataPlaneError> {
    debug_assert_eq!(
        request.dataframe.width(),
        request.dataframe.columns().len(),
        "DataFrame width must match column count"
    );

    match request.format {
        FileFormat::Csv => serialize_text(request.dataframe, FileFormat::Csv, CONTENT_TYPE_CSV),
        FileFormat::Json => serialize_text(request.dataframe, FileFormat::Json, CONTENT_TYPE_JSON),
        FileFormat::Parquet => serialize_parquet(request.dataframe),
        other => Err(ProcessDataPlaneError::UnsupportedFormat { format: other }),
    }
}

fn parse_csv(data: &[u8]) -> Result<polars::frame::DataFrame, ProcessDataPlaneError> {
    let content =
        std::str::from_utf8(data).map_err(|error| ProcessDataPlaneError::DataParsing {
            reason: format!("invalid UTF-8: {error}"),
        })?;
    let config = default_csv_processing_config();
    content_parser::parse_csv_from_string(content, &config).map_err(|error| {
        ProcessDataPlaneError::DataParsing {
            reason: error.to_string(),
        }
    })
}

fn parse_json(data: &[u8]) -> Result<polars::frame::DataFrame, ProcessDataPlaneError> {
    seaglass_data_io::records::read_json_to_dataframe(data).map_err(|error| {
        ProcessDataPlaneError::DataParsing {
            reason: error.to_string(),
        }
    })
}

fn parse_parquet(data: &[u8]) -> Result<polars::frame::DataFrame, ProcessDataPlaneError> {
    read_parquet_bytes(data, ParquetReadOptions).map_err(map_parquet_read_error)
}

fn map_parquet_read_error(error: ParquetByteError) -> ProcessDataPlaneError {
    ProcessDataPlaneError::DataParsing {
        reason: error.to_string(),
    }
}

fn map_parquet_write_error(error: ParquetByteError) -> ProcessDataPlaneError {
    ProcessDataPlaneError::Serialization {
        reason: error.to_string(),
    }
}

fn serialize_text(
    dataframe: &polars::frame::DataFrame,
    format: FileFormat,
    content_type: &'static str,
) -> Result<OutputPayload, ProcessDataPlaneError> {
    let body = FileExportService::new()
        .export_to_string(dataframe, format)
        .map_err(|error| ProcessDataPlaneError::Serialization {
            reason: error.to_string(),
        })?;
    Ok(OutputPayload::Text { content_type, body })
}

fn serialize_parquet(
    dataframe: &polars::frame::DataFrame,
) -> Result<OutputPayload, ProcessDataPlaneError> {
    let body = write_parquet_bytes(dataframe, ParquetWriteOptions::default())
        .map_err(map_parquet_write_error)?;
    Ok(OutputPayload::Bytes {
        content_type: CONTENT_TYPE_PARQUET,
        body,
    })
}

fn default_csv_processing_config() -> CsvProcessingConfig {
    debug_assert!(
        DEFAULT_CSV_INFER_SCHEMA_ROW_COUNT > 0,
        "CSV schema inference row count must be positive"
    );

    CsvProcessingConfig {
        separator_byte: CSV_DELIMITER,
        has_header: true,
        quote_char: Some(CSV_QUOTE),
        skip_rows: 0,
        max_rows: None,
        encoding: CSV_ENCODING.to_string(),
        delimiter_mode:
            seaglass_data_io::services::file_operations::csv_config::DelimiterMode::Auto,
        custom_delimiter: None,
        override_header_detection: None,
        override_type_inference: None,
        null_values: Vec::new(),
        comment_char: None,
        infer_schema_rows: Some(DEFAULT_CSV_INFER_SCHEMA_ROW_COUNT),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CSV_FIXTURE: &[u8] = b"name\nalice\n";
    const CSV_COLUMN: &str = "name";
    const CSV_VALUE: &str = "alice";
    const JSON_FIXTURE: &[u8] = br#"[{"name":"alice"}]"#;
    const INVALID_JSON_FIXTURE: &[u8] = br#"[{not valid json}]"#;
    const EXPECTED_ROW_COUNT: usize = 1;
    const EXPECTED_COLUMN_COUNT: usize = 1;
    const INVALID_UTF8_BYTES: &[u8] = &[0xff];
    const PARQUET_COUNT_COLUMN: &str = "count";
    const PARQUET_SECOND_VALUE: &str = "bob";
    const PARQUET_FIRST_COUNT: i64 = 1;
    const PARQUET_SECOND_COUNT: i64 = 2;
    const PARQUET_ROW_COUNT: usize = 2;
    const PARQUET_COLUMN_COUNT: usize = 2;
    const INVALID_PARQUET_FIXTURE: &[u8] = b"not parquet";
    const PARQUET_MAGIC: &[u8] = b"PAR1";
    const PARQUET_READ_ERROR_REASON: &str = "read failed";
    const PARQUET_WRITE_ERROR_REASON: &str = "write failed";

    #[cfg(not(target_arch = "wasm32"))]
    fn parquet_dataframe_fixture() -> polars::frame::DataFrame {
        polars::df!(
            CSV_COLUMN => [CSV_VALUE, PARQUET_SECOND_VALUE],
            PARQUET_COUNT_COLUMN => [PARQUET_FIRST_COUNT, PARQUET_SECOND_COUNT],
        )
        .expect("test Parquet DataFrame should build")
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn parquet_bytes_fixture() -> Vec<u8> {
        let dataframe = parquet_dataframe_fixture();
        write_parquet_bytes(&dataframe, ParquetWriteOptions::default())
            .expect("fixture Parquet bytes should write through data-IO")
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn assert_parquet_dataframe_shape(dataframe: &polars::frame::DataFrame) {
        assert_eq!(dataframe.height(), PARQUET_ROW_COUNT);
        assert_eq!(dataframe.width(), PARQUET_COLUMN_COUNT);
        assert!(dataframe.column(CSV_COLUMN).is_ok());
        assert!(dataframe.column(PARQUET_COUNT_COLUMN).is_ok());
    }

    #[test]
    fn parse_input_accepts_csv_bytes() {
        let parsed = parse_input(ParseInputRequest {
            data: CSV_FIXTURE,
            format: FileFormat::Csv,
        })
        .expect("CSV bytes should parse");

        assert_eq!(parsed.dataframe.height(), EXPECTED_ROW_COUNT);
        assert_eq!(parsed.dataframe.width(), EXPECTED_COLUMN_COUNT);
        let displayed_value = parsed
            .dataframe
            .column(CSV_COLUMN)
            .expect("CSV column should exist")
            .get(0)
            .expect("CSV row should exist")
            .to_string();
        assert!(
            displayed_value.contains(CSV_VALUE),
            "CSV row display should include parsed value: {displayed_value}"
        );
    }

    #[test]
    fn parse_input_rejects_invalid_utf8_csv() {
        let error = parse_input(ParseInputRequest {
            data: INVALID_UTF8_BYTES,
            format: FileFormat::Csv,
        })
        .expect_err("invalid UTF-8 CSV should fail");

        assert!(matches!(
            error,
            ProcessDataPlaneError::DataParsing { reason } if reason.contains("invalid UTF-8")
        ));
    }

    #[test]
    fn parse_input_accepts_json_bytes() {
        let parsed = parse_input(ParseInputRequest {
            data: JSON_FIXTURE,
            format: FileFormat::Json,
        })
        .expect("JSON bytes should parse through data-IO owner");

        assert_eq!(parsed.dataframe.height(), EXPECTED_ROW_COUNT);
        assert_eq!(parsed.dataframe.width(), EXPECTED_COLUMN_COUNT);
        assert!(parsed.dataframe.column(CSV_COLUMN).is_ok());
    }

    #[test]
    fn parse_input_rejects_malformed_json() {
        let error = parse_input(ParseInputRequest {
            data: INVALID_JSON_FIXTURE,
            format: FileFormat::Json,
        })
        .expect_err("malformed JSON should fail");

        assert!(matches!(
            error,
            ProcessDataPlaneError::DataParsing { reason } if !reason.is_empty()
        ));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn parse_input_accepts_parquet_bytes_from_data_io_port() {
        let bytes = parquet_bytes_fixture();

        let parsed = parse_input(ParseInputRequest {
            data: &bytes,
            format: FileFormat::Parquet,
        })
        .expect("Parquet bytes should parse through data-IO owner");

        assert_parquet_dataframe_shape(&parsed.dataframe);
    }

    #[test]
    fn parse_input_rejects_malformed_parquet_bytes() {
        let error = parse_input(ParseInputRequest {
            data: INVALID_PARQUET_FIXTURE,
            format: FileFormat::Parquet,
        })
        .expect_err("malformed Parquet bytes should fail");

        assert!(matches!(
            error,
            ProcessDataPlaneError::DataParsing { reason }
                if reason.contains("Parquet byte read failed")
        ));
    }

    #[test]
    fn parquet_read_errors_map_to_data_parsing() {
        let error = map_parquet_read_error(ParquetByteError::Read {
            reason: PARQUET_READ_ERROR_REASON.to_string(),
        });

        assert!(matches!(
            error,
            ProcessDataPlaneError::DataParsing { reason }
                if reason.contains(PARQUET_READ_ERROR_REASON)
        ));
    }

    #[test]
    fn parquet_write_errors_map_to_serialization() {
        let error = map_parquet_write_error(ParquetByteError::Write {
            reason: PARQUET_WRITE_ERROR_REASON.to_string(),
        });

        assert!(matches!(
            error,
            ProcessDataPlaneError::Serialization { reason }
                if reason.contains(PARQUET_WRITE_ERROR_REASON)
        ));
    }

    #[test]
    fn parse_input_rejects_unsupported_format() {
        let error = parse_input(ParseInputRequest {
            data: CSV_FIXTURE,
            format: FileFormat::Xml,
        })
        .expect_err("XML input is not a process data-plane format");

        assert_eq!(
            error,
            ProcessDataPlaneError::UnsupportedFormat {
                format: FileFormat::Xml,
            }
        );
    }

    #[test]
    fn serialize_output_returns_csv_payload() {
        let dataframe = polars::df!(CSV_COLUMN => [CSV_VALUE]).expect("test DataFrame builds");
        let payload = serialize_output(SerializeOutputRequest {
            dataframe: &dataframe,
            format: FileFormat::Csv,
        })
        .expect("CSV serialization should succeed");

        match payload {
            OutputPayload::Text { content_type, body } => {
                assert_eq!(content_type, CONTENT_TYPE_CSV);
                assert!(body.contains(CSV_COLUMN));
                assert!(body.contains(CSV_VALUE));
            }
            OutputPayload::Bytes { .. } => panic!("CSV output should be text"),
        }
    }

    #[test]
    fn serialize_output_returns_json_payload() {
        let dataframe = polars::df!(CSV_COLUMN => [CSV_VALUE]).expect("test DataFrame builds");
        let payload = serialize_output(SerializeOutputRequest {
            dataframe: &dataframe,
            format: FileFormat::Json,
        })
        .expect("JSON serialization should succeed");

        match payload {
            OutputPayload::Text { content_type, body } => {
                assert_eq!(content_type, CONTENT_TYPE_JSON);
                assert!(body.contains(CSV_COLUMN));
                assert!(body.contains(CSV_VALUE));
            }
            OutputPayload::Bytes { .. } => panic!("JSON output should be text"),
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn serialize_output_returns_parquet_byte_payload() {
        let dataframe = parquet_dataframe_fixture();
        let payload = serialize_output(SerializeOutputRequest {
            dataframe: &dataframe,
            format: FileFormat::Parquet,
        })
        .expect("Parquet serialization should succeed through data-IO owner");

        match payload {
            OutputPayload::Bytes { content_type, body } => {
                assert_eq!(content_type, CONTENT_TYPE_PARQUET);
                assert!(body.starts_with(PARQUET_MAGIC));
                assert!(body.ends_with(PARQUET_MAGIC));
                let round_tripped = read_parquet_bytes(&body, ParquetReadOptions)
                    .expect("Parquet response bytes should read through data-IO");
                assert_parquet_dataframe_shape(&round_tripped);
            }
            OutputPayload::Text { .. } => panic!("Parquet output should be bytes"),
        }
    }

    #[test]
    fn serialize_output_rejects_unsupported_format() {
        let dataframe = polars::df!(CSV_COLUMN => [CSV_VALUE]).expect("test DataFrame builds");
        let error = serialize_output(SerializeOutputRequest {
            dataframe: &dataframe,
            format: FileFormat::Xml,
        })
        .expect_err("XML output is not a process data-plane format");

        assert_eq!(
            error,
            ProcessDataPlaneError::UnsupportedFormat {
                format: FileFormat::Xml,
            }
        );
    }
}
