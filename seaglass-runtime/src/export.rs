//! Data export facades for host applications.
//!
//! Re-exports format conversion from the engine without requiring
//! a direct seaglass-pipeline dependency.

use std::io::Write;

/// Compatibility wrapper for legacy callers that imported export helpers directly.
///
/// New backend-specific callers should use
/// [`crate::adapters::polars::dataframe_to_xml`] so the default runtime facade
/// stays backend-neutral.
pub fn dataframe_to_xml(
    df: &mut polars::prelude::DataFrame,
) -> Result<String, crate::RuntimeError> {
    crate::adapters::polars::dataframe_to_xml(df)
}

/// Structured failures from runtime-owned output writing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuntimeOutputError {
    /// Backend-neutral export planning rejected the runtime table.
    InvalidExportPlan(crate::ports::RuntimePortError),
    /// Backend adapter could not materialize the table for the native sink.
    TableAdapter { reason: String },
    /// Native sink rejected or failed the output write.
    OutputWrite { reason: String },
}

impl core::fmt::Display for RuntimeOutputError {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "stable Rust does not support const trait implementation methods"
        )
    )]
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::InvalidExportPlan(error) => write!(formatter, "invalid runtime output: {error}"),
            Self::TableAdapter { reason } => {
                write!(formatter, "runtime output adapter failed: {reason}")
            }
            Self::OutputWrite { reason } => {
                write!(formatter, "runtime output write failed: {reason}")
            }
        }
    }
}

impl std::error::Error for RuntimeOutputError {}

/// Named Polars display adapter for backend-neutral runtime tables.
pub fn runtime_table_to_dataframe(
    table: crate::RuntimeTable,
) -> Result<polars::prelude::DataFrame, RuntimeOutputError> {
    seaglass_pipeline::backend::polars::runtime_table_to_data_frame(table).map_err(|error| {
        RuntimeOutputError::TableAdapter {
            reason: error.to_string(),
        }
    })
}

/// Imperative shell: write a backend-neutral runtime output table through the runtime output port.
pub fn save_runtime_table_output(
    table: &crate::RuntimeTable,
    pipeline: &seaglass_types::pipeline::Pipeline,
) -> Result<seaglass_platform_core::download::payload::Exported<()>, RuntimeOutputError> {
    let plan =
        crate::ports::plan_table_export(crate::ports::RuntimeTableExportFacts::from_table(table))
            .map_err(RuntimeOutputError::InvalidExportPlan)?;
    match pipeline.io.output_format {
        seaglass_types::parsed::ParsedFileFormat::Csv => {
            write_runtime_table_csv(table, pipeline, &plan)
        }
        seaglass_types::parsed::ParsedFileFormat::Excel
        | seaglass_types::parsed::ParsedFileFormat::Parquet
        | seaglass_types::parsed::ParsedFileFormat::Json
        | seaglass_types::parsed::ParsedFileFormat::Arrow
        | seaglass_types::parsed::ParsedFileFormat::Xml => {
            crate::adapters::polars::save_runtime_table_output_with_plan(table, pipeline, &plan)
                .map_err(crate::adapters::polars::RuntimeTableOutputAdapterError::into_output_error)
        }
    }
}

fn write_runtime_table_csv(
    table: &crate::RuntimeTable,
    pipeline: &seaglass_types::pipeline::Pipeline,
    plan: &crate::ports::RuntimeTableExportPlan,
) -> Result<seaglass_platform_core::download::payload::Exported<()>, RuntimeOutputError> {
    debug_assert!(plan.column_count > 0);
    debug_assert!(!plan.column_names.is_empty());
    let output_file = pipeline
        .io
        .output_file()
        .ok_or_else(|| RuntimeOutputError::OutputWrite {
            reason: "runtime output path is required".to_string(),
        })?;
    let output_path =
        seaglass_pipeline::executor::output_policy_owner::RelativeOutputPath::try_from(output_file)
            .map_err(output_write_error)?;
    let payload = crate::ports::render_runtime_table_csv(plan, table)
        .map_err(RuntimeOutputError::InvalidExportPlan)?;
    let mut file = seaglass_pipeline::executor::output_policy_owner::open_default_output_file(
        &output_path,
        false,
    )
    .map_err(output_write_error)?;
    let write_result = file
        .write_all(payload.content.as_bytes())
        .and_then(|()| file.sync_all());
    drop(file);
    if let Err(error) = write_result {
        let _cleanup_result = std::fs::remove_file(output_path.as_path());
        return Err(RuntimeOutputError::OutputWrite {
            reason: error.to_string(),
        });
    }
    Ok(seaglass_platform_core::download::payload::Exported {
        content: (),
        csv_formula_policy: payload.csv_formula_policy,
    })
}

fn output_write_error(error: seaglass_pipeline::executor::ExecutorError) -> RuntimeOutputError {
    RuntimeOutputError::OutputWrite {
        reason: error.to_string(),
    }
}

pub use seaglass_pipeline::services::schema_sample_data::{
    true_e2e_demo_story_facts, TrueE2eDemoStoryFacts, TrueE2eDemoStoryHighlight,
    TrueE2eDemoValidationCallout, TRUE_E2E_DEMO_EXPECTED_VALIDATION_ISSUES,
    TRUE_E2E_DEMO_ROW_COUNT, TRUE_E2E_DEMO_TITLE,
};

pub fn test_pipeline_schema_at(created_at: String) -> Result<String, String> {
    seaglass_pipeline::validation::test_pipeline_schema_at(created_at)
}

#[cfg(any(test, debug_assertions, not(feature = "no-sample-data")))]
pub fn with_sample_data() -> seaglass_types::pipeline::Pipeline {
    seaglass_pipeline::services::schema_sample_data::with_sample_data()
}

#[cfg(any(test, debug_assertions, not(feature = "no-sample-data")))]
pub fn with_true_e2e_demo_data() -> seaglass_types::pipeline::Pipeline {
    seaglass_pipeline::services::schema_sample_data::with_true_e2e_demo_data()
}

pub fn try_init_transformations() -> Result<(), seaglass_types::errors::SchemaError> {
    seaglass_pipeline::transformation_bridge::try_init_transformations()
}

pub fn init_transformations() {
    seaglass_pipeline::transformation_bridge::init_transformations();
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambient_clock,
        reason = "runtime facade legacy wrapper captures shell timestamp"
    )
)]
fn compat_now_utc() -> chrono::DateTime<chrono::Utc> {
    chrono::Utc::now()
}

/// Shell-only compatibility wrapper that captures wall-clock time before delegating.
///
/// Deterministic/runtime-core callers should use [`reapply_node_transformations_at`]
/// and pass the semantic execution timestamp supplied by their shell boundary.
#[deprecated(
    since = "0.1.0",
    note = "use reapply_node_transformations_at with an explicit timestamp"
)]
pub fn reapply_node_transformations(
    pipeline: &mut seaglass_types::pipeline::Pipeline,
    node_n: u32,
) -> Result<Option<polars::prelude::DataFrame>, crate::RuntimeError> {
    reapply_node_transformations_at(pipeline, node_n, compat_now_utc())
}

pub fn reapply_node_transformations_at(
    pipeline: &mut seaglass_types::pipeline::Pipeline,
    node_n: u32,
    now_utc: chrono::DateTime<chrono::Utc>,
) -> Result<Option<polars::prelude::DataFrame>, crate::RuntimeError> {
    crate::adapters::polars::reapply_node_transformations_at(pipeline, node_n, now_utc)
}

#[cfg(test)]
mod tests;
