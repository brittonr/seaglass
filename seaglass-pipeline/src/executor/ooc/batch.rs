//! Bounded-memory Parquet chunked execution helpers for out-of-core streaming.

use polars::prelude::IntoLazy;
use polars_io::SerReader;
use seaglass_dataframe_model::polars_engine::InMemoryCollect;

type ExecError = crate::executor::ExecutorError;
type ChunkRunRequest<'a> = super::types::ParquetChunkRunRequest<'a>;
type ChunkRunResult = super::types::OutOfCoreParquetRunResult;
type BudgetPlan = super::types::OutOfCorePlan;
type Telemetry = super::types::OutOfCoreTelemetry;

pub(super) struct SourceMetrics {
    pub(super) total_rows_count: u64,
    pub(super) estimated_row_bytes: Option<u64>,
}

struct SliceBounds {
    start_row_index: usize,
    max_row_count: usize,
}

struct StagingContext<'a> {
    request: &'a ChunkRunRequest<'a>,
    plan: &'a BudgetPlan,
    total_input_rows: u64,
    staging_path: &'a std::path::Path,
}

pub(super) fn inspect_parquet_metrics(path: &std::path::Path) -> Result<SourceMetrics, ExecError> {
    debug_assert_ne!(path.as_os_str().len(), 0);
    let file_size_bytes = std::fs::metadata(path)
        .map_err(|error| ExecError::IoError(format!("failed to stat Parquet input: {error}")))?
        .len();
    let mut file = std::fs::File::open(path)
        .map_err(|error| ExecError::IoError(format!("failed to open Parquet input: {error}")))?;
    let mut reader = polars::prelude::ParquetReader::new(&mut file);
    let metadata = reader.get_metadata().map_err(|error| {
        ExecError::DataLoading(format!("failed to read Parquet footer metadata: {error}"))
    })?;
    let total_rows_count = super::types::usize_to_u64(metadata.num_rows, "Parquet footer rows")?;
    let estimated_row_bytes = if total_rows_count > 0 {
        let raw_bytes = file_size_bytes.checked_div(total_rows_count).unwrap_or(1);
        Some(raw_bytes.max(1))
    } else {
        None
    };
    debug_assert!(estimated_row_bytes.is_none_or(|bytes| bytes > 0));
    Ok(SourceMetrics {
        total_rows_count,
        estimated_row_bytes,
    })
}

pub(super) fn run_streaming_parquet_chunks(
    request: &ChunkRunRequest<'_>,
    plan: BudgetPlan,
    total_input_rows: u64,
) -> Result<ChunkRunResult, ExecError> {
    debug_assert_ne!(plan.max_chunk_rows, 0);
    debug_assert!(plan.out_of_core_active);
    let streaming_exec =
        crate::streaming::transformations::StreamingTransformationExecutor::try_new()?;
    let staging_path = super::scratch::staging_output_path(request.output_path);
    let mut acc = super::engine::ChunkAccumulator::new();
    let effective_spill_dir = request.spill_dir.or_else(|| request.output_path.parent());
    let mut spill = super::engine::build_optional_spill_controller(
        request.budget,
        effective_spill_dir,
        &request.output_path.to_string_lossy(),
    );

    let ctx = StagingContext {
        request,
        plan: &plan,
        total_input_rows,
        staging_path: &staging_path,
    };
    if let Err(error) = stream_slices_to_staging(&ctx, &streaming_exec, &mut acc, &mut spill) {
        super::scratch::remove_file_best_effort(&staging_path);
        return Err(error);
    }

    std::fs::rename(&staging_path, request.output_path).map_err(|error| {
        super::scratch::remove_file_best_effort(&staging_path);
        ExecError::IoError(format!("failed to commit streamed Parquet output: {error}"))
    })?;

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
    Ok(ChunkRunResult {
        plan,
        telemetry,
        rolling_blake3_hex: acc.hasher.finalize_hex(),
    })
}

