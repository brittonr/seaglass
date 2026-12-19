//! Imperative shell: streaming chunk-based writers for CSV, Parquet, JSON, XML, and XLSX output formats.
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
use quick_xml::events::{BytesEnd, BytesStart, Event};
use quick_xml::writer::Writer;
use seaglass_data_io::file_formats::{
    ensure_tabular_path_supported, PRESERVES_TABULAR_DATA_IO_UNSUPPORTED_REASON,
};
use seaglass_kernel::pipeline::config::ParquetCompression as ConfigParquetCompression;

const DEFAULT_STREAMING_SINK_MAX_ROWS: usize = 1_000_000;
const DEFAULT_STREAMING_SINK_MAX_CHUNK_ROWS: usize = 100_000;
const DEFAULT_STREAMING_SINK_MAX_CHUNKS: usize = 100_000;
const DEFAULT_STREAMING_SINK_MAX_COLUMNS: usize = 10_000;
const DEFAULT_STREAMING_SINK_MAX_SCHEMA_FIELDS: usize = DEFAULT_STREAMING_SINK_MAX_COLUMNS;
const DEFAULT_STREAMING_SINK_MAX_ESTIMATED_BYTES: usize = 200_000_000;
const STREAMING_OUTPUT_TEMP_EXTENSION: &str = "streaming-tmp";
const STREAMING_SINK_DENY_OVERWRITE: bool = false;

fn polars_parquet_compression(compression: ConfigParquetCompression) -> ParquetCompression {
    match compression {
        ConfigParquetCompression::Snappy => ParquetCompression::Snappy,
        ConfigParquetCompression::Uncompressed => ParquetCompression::Uncompressed,
    }
}

/// Canonical streaming file output sink format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamingSinkFormat {
    Csv,
    Parquet,
    Json,
    Xml,
    Xlsx,
}

