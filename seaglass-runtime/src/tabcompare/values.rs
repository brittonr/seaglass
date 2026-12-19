//! Value encoding, equality, preview formatting, and row-key BLAKE3 hashing for table diffs.

const KEY_FIELD_SEPARATOR: char = '\u{1f}';

/// Paired ordinal indices for keyless diff hashing.
pub(crate) struct OrdinalPair {
    pub(crate) left_row: usize,
    pub(crate) right_row: usize,
}

/// Widen a `u32` row count into a slice index on supported 32- and 64-bit targets.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::platform_dependent_cast,
        reason = "u32 row counts fit usize on supported 32- and 64-bit targets"
    )
)]
pub(crate) const fn widen_u32(count: u32) -> usize {
    count as usize
}

/// Fetch a cell value by column name and row index, returning `Null` when out of bounds.
pub(crate) fn cell_value<'a>(
    table: &'a crate::RuntimeTable,
    column: &str,
    row_idx: usize,
) -> &'a crate::RuntimeValue {
    table
        .column(column)
        .ok()
        .and_then(|col| col.values().get(row_idx))
        .unwrap_or(&crate::RuntimeValue::Null)
}

/// Encode an ordered tuple of columns at `row_idx` into a collision-free canonical key string.
pub(crate) fn encode_row_signature(
    table: &crate::RuntimeTable,
    row_idx: usize,
    columns: &[String],
) -> String {
    let mut encoded = String::new();
    for (idx, col) in columns.iter().enumerate() {
        if idx > 0 {
            encoded.push(KEY_FIELD_SEPARATOR);
        }
        encoded.push_str(&encode_value_token(cell_value(table, col, row_idx)));
    }
    encoded
}

/// Compare two `RuntimeValue` cells using deterministic semantic equality (`NaN == NaN`).
pub(crate) fn cells_equal(left: &crate::RuntimeValue, right: &crate::RuntimeValue) -> bool {
    match (left, right) {
        (crate::RuntimeValue::Null, crate::RuntimeValue::Null) => true,
        (crate::RuntimeValue::Boolean(a), crate::RuntimeValue::Boolean(b)) => a == b,
        (crate::RuntimeValue::Integer(a), crate::RuntimeValue::Integer(b)) => a == b,
        (crate::RuntimeValue::Float(a), crate::RuntimeValue::Float(b)) => {
            (a.is_nan() && b.is_nan()) || (*a == *b)
        }
        (crate::RuntimeValue::Text(a), crate::RuntimeValue::Text(b)) => a == b,
        _ => false,
    }
}

/// Format a bounded non-redacted preview string for one cell value.
pub(crate) fn format_preview(value: &crate::RuntimeValue) -> String {
    let raw = match value {
        crate::RuntimeValue::Null => "<null>".to_string(),
        other => other.as_display_text(),
    };
    let mut chars = raw.chars();
    let truncated: String = chars
        .by_ref()
        .take(super::types::MAX_CELL_PREVIEW_CHARS)
        .collect();
    if chars.next().is_some() {
        format!("{truncated}...")
    } else {
        truncated
    }
}

/// Hash a canonical key signature and duplicate occurrence index with BLAKE3.
pub(crate) fn hash_key_occurrence(key_sig: &str, occurrence: usize) -> String {
    let payload = format!("key:{key_sig}#occ:{occurrence}");
    seaglass_registry_model::process_port_blake3_hex(payload.as_bytes())
}

/// Hash a paired keyless ordinal alignment with BLAKE3.
pub(crate) fn hash_ordinal_row(pair: OrdinalPair) -> String {
    let payload = format!("ordinal:left:{}:right:{}", pair.left_row, pair.right_row);
    seaglass_registry_model::process_port_blake3_hex(payload.as_bytes())
}

/// Hash a single unmatched ordinal row on one side with BLAKE3.
pub(crate) fn hash_single_ordinal(side: &str, row_idx: usize) -> String {
    let payload = format!("ordinal:{side}:{row_idx}");
    seaglass_registry_model::process_port_blake3_hex(payload.as_bytes())
}

/// Canonical string label for a `RuntimeDataType`.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "every RuntimeDataType variant has a canonical diff type label"
    )
)]
pub(crate) const fn format_data_type(data_type: crate::RuntimeDataType) -> &'static str {
    match data_type {
        crate::RuntimeDataType::Null => "null",
        crate::RuntimeDataType::Boolean => "boolean",
        crate::RuntimeDataType::Integer => "integer",
        crate::RuntimeDataType::Float => "float",
        crate::RuntimeDataType::Text => "text",
    }
}

fn encode_value_token(value: &crate::RuntimeValue) -> String {
    match value {
        crate::RuntimeValue::Null => "N:".to_string(),
        crate::RuntimeValue::Boolean(flag) => {
            if *flag {
                "B:1".to_string()
            } else {
                "B:0".to_string()
            }
        }
        crate::RuntimeValue::Integer(num) => format!("I:{num}"),
        crate::RuntimeValue::Float(num) => {
            if num.is_nan() {
                "F:NaN".to_string()
            } else if *num == 0.0 {
                "F:0.0".to_string()
            } else {
                format!("F:{}", num.to_bits())
            }
        }
        crate::RuntimeValue::Text(text) => format!("T:{}:{text}", text.len()),
    }
}
