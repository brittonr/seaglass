//! HTTP route handlers for AI Data Workbench (`POST /ai/profile`, `POST /ai/synthesize`,
//! `POST /diff`) and Hybrid Browser-to-Daemon Arrow IPC Offload (`POST /offload/execute`).

use axum::response::IntoResponse;

/// `POST /ai/profile` — compute a zero-PII column profile with a canonical BLAKE3 receipt.
pub async fn profile_handler(
    headers: axum::http::HeaderMap,
    body: axum::body::Bytes,
) -> Result<axum::Json<crate::workbench::SchemaProfileResponse>, crate::errors::DaemonError> {
    crate::workbench::codec::validate_byte_bound(crate::workbench::codec::ByteBound {
        actual_bytes: body.len(),
        max_bytes: crate::workbench::MAX_WORKBENCH_PAYLOAD_BYTES,
    })
    .map_err(crate::workbench::httphelp::payload_error_to_daemon)?;
    let content_type = crate::workbench::httphelp::media_type_header(&headers, "content-type");
    let response = tokio::task::spawn_blocking(move || {
        crate::workbench::profile_raw_http_bytes(content_type.as_deref(), body.as_ref())
    })
    .await
    .map_err(|error| {
        crate::errors::DaemonError::Execution(format!("profile task failed: {error}"))
    })?
    .map_err(crate::workbench::httphelp::payload_error_to_daemon)?;
    Ok(axum::Json(response))
}

/// `POST /ai/synthesize` — synthesize and strictly validate a declarative Nickel `.ncl` pipeline.
pub async fn synthesize_handler(
    axum::Json(request): axum::Json<crate::workbench::SynthesizePipelineRequest>,
) -> Result<axum::Json<crate::workbench::SynthesizePipelineResponse>, crate::errors::DaemonError> {
    let response =
        tokio::task::spawn_blocking(move || crate::workbench::synthesize_and_validate(&request))
            .await
            .map_err(|error| {
                crate::errors::DaemonError::Execution(format!("synthesis task failed: {error}"))
            })?
            .map_err(crate::workbench::httphelp::synthesis_error_to_daemon)?;
    Ok(axum::Json(response))
}

/// `POST /diff` — compare two bounded tabular inputs with redacted-by-default BLAKE3 receipt.
pub async fn diff_handler(
    axum::Json(request): axum::Json<crate::workbench::TableDiffRequest>,
) -> Result<axum::Json<crate::workbench::TableDiffResponse>, crate::errors::DaemonError> {
    let response =
        tokio::task::spawn_blocking(move || crate::workbench::diff_table_request(&request))
            .await
            .map_err(|error| {
                crate::errors::DaemonError::Execution(format!("diff task failed: {error}"))
            })?
            .map_err(crate::workbench::httphelp::payload_error_to_daemon)?;
    Ok(axum::Json(response))
}

/// `POST /offload/execute` — execute Arrow IPC / CSV payload natively with streaming telemetry.
pub async fn offload_execute_handler(
    axum::extract::State(state): axum::extract::State<std::sync::Arc<crate::state::AppState>>,
    headers: axum::http::HeaderMap,
    body: axum::body::Bytes,
) -> Result<axum::response::Response, crate::errors::DaemonError> {
    debug_assert!(std::sync::Arc::strong_count(&state) >= 1);
    crate::workbench::codec::validate_byte_bound(crate::workbench::codec::ByteBound {
        actual_bytes: body.len(),
        max_bytes: crate::workbench::MAX_OFFLOAD_REQUEST_BYTES,
    })
    .map_err(crate::workbench::httphelp::payload_error_to_daemon)?;

    let content_type = crate::workbench::httphelp::media_type_header(&headers, "content-type");
    let accept = crate::workbench::httphelp::media_type_header(&headers, "accept");
    let decoded = decode_offload_http_request(&headers, content_type.as_deref(), body).await?;
    let output_format =
        crate::workbench::resolve_output_format(accept.as_deref(), decoded.requested_format);
    let is_raw_response = matches!(
        accept.as_deref(),
        Some(
            crate::workbench::MIME_ARROW_FILE
                | crate::workbench::MIME_ARROW_STREAM
                | "application/octet-stream"
                | crate::workbench::MIME_CSV
        )
    );
    debug_assert!(decoded.budget.chunk_rows >= 1);
    let outcome = crate::workbench::execute_offload_service(
        &state,
        decoded.pipeline_source,
        decoded.dataframe,
        decoded.budget,
        output_format,
    )
    .await
    .map_err(crate::workbench::httphelp::offload_error_to_daemon)?;

    Ok(build_offload_http_response(outcome, is_raw_response))
}

struct DecodedOffloadHttp {
    pipeline_source: Option<String>,
    dataframe: polars::frame::DataFrame,
    budget: crate::workbench::OffloadBudget,
    requested_format: Option<crate::workbench::OffloadOutputFormat>,
}

