//! Bounded-memory Parquet and LazyFrame out-of-core streaming entry points.
//!
//! Every batch collection executes through `InMemoryCollect::collect_in_memory()`
//! to preserve Seaglass's Polars engine affinity policy.

use seaglass_dataframe_model::polars_engine::InMemoryCollect;

type ExecError = crate::executor::ExecutorError;
type ChunkRunRequest<'a> = super::types::ParquetChunkRunRequest<'a>;
type ChunkRunResult = super::types::OutOfCoreParquetRunResult;
type LazyRequest<'a> = super::types::LazyStreamRequest<'a>;
type StreamResult = super::types::OutOfCoreStreamResult;
type Telemetry = super::types::OutOfCoreTelemetry;
type MemoryBudget = super::types::StreamingMemoryBudget;

pub(super) struct ChunkAccumulator {
    pub(super) hasher: super::integrity::RollingFrameHasher,
    pub(super) chunks_processed_count: u64,
    pub(super) peak_batch_rows_count: usize,
    pub(super) cumulative_bytes: u64,
}

impl ChunkAccumulator {
    pub(super) fn new() -> Self {
        Self {
            hasher: super::integrity::RollingFrameHasher::new(),
            chunks_processed_count: 0,
            peak_batch_rows_count: 0,
            cumulative_bytes: 0,
        }
    }

    pub(super) fn record_chunk(
        &mut self,
        chunk: &polars::prelude::DataFrame,
    ) -> Result<u64, ExecError> {
        self.hasher.update_dataframe(chunk)?;
        self.chunks_processed_count = self
            .chunks_processed_count
            .checked_add(1)
            .ok_or_else(|| ExecError::Configuration("chunk counter overflowed u64".to_string()))?;
        self.peak_batch_rows_count = self.peak_batch_rows_count.max(chunk.height());
        let chunk_bytes = super::types::usize_to_u64(chunk.estimated_size(), "chunk bytes")?;
        self.cumulative_bytes = self.cumulative_bytes.saturating_add(chunk_bytes);
        debug_assert_ne!(self.chunks_processed_count, 0);
        Ok(chunk_bytes)
    }
}

/// Execute a Parquet-to-Parquet transformation pipeline under an explicit memory budget.
pub fn execute_chunked_parquet_to_parquet(
    request: &ChunkRunRequest<'_>,
) -> Result<ChunkRunResult, ExecError> {
    super::types::validate_budget(request.budget)?;
    let metrics = super::batch::inspect_parquet_metrics(request.input_path)?;
    let op_names_owned = collect_enabled_operator_names(request.transformations);
    let op_refs: Vec<&str> = op_names_owned.iter().map(String::as_str).collect();
    let plan = super::policy::plan_out_of_core_execution(&super::types::OutOfCorePlanRequest {
        estimated_total_rows: Some(metrics.total_rows_count),
        estimated_row_bytes: metrics.estimated_row_bytes,
        operator_names: &op_refs,
        budget: request.budget,
    })?;

    if !plan.out_of_core_active {
        return super::batch::run_eager_parquet_fallback(request, plan);
    }

    super::batch::run_streaming_parquet_chunks(request, plan, metrics.total_rows_count)
}

/// Stream a `LazyFrame` in bounded `max_chunk_rows` batches with rolling BLAKE3 verification.
pub fn stream_lazy_frame_with_budget(
    request: LazyRequest<'_>,
    on_chunk: &mut dyn FnMut(&polars::prelude::DataFrame) -> Result<(), ExecError>,
) -> Result<StreamResult, ExecError> {
    super::types::validate_budget(request.budget)?;
    let plan = super::policy::plan_out_of_core_execution(&super::types::OutOfCorePlanRequest {
        estimated_total_rows: request.estimated_total_rows,
        estimated_row_bytes: request.estimated_row_bytes,
        operator_names: request.operator_names,
        budget: request.budget,
    })?;
    debug_assert_ne!(plan.max_chunk_rows, 0);

    if !plan.out_of_core_active {
        debug_assert!(plan.fallback_reason.is_some());
        let frame = request.lazy_frame.collect_in_memory().map_err(|error| {
            ExecError::DataLoading(format!("out-of-core fallback collect failed: {error}"))
        })?;
        let mut acc = ChunkAccumulator::new();
        acc.record_chunk(&frame)?;
        on_chunk(&frame)?;
        let telemetry = Telemetry {
            out_of_core_active: false,
            chunks_processed: acc.chunks_processed_count,
            total_rows_streamed: acc.hasher.total_rows(),
            peak_batch_rows: acc.peak_batch_rows_count,
            spill_files_written: 0,
            fallback_reason: plan.fallback_reason.clone(),
        };
        return Ok(StreamResult {
            plan,
            telemetry,
            rolling_blake3_hex: acc.hasher.finalize_hex(),
        });
    }

    stream_lazy_frame_chunks(
        request.lazy_frame,
        plan,
        request.budget,
        request.spill_dir,
        on_chunk,
    )
}