impl StreamingSinkFormat {
    fn from_requested(format: &str) -> Result<Self, ExecutorError> {
        match format.trim().to_ascii_lowercase().as_str() {
            "csv" => Ok(Self::Csv),
            "parquet" => Ok(Self::Parquet),
            "json" | "jsonl" | "ndjson" => Ok(Self::Json),
            "xml" => Ok(Self::Xml),
            "excel" | "xlsx" => Ok(Self::Xlsx),
            "arrow" | "ipc" | "feather" => Err(ExecutorError::UnsupportedFormat(
                "Arrow IPC streaming sinks are not supported; write the final output as Arrow IPC without streaming, or use parquet".to_string(),
            )),
            "xls" => Err(ExecutorError::UnsupportedFormat(
                "Legacy .xls streaming sinks are not supported; use .xlsx".to_string(),
            )),
            "yaml" | "yml" | "toml" => Err(ExecutorError::UnsupportedFormat(
                "format is not part of the CSV/Parquet/JSON/generated XML/XLSX streaming sink matrix"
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
        let estimated_byte_count = dataframe.estimated_size();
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
    // `ParsedFileFormat` collapses `.xls` and `.xlsx` to `excel`, so the raw format string cannot
    // name the legacy sink; the path can, and the extension check below would otherwise report
    // the generic "requires a .xlsx file path" for a `.xls` target.
    if request
        .file_path
        .as_path()
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("xls"))
    {
        return Err(ExecutorError::UnsupportedFormat(
            "Legacy .xls streaming sinks are not supported; use .xlsx".to_string(),
        ));
    }
    let format = StreamingSinkFormat::from_requested(request.format)?;
    if format == StreamingSinkFormat::Xlsx
        && !request
            .file_path
            .as_path()
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("xlsx"))
    {
        return Err(ExecutorError::UnsupportedFormat(
            "XLSX streaming output requires a .xlsx file path".to_string(),
        ));
    }
    Ok(format)
}

/// Functional core: validate a chunk and return the post-write state.
pub fn validate_streaming_sink_chunk(
    request: StreamingSinkChunkPolicyRequest,
) -> Result<StreamingSinkState, ExecutorError> {
    validate_streaming_sink_shape(request.shape, request.limits)?;
    if request.format == StreamingSinkFormat::Xlsx {
        const XLSX_MAX_DATA_ROWS: usize = 1_048_575;
        const XLSX_MAX_COLUMNS: usize = 16_384;
        if request.shape.column_count > XLSX_MAX_COLUMNS
            || request.state.row_count > XLSX_MAX_DATA_ROWS
            || request.shape.row_count > XLSX_MAX_DATA_ROWS - request.state.row_count
        {
            return Err(ExecutorError::Configuration(
                "XLSX worksheet exceeds its 1,048,576-row or 16,384-column limit".to_string(),
            ));
        }
    }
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
        return Err(ExecutorError::OutputRowLimitExceeded {
            rows: saturating_usize_to_u64(next_row_count),
            limit: saturating_usize_to_u64(request.limits.max_rows),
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
        return Err(ExecutorError::Configuration(format!(
            "streaming file sink schema contains an empty column name ({})",
            crate::executor::errors::EMPTY_COLUMN_NAME_HINT
        )));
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

fn saturating_usize_to_u64(value: usize) -> u64 {
    match u64::try_from(value) {
        Ok(converted) => converted,
        Err(_) => u64::MAX,
    }
}

/// Writer for streaming output.
///
/// Any `write_chunk` error is terminal. Further writes, staged preparation, and
/// finalization fail without publishing the accepted prefix.
/// XML retains ordered column names from the first chunk, including zero-row chunks.
/// XML streams must receive a chunk with at least one column before finalization.
pub struct StreamingWriter {
    writer_impl: Box<dyn ChunkWriter>,
    format: StreamingSinkFormat,
    limits: StreamingSinkLimits,
    state: StreamingSinkState,
    failed: bool,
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
        Self::new_native_with_csv_delimiter(output_path, format, limits, b',')
    }

    pub(crate) fn new_native_with_csv_delimiter(
        output_path: RelativeOutputPath,
        format: &str,
        limits: StreamingSinkLimits,
        delimiter: u8,
    ) -> Result<Self, ExecutorError> {
        Self::new_native_with_io_options(
            output_path,
            format,
            limits,
            delimiter,
            ConfigParquetCompression::Snappy,
            None,
        )
    }

    pub(crate) fn new_native_with_io_options(
        output_path: RelativeOutputPath,
        format: &str,
        limits: StreamingSinkLimits,
        delimiter: u8,
        compression: ConfigParquetCompression,
        sheet_name: Option<&str>,
    ) -> Result<Self, ExecutorError> {
        let request = StreamingSinkPolicyRequest {
            file_path: &output_path,
            format,
            limits,
        };
        let streaming_format = validate_streaming_sink_policy(request)?;
        let writer_impl = native::create_chunk_writer(
            streaming_format,
            output_path,
            delimiter,
            compression,
            limits,
            sheet_name,
        )?;
        Ok(Self {
            writer_impl,
            format: streaming_format,
            limits,
            state: StreamingSinkState::default(),
            failed: false,
        })
    }
    pub(crate) fn new_source_bounded_parquet(
        output_path: RelativeOutputPath,
        limits: StreamingSinkLimits,
        compression: ConfigParquetCompression,
    ) -> Result<Self, ExecutorError> {
        let format = validate_streaming_sink_policy(StreamingSinkPolicyRequest {
            file_path: &output_path,
            format: "parquet",
            limits,
        })?;
        let writer_impl = native::create_staged_parquet_writer(output_path, compression)?;
        Ok(Self {
            writer_impl,
            format,
            limits,
            state: StreamingSinkState::default(),
            failed: false,
        })
    }

    pub fn write_chunk(&mut self, chunk: &DataFrame) -> Result<(), ExecutorError> {
        self.ensure_healthy()?;
        let result: Result<(), ExecutorError> = (|| {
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
        })();
        if result.is_err() {
            self.failed = true;
        }
        result
    }

    fn ensure_healthy(&self) -> Result<(), ExecutorError> {
        if self.failed {
            return Err(ExecutorError::DataLoading(
                "Cannot publish output after a failed streaming chunk".to_string(),
            ));
        }
        Ok(())
    }

    /// Flush and sync a source-bounded sink without publishing it.
    pub(crate) fn prepare_source_bounded(self) -> Result<PreparedFileOutput, ExecutorError> {
        self.ensure_healthy()?;
        self.writer_impl.prepare()
    }

    pub fn finalize(self) -> Result<(), ExecutorError> {
        self.ensure_healthy()?;
        self.writer_impl.finalize()
    }
}

/// Trait for chunk-based writers
trait ChunkWriter: Send {
    fn write_chunk(&mut self, chunk: &DataFrame) -> Result<(), ExecutorError>;
    fn finalize(self: Box<Self>) -> Result<(), ExecutorError>;
    fn prepare(self: Box<Self>) -> Result<PreparedFileOutput, ExecutorError> {
        Err(ExecutorError::UnsupportedFeature(
            "staged preparation is unavailable for this sink format".to_string(),
        ))
    }
}

mod native;

pub(crate) use native::PreparedFileOutput;