pub(super) fn run_eager_parquet_fallback(
    request: &ChunkRunRequest<'_>,
    plan: BudgetPlan,
) -> Result<ChunkRunResult, ExecError> {
    debug_assert!(!plan.out_of_core_active);
    debug_assert!(plan.fallback_reason.is_some());
    let file = std::fs::File::open(request.input_path).map_err(|error| {
        ExecError::IoError(format!(
            "failed to open Parquet input for fallback: {error}"
        ))
    })?;
    let input_df = polars::prelude::ParquetReader::new(file)
        .finish()
        .map_err(|error| {
            ExecError::DataLoading(format!(
                "failed to read Parquet input for fallback: {error}"
            ))
        })?;
    let output_df = apply_eager_fallback_transformations(input_df, request.transformations)?;
    let rolling_hex = super::integrity::rolling_dataframe_blake3(&output_df)?;
    let staging_path = super::scratch::staging_output_path(request.output_path);
    super::scratch::write_single_parquet_file(&staging_path, &output_df)?;
    std::fs::rename(&staging_path, request.output_path).map_err(|error| {
        super::scratch::remove_file_best_effort(&staging_path);
        ExecError::IoError(format!("failed to commit fallback Parquet output: {error}"))
    })?;

    let row_count_u64 = super::types::usize_to_u64(output_df.height(), "fallback row count")?;
    let telemetry = Telemetry {
        out_of_core_active: false,
        chunks_processed: 1,
        total_rows_streamed: row_count_u64,
        peak_batch_rows: output_df.height(),
        spill_files_written: 0,
        fallback_reason: plan.fallback_reason.clone(),
    };
    Ok(ChunkRunResult {
        plan,
        telemetry,
        rolling_blake3_hex: rolling_hex,
    })
}

fn stream_slices_to_staging(
    ctx: &StagingContext<'_>,
    streaming_exec: &crate::streaming::transformations::StreamingTransformationExecutor,
    acc: &mut super::engine::ChunkAccumulator,
    spill: &mut Option<super::scratch::SpillController>,
) -> Result<(), ExecError> {
    debug_assert_ne!(ctx.plan.max_chunk_rows, 0);
    let mut batched_writer: Option<polars_io::parquet::write::BatchedWriter<std::fs::File>> = None;
    let total_row_count = usize::try_from(ctx.total_input_rows)
        .map_err(|_| ExecError::Configuration("Parquet input row count exceeds usize".into()))?;
    let mut cursor_rows: usize = 0;

    loop {
        let remaining_count = total_row_count.saturating_sub(cursor_rows);
        let batch_row_count = remaining_count.min(ctx.plan.max_chunk_rows);
        let bounds = SliceBounds {
            start_row_index: cursor_rows,
            max_row_count: batch_row_count,
        };
        let raw_chunk = read_parquet_slice(ctx.request.input_path, &bounds)?;
        let transformed =
            apply_streaming_chunk(streaming_exec, raw_chunk, ctx.request.transformations)?;
        acc.record_chunk(&transformed)?;
        super::engine::maybe_spill_chunk(
            spill,
            ctx.request.budget,
            acc.cumulative_bytes,
            &transformed,
        )?;
        write_batched_parquet_chunk(ctx.staging_path, &mut batched_writer, &transformed)?;

        cursor_rows = cursor_rows
            .checked_add(batch_row_count)
            .ok_or_else(|| ExecError::Configuration("Parquet slice offset overflowed".into()))?;
        if cursor_rows >= total_row_count {
            break;
        }
    }

    debug_assert!(cursor_rows >= total_row_count);
    if let Some(writer) = batched_writer {
        writer.finish().map_err(|error| {
            ExecError::DataLoading(format!("failed to finalize Parquet stream: {error}"))
        })?;
    }
    Ok(())
}

