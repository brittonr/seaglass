//! Data export facades for host applications.
//!
//! Re-exports format conversion from the engine without requiring
//! a direct seaglass-pipeline dependency.

use polars::prelude::DataFrame;
use std::io::Write;

/// Compatibility wrapper for legacy callers that imported export helpers directly.
///
/// New backend-specific callers should use
/// [`crate::adapters::polars::dataframe_to_xml`] so the default runtime facade
/// stays backend-neutral.
pub fn dataframe_to_xml(df: &mut DataFrame) -> Result<String, crate::RuntimeError> {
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
) -> Result<DataFrame, RuntimeOutputError> {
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
) -> Result<(), RuntimeOutputError> {
    let plan =
        crate::ports::plan_table_export(crate::ports::RuntimeTableExportFacts::from_table(table))
            .map_err(RuntimeOutputError::InvalidExportPlan)?;
    match pipeline.io.output_format {
        seaglass_types::parsed::ParsedFileFormat::Csv => {
            write_runtime_table_csv(table, pipeline, &plan)
        }
        _ => crate::adapters::polars::save_runtime_table_output_with_plan(table, pipeline, &plan)
            .map_err(runtime_output_adapter_error),
    }
}

fn write_runtime_table_csv(
    table: &crate::RuntimeTable,
    pipeline: &seaglass_types::pipeline::Pipeline,
    plan: &crate::ports::RuntimeTableExportPlan,
) -> Result<(), RuntimeOutputError> {
    let output_file =
        pipeline
            .io
            .output_file
            .as_deref()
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
        .write_all(payload.as_bytes())
        .and_then(|()| file.sync_all());
    drop(file);
    if let Err(error) = write_result {
        let _cleanup_result = std::fs::remove_file(output_path.as_path());
        return Err(RuntimeOutputError::OutputWrite {
            reason: error.to_string(),
        });
    }
    Ok(())
}

fn output_write_error(error: seaglass_pipeline::executor::ExecutorError) -> RuntimeOutputError {
    RuntimeOutputError::OutputWrite {
        reason: error.to_string(),
    }
}

fn runtime_output_adapter_error(
    error: crate::adapters::polars::RuntimeTableOutputAdapterError,
) -> RuntimeOutputError {
    match error {
        crate::adapters::polars::RuntimeTableOutputAdapterError::InvalidPlan(error) => {
            RuntimeOutputError::InvalidExportPlan(error)
        }
        crate::adapters::polars::RuntimeTableOutputAdapterError::TableAdapter { reason } => {
            RuntimeOutputError::TableAdapter { reason }
        }
        crate::adapters::polars::RuntimeTableOutputAdapterError::OutputWrite { reason } => {
            RuntimeOutputError::OutputWrite { reason }
        }
    }
}

pub fn test_pipeline_schema_at(created_at: String) -> Result<String, String> {
    seaglass_pipeline::validation::test_pipeline_schema_at(created_at)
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
) -> Result<Option<DataFrame>, crate::RuntimeError> {
    reapply_node_transformations_at(pipeline, node_n, compat_now_utc())
}

