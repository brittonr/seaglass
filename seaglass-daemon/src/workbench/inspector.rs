//! Zero-PII columnar schema profiling with canonical BLAKE3 receipts.

/// Canonical receipt schema version for zero-PII table schema profiles.
pub const SCHEMA_PROFILE_VERSION: &str = "seaglass.schema-profile.v1";

const BASIS_POINTS_SCALE: u64 = 10_000;
const PROFILE_DIGEST_DOMAIN: &str = "seaglass.schema-profile.v1";

const fn default_none<T>() -> Option<T> {
    None
}

const fn default_empty_vec<T>() -> Vec<T> {
    Vec::new()
}

/// Request payload for `POST /ai/profile` and MCP tool `seaglass_profile_schema`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SchemaProfileRequest {
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub input_csv: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub input_rows: Option<Vec<std::collections::BTreeMap<String, serde_json::Value>>>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub arrow_ipc_base64: Option<String>,
}

impl SchemaProfileRequest {
    /// Borrow fields as a shared bounded `TabularInput`.
    pub fn as_tabular_input(&self) -> super::codec::TabularInput {
        super::codec::TabularInput {
            input_csv: self.input_csv.clone(),
            input_rows: self.input_rows.clone(),
            arrow_ipc_base64: self.arrow_ipc_base64.clone(),
        }
    }
}

/// Zero-PII profile metrics for a single column. Raw cell values are never included.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ColumnProfileEntry {
    pub name: String,
    pub data_type: String,
    pub row_count: u64,
    pub null_count: u64,
    pub null_rate_bps: u32,
    pub distinct_count: u64,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub min_len: Option<u32>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub max_len: Option<u32>,
}

/// Canonical zero-PII schema profile response sealed with a BLAKE3 receipt digest.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SchemaProfileResponse {
    pub schema_version: String,
    pub row_count: u64,
    pub column_count: u32,
    pub values_redacted: bool,
    #[serde(default = "default_empty_vec")]
    pub columns: Vec<ColumnProfileEntry>,
    pub receipt_digest_b3: String,
}

#[derive(serde::Serialize)]
struct CanonicalProfileSeal<'a> {
    schema_version: &'a str,
    row_count: u64,
    column_count: u32,
    values_redacted: bool,
    columns: &'a [ColumnProfileEntry],
}

#[derive(Clone, Copy)]
pub(crate) struct NullRatio {
    null_count: u64,
    row_count: u64,
}

/// Decode raw HTTP bytes (`text/csv`, Arrow IPC, or JSON `SchemaProfileRequest`) and profile.
pub fn profile_raw_http_bytes(
    content_type: Option<&str>,
    bytes: &[u8],
) -> Result<SchemaProfileResponse, super::codec::PayloadError> {
    debug_assert_ne!(SCHEMA_PROFILE_VERSION, "");
    let max_bytes = super::codec::MAX_WORKBENCH_PAYLOAD_BYTES;
    debug_assert!(max_bytes > 0);
    if let Some(mime) = content_type {
        if mime == super::codec::MIME_CSV {
            let dataframe = super::codec::decode_csv_bytes(bytes, max_bytes)?;
            return profile_dataframe(&dataframe);
        }
        if mime == super::codec::MIME_ARROW_FILE
            || mime == super::codec::MIME_ARROW_STREAM
            || mime == "application/octet-stream"
        {
            let dataframe = super::codec::decode_arrow_ipc_bytes(bytes, max_bytes)?;
            return profile_dataframe(&dataframe);
        }
    }
    let request: SchemaProfileRequest = serde_json::from_slice(bytes).map_err(|error| {
        super::codec::PayloadError::InvalidInput {
            reason: format!("invalid profile request JSON: {error}"),
        }
    })?;
    profile_schema_request(&request)
}

/// Decode a `SchemaProfileRequest` and compute its zero-PII schema profile receipt.
pub fn profile_schema_request(
    request: &SchemaProfileRequest,
) -> Result<SchemaProfileResponse, super::codec::PayloadError> {
    let tabular = request.as_tabular_input();
    let dataframe =
        super::codec::decode_tabular_input(&tabular, super::codec::MAX_WORKBENCH_PAYLOAD_BYTES)?;
    profile_dataframe(&dataframe)
}

