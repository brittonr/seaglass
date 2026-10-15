//! Pure download payload planning.
//!
//! This module owns deterministic filename, MIME, byte, JSON, and CSV payload
//! decisions. Native and browser crates receive a `DownloadPayloadPlan` and own
//! only their platform effects.

use crate::{download::filename, FileInfo, PlatformError};
use serde::Serialize;
use std::borrow::Cow;

const CSV_LINE_ENDING: &str = "\r\n";
const CSV_FORMULA_PREFIXES: &[char] = &['=', '+', '-', '@'];
const DEFAULT_DOWNLOAD_MIME_TYPE: &str = "application/octet-stream";

/// Backend-neutral request for planning a download payload.
#[derive(Debug, Clone, Copy)]
pub struct DownloadPayloadRequest<'a> {
    pub filename: &'a str,
    pub content: DownloadPayloadContent<'a>,
    pub explicit_mime_type: Option<&'a str>,
}

/// Backend-neutral payload content accepted by the pure planner.
#[derive(Debug, Clone, Copy)]
pub enum DownloadPayloadContent<'a> {
    Bytes(&'a [u8]),
    Text(&'a str),
    JsonValue(&'a serde_json::Value),
    Csv {
        headers: &'a [String],
        rows: &'a [Vec<String>],
    },
}

/// Fully planned download payload for a concrete adapter to execute.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadPayloadPlan {
    pub safe_filename: String,
    pub bytes: Vec<u8>,
    pub mime_type: String,
}

/// Pure payload-planning failures.
#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
pub enum DownloadPayloadError {
    #[error("Download filename is invalid: {0}")]
    Filename(String),
    #[error("Download serialization failed: {0}")]
    Serialization(String),
}

impl From<DownloadPayloadError> for PlatformError {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "the From trait is non-const and new payload errors require an explicit platform error mapping"
        )
    )]
    fn from(error: DownloadPayloadError) -> Self {
        match error {
            DownloadPayloadError::Filename(message) => PlatformError::FileIo(message),
            DownloadPayloadError::Serialization(message) => PlatformError::Serialization(message),
        }
    }
}

/// Plan a backend-neutral payload from caller-provided facts.
pub fn plan_download_payload(
    request: DownloadPayloadRequest<'_>,
) -> Result<DownloadPayloadPlan, DownloadPayloadError> {
    let bytes = render_payload_content(request.content)?;
    let safe_filename = sanitize_payload_filename(request.filename)?;
    let mime_type = resolve_download_mime_type(request.filename, request.explicit_mime_type);

    Ok(DownloadPayloadPlan {
        safe_filename,
        bytes,
        mime_type,
    })
}

/// Plan a JSON payload from any serializable value.
pub fn plan_serializable_json_download<T: Serialize + ?Sized>(
    filename: &str,
    data: &T,
    explicit_mime_type: Option<&str>,
) -> Result<DownloadPayloadPlan, DownloadPayloadError> {
    let json_content = serialize_json_pretty(data)?;
    build_payload_plan(filename, json_content.into_bytes(), explicit_mime_type)
}

/// Resolve an explicit or filename-derived MIME type for downloads.
pub fn resolve_download_mime_type(filename: &str, explicit_mime_type: Option<&str>) -> String {
    if let Some(mime_type) = explicit_mime_type.filter(|value| !value.trim().is_empty()) {
        return mime_type.to_string();
    }

    FileInfo::new(filename.to_string())
        .mime_type
        .unwrap_or_else(|| DEFAULT_DOWNLOAD_MIME_TYPE.to_string())
}

/// Serialize CSV with row-width validation, CRLF endings, quoting, and formula hardening.
pub fn serialize_csv_download(
    headers: &[String],
    rows: &[Vec<String>],
) -> Result<String, DownloadPayloadError> {
    for row in rows {
        if row.len() != headers.len() {
            return Err(DownloadPayloadError::Serialization(format!(
                "CSV row has {} cells but header has {} columns",
                row.len(),
                headers.len()
            )));
        }
    }

    let mut csv_content = String::new();
    push_csv_record(&mut csv_content, headers);
    for row in rows {
        push_csv_record(&mut csv_content, row);
    }
    Ok(csv_content)
}

fn build_payload_plan(
    filename: &str,
    bytes: Vec<u8>,
    explicit_mime_type: Option<&str>,
) -> Result<DownloadPayloadPlan, DownloadPayloadError> {
    let safe_filename = sanitize_payload_filename(filename)?;
    let mime_type = resolve_download_mime_type(filename, explicit_mime_type);

    Ok(DownloadPayloadPlan {
        safe_filename,
        bytes,
        mime_type,
    })
}

fn sanitize_payload_filename(filename: &str) -> Result<String, DownloadPayloadError> {
    filename::sanitize(filename).map_err(map_filename_error)
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "fallback filename diagnostics format owned platform errors through non-const APIs"
    )
)]
fn map_filename_error(error: PlatformError) -> DownloadPayloadError {
    match error {
        PlatformError::FileIo(message) => DownloadPayloadError::Filename(message),
        other => DownloadPayloadError::Filename(other.to_string()),
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "new payload content variants must fail compilation until serialization semantics are defined"
    )
)]
fn render_payload_content(
    content: DownloadPayloadContent<'_>,
) -> Result<Vec<u8>, DownloadPayloadError> {
    match content {
        DownloadPayloadContent::Bytes(bytes) => Ok(bytes.to_vec()),
        DownloadPayloadContent::Text(text) => Ok(text.as_bytes().to_vec()),
        DownloadPayloadContent::JsonValue(value) => Ok(serialize_json_pretty(value)?.into_bytes()),
        DownloadPayloadContent::Csv { headers, rows } => {
            Ok(serialize_csv_download(headers, rows)?.into_bytes())
        }
    }
}

fn serialize_json_pretty<T: Serialize + ?Sized>(data: &T) -> Result<String, DownloadPayloadError> {
    serde_json::to_string_pretty(data)
        .map_err(|error| DownloadPayloadError::Serialization(error.to_string()))
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::borrowed_argument_types,
        reason = "CSV planner appends in place to one owned buffer and consumes the existing owned-field schema"
    )
)]
fn push_csv_record(csv_content: &mut String, fields: &[String]) {
    for (index, field) in fields.iter().enumerate() {
        if index > 0 {
            csv_content.push(',');
        }
        push_csv_field(csv_content, field);
    }
    csv_content.push_str(CSV_LINE_ENDING);
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::borrowed_argument_types,
        reason = "CSV planner mutates one owned output buffer to avoid per-field intermediate allocations"
    )
)]
fn push_csv_field(csv_content: &mut String, field: &str) {
    let hardened = harden_spreadsheet_formula(field);
    let needs_quotes = hardened
        .chars()
        .any(|character| matches!(character, ',' | '"' | '\r' | '\n'));

    if needs_quotes {
        csv_content.push('"');
    }
    for character in hardened.chars() {
        if character == '"' {
            csv_content.push('"');
        }
        csv_content.push(character);
    }
    if needs_quotes {
        csv_content.push('"');
    }
}

fn harden_spreadsheet_formula(field: &str) -> Cow<'_, str> {
    let candidate = field.trim_start_matches([' ', '\t']);
    if candidate
        .chars()
        .next()
        .is_some_and(|character| CSV_FORMULA_PREFIXES.contains(&character))
    {
        let mut hardened = String::new();
        hardened.push('\'');
        hardened.push_str(field);
        return Cow::Owned(hardened);
    }

    Cow::Borrowed(field)
}

#[cfg(test)]
include!("payload/tests.rs");