fn stream_lazy_frame_chunks(
    lazy_frame: polars::prelude::LazyFrame,
    plan: super::types::OutOfCorePlan,
    budget: &MemoryBudget,
    spill_dir: Option<&std::path::Path>,
    on_chunk: &mut dyn FnMut(&polars::prelude::DataFrame) -> Result<(), ExecError>,
) -> Result<StreamResult, ExecError> {
    debug_assert_ne!(plan.max_chunk_rows, 0);
    let batch_len_u32 = u32::try_from(plan.max_chunk_rows).map_err(|_| {
        ExecError::Configuration("out-of-core max_chunk_rows exceeds u32".to_string())
    })?;
    let mut acc = ChunkAccumulator::new();
    let mut spill = build_optional_spill_controller(budget, spill_dir, "lazy-stream");
    let mut cursor_rows: i64 = 0;

    loop {
        let batch = lazy_frame
            .clone()
            .slice(cursor_rows, batch_len_u32)
            .collect_in_memory()
            .map_err(|error| {
                ExecError::DataLoading(format!("out-of-core lazy slice failed: {error}"))
            })?;
        let height = batch.height();
        if height == 0 && acc.chunks_processed_count > 0 {
            break;
        }
        acc.record_chunk(&batch)?;
        maybe_spill_chunk(&mut spill, budget, acc.cumulative_bytes, &batch)?;
        on_chunk(&batch)?;
        if height < plan.max_chunk_rows {
            break;
        }
        let step_count = i64::try_from(height).map_err(|_| {
            ExecError::Configuration("out-of-core slice offset overflowed i64".to_string())
        })?;
        cursor_rows = cursor_rows.checked_add(step_count).ok_or_else(|| {
            ExecError::Configuration("out-of-core slice offset overflowed i64".to_string())
        })?;
    }

    let spill_count = spill
        .as_ref()
        .map_or(0, super::scratch::SpillController::spill_files_written);
    let telemetry = Telemetry {
        out_of_core_active: true,
        chunks_processed: acc.chunks_processed_count,
        total_rows_streamed: acc.hasher.total_rows(),
        peak_batch_rows: acc.peak_batch_rows_count,
        spill_files_written: spill_count,
        fallback_reason: None,
    };
    Ok(StreamResult {
        plan,
        telemetry,
        rolling_blake3_hex: acc.hasher.finalize_hex(),
    })
}

fn collect_enabled_operator_names(
    transformations: &[crate::schema::Transformation],
) -> Vec<String> {
    let mut names = Vec::with_capacity(transformations.len());
    for transform in transformations {
        if transform.enabled {
            names.push(transform.type_name.to_string());
        }
    }
    names
}

pub(super) fn build_optional_spill_controller(
    budget: &MemoryBudget,
    spill_dir: Option<&std::path::Path>,
    label: &str,
) -> Option<super::scratch::SpillController> {
    if !budget.spill_enabled {
        return None;
    }
    let dir = spill_dir?.to_path_buf();
    let tag = super::scratch::deterministic_spill_tag(label);
    Some(super::scratch::SpillController::new(dir, tag))
}

pub(super) fn maybe_spill_chunk(
    spill: &mut Option<super::scratch::SpillController>,
    budget: &MemoryBudget,
    cumulative_bytes: u64,
    chunk: &polars::prelude::DataFrame,
) -> Result<(), ExecError> {
    if !budget.spill_enabled || cumulative_bytes <= budget.max_memory_bytes {
        return Ok(());
    }
    if let Some(controller) = spill.as_mut() {
        let _ = controller.write_chunk_spill(chunk)?;
    }
    Ok(())
}
