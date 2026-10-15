//! Imperative shell: streaming chunk-based writers for CSV, Parquet, JSON, and XML output formats.
//!
//! r[verify pipeline-execution.streaming-io-capability-boundary.scenario.compatibility]
//! r[impl pipeline-execution.streaming-io-port-boundary.compatibility]

use super::sink_plan::{
    plan_streaming_sink_cleanup, plan_streaming_sink_commit, plan_streaming_sink_open,
    StreamingIoFact, StreamingSinkCleanupRequest, StreamingSinkCommitRequest,
    StreamingSinkLifecycleFacts, StreamingSinkOpenPlan, StreamingSinkOpenRequest,
    StreamingSinkProgressFact,
};
use crate::executor::output_path_policy::RelativeOutputPath;
use crate::executor::ExecutorError;
use polars::prelude::*;
use quick_xml::events::{BytesEnd, BytesStart, BytesText, Event};
use quick_xml::writer::Writer;
use seaglass_data_io::file_formats::{
    ensure_tabular_path_supported, PRESERVES_TABULAR_DATA_IO_UNSUPPORTED_REASON,
};

const CSV_ESTIMATED_ROW_BYTES: usize = 100;
const JSON_ESTIMATED_ROW_BYTES: usize = 200;
const DEFAULT_STREAMING_SINK_MAX_ROWS: usize = 1_000_000;
const DEFAULT_STREAMING_SINK_MAX_CHUNK_ROWS: usize = 100_000;
const DEFAULT_STREAMING_SINK_MAX_CHUNKS: usize = 100_000;
const DEFAULT_STREAMING_SINK_MAX_COLUMNS: usize = 10_000;
const DEFAULT_STREAMING_SINK_MAX_SCHEMA_FIELDS: usize = DEFAULT_STREAMING_SINK_MAX_COLUMNS;
const DEFAULT_STREAMING_SINK_MAX_ESTIMATED_BYTES: usize = 200_000_000;
const DEFAULT_STREAMING_SINK_BYTES_PER_CELL: usize = 64;
const STREAMING_OUTPUT_TEMP_EXTENSION: &str = "streaming-tmp";
const STREAMING_SINK_DENY_OVERWRITE: bool = false;
const PARQUET_MAX_CHUNKS_IN_MEMORY: usize = 10;
const PARQUET_CHUNK_FILES_INITIAL_CAPACITY: usize = 5;

/// Canonical streaming file output sink format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamingSinkFormat {
    Csv,
    Parquet,
    Json,
    Xml,
}

impl StreamingSinkFormat {
    fn from_requested(format: &str) -> Result<Self, ExecutorError> {
        match format.trim().to_ascii_lowercase().as_str() {
            "csv" => Ok(Self::Csv),
            "parquet" => Ok(Self::Parquet),
            "json" | "jsonl" | "ndjson" => Ok(Self::Json),
            "xml" => Ok(Self::Xml),
            "excel" | "xlsx" | "xls" => Err(ExecutorError::UnsupportedFormat(
                "Excel streaming sinks are not supported; use bounded native .xlsx export instead"
                    .to_string(),
            )),
            "yaml" | "yml" | "toml" => Err(ExecutorError::UnsupportedFormat(
                "format is not part of the CSV/Parquet/JSON/generated XML streaming sink matrix"
                    .to_string(),
            )),
            "pr" | "prb" | "preserves" => Err(ExecutorError::UnsupportedFormat(
                PRESERVES_TABULAR_DATA_IO_UNSUPPORTED_REASON.to_string(),
            )),
            _ => Err(ExecutorError::UnsupportedFormat(format.to_string())),
        }
    }
}

/// DataFrame chunk shape used by pure streaming sink policy checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StreamingSinkShape {
    pub row_count: usize,
    pub column_count: usize,
    pub schema_field_count: usize,
    pub estimated_byte_count: usize,
    pub has_empty_column_name: bool,
}

impl StreamingSinkShape {
    pub fn from_dataframe(dataframe: &DataFrame) -> Self {
        let row_count = dataframe.height();
        let column_count = dataframe.width();
        let schema_field_count = dataframe.columns().len();
        let estimated_byte_count = estimate_streaming_sink_byte_count(row_count, column_count);
        let has_empty_column_name = dataframe
            .columns()
            .iter()
            .any(|column| column.name().as_str().trim().is_empty());
        Self {
            row_count,
            column_count,
            schema_field_count,
            estimated_byte_count,
            has_empty_column_name,
        }
    }
}