fn read_parquet_slice(
    path: &std::path::Path,
    bounds: &SliceBounds,
) -> Result<polars::prelude::DataFrame, ExecError> {
    let file = std::fs::File::open(path).map_err(|error| {
        ExecError::IoError(format!("failed to open Parquet slice input: {error}"))
    })?;
    polars::prelude::ParquetReader::new(file)
        .with_slice(Some((bounds.start_row_index, bounds.max_row_count)))
        .finish()
        .map_err(|error| ExecError::DataLoading(format!("failed to decode Parquet slice: {error}")))
}

fn apply_streaming_chunk(
    streaming_exec: &crate::streaming::transformations::StreamingTransformationExecutor,
    chunk: polars::prelude::DataFrame,
    transformations: &[crate::schema::Transformation],
) -> Result<polars::prelude::DataFrame, ExecError> {
    if transformations.is_empty() {
        return Ok(chunk);
    }
    let transformed_lazy = streaming_exec.apply_transformations(chunk.lazy(), transformations)?;
    transformed_lazy.collect_in_memory().map_err(|error| {
        ExecError::TransformationFailed(format!("out-of-core chunk transform failed: {error}"))
    })
}

fn apply_eager_fallback_transformations(
    input_df: polars::prelude::DataFrame,
    transformations: &[crate::schema::Transformation],
) -> Result<polars::prelude::DataFrame, ExecError> {
    if transformations.is_empty() {
        return Ok(input_df);
    }
    debug_assert_ne!(transformations.len(), 0);
    let node_id = "ooc-eager-fallback"
        .try_into()
        .map_err(|error| ExecError::InvalidState(format!("invalid fallback node id: {error}")))?;
    let mut node = crate::schema::Node::new(node_id, "Out-of-Core Eager Fallback");
    node.transformations = transformations.to_vec();
    let proc_ctx = crate::executor::node_processor::ProcessingContext {
        node_outputs: std::sync::Arc::new(std::collections::HashMap::new()),
        named_source_keys: std::sync::Arc::new(Vec::new()),
        now_utc: chrono::DateTime::<chrono::Utc>::from(std::time::UNIX_EPOCH),
        validation_policy: crate::executor::validation::ValidationExecutionPolicy::default(),
        export_effects: None,
        provider_host: None,
        provider_receipts: None,
        provider_stream_batch_rows: None,
        chunk_index: 0,
        node_index: 0,
    };
    let shared_input = seaglass_dataframe_model::shared_df::SharedDataFrame::from(input_df);
    let output = crate::executor::node_processor::NodeProcessor::process(
        &node,
        crate::executor::materialization::NodeInput::Materialized(shared_input),
        None,
        &proc_ctx,
    )?;
    let materialized = output.primary.materialize()?;
    debug_assert_eq!(node.transformations.len(), transformations.len());
    Ok((*materialized).clone())
}

fn write_batched_parquet_chunk(
    staging_path: &std::path::Path,
    batched_writer: &mut Option<polars_io::parquet::write::BatchedWriter<std::fs::File>>,
    chunk: &polars::prelude::DataFrame,
) -> Result<(), ExecError> {
    debug_assert_ne!(staging_path.as_os_str().len(), 0);
    if batched_writer.is_none() {
        let out_file = std::fs::File::create(staging_path).map_err(|error| {
            ExecError::IoError(format!("failed to create staged Parquet output: {error}"))
        })?;
        let writer = polars::prelude::ParquetWriter::new(out_file)
            .with_compression(polars::prelude::ParquetCompression::Snappy)
            .batched(chunk.schema())
            .map_err(|error| {
                ExecError::DataLoading(format!("failed to start batched Parquet writer: {error}"))
            })?;
        *batched_writer = Some(writer);
    }
    debug_assert!(batched_writer.is_some());
    let Some(writer) = batched_writer.as_mut() else {
        return Err(ExecError::InvalidState(
            "batched Parquet writer was not initialized".to_string(),
        ));
    };
    let mut aligned = chunk.clone();
    aligned.align_chunks();
    writer
        .write_batch(&aligned)
        .map_err(|error| ExecError::DataLoading(format!("failed to write Parquet batch: {error}")))
}
