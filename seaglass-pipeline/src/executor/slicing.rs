//! Row-chunk slicing and sink-limit projection helpers for streaming output publication.

type ExecError = super::ExecutorError;
type ExecOptions = super::ExecutionOptions;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct DataFrameRowChunk {
    pub(super) start_row_index: i64,
    pub(super) len_rows: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct RowChunkPlanRequest {
    pub(super) total_rows: usize,
    pub(super) max_chunk_rows: usize,
}

pub(super) fn streaming_output_row_chunks(
    request: RowChunkPlanRequest,
) -> Result<Vec<DataFrameRowChunk>, ExecError> {
    if request.max_chunk_rows == 0 {
        return Err(ExecError::Configuration(
            "streaming output chunk row limit must be positive".to_string(),
        ));
    }
    debug_assert_ne!(request.max_chunk_rows, 0);

    if request.total_rows == 0 {
        return Ok(vec![DataFrameRowChunk {
            start_row_index: 0,
            len_rows: 0,
        }]);
    }

    let numerator = request
        .total_rows
        .saturating_add(request.max_chunk_rows.saturating_sub(1));
    let chunk_count = numerator
        .checked_div(request.max_chunk_rows)
        .ok_or_else(|| {
            ExecError::Configuration(
                "streaming output chunk row limit must be positive".to_string(),
            )
        })?;
    let mut chunks = Vec::with_capacity(chunk_count);
    let mut cursor_rows: usize = 0;
    while cursor_rows < request.total_rows {
        let remaining_rows = request.total_rows.saturating_sub(cursor_rows);
        let len_rows = remaining_rows.min(request.max_chunk_rows);
        chunks.push(DataFrameRowChunk {
            start_row_index: row_offset_to_i64(cursor_rows)?,
            len_rows,
        });
        cursor_rows = cursor_rows.saturating_add(len_rows);
    }
    debug_assert_eq!(chunks.len(), chunk_count);
    Ok(chunks)
}

pub(super) fn row_offset_to_i64(cursor_rows: usize) -> Result<i64, ExecError> {
    i64::try_from(cursor_rows).map_err(|_| {
        ExecError::Configuration(format!(
            "streaming output row offset {cursor_rows} exceeds platform slice capacity"
        ))
    })
}

/// Native file sink bounds: the writer defaults, with caller-requested overrides.
pub(super) fn native_file_sink_limits(
    options: &ExecOptions,
) -> super::data_format::NativeFileSinkLimits {
    let defaults = super::data_format::NativeFileSinkLimits::default();
    super::data_format::NativeFileSinkLimits {
        max_rows: options.max_output_rows.unwrap_or(defaults.max_rows),
        max_estimated_bytes: options
            .max_output_estimated_bytes
            .unwrap_or(defaults.max_estimated_bytes),
        ..defaults
    }
}

/// Streaming file sink bounds: the writer defaults, with caller-requested overrides.
pub(super) fn streaming_file_sink_limits(
    options: &ExecOptions,
) -> crate::streaming::writer::StreamingSinkLimits {
    let defaults = crate::streaming::writer::StreamingSinkLimits::default();
    crate::streaming::writer::StreamingSinkLimits {
        max_rows: options.max_output_rows.unwrap_or(defaults.max_rows),
        max_estimated_bytes: options
            .max_output_estimated_bytes
            .unwrap_or(defaults.max_estimated_bytes),
        ..defaults
    }
}
