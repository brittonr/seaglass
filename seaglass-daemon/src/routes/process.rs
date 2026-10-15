//! POST /process — accept data, run pipeline, return transformed result.

use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::{IntoResponse, Response};

use super::process_data_plane::{
    OutputPayload, ParseInputRequest, ProcessDataPlaneError, SerializeOutputRequest,
};
use super::process_runtime::{ProcessRuntimeError, ProcessRuntimeRequest};

use crate::errors::DaemonError;
use crate::state::AppState;

/// POST /process handler.
pub async fn process_handler(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, DaemonError> {
    debug_assert!(
        super::process_core::MAX_PROCESS_BYTES > 0,
        "max process bytes must be positive"
    );

    validate_body_size(body.len())?;

    let formats = negotiate_formats(&headers)?;
    let input_format = formats.input;
    let output_format = formats.output;

    let parsed = super::process_data_plane::parse_input(ParseInputRequest {
        data: body.as_ref(),
        format: input_format,
    })
    .map_err(data_plane_error_to_daemon)?;

    // Acquire read lock on pipeline
    let guard = state.pipeline.read().await;
    let loaded = guard.as_ref().ok_or(DaemonError::NoPipeline)?;

    let pipeline = loaded.pipeline.clone();
    drop(guard);

    let result = super::process_runtime::execute_process_pipeline(ProcessRuntimeRequest {
        pipeline: &pipeline,
        input: parsed.dataframe,
        execution_timestamp: process_execution_timestamp(),
    })
    .map_err(runtime_error_to_daemon)?;

    state.increment_requests();

    let payload = super::process_data_plane::serialize_output(SerializeOutputRequest {
        dataframe: &result.dataframe,
        format: output_format,
    })
    .map_err(data_plane_error_to_daemon)?;
    Ok(output_payload_to_response(payload))
}

fn validate_body_size(body_len: usize) -> Result<(), DaemonError> {
    super::process_core::validate_process_body_size(body_len).map_err(|error| match error {
        super::process_core::BodyAdmissionError::BodyTooLarge { max_bytes, .. } => {
            DaemonError::BodyTooLarge { max_bytes }
        }
    })
}

fn output_payload_to_response(payload: OutputPayload) -> Response {
    match payload {
        OutputPayload::Text { content_type, body } => {
            ([("content-type", content_type)], body).into_response()
        }
        OutputPayload::Bytes { content_type, body } => {
            ([("content-type", content_type)], body).into_response()
        }
    }
}

fn data_plane_error_to_daemon(error: ProcessDataPlaneError) -> DaemonError {
    match error {
        ProcessDataPlaneError::DataParsing { reason } => DaemonError::DataParsing(reason),
        ProcessDataPlaneError::Serialization { reason } => DaemonError::Serialization(reason),
        ProcessDataPlaneError::UnsupportedFormat { format } => {
            DaemonError::UnsupportedContentType(format!("{format:?}"))
        }
    }
}

fn runtime_error_to_daemon(error: ProcessRuntimeError) -> DaemonError {
    match error {
        ProcessRuntimeError::InputAdapter { reason } => DaemonError::DataParsing(reason),
        ProcessRuntimeError::Execution { reason } => DaemonError::Execution(reason),
        ProcessRuntimeError::OutputAdapter { reason } => DaemonError::Execution(reason),
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambient_clock,
        reason = "daemon route shell captures semantic runtime execution timestamp"
    )
)]
fn process_execution_timestamp() -> chrono::DateTime<chrono::Utc> {
    chrono::Utc::now()
}

/// Shell adapter: extract Axum headers and delegate protocol negotiation to the core.
fn negotiate_formats(
    headers: &HeaderMap,
) -> Result<super::process_core::NegotiatedFormats, DaemonError> {
    super::process_core::negotiate_formats(
        header_text(headers, "content-type"),
        header_text(headers, "accept"),
    )
    .map_err(|error| match error {
        super::process_core::NegotiationError::UnsupportedContentType { value } => {
            DaemonError::UnsupportedContentType(value)
        }
    })
}

fn header_text<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name).and_then(|value| value.to_str().ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routes::process_core;
    use crate::state::AppState;
    use axum::http::StatusCode;
    use web_time::Instant;

    const TEST_NODE_ID: &str = "test-node";
    const CSV_FIXTURE: &str = "name\nalice\n";
    const LIMIT_INCREMENT: usize = 1;

    #[test]
    fn body_size_accepts_limit() {
        validate_body_size(process_core::MAX_PROCESS_BYTES)
            .expect("limit-sized body should be accepted");
    }

    #[test]
    fn body_size_rejects_oversized_request() {
        let oversized = process_core::MAX_PROCESS_BYTES
            .checked_add(LIMIT_INCREMENT)
            .expect("oversized test length should fit usize");

        let error = validate_body_size(oversized).expect_err("oversized body should fail");

        assert!(matches!(
            error,
            DaemonError::BodyTooLarge {
                max_bytes: process_core::MAX_PROCESS_BYTES
            }
        ));
    }

    #[tokio::test]
    async fn process_handler_reports_no_pipeline_after_valid_parse() {
        let state = Arc::new(AppState::new_at(TEST_NODE_ID.to_string(), Instant::now()));
        let response = process_handler(
            State(state),
            HeaderMap::new(),
            Bytes::from_static(CSV_FIXTURE.as_bytes()),
        )
        .await
        .expect_err("missing loaded pipeline should be reported");

        assert!(matches!(response, DaemonError::NoPipeline));
    }

    #[test]
    fn daemon_error_mapping_preserves_data_plane_categories() {
        let error = data_plane_error_to_daemon(ProcessDataPlaneError::UnsupportedFormat {
            format: seaglass_data_io::file_formats::FileFormat::Xml,
        });
        let response = error.into_response();

        assert_eq!(response.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);
    }

    #[test]
    fn daemon_error_mapping_preserves_runtime_categories() {
        let error = runtime_error_to_daemon(ProcessRuntimeError::InputAdapter {
            reason: "empty column".to_string(),
        });
        let response = error.into_response();

        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }
}
