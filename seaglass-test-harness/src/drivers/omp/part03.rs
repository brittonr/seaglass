fn protocol_response_error(error: crate::drivers::wire::WireResponseError) -> crate::driver::DriverError {
    crate::driver::DriverError::Other(error.to_string())
}

fn js_response_error(error: crate::drivers::wire::WireResponseError) -> crate::driver::DriverError {
    crate::driver::DriverError::JsError(error.to_string())
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "the pinned compiler rejects const evaluation because this helper implements a trait or calls non-const library operations"))]
/// Map an HTTP error to a more specific `DriverError` when possible.
fn map_tab_error(err: reqwest::Error, tab_id: &str) -> crate::driver::DriverError {
    if err.status() == Some(reqwest::StatusCode::NOT_FOUND) {
        crate::driver::DriverError::TabNotFound(tab_id.to_owned())
    } else {
        crate::driver::DriverError::Http(err)
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::ambiguous_params, reason = "parameter roles are fixed by the compatibility API and positive and negative adapter tests cover invalid role values"))]
fn map_operation_http_error(
    err: reqwest::Error,
    tab_id: &str,
    operation: &'static str,
) -> crate::driver::DriverError {
    match err.status() {
        Some(status) => crate::driver::DriverError::Other(format!(
            "{operation} request failed for tab {tab_id}: HTTP {status}"
        )),
        None => crate::driver::DriverError::Http(err),
    }
}

/// Decode a base64 string (standard alphabet) to bytes.
fn base64_decode(input: &str) -> Result<Vec<u8>, crate::driver::DriverError> {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD
        .decode(input.trim())
        .map_err(|e| crate::driver::DriverError::Other(format!("base64 decode failed: {e}")))
}
