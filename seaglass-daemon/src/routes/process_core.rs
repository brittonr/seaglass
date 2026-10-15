//! Deterministic protocol decisions for the daemon process route.
//!
//! Functional core: maps explicit header text facts to input/output file formats.
//! Axum header extraction, byte parsing, runtime execution, and response writing
//! remain in the route shell.

use seaglass_data_io::file_formats::FileFormat;

pub const MAX_PROCESS_BYTES: usize = 268_435_456;

const DEFAULT_CONTENT_TYPE: &str = "text/csv";
const MIME_CSV: &str = "text/csv";
const MIME_JSON: &str = "application/json";
const MIME_PARQUET: &str = "application/octet-stream";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NegotiatedFormats {
    pub input: FileFormat,
    pub output: FileFormat,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NegotiationError {
    #[error("unsupported content type: {value}")]
    UnsupportedContentType { value: String },
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum BodyAdmissionError {
    #[error("request body length {body_len} exceeds maximum {max_bytes}")]
    BodyTooLarge { body_len: usize, max_bytes: usize },
}

pub fn validate_process_body_size(body_len: usize) -> Result<(), BodyAdmissionError> {
    if body_len > MAX_PROCESS_BYTES {
        return Err(BodyAdmissionError::BodyTooLarge {
            body_len,
            max_bytes: MAX_PROCESS_BYTES,
        });
    }
    Ok(())
}

pub fn negotiate_formats(
    content_type: Option<&str>,
    accept: Option<&str>,
) -> Result<NegotiatedFormats, NegotiationError> {
    let input = input_format(content_type)?;
    let output = output_format(accept).unwrap_or_else(|| input.clone());
    Ok(NegotiatedFormats { input, output })
}

pub fn input_format(content_type: Option<&str>) -> Result<FileFormat, NegotiationError> {
    let value = media_type(content_type.unwrap_or(DEFAULT_CONTENT_TYPE));
    format_for_content_type(value).ok_or_else(|| NegotiationError::UnsupportedContentType {
        value: value.to_string(),
    })
}

pub fn output_format(accept: Option<&str>) -> Option<FileFormat> {
    accept.and_then(|value| format_for_accept(media_type(value)))
}

fn media_type(value: &str) -> &str {
    value.split(';').next().unwrap_or(value).trim()
}

fn format_for_content_type(value: &str) -> Option<FileFormat> {
    match value {
        MIME_CSV => Some(FileFormat::Csv),
        MIME_JSON => Some(FileFormat::Json),
        MIME_PARQUET => Some(FileFormat::Parquet),
        _ => None,
    }
}

fn format_for_accept(value: &str) -> Option<FileFormat> {
    match value {
        MIME_CSV => Some(FileFormat::Csv),
        MIME_JSON => Some(FileFormat::Json),
        MIME_PARQUET => Some(FileFormat::Parquet),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const JSON_WITH_CHARSET: &str = "application/json; charset=utf-8";
    const PARQUET_MIME: &str = "application/octet-stream";
    const XML_MIME: &str = "application/xml";
    const EMPTY_MIME: &str = " ";
    const BODY_LIMIT_INCREMENT: usize = 1;

    #[test]
    fn body_size_admits_exact_limit() {
        validate_process_body_size(MAX_PROCESS_BYTES).expect("limit-sized body is admitted");
    }

    #[test]
    fn body_size_rejects_oversized_body() {
        let body_len = MAX_PROCESS_BYTES
            .checked_add(BODY_LIMIT_INCREMENT)
            .expect("oversized fixture length should fit usize");
        let error = validate_process_body_size(body_len).expect_err("oversized body fails closed");

        assert_eq!(
            error,
            BodyAdmissionError::BodyTooLarge {
                body_len,
                max_bytes: MAX_PROCESS_BYTES,
            }
        );
    }

    #[test]
    fn missing_headers_default_to_csv_input_and_output() {
        let formats = negotiate_formats(None, None).expect("missing headers are supported");

        assert_eq!(formats.input, FileFormat::Csv);
        assert_eq!(formats.output, FileFormat::Csv);
    }

    #[test]
    fn content_type_parameters_are_ignored_for_input_format() {
        let formats = negotiate_formats(Some(JSON_WITH_CHARSET), None)
            .expect("JSON with charset is supported");

        assert_eq!(formats.input, FileFormat::Json);
        assert_eq!(formats.output, FileFormat::Json);
    }

    #[test]
    fn accept_header_selects_supported_output_format() {
        let formats = negotiate_formats(Some(MIME_CSV), Some(PARQUET_MIME))
            .expect("CSV input and parquet output are supported");

        assert_eq!(formats.input, FileFormat::Csv);
        assert_eq!(formats.output, FileFormat::Parquet);
    }

    #[test]
    fn unsupported_accept_header_defaults_to_input_format() {
        let formats = negotiate_formats(Some(MIME_JSON), Some(XML_MIME))
            .expect("unsupported accept falls back to input format");

        assert_eq!(formats.input, FileFormat::Json);
        assert_eq!(formats.output, FileFormat::Json);
    }

    #[test]
    fn unsupported_content_type_is_rejected() {
        let error = negotiate_formats(Some(XML_MIME), None)
            .expect_err("unsupported input content type must fail");

        assert_eq!(
            error,
            NegotiationError::UnsupportedContentType {
                value: XML_MIME.to_string(),
            }
        );
    }

    #[test]
    fn empty_content_type_is_rejected() {
        let error = negotiate_formats(Some(EMPTY_MIME), None)
            .expect_err("empty input content type must fail");

        assert_eq!(
            error,
            NegotiationError::UnsupportedContentType {
                value: String::new(),
            }
        );
    }
}