async fn decode_offload_http_request(
    headers: &axum::http::HeaderMap,
    content_type: Option<&str>,
    body: axum::body::Bytes,
) -> Result<DecodedOffloadHttp, crate::errors::DaemonError> {
    debug_assert!(crate::workbench::MAX_OFFLOAD_REQUEST_BYTES > 0);
    let is_raw_arrow = matches!(
        content_type,
        Some(
            crate::workbench::MIME_ARROW_FILE
                | crate::workbench::MIME_ARROW_STREAM
                | "application/octet-stream"
        )
    );
    if is_raw_arrow || content_type == Some(crate::workbench::MIME_CSV) {
        return decode_raw_offload_request(headers, body, is_raw_arrow).await;
    }
    let request: crate::workbench::OffloadExecuteRequest = serde_json::from_slice(body.as_ref())
        .map_err(|error| {
            crate::errors::DaemonError::DataParsing(format!(
                "invalid offload JSON request: {error}"
            ))
        })?;
    let budget = crate::workbench::validate_budget(request.chunk_rows, request.max_memory_bytes)
        .map_err(crate::workbench::httphelp::offload_error_to_daemon)?;
    debug_assert!(budget.chunk_rows >= 1);
    let tabular = crate::workbench::TabularInput {
        input_csv: request.input_csv,
        input_rows: request.input_rows,
        arrow_ipc_base64: request.arrow_ipc_base64,
    };
    let dataframe = tokio::task::spawn_blocking(move || {
        crate::workbench::decode_tabular_input(
            &tabular,
            crate::workbench::MAX_OFFLOAD_REQUEST_BYTES,
        )
    })
    .await
    .map_err(|error| {
        crate::errors::DaemonError::DataParsing(format!("offload decode task failed: {error}"))
    })?
    .map_err(crate::workbench::httphelp::payload_error_to_daemon)?;

    Ok(DecodedOffloadHttp {
        pipeline_source: request.pipeline_source,
        dataframe,
        budget,
        requested_format: request.output_format,
    })
}

async fn decode_raw_offload_request(
    headers: &axum::http::HeaderMap,
    body: axum::body::Bytes,
    is_raw_arrow: bool,
) -> Result<DecodedOffloadHttp, crate::errors::DaemonError> {
    debug_assert!(crate::workbench::MAX_OFFLOAD_REQUEST_BYTES > 0);
    let pipeline_source = crate::workbench::httphelp::decode_header_pipeline(headers)?;
    let chunk_rows = crate::workbench::httphelp::parse_header_int::<u32>(
        headers,
        crate::workbench::HEADER_CHUNK_ROWS,
    )?;
    let max_memory_bytes = crate::workbench::httphelp::parse_header_int::<u64>(
        headers,
        crate::workbench::HEADER_MAX_MEMORY_BYTES,
    )?;
    let budget = crate::workbench::validate_budget(chunk_rows, max_memory_bytes)
        .map_err(crate::workbench::httphelp::offload_error_to_daemon)?;
    debug_assert!(budget.chunk_rows >= 1);
    let dataframe = tokio::task::spawn_blocking(move || {
        if is_raw_arrow {
            crate::workbench::decode_arrow_ipc_bytes(
                body.as_ref(),
                crate::workbench::MAX_OFFLOAD_REQUEST_BYTES,
            )
        } else {
            crate::workbench::decode_csv_bytes(
                body.as_ref(),
                crate::workbench::MAX_OFFLOAD_REQUEST_BYTES,
            )
        }
    })
    .await
    .map_err(|error| {
        crate::errors::DaemonError::DataParsing(format!("offload decode task failed: {error}"))
    })?
    .map_err(crate::workbench::httphelp::payload_error_to_daemon)?;

    let requested_format = Some(if is_raw_arrow {
        crate::workbench::OffloadOutputFormat::ArrowIpc
    } else {
        crate::workbench::OffloadOutputFormat::Csv
    });
    Ok(DecodedOffloadHttp {
        pipeline_source,
        dataframe,
        budget,
        requested_format,
    })
}

fn build_offload_http_response(
    outcome: crate::workbench::OffloadExecOutput,
    is_raw_response: bool,
) -> axum::response::Response {
    debug_assert_eq!(outcome.response.receipt_digest_b3.len(), 64);
    debug_assert!(outcome.response.chunks_processed >= 1);
    let mut response = if is_raw_response {
        if let Some(bytes) = outcome.raw_arrow_bytes {
            ([("content-type", crate::workbench::MIME_ARROW_FILE)], bytes).into_response()
        } else if let Some(csv) = outcome.raw_csv_text {
            ([("content-type", crate::workbench::MIME_CSV)], csv).into_response()
        } else {
            axum::Json(&outcome.response).into_response()
        }
    } else {
        axum::Json(&outcome.response).into_response()
    };

    let ooc_str = if outcome.response.out_of_core_active {
        "true"
    } else {
        "false"
    };
    let rows_out_str = outcome.response.rows_out.to_string();
    let chunks_str = outcome.response.chunks_processed.to_string();
    crate::workbench::httphelp::insert_header_value(
        response.headers_mut(),
        crate::workbench::httphelp::HeaderEntry {
            name: crate::workbench::HEADER_RECEIPT_DIGEST,
            value: &outcome.response.receipt_digest_b3,
        },
    );
    crate::workbench::httphelp::insert_header_value(
        response.headers_mut(),
        crate::workbench::httphelp::HeaderEntry {
            name: crate::workbench::HEADER_ROWS_OUT,
            value: &rows_out_str,
        },
    );
    crate::workbench::httphelp::insert_header_value(
        response.headers_mut(),
        crate::workbench::httphelp::HeaderEntry {
            name: crate::workbench::HEADER_OUT_OF_CORE_ACTIVE,
            value: ooc_str,
        },
    );
    crate::workbench::httphelp::insert_header_value(
        response.headers_mut(),
        crate::workbench::httphelp::HeaderEntry {
            name: crate::workbench::HEADER_CHUNKS_PROCESSED,
            value: &chunks_str,
        },
    );
    response
}
