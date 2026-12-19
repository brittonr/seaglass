//! Chunked validation report merging, result accumulation, and file-source dispatch.

type ExecError = super::ExecutorError;
type ExecOptions = super::ExecutionOptions;
type Frame = polars::prelude::DataFrame;

/// Text every warn-mode "this rule could not run" finding starts with.
const EXECUTION_ERROR_WARNING_MARKER: &str = "Validation execution error:";

/// Shift a chunk's rejected-row numbers by the rows the node validated before it.
pub(super) fn offset_chunk_rejected_rows(
    accumulated: &[crate::validation::ValidationReport],
    pipeline: &crate::schema::Pipeline,
    rejected: &mut [(String, Frame)],
) -> Result<(), ExecError> {
    debug_assert_eq!(accumulated.len(), pipeline.pipeline.len());
    for (node_id, frame) in rejected.iter_mut() {
        let Some(node_idx) = pipeline
            .pipeline
            .iter()
            .position(|node| &node.id == node_id)
        else {
            continue;
        };
        let prior_rows = match accumulated.get(node_idx) {
            Some(report) => super::bounds::saturating_usize_to_u64(report.rows_checked()),
            None => 0,
        };
        if prior_rows == 0 {
            continue;
        }
        shift_rejected_row_column(node_id, frame, prior_rows)?;
    }
    debug_assert_eq!(pipeline.pipeline.len(), accumulated.len());
    Ok(())
}

fn shift_rejected_row_column(
    node_id: &str,
    frame: &mut Frame,
    prior_rows: u64,
) -> Result<(), ExecError> {
    debug_assert_ne!(node_id, "");
    debug_assert_ne!(prior_rows, 0);
    let rows = frame.column("_seaglass_row").map_err(|error| {
        ExecError::ValidationFailed(format!(
            "rejected rows for node '{node_id}' lost their row column: {error}"
        ))
    })?;
    let shifted: Vec<u64> = rows
        .u64()
        .map_err(|error| {
            ExecError::ValidationFailed(format!(
                "rejected rows for node '{node_id}' have non-integer row numbers: {error}"
            ))
        })?
        .iter()
        .map(|row| row.unwrap_or_default().saturating_add(prior_rows))
        .collect();
    let shifted_col = polars::prelude::Column::new("_seaglass_row".into(), shifted);
    frame.with_column(shifted_col).map_err(|error| {
        ExecError::ValidationFailed(format!(
            "failed to shift rejected row numbers for node '{node_id}': {error}"
        ))
    })?;
    Ok(())
}

pub(super) fn offset_chunk_validation_rows(
    accumulated: &[crate::validation::ValidationReport],
    chunk_pipeline: &mut crate::schema::Pipeline,
) {
    debug_assert_eq!(accumulated.len(), chunk_pipeline.pipeline.len());
    for (total, node) in accumulated.iter().zip(&mut chunk_pipeline.pipeline) {
        if let Some(report) = node.validation_report.as_mut() {
            super::validation::offset_report_rows(report, total.rows_checked());
        }
    }
}

pub(super) fn merge_chunk_validation_reports(
    accumulated: &mut [crate::validation::ValidationReport],
    chunk_pipeline: &mut crate::schema::Pipeline,
) {
    debug_assert_eq!(accumulated.len(), chunk_pipeline.pipeline.len());
    for (total, node) in accumulated.iter_mut().zip(&mut chunk_pipeline.pipeline) {
        if let Some(mut report) = node.validation_report.take() {
            report.warnings.retain(|warning| {
                !warning.contains(EXECUTION_ERROR_WARNING_MARKER)
                    || !total.warnings.iter().any(|existing| existing == warning)
            });
            total.absorb_bounded(report, super::SOURCE_BOUNDED_VALIDATION_SAMPLE_LIMIT);
        }
    }
}

pub(super) fn truncate_merged_validation_details(
    reports: &mut [crate::validation::ValidationReport],
    config: &crate::schema::ValidationConfig,
) -> Result<(), ExecError> {
    let policy = super::validation::validation_execution_policy(config)?;
    for report in reports.iter_mut() {
        report.errors.truncate(policy.max_errors_count);
        report.warnings.truncate(policy.max_warnings_count);
    }
    Ok(())
}

