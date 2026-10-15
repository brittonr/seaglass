//! Response parsing for the OMP Eval browser bridge.
//!
//! HTTP transport and browser lifetime are owned by the active Eval runner.

const JSON_X_FIELD: &str = "x";
const JSON_Y_FIELD: &str = "y";
const SCREENSHOT_FIELD: &str = "screenshot";
const DATA_FIELD: &str = "data";
const RESULT_FIELD: &str = "result";
const VALUE_FIELD: &str = "value";
const ERROR_FIELD: &str = "error";
const TEXT_FIELD: &str = "text";
const UNDEFINED_JS_RESULT: &str = "undefined";
const LEVEL_FIELD: &str = "level";
const CONSOLE_LEVEL_LOG: &str = "log";
const CONSOLE_LEVEL_WARN: &str = "warn";
const CONSOLE_LEVEL_ERROR: &str = "error";
const FILL_TARGET_OPERATION: &str = "fill target";
const SCREENSHOT_OPERATION: &str = "screenshot";
const EXEC_JS_OPERATION: &str = "execute JavaScript";
const TEXT_OPERATION: &str = "text extraction";
const CONSOLE_LOGS_OPERATION: &str = "console logs";
pub const SCROLL_OPERATION: &str = "scroll";
const HTTP_BAD_REQUEST: u16 = 400;
const HTTP_NOT_FOUND: u16 = 404;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum WireResponseError {
    #[error("{operation} parse failed: {message}")]
    InvalidJson {
        operation: &'static str,
        message: String,
    },
    #[error("{operation} missing {field}")]
    MissingField {
        operation: &'static str,
        field: &'static str,
    },
    #[error("{operation} {field} out of range")]
    FieldOutOfRange {
        operation: &'static str,
        field: &'static str,
    },
    #[error("{operation} protocol error: {message}")]
    ProtocolError {
        operation: &'static str,
        message: String,
    },
    #[error("{operation} unsupported response: HTTP {status}")]
    UnsupportedResponse {
        operation: &'static str,
        status: u16,
    },
}

pub fn extract_screenshot_b64(body: &serde_json::Value) -> Option<String> {
    body.get(SCREENSHOT_FIELD)?
        .get(DATA_FIELD)?
        .as_str()
        .map(ToOwned::to_owned)
}

pub fn required_screenshot_b64(body: &serde_json::Value) -> Result<String, WireResponseError> {
    extract_screenshot_b64(body).ok_or(WireResponseError::MissingField {
        operation: SCREENSHOT_OPERATION,
        field: DATA_FIELD,
    })
}

pub fn parse_fill_target_center(result: &str) -> Result<Option<(u32, u32)>, WireResponseError> {
    if result == "null" || result.is_empty() {
        return Ok(None);
    }
    let value = serde_json::from_str::<serde_json::Value>(result).map_err(|error| {
        WireResponseError::InvalidJson {
            operation: FILL_TARGET_OPERATION,
            message: error.to_string(),
        }
    })?;
    let x = parse_u32_field(&value, JSON_X_FIELD, FILL_TARGET_OPERATION)?;
    let y = parse_u32_field(&value, JSON_Y_FIELD, FILL_TARGET_OPERATION)?;
    Ok(Some((x, y)))
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "fallible shell and test helpers preserve structured failure evidence; assertions would replace required errors with panics"
    )
)]
pub fn parse_js_result_body(body: &serde_json::Value) -> Result<String, WireResponseError> {
    let result = body
        .get(RESULT_FIELD)
        .ok_or(WireResponseError::MissingField {
            operation: EXEC_JS_OPERATION,
            field: RESULT_FIELD,
        })?;
    if let Some(message) = result.get(ERROR_FIELD).and_then(serde_json::Value::as_str) {
        return Err(WireResponseError::ProtocolError {
            operation: EXEC_JS_OPERATION,
            message: message.to_owned(),
        });
    }
    let Some(value) = result.get(VALUE_FIELD) else {
        return Ok(UNDEFINED_JS_RESULT.to_owned());
    };
    Ok(match value {
        serde_json::Value::String(text) => text.clone(),
        other => other.to_string(),
    })
}

pub fn parse_text_response_body(body: &serde_json::Value) -> Result<String, WireResponseError> {
    required_string_field(body, TEXT_FIELD, TEXT_OPERATION)
}

pub fn parse_console_log_entries(
    result: &str,
) -> Result<Vec<crate::driver::ConsoleEntry>, WireResponseError> {
    if result.is_empty() || result == "[]" {
        return Ok(Vec::new());
    }
    let entries = serde_json::from_str::<Vec<serde_json::Value>>(result).map_err(|error| {
        WireResponseError::InvalidJson {
            operation: CONSOLE_LOGS_OPERATION,
            message: error.to_string(),
        }
    })?;
    entries
        .iter()
        .map(parse_console_log_entry)
        .collect::<Result<Vec<_>, _>>()
}

pub fn unsupported_operation_response(
    operation: &'static str,
    status: u16,
) -> Option<WireResponseError> {
    if status == HTTP_BAD_REQUEST || status == HTTP_NOT_FOUND {
        Some(WireResponseError::UnsupportedResponse { operation, status })
    } else {
        None
    }
}

fn parse_console_log_entry(
    entry: &serde_json::Value,
) -> Result<crate::driver::ConsoleEntry, WireResponseError> {
    let level = parse_console_level(required_string_field(
        entry,
        LEVEL_FIELD,
        CONSOLE_LOGS_OPERATION,
    )?)?;
    let text = required_string_field(entry, TEXT_FIELD, CONSOLE_LOGS_OPERATION)?;
    Ok(crate::driver::ConsoleEntry { level, text })
}

fn parse_console_level(level: String) -> Result<crate::driver::ConsoleLevel, WireResponseError> {
    match level.as_str() {
        CONSOLE_LEVEL_LOG => Ok(crate::driver::ConsoleLevel::Log),
        CONSOLE_LEVEL_WARN => Ok(crate::driver::ConsoleLevel::Warn),
        CONSOLE_LEVEL_ERROR => Ok(crate::driver::ConsoleLevel::Error),
        other => Err(WireResponseError::ProtocolError {
            operation: CONSOLE_LOGS_OPERATION,
            message: format!("unknown console level {other}"),
        }),
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambiguous_params,
        reason = "parameter roles are fixed by the compatibility API and positive and negative adapter tests cover invalid role values"
    )
)]
fn required_string_field(
    value: &serde_json::Value,
    field: &'static str,
    operation: &'static str,
) -> Result<String, WireResponseError> {
    value
        .get(field)
        .and_then(serde_json::Value::as_str)
        .map(ToOwned::to_owned)
        .ok_or(WireResponseError::MissingField { operation, field })
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambiguous_params,
        reason = "parameter roles are fixed by the compatibility API and positive and negative adapter tests cover invalid role values"
    )
)]
fn parse_u32_field(
    value: &serde_json::Value,
    field: &'static str,
    operation: &'static str,
) -> Result<u32, WireResponseError> {
    let raw_value = value
        .get(field)
        .and_then(serde_json::Value::as_u64)
        .ok_or(WireResponseError::MissingField { operation, field })?;
    u32::try_from(raw_value).map_err(|_| WireResponseError::FieldOutOfRange { operation, field })
}
