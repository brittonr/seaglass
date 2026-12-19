use super::*;
use chrono::TimeZone;

const OUTPUT_COLUMN: &str = "name";
const OUTPUT_VALUE: &str = "ALICE";
const TEST_OUTPUT_DIR: &str = "target/tmp/seaglass-runtime-output";
const TEST_OUTPUT_FILE: &str = "runtime-output.csv";
const UNUSED_OUTPUT_FILE: &str = "unused-output.csv";
const TEST_OUTPUT_DIRECTORY: &str = "runtime-output-directory";
const EXPECTED_SAMPLE_NODE_COUNT: usize = 1;
const EXPECTED_SAMPLE_ROW_COUNT: usize = 50;
const EXPECTED_SAMPLE_COLUMN_COUNT: usize = 8;
const EXPECTED_TRUE_DEMO_NODE_COUNT: usize = 2;

fn fixed_timestamp(year: i32) -> chrono::DateTime<chrono::Utc> {
    chrono::Utc
        .with_ymd_and_hms(year, 1, 2, 3, 4, 5)
        .single()
        .expect("fixed timestamp should be valid")
}

fn sql_now_reapply_pipeline() -> seaglass_types::pipeline::Pipeline {
    let mut pipeline = seaglass_types::pipeline::Pipeline::new();
    let input_df = polars::df!("value" => [1i64]).expect("input DataFrame should build");
    let mut node = seaglass_types::pipeline::Node::new(
        ("sql_now").try_into().expect("valid fixture ID"),
        "SQL now",
    );
    node.transformations
        .push(seaglass_types::pipeline::Transformation {
            type_name: seaglass_types::parsed::TransformationType::SqlQuery,
            enabled: true,
            params: Some(std::collections::HashMap::from([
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

fn output_pipeline(output_path: &std::path::Path) -> seaglass_types::pipeline::Pipeline {
    let mut pipeline = seaglass_types::pipeline::Pipeline::new();
    pipeline.io.output =
        seaglass_kernel::pipeline::OutputEndpoint::File(output_path.to_string_lossy().into_owned());
    pipeline.io.output_format = seaglass_types::parsed::ParsedFileFormat::Csv;
    pipeline
}

fn clean_output_path(file_name: &str) -> std::path::PathBuf {
    let output_dir = std::path::PathBuf::from(TEST_OUTPUT_DIR);
    std::fs::create_dir_all(&output_dir).expect("runtime output test dir should exist");
    let output_path = output_dir.join(file_name);
    match std::fs::remove_file(&output_path) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => panic!("runtime output file should be removable: {error}"),
    }
    output_path
}

fn clean_output_directory(directory_name: &str) -> std::path::PathBuf {
    let output_dir = std::path::PathBuf::from(TEST_OUTPUT_DIR);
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
    let table = crate::RuntimeTable::new(vec![
        crate::RuntimeColumn::text("name", ["=SUM(1,2)", "safe"]).expect("text column"),
        crate::RuntimeColumn::integers("amount", [-3, 4]).expect("integer column"),
    ])
    .expect("runtime table");

    let exported =
        save_runtime_table_output(&table, &pipeline).expect("runtime table output should write");
    assert_eq!(
        exported.csv_formula_policy,
        Some(seaglass_platform_core::download::payload::CsvFormulaPolicy::Escape)
    );
    let rows = csv::Reader::from_path(&output_path)
        .expect("read exported CSV")
        .records()
        .collect::<Result<Vec<_>, _>>()
        .expect("decode exported CSV");
    assert_eq!(rows[0].get(0), Some("'=SUM(1,2)"));
    assert_eq!(rows[0].get(1), Some("-3"));
    assert_eq!(rows[1].get(0), Some("safe"));
}

#[test]
fn save_runtime_table_output_propagates_non_csv_adapter_policy() {
    use polars::prelude::SerReader;

    let output_path = clean_output_path("runtime-output.parquet");
    let mut pipeline = output_pipeline(&output_path);
    pipeline.io.output_format = seaglass_types::parsed::ParsedFileFormat::Parquet;

    let exported = save_runtime_table_output(&runtime_output_table(), &pipeline)
        .expect("native Parquet output should write");
    assert_eq!(exported.csv_formula_policy, None);
    let frame = polars::prelude::ParquetReader::new(
        std::fs::File::open(&output_path).expect("Parquet file"),
    )
    .finish()
    .expect("Parquet output should parse");
    assert_eq!(
        frame
            .column(OUTPUT_COLUMN)
            .expect("column")
            .str()
            .expect("string")
            .get(0),
        Some(OUTPUT_VALUE)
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
fn with_sample_data_returns_runtime_compatibility_pipeline() {
    let pipeline = with_sample_data();

    assert!(pipeline.file_loaded);
    assert_eq!(pipeline.pipeline.len(), EXPECTED_SAMPLE_NODE_COUNT);
    let Some(node) = pipeline.pipeline.first() else {
        panic!("sample data pipeline should contain a node");
    };
    let Some(input_df) = node.input_df.as_ref() else {
        panic!("sample data node should have input data");
    };
    assert_eq!(input_df.height(), EXPECTED_SAMPLE_ROW_COUNT);
    assert_eq!(input_df.width(), EXPECTED_SAMPLE_COLUMN_COUNT);
    assert_eq!(pipeline.selected_node_id.as_deref(), Some(node.id.as_str()));
}

#[test]
fn with_true_e2e_demo_data_returns_runtime_ready_pipeline() {
    let pipeline = with_true_e2e_demo_data();

    assert!(pipeline.file_loaded);
    assert_eq!(pipeline.pipeline.len(), EXPECTED_TRUE_DEMO_NODE_COUNT);
    assert!(pipeline.original_df.height() > 0);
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