/// Compute a deterministic, zero-PII column profile and BLAKE3 receipt over a `DataFrame`.
pub fn profile_dataframe(
    dataframe: &polars::frame::DataFrame,
) -> Result<SchemaProfileResponse, super::codec::PayloadError> {
    let row_count = super::codec::count_u64(dataframe.height());
    let column_count = super::codec::count_u32(dataframe.width());
    debug_assert_eq!(dataframe.width(), dataframe.columns().len());

    let mut columns = Vec::with_capacity(dataframe.width());
    for column in dataframe.columns() {
        columns.push(profile_single_column(column, row_count));
    }
    debug_assert_eq!(columns.len(), dataframe.width());

    let seal = CanonicalProfileSeal {
        schema_version: SCHEMA_PROFILE_VERSION,
        row_count,
        column_count,
        values_redacted: true,
        columns: columns.as_slice(),
    };
    let receipt_digest_b3 = super::codec::canonical_blake3_hex(PROFILE_DIGEST_DOMAIN, &seal)?;
    Ok(SchemaProfileResponse {
        schema_version: SCHEMA_PROFILE_VERSION.to_string(),
        row_count,
        column_count,
        values_redacted: true,
        columns,
        receipt_digest_b3,
    })
}

fn profile_single_column(column: &polars::prelude::Column, row_count: u64) -> ColumnProfileEntry {
    let is_string_col = matches!(column.dtype(), polars::prelude::DataType::String);
    let mut null_count: u64 = 0;
    let mut distinct_hashes = std::collections::BTreeSet::new();
    let mut min_len: Option<u32> = None;
    let mut max_len: Option<u32> = None;

    for row_idx in 0..column.len() {
        match column.get(row_idx) {
            Ok(polars::prelude::AnyValue::Null) | Err(_) => {
                null_count = null_count.saturating_add(1);
            }
            Ok(value) => {
                let encoded_cell = canonical_cell_token(&value);
                let cell_hash = seaglass_runtime::process_ports::process_port_blake3_hex(
                    encoded_cell.as_bytes(),
                );
                distinct_hashes.insert(cell_hash);
                if is_string_col {
                    update_string_length_bounds(&value, &mut min_len, &mut max_len);
                }
            }
        }
    }

    let null_rate_bps = compute_null_rate_bps(NullRatio {
        null_count,
        row_count,
    });
    debug_assert!(null_rate_bps <= 10_000);
    debug_assert!(null_count <= row_count);
    ColumnProfileEntry {
        name: column.name().to_string(),
        data_type: format!("{}", column.dtype()),
        row_count,
        null_count,
        null_rate_bps,
        distinct_count: super::codec::count_u64(distinct_hashes.len()),
        min_len,
        max_len,
    }
}

pub(crate) fn update_string_length_bounds(
    value: &polars::prelude::AnyValue<'_>,
    min_len: &mut Option<u32>,
    max_len: &mut Option<u32>,
) {
    let text = match value {
        polars::prelude::AnyValue::String(slice) => *slice,
        polars::prelude::AnyValue::StringOwned(owned) => owned.as_str(),
        _ => return,
    };
    let char_len = super::codec::count_u32(text.chars().count());
    *min_len = Some(min_len.map_or(char_len, |current| current.min(char_len)));
    *max_len = Some(max_len.map_or(char_len, |current| current.max(char_len)));
}

pub(crate) fn compute_null_rate_bps(ratio: NullRatio) -> u32 {
    let Some(quotient) = ratio
        .null_count
        .saturating_mul(BASIS_POINTS_SCALE)
        .checked_div(ratio.row_count)
    else {
        return 0;
    };
    let clamped = quotient.min(BASIS_POINTS_SCALE);
    match u32::try_from(clamped) {
        Ok(bps) => bps,
        Err(_) => 10_000,
    }
}

pub(crate) fn canonical_cell_token(value: &polars::prelude::AnyValue<'_>) -> String {
    match value {
        polars::prelude::AnyValue::Null => "null".to_string(),
        polars::prelude::AnyValue::Boolean(flag) => format!("bool:{flag}"),
        polars::prelude::AnyValue::String(slice) => format!("str:{slice}"),
        polars::prelude::AnyValue::StringOwned(owned) => format!("str:{owned}"),
        polars::prelude::AnyValue::Int8(num) => format!("int:{num}"),
        polars::prelude::AnyValue::Int16(num) => format!("int:{num}"),
        polars::prelude::AnyValue::Int32(num) => format!("int:{num}"),
        polars::prelude::AnyValue::Int64(num) => format!("int:{num}"),
        polars::prelude::AnyValue::UInt8(num) => format!("uint:{num}"),
        polars::prelude::AnyValue::UInt16(num) => format!("uint:{num}"),
        polars::prelude::AnyValue::UInt32(num) => format!("uint:{num}"),
        polars::prelude::AnyValue::UInt64(num) => format!("uint:{num}"),
        polars::prelude::AnyValue::Float32(num) => format!("f32:{:08x}", num.to_bits()),
        polars::prelude::AnyValue::Float64(num) => format!("f64:{:016x}", num.to_bits()),
        other => format!("other:{other}"),
    }
}
