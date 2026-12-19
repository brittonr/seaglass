//! Execution backend selection and adapters.
//!
//! This module is the shell seam that selects one backend for a full execution
//! and requires that backend to accept the Seaglass-owned logical plan before
//! any node work begins.

use crate::executor::frame_digest::FrameDigestMemo;
use crate::executor::planner::ExecutionPlan;
use crate::executor::{ExecutionOptions, ExecutionResult, ExecutorError};
use crate::logical::LogicalPlan;
use crate::runtime::{RuntimeBackend, RuntimeTable};
use crate::schema::Pipeline;

pub mod polars;

type BackendDataFrame = ::polars::prelude::DataFrame;

/// Backend selected for a full execution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectedBackend {
    /// Selected backend.
    pub backend: RuntimeBackend,
    /// Logical plan accepted by the selected backend.
    pub logical_plan: LogicalPlan,
}

/// Select and validate one backend for the full execution.
pub fn select_backend_for_pipeline(
    pipeline: &Pipeline,
    _options: &ExecutionOptions,
) -> Result<SelectedBackend, ExecutorError> {
    let logical_plan = LogicalPlan::from_pipeline(pipeline);
    polars::capabilities()
        .require_plan(&logical_plan)
        .map_err(|error| ExecutorError::UnsupportedFeature(error.to_string()))?;

    Ok(SelectedBackend {
        backend: RuntimeBackend::Polars,
        logical_plan,
    })
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::too_many_parameters,
        reason = "internal backend runner threads shared execution logs and named source tables"
    )
)]
pub(crate) fn run_with_selected_backend(
    pipeline: &mut Pipeline,
    input_data: Option<BackendDataFrame>,
    options: &ExecutionOptions,
    plan: &ExecutionPlan,
    digest_memo: &FrameDigestMemo,
    export_effects: &Option<std::sync::Arc<crate::export_effects::ExportEffectLog>>,
    provider_receipts: &Option<std::sync::Arc<crate::host::first::ProviderReceiptLog>>,
    named_sources: &std::collections::BTreeMap<
        String,
        seaglass_dataframe_model::shared_df::SharedDataFrame,
    >,
    chunk_index: usize,
) -> Result<ExecutionResult, ExecutorError> {
    let selected = select_backend_for_pipeline(pipeline, options)?;
    match selected.backend {
        RuntimeBackend::Polars => polars::run_with_plan(
            pipeline,
            input_data,
            polars::PlannedBackendRun {
                options,
                logical_plan: &selected.logical_plan,
                plan,
                digest_memo,
                export_effects,
                provider_receipts,
                named_sources,
                chunk_index,
            },
        ),
    }
}

pub(crate) fn execute_runtime_pipeline(
    pipeline: &mut Pipeline,
    input_table: Option<RuntimeTable>,
    options: ExecutionOptions,
) -> Result<polars::RuntimeBackendExecution, polars::PolarsBackendError> {
    polars::execute_runtime_pipeline(pipeline, input_table, options)
}
