//! Native multi-threaded Polars offload execution with chunked out-of-core support and receipts.

const OFFLOAD_DIGEST_DOMAIN: &str = "seaglass.offload-execute.v1";
const BYTES_PER_MEBIBYTE: u64 = 1_048_576;

/// Inputs required to execute one synchronous offload request on a blocking worker thread.
pub struct OffloadExecInput<'a> {
    pub pipeline: &'a seaglass_types::pipeline::Pipeline,
    pub dataframe: polars::frame::DataFrame,
    pub budget: super::offloaddto::OffloadBudget,
    pub output_format: super::offloaddto::OffloadOutputFormat,
    pub provider_host: Option<seaglass_runtime::process_ports::ProviderHostCapability>,
    pub execution_timestamp: chrono::DateTime<chrono::Utc>,
}

/// Completed offload execution output ready to return as raw bytes or a JSON envelope.
pub struct OffloadExecOutput {
    pub response: super::offloaddto::OffloadExecuteResponse,
    pub raw_arrow_bytes: Option<Vec<u8>>,
    pub raw_csv_text: Option<String>,
}

#[derive(serde::Serialize)]
struct CanonicalOffloadSeal<'a> {
    schema_version: &'a str,
    rows_in: u64,
    rows_out: u64,
    columns: &'a [super::offloaddto::OffloadColumnSummary],
    out_of_core_active: bool,
    chunks_processed: u64,
    validation_passed: bool,
    validation_error_count: u64,
    output_digest_b3: &'a str,
}

struct ChunkRunSummary {
    dataframe: polars::frame::DataFrame,
    out_of_core_active: bool,
    chunks_processed: u64,
    validation_error_count: u64,
}

#[derive(Clone, Copy)]
struct ChunkSizePlan {
    total_rows: usize,
    requested_rows: usize,
    is_memory_triggered: bool,
}

/// Execute an offload request via Seaglass's multi-threaded Polars engine.
pub fn execute_offload_sync(
    input: OffloadExecInput<'_>,
) -> Result<OffloadExecOutput, super::offloaddto::OffloadError> {
    super::offloaddto::validate_offload_pipeline_paths(input.pipeline)?;
    let rows_in = super::codec::count_u64(input.dataframe.height());
    let summary = run_pipeline_chunks(&input)?;
    let rows_out = super::codec::count_u64(summary.dataframe.height());
    let columns = collect_columns(&summary.dataframe);
    debug_assert!(summary.chunks_processed >= 1);
    debug_assert_eq!(columns.len(), summary.dataframe.width());

    let encoded = super::wire::serialize_offload_output(&summary.dataframe, input.output_format)?;
    let is_validation_passed = summary.validation_error_count == 0;
    let seal = CanonicalOffloadSeal {
        schema_version: super::offloaddto::OFFLOAD_SCHEMA_VERSION,
        rows_in,
        rows_out,
        columns: &columns,
        out_of_core_active: summary.out_of_core_active,
        chunks_processed: summary.chunks_processed,
        validation_passed: is_validation_passed,
        validation_error_count: summary.validation_error_count,
        output_digest_b3: &encoded.output_digest_b3,
    };
    let receipt_digest_b3 = super::codec::canonical_blake3_hex(OFFLOAD_DIGEST_DOMAIN, &seal)
        .map_err(|error| super::offloaddto::OffloadError::Serialization {
            reason: error.to_string(),
        })?;
    let arrow_ipc_base64 = encoded
        .raw_arrow_bytes
        .as_deref()
        .map(super::b64::encode_base64);
    let execution_mode = if summary.out_of_core_active {
        "chunked_out_of_core".to_string()
    } else {
        "in_memory".to_string()
    };

    let response = super::offloaddto::OffloadExecuteResponse {
        schema_version: super::offloaddto::OFFLOAD_SCHEMA_VERSION.to_string(),
        receipt_digest_b3,
        rows_in,
        rows_out,
        columns,
        output_format: input.output_format,
        arrow_ipc_base64,
        output_csv: encoded.raw_csv_text.clone(),
        output_rows: encoded.output_rows,
        out_of_core_active: summary.out_of_core_active,
        chunks_processed: summary.chunks_processed,
        chunk_rows: input.budget.chunk_rows,
        max_memory_bytes: input.budget.max_memory_bytes,
        execution_mode,
        validation_passed: is_validation_passed,
        validation_error_count: summary.validation_error_count,
    };
    Ok(OffloadExecOutput {
        response,
        raw_arrow_bytes: encoded.raw_arrow_bytes,
        raw_csv_text: encoded.raw_csv_text,
    })
}

