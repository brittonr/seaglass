//! HTTP header parsing and error mapping helpers for workbench and offload routes.

pub(crate) struct HeaderEntry<'a> {
    pub name: &'static str,
    pub value: &'a str,
}

pub(crate) fn insert_header_value(headers: &mut axum::http::HeaderMap, entry: HeaderEntry<'_>) {
    if let Ok(parsed) = axum::http::HeaderValue::from_str(entry.value) {
        headers.insert(
            axum::http::header::HeaderName::from_static(entry.name),
            parsed,
        );
    }
}

pub(crate) fn media_type_header(headers: &axum::http::HeaderMap, name: &str) -> Option<String> {
    let raw = headers.get(name)?.to_str().ok()?;
    let trimmed = raw.split(';').next().unwrap_or(raw).trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_ascii_lowercase())
    }
}

pub(crate) fn decode_header_pipeline(
    headers: &axum::http::HeaderMap,
) -> Result<Option<String>, crate::errors::DaemonError> {
    let Some(header) = headers.get(super::offloaddto::HEADER_PIPELINE_BASE64) else {
        return Ok(None);
    };
    let encoded = header.to_str().map_err(|error| {
        crate::errors::DaemonError::DataParsing(format!("invalid pipeline header UTF-8: {error}"))
    })?;
    let max_bytes = super::codec::count_u32(crate::pipeline_source::PIPELINE_SOURCE_MAX_BYTES);
    let bytes =
        super::b64::decode_base64_strict(encoded, max_bytes).map_err(payload_error_to_daemon)?;
    String::from_utf8(bytes).map(Some).map_err(|error| {
        crate::errors::DaemonError::DataParsing(format!(
            "decoded pipeline header invalid UTF-8: {error}"
        ))
    })
}

pub(crate) fn parse_header_int<T: std::str::FromStr>(
    headers: &axum::http::HeaderMap,
    name: &'static str,
) -> Result<Option<T>, crate::errors::DaemonError>
where
    T::Err: std::fmt::Display,
{
    let Some(header) = headers.get(name) else {
        return Ok(None);
    };
    let text = header.to_str().map_err(|error| {
        crate::errors::DaemonError::DataParsing(format!("invalid header '{name}': {error}"))
    })?;
    text.trim().parse::<T>().map(Some).map_err(|error| {
        crate::errors::DaemonError::DataParsing(format!("invalid integer header '{name}': {error}"))
    })
}

pub(crate) fn payload_error_to_daemon(
    error: super::codec::PayloadError,
) -> crate::errors::DaemonError {
    if let super::codec::PayloadError::BodyTooLarge { max_bytes, .. } = error {
        return crate::errors::DaemonError::BodyTooLarge { max_bytes };
    }
    if let super::codec::PayloadError::InvalidInput { reason } = error {
        return crate::errors::DaemonError::DataParsing(reason);
    }
    crate::errors::DaemonError::Serialization(error.to_string())
}

pub(crate) fn synthesis_error_to_daemon(
    error: super::render::SynthesisError,
) -> crate::errors::DaemonError {
    if let super::render::SynthesisError::InvalidIntent { reason } = error {
        return crate::errors::DaemonError::DataParsing(reason);
    }
    crate::errors::DaemonError::PipelineEvaluation(error.to_string())
}

pub(crate) fn offload_error_to_daemon(
    error: super::offloaddto::OffloadError,
) -> crate::errors::DaemonError {
    if let super::offloaddto::OffloadError::BodyTooLarge { max_bytes, .. } = error {
        return crate::errors::DaemonError::BodyTooLarge { max_bytes };
    }
    if let super::offloaddto::OffloadError::Forbidden { reason } = error {
        return crate::errors::DaemonError::Forbidden(reason);
    }
    if let super::offloaddto::OffloadError::InvalidInput { reason } = error {
        return crate::errors::DaemonError::DataParsing(reason);
    }
    if let super::offloaddto::OffloadError::PipelineEvaluation { reason } = error {
        return crate::errors::DaemonError::PipelineEvaluation(reason);
    }
    if let super::offloaddto::OffloadError::Execution { reason } = error {
        return crate::errors::DaemonError::Execution(reason);
    }
    crate::errors::DaemonError::Serialization(error.to_string())
}
