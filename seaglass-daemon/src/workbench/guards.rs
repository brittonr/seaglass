//! Fail-closed identifier, format, and range validation helpers for pipeline synthesis.

const MAX_INPUT_COLUMNS: usize = 512;
const MAX_COLUMN_NAME_LEN: usize = 128;
const MAX_MESSAGE_LEN: usize = 256;

pub(crate) fn validate_initial_columns(
    columns: &[String],
) -> Result<Vec<String>, super::render::SynthesisError> {
    if columns.is_empty() || columns.len() > MAX_INPUT_COLUMNS {
        return Err(invalid_intent(format!(
            "input_columns must contain 1..={MAX_INPUT_COLUMNS} column names"
        )));
    }
    let mut seen = std::collections::BTreeSet::new();
    let mut validated = Vec::with_capacity(columns.len());
    for name in columns {
        validate_column_name(name)?;
        if !seen.insert(name.as_str()) {
            return Err(invalid_intent(format!("duplicate input column '{name}'")));
        }
        validated.push(name.clone());
    }
    debug_assert_eq!(validated.len(), columns.len());
    debug_assert_ne!(validated.len(), 0);
    Ok(validated)
}

pub(crate) fn validate_column_name(name: &str) -> Result<(), super::render::SynthesisError> {
    let bytes = name.as_bytes();
    if bytes.is_empty() || bytes.len() > MAX_COLUMN_NAME_LEN {
        return Err(invalid_intent(format!(
            "invalid column name '{name}': length must be 1..={MAX_COLUMN_NAME_LEN}"
        )));
    }
    let is_first_valid = bytes[0].is_ascii_alphabetic() || bytes[0] == b'_';
    let is_rest_valid = bytes
        .iter()
        .all(|byte| byte.is_ascii_alphanumeric() || *byte == b'_');
    if !is_first_valid || !is_rest_valid {
        return Err(invalid_intent(format!(
            "invalid column name '{name}': must match [A-Za-z_][A-Za-z0-9_]*"
        )));
    }
    Ok(())
}

pub(crate) fn normalize_output_format(
    format: Option<&str>,
) -> Result<&'static str, super::render::SynthesisError> {
    match format.unwrap_or("csv").trim().to_ascii_lowercase().as_str() {
        "csv" => Ok("csv"),
        "json" => Ok("json"),
        "parquet" => Ok("parquet"),
        "arrow" | "arrow_ipc" => Ok("arrow"),
        other => Err(invalid_intent(format!(
            "unsupported output_format '{other}' (expected csv, json, parquet, or arrow)"
        ))),
    }
}

pub(crate) fn sanitize_label(label: &str) -> Result<String, super::render::SynthesisError> {
    let trimmed = label.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_MESSAGE_LEN {
        return Err(invalid_intent(format!(
            "label must be 1..={MAX_MESSAGE_LEN} characters"
        )));
    }
    if trimmed.chars().any(char::is_control) {
        return Err(invalid_intent("label must not contain control characters"));
    }
    Ok(trimmed.to_string())
}

pub(crate) fn require_active_column(
    active: &[String],
    column: &str,
) -> Result<(), super::render::SynthesisError> {
    validate_column_name(column)?;
    if !active.iter().any(|existing| existing == column) {
        return Err(invalid_intent(format!(
            "unknown column '{column}' not present in active schema"
        )));
    }
    Ok(())
}

pub(crate) fn build_range_expression(
    column: &str,
    min: Option<f64>,
    max: Option<f64>,
) -> Result<String, super::render::SynthesisError> {
    if min.is_some_and(|val| !val.is_finite()) || max.is_some_and(|val| !val.is_finite()) {
        return Err(invalid_intent("validate_range bounds must be finite"));
    }
    match (min, max) {
        (Some(low), Some(high)) if low > high => Err(invalid_intent(
            "validate_range min must be less than or equal to max",
        )),
        (Some(low), Some(high)) => Ok(format!("{column} >= {low} AND {column} <= {high}")),
        (Some(low), None) => Ok(format!("{column} >= {low}")),
        (None, Some(high)) => Ok(format!("{column} <= {high}")),
        (None, None) => Err(invalid_intent(
            "validate_range requires at least one of min or max",
        )),
    }
}

pub(crate) fn invalid_intent(reason: impl Into<String>) -> super::render::SynthesisError {
    super::render::SynthesisError::InvalidIntent {
        reason: reason.into(),
    }
}