/// Configurable streaming output sink bounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StreamingSinkLimits {
    pub max_rows: usize,
    pub max_chunk_rows: usize,
    pub max_chunks: usize,
    pub max_columns: usize,
    pub max_schema_fields: usize,
    pub max_estimated_bytes: usize,
}

impl Default for StreamingSinkLimits {
    fn default() -> Self {
        Self {
            max_rows: DEFAULT_STREAMING_SINK_MAX_ROWS,
            max_chunk_rows: DEFAULT_STREAMING_SINK_MAX_CHUNK_ROWS,
            max_chunks: DEFAULT_STREAMING_SINK_MAX_CHUNKS,
            max_columns: DEFAULT_STREAMING_SINK_MAX_COLUMNS,
            max_schema_fields: DEFAULT_STREAMING_SINK_MAX_SCHEMA_FIELDS,
            max_estimated_bytes: DEFAULT_STREAMING_SINK_MAX_ESTIMATED_BYTES,
        }
    }
}

/// Pure writer-construction policy request.
#[derive(Debug, Clone, Copy)]
pub struct StreamingSinkPolicyRequest<'a> {
    pub file_path: &'a RelativeOutputPath,
    pub format: &'a str,
    pub limits: StreamingSinkLimits,
}

/// Accumulated streaming sink state used by pure chunk bounds checks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StreamingSinkState {
    pub chunk_count: usize,
    pub row_count: usize,
    pub estimated_byte_count: usize,
}

/// Pure chunk-write policy request.
#[derive(Debug, Clone, Copy)]
pub struct StreamingSinkChunkPolicyRequest {
    pub format: StreamingSinkFormat,
    pub limits: StreamingSinkLimits,
    pub state: StreamingSinkState,
    pub shape: StreamingSinkShape,
}

/// r[impl pipeline-execution.streaming-io-port-boundary.core]
/// Functional core: validate format/path metadata before constructing a streaming writer.
pub fn validate_streaming_sink_policy(
    request: StreamingSinkPolicyRequest<'_>,
) -> Result<StreamingSinkFormat, ExecutorError> {
    if request.file_path.as_path().as_os_str().is_empty() {
        return Err(ExecutorError::Configuration(
            "streaming output file path must not be empty".to_string(),
        ));
    }
    ensure_tabular_path_supported(request.file_path.as_path().to_string_lossy().as_ref())
        .map_err(|error| ExecutorError::UnsupportedFormat(error.to_string()))?;
    validate_streaming_sink_limits(request.limits)?;
    StreamingSinkFormat::from_requested(request.format)
}

/// Functional core: validate a chunk and return the post-write state.
pub fn validate_streaming_sink_chunk(
    request: StreamingSinkChunkPolicyRequest,
) -> Result<StreamingSinkState, ExecutorError> {
    validate_streaming_sink_shape(request.shape, request.limits)?;
    let next_chunk_count = request.state.chunk_count.saturating_add(1);
    let next_row_count = request
        .state
        .row_count
        .saturating_add(request.shape.row_count);
    let next_estimated_byte_count = request
        .state
        .estimated_byte_count
        .saturating_add(request.shape.estimated_byte_count);

    if next_chunk_count > request.limits.max_chunks {
        return Err(ExecutorError::Configuration(format!(
            "streaming file sink has {next_chunk_count} chunks, exceeding limit {}",
            request.limits.max_chunks
        )));
    }
    if next_row_count > request.limits.max_rows {
        return Err(ExecutorError::MemoryBudgetExceeded {
            requested_bytes: saturating_usize_to_u64(next_row_count),
            limit_bytes: saturating_usize_to_u64(request.limits.max_rows),
        });
    }
    if next_estimated_byte_count > request.limits.max_estimated_bytes {
        return Err(ExecutorError::MemoryBudgetExceeded {
            requested_bytes: saturating_usize_to_u64(next_estimated_byte_count),
            limit_bytes: saturating_usize_to_u64(request.limits.max_estimated_bytes),
        });
    }

    Ok(StreamingSinkState {
        chunk_count: next_chunk_count,
        row_count: next_row_count,
        estimated_byte_count: next_estimated_byte_count,
    })
}

