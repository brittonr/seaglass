//! Pure download payload planning.
//!
//! This module owns deterministic filename, MIME, byte, JSON, and CSV payload
//! decisions. Native and browser crates receive a `DownloadPayloadPlan` and own
//! only their platform effects.

use crate::{FileInfo, PlatformError, download::filename};
use serde::Serialize;
use std::borrow::Cow;

#[path = "payload/dialect.rs"]
mod dialect;

pub use dialect::{csv_escaped_header_collision, csv_escaped_header_collision_names};

#[path = "payload/record.rs"]
mod record;

const CSV_FORMULA_PREFIXES: &[char] = &['=', '+', '-', '@'];

/// Selected policy for spreadsheet formula-leading CSV text cells.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CsvFormulaPolicy {
    #[default]
    Escape,
    Reject,
    Preserve,
}

impl CsvFormulaPolicy {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "new CSV formula policies must define a wire name rather than inherit a permissive default"
        )
    )]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Escape => "escape",
            Self::Reject => "reject",
            Self::Preserve => "preserve",
        }
    }
}

/// Export content together with the selected CSV policy, if the format is CSV.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exported<T> {
    pub content: T,
    pub csv_formula_policy: Option<CsvFormulaPolicy>,
}

impl<T> Exported<T> {
    pub fn csv(content: T, policy: CsvFormulaPolicy) -> Self {
        Self {
            content,
            csv_formula_policy: Some(policy),
        }
    }

    pub fn other(content: T) -> Self {
        Self {
            content,
            csv_formula_policy: None,
        }
    }
}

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
    pub csv_formula_policy: Option<CsvFormulaPolicy>,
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
    let exported = render_payload_content(request.content)?;
    let safe_filename = sanitize_payload_filename(request.filename)?;
    let mime_type = resolve_download_mime_type(request.filename, request.explicit_mime_type);

    Ok(DownloadPayloadPlan {
        safe_filename,
        bytes: exported.content,
        mime_type,
        csv_formula_policy: exported.csv_formula_policy,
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
) -> Result<Exported<String>, DownloadPayloadError> {
    for row in rows {
        if row.len() != headers.len() {
            return Err(DownloadPayloadError::Serialization(format!(
                "CSV row has {} cells but header has {} columns",
                row.len(),
                headers.len()
            )));
        }
        debug_assert_eq!(row.len(), headers.len());
    }

    if let Some(index) = csv_escaped_header_collision(headers.iter().map(String::as_str)) {
        return Err(DownloadPayloadError::Serialization(format!(
            "escaped header collision at column index {index}"
        )));
    }

    let mut csv_content = String::new();
    record::append(&mut csv_content, headers);
    for row in rows {
        record::append(&mut csv_content, row);
    }
    debug_assert!(csv_content.ends_with("\r\n"));
    Ok(Exported::csv(csv_content, CsvFormulaPolicy::Escape))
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
        csv_formula_policy: None,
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
) -> Result<Exported<Vec<u8>>, DownloadPayloadError> {
    match content {
        DownloadPayloadContent::Bytes(bytes) => Ok(Exported::other(bytes.to_vec())),
        DownloadPayloadContent::Text(text) => Ok(Exported::other(text.as_bytes().to_vec())),
        DownloadPayloadContent::JsonValue(value) => {
            Ok(Exported::other(serialize_json_pretty(value)?.into_bytes()))
        }
        DownloadPayloadContent::Csv { headers, rows } => {
            let exported = serialize_csv_download(headers, rows)?;
            Ok(Exported {
                content: exported.content.into_bytes(),
                csv_formula_policy: exported.csv_formula_policy,
            })
        }
    }
}

fn serialize_json_pretty<T: Serialize + ?Sized>(data: &T) -> Result<String, DownloadPayloadError> {
    serde_json::to_string_pretty(data)
        .map_err(|error| DownloadPayloadError::Serialization(error.to_string()))
}

/// Classify formula-leading text without allocating or changing the original cell.
pub fn csv_formula_leading(field: &str) -> bool {
    let candidate = field.trim_start_matches(|character: char| {
        character.is_ascii_whitespace() || character.is_ascii_control()
    });
    candidate
        .chars()
        .next()
        .is_some_and(|character| CSV_FORMULA_PREFIXES.contains(&character))
}

/// Escape a CSV text field before encoding it, leaving benign fields borrowed.
///
/// Shared by download, report, and generated-data CSV outputs; numeric columns
/// must be identified by their caller and must not be passed through this policy.
pub fn escape_csv_formula_field(field: &str) -> Cow<'_, str> {
    if csv_formula_leading(field) {
        let mut hardened = String::new();
        hardened.push('\'');
        hardened.push_str(field);
        return Cow::Owned(hardened);
    }

    Cow::Borrowed(field)
}

#[cfg(test)]
include!("payload/tests.rs");