pub fn reapply_node_transformations_at(
    pipeline: &mut seaglass_types::pipeline::Pipeline,
    node_n: u32,
    now_utc: chrono::DateTime<chrono::Utc>,
) -> Result<Option<DataFrame>, crate::RuntimeError> {
    crate::adapters::polars::reapply_node_transformations_at(pipeline, node_n, now_utc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use polars::df;
    use seaglass_types::parsed::TransformationType;
    use seaglass_types::pipeline::{Node, Pipeline, Transformation};
    use std::collections::HashMap;
    use std::path::{Path, PathBuf};

    const OUTPUT_COLUMN: &str = "name";
    const OUTPUT_VALUE: &str = "ALICE";
    const TEST_OUTPUT_DIR: &str = "target/tmp/seaglass-runtime-output";
    const TEST_OUTPUT_FILE: &str = "runtime-output.csv";
    const UNUSED_OUTPUT_FILE: &str = "unused-output.csv";
    const TEST_OUTPUT_DIRECTORY: &str = "runtime-output-directory";

    fn fixed_timestamp(year: i32) -> chrono::DateTime<chrono::Utc> {
        chrono::Utc
            .with_ymd_and_hms(year, 1, 2, 3, 4, 5)
            .single()
            .expect("fixed timestamp should be valid")
    }

    fn sql_now_reapply_pipeline() -> Pipeline {
        let mut pipeline = Pipeline::new();
        let input_df = df!("value" => [1i64]).expect("input DataFrame should build");
        let mut node = Node::new("sql_now", "SQL now");
        node.transformations.push(Transformation {
            type_name: TransformationType::SqlQuery,
            enabled: true,
            params: Some(HashMap::from([
                (
                    "query".to_string(),
                    "SELECT value, NOW() AS execution_time FROM input".to_string(),
                ),
                ("table_name".to_string(), "input".to_string()),
            ])),
            ..Default::default()
        });
        pipeline.original_df = std::sync::Arc::new(input_df);
        pipeline.file_loaded = true;
        pipeline.pipeline = vec![node];
        debug_assert_eq!(pipeline.pipeline.len(), 1);
        debug_assert!(pipeline.original_df.height() > 0);
        pipeline
    }

    fn run_sql_now_reapply_at(execution_timestamp: chrono::DateTime<chrono::Utc>) -> String {
        try_init_transformations().expect("transformation registry should initialize");
        let mut pipeline = sql_now_reapply_pipeline();
        let output = reapply_node_transformations_at(&mut pipeline, 0, execution_timestamp)
            .expect("runtime reapply should execute")
            .expect("runtime reapply should return output");
        debug_assert_eq!(output.height(), 1);
        debug_assert!(output.width() >= 2);
        output
            .column("execution_time")
            .expect("SQL output should contain execution_time")
            .get(0)
            .expect("timestamp cell should exist")
            .to_string()
    }

    fn runtime_output_table() -> crate::RuntimeTable {
        crate::RuntimeTable::new(vec![crate::RuntimeColumn::text(
            OUTPUT_COLUMN,
            [OUTPUT_VALUE],
        )
        .expect("runtime output column should build")])
        .expect("runtime output table should build")
    }

    fn output_pipeline(output_path: &Path) -> Pipeline {
        let mut pipeline = Pipeline::new();
        pipeline.io.output_file = Some(output_path.to_string_lossy().into_owned());
        pipeline.io.output_format = seaglass_types::parsed::ParsedFileFormat::Csv;
        pipeline
    }

    fn clean_output_path(file_name: &str) -> PathBuf {
        let output_dir = PathBuf::from(TEST_OUTPUT_DIR);
        std::fs::create_dir_all(&output_dir).expect("runtime output test dir should exist");
        let output_path = output_dir.join(file_name);
        match std::fs::remove_file(&output_path) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => panic!("runtime output file should be removable: {error}"),
        }
        output_path
    }

    fn clean_output_directory(directory_name: &str) -> PathBuf {
        let output_dir = PathBuf::from(TEST_OUTPUT_DIR);
        std::fs::create_dir_all(&output_dir).expect("runtime output test dir should exist");
        let output_path = output_dir.join(directory_name);
        if output_path.is_dir() {
            std::fs::remove_dir_all(&output_path)
                .expect("runtime output directory should be removable");
        } else {
            match std::fs::remove_file(&output_path) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => panic!("runtime output file should be removable: {error}"),
            }
        }
        std::fs::create_dir_all(&output_path).expect("runtime output directory should exist");
        output_path
    }

    #[test]
    fn save_runtime_table_output_writes_csv_using_runtime_port() {
        let output_path = clean_output_path(TEST_OUTPUT_FILE);
        let pipeline = output_pipeline(&output_path);

        save_runtime_table_output(&runtime_output_table(), &pipeline)
            .expect("runtime table output should write");

        let content = std::fs::read_to_string(&output_path).expect("runtime output should be read");
        assert!(
            content.contains(OUTPUT_COLUMN),
            "runtime output should contain header: {content}"
        );
        assert!(
            content.contains(OUTPUT_VALUE),
            "runtime output should contain row value: {content}"
        );
    }

    #[test]
    fn save_runtime_table_output_rejects_empty_table_before_adapter() {
        let output_path = clean_output_path(UNUSED_OUTPUT_FILE);
        let pipeline = output_pipeline(&output_path);

        let error = save_runtime_table_output(&crate::RuntimeTable::empty(), &pipeline)
            .expect_err("empty runtime output table should be rejected");

        assert_eq!(
            error,
            RuntimeOutputError::InvalidExportPlan(crate::ports::RuntimePortError::MissingColumns)
        );
        assert!(
            !output_path.exists(),
            "rejected runtime output should not create a file"
        );
    }

    #[test]
    fn save_runtime_table_output_reports_writer_failure() {
        let output_path = clean_output_directory(TEST_OUTPUT_DIRECTORY);
        let pipeline = output_pipeline(&output_path);

        let error = save_runtime_table_output(&runtime_output_table(), &pipeline)
            .expect_err("directory output path should fail at the adapter write boundary");

        match error {
            RuntimeOutputError::OutputWrite { reason } => {
                assert!(
                    !reason.is_empty(),
                    "writer failure should include a diagnostic"
                );
            }
            other => panic!("expected output write failure, got {other:?}"),
        }
    }

    #[test]
    fn fixed_runtime_reapply_timestamp_controls_sql_now() {
        let first_timestamp = fixed_timestamp(2024);
        let second_timestamp = fixed_timestamp(2025);

        let first = run_sql_now_reapply_at(first_timestamp);
        let replay = run_sql_now_reapply_at(first_timestamp);
        let second = run_sql_now_reapply_at(second_timestamp);

        assert_eq!(first, replay);
        assert_ne!(first, second);
    }
}