fn validate_streaming_sink_limits(limits: StreamingSinkLimits) -> Result<(), ExecutorError> {
    if limits.max_chunks == 0 {
        return Err(ExecutorError::Configuration(
            "streaming file sink max_chunks must be positive".to_string(),
        ));
    }
    if limits.max_columns == 0 {
        return Err(ExecutorError::Configuration(
            "streaming file sink max_columns must be positive".to_string(),
        ));
    }
    if limits.max_schema_fields == 0 {
        return Err(ExecutorError::Configuration(
            "streaming file sink max_schema_fields must be positive".to_string(),
        ));
    }
    Ok(())
}

fn validate_streaming_sink_shape(
    shape: StreamingSinkShape,
    limits: StreamingSinkLimits,
) -> Result<(), ExecutorError> {
    if shape.has_empty_column_name {
        return Err(ExecutorError::Configuration(
            "streaming file sink schema contains an empty column name".to_string(),
        ));
    }
    if shape.row_count > limits.max_chunk_rows {
        return Err(ExecutorError::MemoryBudgetExceeded {
            requested_bytes: saturating_usize_to_u64(shape.row_count),
            limit_bytes: saturating_usize_to_u64(limits.max_chunk_rows),
        });
    }
    if shape.column_count > limits.max_columns {
        return Err(ExecutorError::Configuration(format!(
            "streaming file sink has {} columns, exceeding limit {}",
            shape.column_count, limits.max_columns
        )));
    }
    if shape.schema_field_count > limits.max_schema_fields {
        return Err(ExecutorError::Configuration(format!(
            "streaming file sink has {} schema fields, exceeding limit {}",
            shape.schema_field_count, limits.max_schema_fields
        )));
    }
    if shape.estimated_byte_count > limits.max_estimated_bytes {
        return Err(ExecutorError::MemoryBudgetExceeded {
            requested_bytes: saturating_usize_to_u64(shape.estimated_byte_count),
            limit_bytes: saturating_usize_to_u64(limits.max_estimated_bytes),
        });
    }
    Ok(())
}

const fn estimate_streaming_sink_byte_count(row_count: usize, column_count: usize) -> usize {
    row_count
        .saturating_mul(column_count)
        .saturating_mul(DEFAULT_STREAMING_SINK_BYTES_PER_CELL)
}

fn saturating_usize_to_u64(value: usize) -> u64 {
    match u64::try_from(value) {
        Ok(converted) => converted,
        Err(_) => u64::MAX,
    }
}

/// Writer for streaming output.
pub struct StreamingWriter {
    writer_impl: Box<dyn ChunkWriter>,
    format: StreamingSinkFormat,
    limits: StreamingSinkLimits,
    state: StreamingSinkState,
}

impl StreamingWriter {
    pub fn new(output_path: RelativeOutputPath, format: &str) -> Result<Self, ExecutorError> {
        Self::new_native_with_limits(output_path, format, StreamingSinkLimits::default())
    }

    pub fn new_with_limits(
        output_path: RelativeOutputPath,
        format: &str,
        limits: StreamingSinkLimits,
    ) -> Result<Self, ExecutorError> {
        Self::new_native_with_limits(output_path, format, limits)
    }

    /// r[impl pipeline-execution.streaming-io-port-boundary.composition]
    /// Select the native sink adapter at an imperative runtime boundary.
    pub fn new_native_with_limits(
        output_path: RelativeOutputPath,
        format: &str,
        limits: StreamingSinkLimits,
    ) -> Result<Self, ExecutorError> {
        let request = StreamingSinkPolicyRequest {
            file_path: &output_path,
            format,
            limits,
        };
        let streaming_format = validate_streaming_sink_policy(request)?;
        let writer_impl = native::create_chunk_writer(streaming_format, output_path)?;

        Ok(Self {
            writer_impl,
            format: streaming_format,
            limits,
            state: StreamingSinkState::default(),
        })
    }

    pub fn write_chunk(&mut self, chunk: &DataFrame) -> Result<(), ExecutorError> {
        let shape = StreamingSinkShape::from_dataframe(chunk);
        let next_state = validate_streaming_sink_chunk(StreamingSinkChunkPolicyRequest {
            format: self.format,
            limits: self.limits,
            state: self.state,
            shape,
        })?;
        self.writer_impl.write_chunk(chunk)?;
        self.state = next_state;
        Ok(())
    }

    pub fn finalize(self) -> Result<(), ExecutorError> {
        self.writer_impl.finalize()
    }
}

/// Trait for chunk-based writers
trait ChunkWriter: Send {
    fn write_chunk(&mut self, chunk: &DataFrame) -> Result<(), ExecutorError>;
    fn finalize(self: Box<Self>) -> Result<(), ExecutorError>;
}

mod native;