pub(super) fn attach_chunk_validation_reports(
    accumulated: Vec<crate::validation::ValidationReport>,
    pipeline: &mut crate::schema::Pipeline,
) {
    debug_assert_eq!(accumulated.len(), pipeline.pipeline.len());
    for (total, node) in accumulated.into_iter().zip(&mut pipeline.pipeline) {
        node.validation_report = Some(total);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct SourceBoundedPreviewPolicy {
    pub(super) max_preview_rows: usize,
}

impl Default for SourceBoundedPreviewPolicy {
    fn default() -> Self {
        Self::standard()
    }
}

impl SourceBoundedPreviewPolicy {
    pub(super) const fn standard() -> Self {
        Self {
            max_preview_rows: super::DEFAULT_SOURCE_BOUNDED_PREVIEW_ROW_LIMIT,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct SourceBoundedResultAccumulator {
    policy: SourceBoundedPreviewPolicy,
    pub(super) chunk_count: u64,
    pub(super) row_count: u64,
    pub(super) schema_columns: Vec<String>,
    pub(super) preview_row_count: u64,
}

impl SourceBoundedResultAccumulator {
    pub(super) fn new(policy: SourceBoundedPreviewPolicy) -> Result<Self, ExecError> {
        validate_source_bounded_preview_policy(policy)?;
        Ok(Self {
            policy,
            chunk_count: 0,
            row_count: 0,
            schema_columns: Vec::new(),
            preview_row_count: 0,
        })
    }

    pub(super) fn observe_chunk(&mut self, chunk: &Frame) -> Result<(), ExecError> {
        if self.schema_columns.is_empty() {
            self.schema_columns = chunk
                .get_column_names()
                .into_iter()
                .map(ToString::to_string)
                .collect();
        }

        let chunk_rows = usize_to_u64(chunk.height(), "source-bounded chunk row count")?;
        self.row_count = self
            .row_count
            .checked_add(chunk_rows)
            .ok_or_else(|| source_bounded_counter_overflow("row count"))?;
        self.chunk_count = self
            .chunk_count
            .checked_add(1)
            .ok_or_else(|| source_bounded_counter_overflow("chunk count"))?;
        let max_preview_rows_u64 = usize_to_u64(
            self.policy.max_preview_rows,
            "source-bounded preview row limit",
        )?;
        let remaining_preview_rows = max_preview_rows_u64.saturating_sub(self.preview_row_count);
        let preview_rows = chunk_rows.min(remaining_preview_rows);
        self.preview_row_count = self
            .preview_row_count
            .checked_add(preview_rows)
            .ok_or_else(|| source_bounded_counter_overflow("preview row count"))?;
        debug_assert_ne!(self.chunk_count, 0);
        debug_assert!(self.preview_row_count <= max_preview_rows_u64);
        Ok(())
    }

    pub(super) fn finish(
        &self,
        pipeline: &crate::schema::Pipeline,
    ) -> super::ExecutionOutputContract {
        super::ExecutionOutputContract::SourceBoundedFileSink(super::SourceBoundedOutputSummary {
            artifact_identity: pipeline
                .io
                .output_file()
                .map(super::receipt_safe_file_artifact_identity),
            row_count: self.row_count,
            chunk_count: self.chunk_count,
            schema_columns: self.schema_columns.clone(),
            preview_row_count: self.preview_row_count,
            omitted_full_output_reason: super::SOURCE_BOUNDED_OMITTED_FULL_OUTPUT_REASON
                .to_string(),
        })
    }
}

pub(super) fn validate_source_bounded_preview_policy(
    policy: SourceBoundedPreviewPolicy,
) -> Result<(), ExecError> {
    if policy.max_preview_rows == 0 {
        return Err(ExecError::Configuration(
            "source-bounded preview row limit must be greater than zero".to_string(),
        ));
    }
    Ok(())
}

pub(super) fn usize_to_u64(value: usize, label: &str) -> Result<u64, ExecError> {
    u64::try_from(value).map_err(|_| {
        ExecError::Configuration(format!(
            "{label} exceeds u64 range for source-bounded result facts"
        ))
    })
}

pub(super) fn source_bounded_counter_overflow(label: &str) -> ExecError {
    ExecError::Configuration(format!(
        "source-bounded {label} exceeded u64 range while summarizing output"
    ))
}

pub(super) fn source_bounded_result_facts(
    facts: &super::planner::ExecutionFacts,
    output_contract: &super::ExecutionOutputContract,
) -> Result<super::planner::ExecutionFacts, ExecError> {
    let super::ExecutionOutputContract::SourceBoundedFileSink(summary) = output_contract else {
        return Ok(facts.clone());
    };
    let chunk_count = usize::try_from(summary.chunk_count).map_err(|_| {
        ExecError::Configuration(
            "source-bounded chunk count exceeds platform capacity for planner facts".to_string(),
        )
    })?;

    let mut result = facts.clone();
    result.streaming_chunk_estimate = super::planner::StreamingChunkEstimate::Known {
        chunks: chunk_count,
    };
    result.streaming_progress =
        super::planner::StreamingProgressFacts::from_row_count(summary.row_count, None)
            .map_err(|error| ExecError::Configuration(error.diagnostic().to_string()))?;
    Ok(result)
}

pub(super) enum SourceBoundedFileSource {
    Csv(Box<super::delimited::SourceBoundedCsvSource<std::fs::File>>),
    Ndjson(super::ndjson_source::SourceBoundedNdjsonSource<std::io::BufReader<std::fs::File>>),
    Parquet(super::parquet_source::SourceBoundedParquetSource),
}

impl SourceBoundedFileSource {
    pub(super) fn new(
        pipeline: &crate::schema::Pipeline,
        options: &ExecOptions,
    ) -> Result<Self, ExecError> {
        match pipeline.io.input_format.as_str() {
            "parquet" => super::parquet_source::SourceBoundedParquetSource::new(pipeline, options)
                .map(Self::Parquet),
            "json"
                if pipeline
                    .io
                    .input_files()
                    .first()
                    .is_some_and(|path| super::planner::is_explicit_ndjson_path(path)) =>
            {
                super::ndjson_source::SourceBoundedNdjsonSource::new(pipeline, options)
                    .map(Self::Ndjson)
            }
            _ => super::delimited::SourceBoundedCsvSource::new(pipeline, options)
                .map(|source| Self::Csv(Box::new(source))),
        }
    }

    pub(super) fn next_chunk(&mut self) -> Result<Option<Frame>, ExecError> {
        match self {
            Self::Csv(source) => source.next_chunk(),
            Self::Ndjson(source) => source.next_chunk(),
            Self::Parquet(source) => source.next_chunk(),
        }
    }
}
