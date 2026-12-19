//! Bounded tabular payload decoding, Arrow IPC codecs, and BLAKE3 receipt digests.

use polars::prelude::{SerReader, SerWriter};

/// Default maximum payload bytes for AI workbench profiling and diff operations (16 MiB).
pub const MAX_WORKBENCH_PAYLOAD_BYTES: u32 = 16_777_216;
/// Canonical MIME media type for Arrow IPC file format.
pub const MIME_ARROW_FILE: &str = "application/vnd.apache.arrow.file";
/// Canonical MIME media type for Arrow IPC stream format.
pub const MIME_ARROW_STREAM: &str = "application/vnd.apache.arrow.stream";
/// Canonical MIME media type for CSV payloads.
pub const MIME_CSV: &str = "text/csv";
/// Canonical MIME media type for JSON payloads.
pub const MIME_JSON: &str = "application/json";

const fn default_none<T>() -> Option<T> {
    None
}

/// Bounded tabular payload carried inside JSON HTTP or MCP workbench requests.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TabularInput {
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub input_csv: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub input_rows: Option<Vec<std::collections::BTreeMap<String, serde_json::Value>>>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub arrow_ipc_base64: Option<String>,
}

/// Explicit byte-length bound check arguments.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ByteBound {
    pub actual_bytes: usize,
    pub max_bytes: u32,
}

/// Errors produced while decoding or encoding bounded workbench payloads.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PayloadError {
    #[error("payload length {actual_bytes} exceeds maximum {max_bytes} bytes")]
    BodyTooLarge {
        actual_bytes: usize,
        max_bytes: usize,
    },
    #[error("invalid tabular payload: {reason}")]
    InvalidInput { reason: String },
    #[error("payload encoding failed: {reason}")]
    Encoding { reason: String },
}

/// Compute a deterministic domain-separated BLAKE3 hex digest over a serializable receipt payload.
pub fn canonical_blake3_hex<T: serde::Serialize>(
    domain: &str,
    value: &T,
) -> Result<String, PayloadError> {
    debug_assert_ne!(domain, "");
    let encoded = serde_json::to_vec(value).map_err(|error| PayloadError::Encoding {
        reason: format!("canonical JSON serialization failed: {error}"),
    })?;
    debug_assert_ne!(encoded.len(), 0);
    let cap = domain.len().saturating_add(encoded.len()).saturating_add(1);
    let mut material = Vec::with_capacity(cap);
    material.extend_from_slice(domain.as_bytes());
    material.push(0);
    material.extend_from_slice(&encoded);
    Ok(seaglass_runtime::process_ports::process_port_blake3_hex(
        &material,
    ))
}

pub(crate) fn count_u32(value: usize) -> u32 {
    match u32::try_from(value) {
        Ok(count) => count,
        Err(_) => u32::MAX,
    }
}

pub(crate) fn count_u64(value: usize) -> u64 {
    match u64::try_from(value) {
        Ok(count) => count,
        Err(_) => u64::MAX,
    }
}

pub(crate) fn u32_to_usize(value: u32) -> usize {
    match usize::try_from(value) {
        Ok(converted) => converted,
        Err(_) => usize::MAX,
    }
}

/// Decode a `TabularInput` enforcing exactly one populated input field and `max_bytes` bound.
pub fn decode_tabular_input(
    input: &TabularInput,
    max_bytes: u32,
) -> Result<polars::frame::DataFrame, PayloadError> {
    debug_assert!(max_bytes > 0);
    let present = usize::from(input.input_csv.is_some())
        .saturating_add(usize::from(input.input_rows.is_some()))
        .saturating_add(usize::from(input.arrow_ipc_base64.is_some()));
    if present != 1 {
        return Err(PayloadError::InvalidInput {
            reason: "specify exactly one of input_csv, input_rows, or arrow_ipc_base64".to_string(),
        });
    }
    debug_assert_eq!(present, 1);
    if let Some(csv_text) = input.input_csv.as_deref() {
        return decode_csv_bytes(csv_text.as_bytes(), max_bytes);
    }
    if let Some(rows) = input.input_rows.as_deref() {
        return decode_json_rows(rows, max_bytes);
    }
    if let Some(encoded) = input.arrow_ipc_base64.as_deref() {
        let raw = super::b64::decode_base64_strict(encoded, max_bytes)?;
        return decode_arrow_ipc_bytes(&raw, max_bytes);
    }
    Err(PayloadError::InvalidInput {
        reason: "no tabular input provided".to_string(),
    })
}