fn run_pipeline_chunks(
    input: &OffloadExecInput<'_>,
) -> Result<ChunkRunSummary, super::offloaddto::OffloadError> {
    let total_rows = input.dataframe.height();
    let chunk_row_count = usize::try_from(input.budget.chunk_rows).map_err(|_| {
        super::offloaddto::OffloadError::InvalidInput {
            reason: "chunk_rows does not fit platform usize".to_string(),
        }
    })?;
    debug_assert!(chunk_row_count >= 1);
    let estimated_bytes = super::codec::count_u64(input.dataframe.estimated_size());
    let is_memory_triggered = input
        .budget
        .max_memory_bytes
        .is_some_and(|limit_bytes| estimated_bytes > limit_bytes && total_rows > 1);
    let is_chunked =
        (input.budget.explicit_chunk_rows && total_rows > chunk_row_count) || is_memory_triggered;
    debug_assert!(!is_chunked || total_rows > 0);

    if !is_chunked {
        let (out_df, errors) = run_single_slice(input, input.dataframe.clone(), false)?;
        return Ok(ChunkRunSummary {
            dataframe: out_df,
            out_of_core_active: false,
            chunks_processed: 1,
            validation_error_count: errors,
        });
    }

    let effective_chunk_rows = resolve_chunk_row_count(ChunkSizePlan {
        total_rows,
        requested_rows: chunk_row_count,
        is_memory_triggered,
    });
    let mut combined: Option<polars::frame::DataFrame> = None;
    let mut chunks_processed: u64 = 0;
    let mut total_errors: u64 = 0;
    let mut start_row_index: usize = 0;

    while start_row_index < total_rows {
        let slice_row_count = effective_chunk_rows.min(total_rows.saturating_sub(start_row_index));
        let slice_start_index = i64::try_from(start_row_index).map_err(|_| {
            super::offloaddto::OffloadError::Execution {
                reason: "chunk row offset exceeds i64".to_string(),
            }
        })?;
        let slice_df = input.dataframe.slice(slice_start_index, slice_row_count);
        let (chunk_out, chunk_errors) = run_single_slice(input, slice_df, true)?;
        total_errors = total_errors.saturating_add(chunk_errors);
        chunks_processed = chunks_processed.saturating_add(1);
        match combined.as_mut() {
            Some(acc) => {
                acc.vstack_mut(&chunk_out).map_err(|error| {
                    super::offloaddto::OffloadError::Execution {
                        reason: format!("chunk vertical concat failed: {error}"),
                    }
                })?;
            }
            None => combined = Some(chunk_out),
        }
        start_row_index = start_row_index.saturating_add(slice_row_count);
    }

    let dataframe = combined.unwrap_or_else(polars::frame::DataFrame::empty);
    Ok(ChunkRunSummary {
        dataframe,
        out_of_core_active: true,
        chunks_processed: chunks_processed.max(1),
        validation_error_count: total_errors,
    })
}

const fn resolve_chunk_row_count(plan: ChunkSizePlan) -> usize {
    if plan.is_memory_triggered && plan.requested_rows >= plan.total_rows {
        let half = plan.total_rows / 2;
        if half == 0 {
            1
        } else {
            half
        }
    } else if plan.requested_rows == 0 {
        1
    } else {
        plan.requested_rows
    }
}

fn run_single_slice(
    input: &OffloadExecInput<'_>,
    slice_df: polars::frame::DataFrame,
    is_out_of_core_active: bool,
) -> Result<(polars::frame::DataFrame, u64), super::offloaddto::OffloadError> {
    debug_assert_eq!(slice_df.width(), slice_df.columns().len());
    let runtime_table = seaglass_runtime::adapters::polars::data_frame_to_runtime_table(&slice_df)
        .map_err(|error| super::offloaddto::OffloadError::Execution {
            reason: error.to_string(),
        })?;
    let options = build_offload_options(input, is_out_of_core_active);
    debug_assert!(options.require_explicit_execution_timestamp);
    let result = seaglass_runtime::execute_in_memory(seaglass_runtime::InMemoryRuntimeRequest {
        pipeline: input.pipeline.durable_spec(),
        input: runtime_table,
        options,
    })
    .map_err(|error| super::offloaddto::OffloadError::Execution {
        reason: error.to_string(),
    })?;
    let error_count = super::codec::count_u64(result.validation.error_count);
    let output_df = seaglass_runtime::adapters::polars::runtime_table_to_data_frame(result.output)
        .map_err(|error| super::offloaddto::OffloadError::Execution {
            reason: error.to_string(),
        })?;
    Ok((output_df, error_count))
}

fn build_offload_options(
    input: &OffloadExecInput<'_>,
    is_out_of_core_active: bool,
) -> seaglass_runtime::ExecutionOptions {
    debug_assert!(input.budget.chunk_rows >= 1);
    let mem_mb_u64 = input
        .budget
        .max_memory_bytes
        .map(|bytes| bytes.div_ceil(BYTES_PER_MEBIBYTE).max(1));
    let mut options = seaglass_runtime::ExecutionOptions::new();
    options.execution_timestamp = Some(input.execution_timestamp);
    options.require_explicit_execution_timestamp = true;
    options.enable_parallel = true;
    options.provider_host = input.provider_host.clone();
    if let Some(mb) = mem_mb_u64 {
        options.enable_memory_budget = true;
        options.memory_budget_mb = usize::try_from(mb).ok();
    }
    if is_out_of_core_active {
        options.enable_streaming = true;
        options.streaming_config = Some(seaglass_runtime::StreamingConfig {
            enabled: true,
            chunk_size: input.budget.chunk_rows,
            auto_streaming_threshold_mb: mem_mb_u64.unwrap_or(64),
            show_progress: false,
            max_chunk_memory_mb: mem_mb_u64.unwrap_or(64),
        });
    }
    debug_assert!(options.enable_parallel);
    options
}

fn collect_columns(
    dataframe: &polars::frame::DataFrame,
) -> Vec<super::offloaddto::OffloadColumnSummary> {
    dataframe
        .columns()
        .iter()
        .map(|col| super::offloaddto::OffloadColumnSummary {
            name: col.name().to_string(),
            data_type: format!("{}", col.dtype()),
        })
        .collect()
}
