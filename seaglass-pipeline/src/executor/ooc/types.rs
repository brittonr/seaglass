//! Out-of-core streaming budget, plan, and telemetry data structures.

type ExecError = crate::executor::ExecutorError;

pub(crate) const DEFAULT_TARGET_CHUNK_ROWS: usize = 10_000;
pub(crate) const DEFAULT_MAX_MEMORY_BYTES: u64 = 67_108_864;

const fn default_none<T>() -> Option<T> {
    None
}

/// Caller-supplied memory and chunking budget for out-of-core execution.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StreamingMemoryBudget {
    /// Upper bound on in-flight batch memory in bytes.
    pub max_memory_bytes: u64,
    /// Preferred maximum number of rows per streamed batch.
    pub target_chunk_rows: usize,
    /// Whether bounded temporary spill files may be written to disk.
    pub spill_enabled: bool,
}

impl StreamingMemoryBudget {
    /// Conservative bounded default budget (64 MiB, 10,000 rows per chunk, spill enabled).
    pub const fn conservative_default() -> Self {
        Self {
            max_memory_bytes: DEFAULT_MAX_MEMORY_BYTES,
            target_chunk_rows: DEFAULT_TARGET_CHUNK_ROWS,
            spill_enabled: true,
        }
    }
}

/// Deterministic planner decision for out-of-core chunked execution.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct OutOfCorePlan {
    /// True when bounded chunked streaming will run; false on explicit fallback.
    pub out_of_core_active: bool,
    /// Deterministic estimate of how many bounded chunks will execute.
    pub estimated_chunks: u64,
    /// Effective upper bound on rows processed per batch.
    pub max_chunk_rows: usize,
    /// Explicit explanation whenever chunked streaming cannot remain active.
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub fallback_reason: Option<String>,
}

/// Redaction-safe execution telemetry emitted for out-of-core runs and audit receipts.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct OutOfCoreTelemetry {
    /// True when execution stayed in bounded chunked streaming mode.
    pub out_of_core_active: bool,
    /// Total number of batches processed during the run.
    pub chunks_processed: u64,
    /// Total number of output rows streamed across all batches.
    pub total_rows_streamed: u64,
    /// Largest single batch height observed during execution.
    pub peak_batch_rows: usize,
    /// Number of temporary spill files written to disk during execution.
    pub spill_files_written: u64,
    /// Explicit fallback reason when chunked execution was downgraded.
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub fallback_reason: Option<String>,
}

/// Pure planning input for [`super::policy::plan_out_of_core_execution`].
#[derive(Debug, Clone, Copy)]
pub struct OutOfCorePlanRequest<'a> {
    /// Known or estimated input row count, if available from source metadata.
    pub estimated_total_rows: Option<u64>,
    /// Known or estimated average bytes per row, if available from source metadata.
    pub estimated_row_bytes: Option<u64>,
    /// Ordered operator or transformation names in the stage.
    pub operator_names: &'a [&'a str],
    /// Memory and chunking budget governing execution.
    pub budget: &'a StreamingMemoryBudget,
}

/// Input parameters for [`super::engine::execute_chunked_parquet_to_parquet`].
#[derive(Debug, Clone, Copy)]
pub struct ParquetChunkRunRequest<'a> {
    /// Input Parquet file path.
    pub input_path: &'a std::path::Path,
    /// Destination Parquet file path.
    pub output_path: &'a std::path::Path,
    /// Memory and chunking budget governing execution.
    pub budget: &'a StreamingMemoryBudget,
    /// Transformations applied to the input table.
    pub transformations: &'a [crate::schema::Transformation],
    /// Optional host-authorized spill directory; falls back to the output parent directory.
    pub spill_dir: Option<&'a std::path::Path>,
}

/// Completed result of a chunked Parquet-to-Parquet run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutOfCoreParquetRunResult {
    /// Deterministic plan computed before reading row groups.
    pub plan: OutOfCorePlan,
    /// Observed execution telemetry for receipts and diagnostics.
    pub telemetry: OutOfCoreTelemetry,
    /// Canonical rolling BLAKE3-256 hex digest of the output stream.
    pub rolling_blake3_hex: String,
}

/// Input parameters for [`super::engine::stream_lazy_frame_with_budget`].
pub struct LazyStreamRequest<'a> {
    /// Source lazy query plan to execute under the budget.
    pub lazy_frame: polars::prelude::LazyFrame,
    /// Known or estimated row count before filtering/streaming, if available.
    pub estimated_total_rows: Option<u64>,
    /// Known or estimated average bytes per row, if available.
    pub estimated_row_bytes: Option<u64>,
    /// Operator names present in the query plan for eager-operator detection.
    pub operator_names: &'a [&'a str],
    /// Memory and chunking budget governing execution.
    pub budget: &'a StreamingMemoryBudget,
    /// Optional spill directory for bounded spill-to-disk segments.
    pub spill_dir: Option<&'a std::path::Path>,
}

/// Completed result of streaming a `LazyFrame` under a memory budget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutOfCoreStreamResult {
    /// Deterministic plan computed before collection.
    pub plan: OutOfCorePlan,
    /// Observed execution telemetry for receipts and diagnostics.
    pub telemetry: OutOfCoreTelemetry,
    /// Canonical rolling BLAKE3-256 hex digest of the streamed batches.
    pub rolling_blake3_hex: String,
}

/// Validate that a streaming memory budget has strictly positive bounds.
pub(crate) fn validate_budget(budget: &StreamingMemoryBudget) -> Result<(), ExecError> {
    if budget.max_memory_bytes == 0 {
        return Err(ExecError::Configuration(
            "out-of-core max_memory_bytes must be greater than zero".to_string(),
        ));
    }
    if budget.target_chunk_rows == 0 {
        return Err(ExecError::Configuration(
            "out-of-core target_chunk_rows must be greater than zero".to_string(),
        ));
    }
    debug_assert_ne!(budget.max_memory_bytes, 0);
    debug_assert_ne!(budget.target_chunk_rows, 0);
    Ok(())
}

/// Convert `usize` to `u64` fail-closed.
pub(crate) fn usize_to_u64(value: usize, label: &str) -> Result<u64, ExecError> {
    debug_assert_ne!(label, "");
    u64::try_from(value)
        .map_err(|_| ExecError::Configuration(format!("out-of-core {label} does not fit in u64")))
}