/// Parse bounded CSV bytes into a Polars `DataFrame`.
pub fn decode_csv_bytes(
    bytes: &[u8],
    max_bytes: u32,
) -> Result<polars::frame::DataFrame, PayloadError> {
    validate_byte_bound(ByteBound {
        actual_bytes: bytes.len(),
        max_bytes,
    })?;
    debug_assert!(bytes.len() <= u32_to_usize(max_bytes));
    if bytes.iter().all(|byte| byte.is_ascii_whitespace()) {
        return Err(PayloadError::InvalidInput {
            reason: "CSV payload must not be empty".to_string(),
        });
    }
    crate::routes::process_data_plane::parse_input(
        crate::routes::process_data_plane::ParseInputRequest {
            data: bytes,
            format: seaglass_data_io::file_formats::FileFormat::Csv,
        },
    )
    .map(|parsed| parsed.dataframe)
    .map_err(|error| PayloadError::InvalidInput {
        reason: error.to_string(),
    })
}

/// Parse bounded JSON row objects into a Polars `DataFrame`.
pub fn decode_json_rows(
    rows: &[std::collections::BTreeMap<String, serde_json::Value>],
    max_bytes: u32,
) -> Result<polars::frame::DataFrame, PayloadError> {
    let encoded = serde_json::to_vec(rows).map_err(|error| PayloadError::InvalidInput {
        reason: format!("invalid JSON row array: {error}"),
    })?;
    validate_byte_bound(ByteBound {
        actual_bytes: encoded.len(),
        max_bytes,
    })?;
    debug_assert!(encoded.len() <= u32_to_usize(max_bytes));
    if rows.is_empty() {
        return Ok(polars::frame::DataFrame::empty());
    }
    let table = crate::ports::parse_preview_input(None, Some(rows))
        .map_err(|error| PayloadError::InvalidInput {
            reason: error.to_string(),
        })?
        .unwrap_or_else(seaglass_runtime::RuntimeTable::empty);
    seaglass_runtime::adapters::polars::runtime_table_to_data_frame(table).map_err(|error| {
        PayloadError::InvalidInput {
            reason: error.to_string(),
        }
    })
}

/// Decode bounded Arrow IPC file bytes into a Polars `DataFrame`.
pub fn decode_arrow_ipc_bytes(
    bytes: &[u8],
    max_bytes: u32,
) -> Result<polars::frame::DataFrame, PayloadError> {
    validate_byte_bound(ByteBound {
        actual_bytes: bytes.len(),
        max_bytes,
    })?;
    debug_assert!(bytes.len() <= u32_to_usize(max_bytes));
    if bytes.is_empty() {
        return Err(PayloadError::InvalidInput {
            reason: "Arrow IPC payload must not be empty".to_string(),
        });
    }
    polars::prelude::IpcReader::new(std::io::Cursor::new(bytes))
        .finish()
        .map_err(|error| PayloadError::InvalidInput {
            reason: format!("Arrow IPC decode failed: {error}"),
        })
}

/// Encode a Polars `DataFrame` into Arrow IPC file bytes.
pub fn encode_arrow_ipc_bytes(
    dataframe: &polars::frame::DataFrame,
) -> Result<Vec<u8>, PayloadError> {
    debug_assert_eq!(dataframe.width(), dataframe.columns().len());
    let mut cloned = dataframe.clone();
    let mut output = Vec::new();
    polars::prelude::IpcWriter::new(&mut output)
        .finish(&mut cloned)
        .map_err(|error| PayloadError::Encoding {
            reason: format!("Arrow IPC encode failed: {error}"),
        })?;
    debug_assert_ne!(output.len(), 0);
    Ok(output)
}

/// Check that a byte length stays within the configured hard bound.
pub(crate) fn validate_byte_bound(bound: ByteBound) -> Result<(), PayloadError> {
    debug_assert!(bound.max_bytes > 0);
    let max_limit_bytes = u32_to_usize(bound.max_bytes);
    if bound.actual_bytes > max_limit_bytes {
        return Err(PayloadError::BodyTooLarge {
            actual_bytes: bound.actual_bytes,
            max_bytes: max_limit_bytes,
        });
    }
    debug_assert!(bound.actual_bytes <= max_limit_bytes);
    Ok(())
}
