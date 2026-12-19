//! Rejected-rows sink: every failing row is written with its node, rule names, and row
//! number, `split` removes them from the main output, and a fail-mode run writes before it
//! reports the failure.

#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use polars::prelude::{Column, DataFrame, IntoLazy};
use seaglass_pipeline::executor::{
    ExecutionOptions, ExecutorError, execute_pipeline_with_options,
};
use seaglass_pipeline::streaming::StreamingConfig;
use seaglass_types::pipeline::config::ValidationFailureMode;
use seaglass_types::pipeline::Validation;
use seaglass_types::validation::ValidationMode;
use seaglass_kernel::pipeline::{InputEndpoint, OutputEndpoint};
use seaglass_types::pipeline::{InputSource, Node, Pipeline};

const NODE_ID: &str = "node_1";
const ROW_COLUMN: &str = "_seaglass_row";
const NODE_COLUMN: &str = "_seaglass_node";
const RULES_COLUMN: &str = "_seaglass_rules";
const TIMESTAMP: &str = "2026-11-09T00:00:00Z";

fn scratch_path(name: &str) -> String {
    let directory = format!("target/rejected-rows-fixture-{}", std::process::id());
    std::fs::create_dir_all(&directory).expect("scratch directory");
    format!("{directory}/{name}")
}

fn input_frame() -> DataFrame {
    DataFrame::new(
        10,
        vec![
            Column::new("id".into(), &[0_i64, 1, 2, 3, 4, 5, 6, 7, 8, 9]),
            Column::new("v".into(), &[1_i64, -1, 2, -2, 3, -3, 4, -4, 5, -5]),
        ],
    )
    .expect("input frame")
}

fn pipeline_with(rules: Vec<Validation>, split: bool, rejected_output: Option<String>) -> Pipeline {
    let mut pipeline = Pipeline::new();
    pipeline.original_df = input_frame()
        .lazy()
        .collect()
        .expect("materialize input")
        .into();
    pipeline.file_loaded = true;
    let mut node = Node::new(NODE_ID.try_into().expect("valid node id"), "Check");
    node.input_source = InputSource::Original;
    node.validations = rules;
    pipeline.pipeline.push(node);
    pipeline.validation.rejected_output = rejected_output;
    pipeline.validation.on_failure = if split {
        ValidationFailureMode::Split
    } else {
        ValidationFailureMode::Keep
    };
    pipeline
}

fn negative_values_rule(mode: ValidationMode) -> Validation {
    Validation::new("positive", "v > 0", "v must be positive").with_mode(mode)
}

fn run(pipeline: &mut Pipeline) -> Result<DataFrame, ExecutorError> {
    run_with(pipeline, false)
}

fn run_result(
    pipeline: &mut Pipeline,
    allow_overwrite: bool,
) -> Result<seaglass_pipeline::executor::ExecutionResult, ExecutorError> {
    let options = ExecutionOptions {
        allow_output_overwrite: allow_overwrite,
        execution_timestamp: Some(
            chrono::DateTime::parse_from_rfc3339(TIMESTAMP)
                .expect("fixed timestamp")
                .with_timezone(&chrono::Utc),
        ),
        ..ExecutionOptions::default()
    };
    execute_pipeline_with_options(pipeline, Some(input_frame()), options)
}

fn run_with(pipeline: &mut Pipeline, allow_overwrite: bool) -> Result<DataFrame, ExecutorError> {
    run_result(pipeline, allow_overwrite).map(|result| result.output.as_ref().clone())
}

fn rejected_rows(path: &str) -> Vec<(u64, String, String)> {
    let mut reader = csv::Reader::from_path(path).expect("rejected rows file exists");
    let headers = reader.headers().expect("headers").clone();
    let node_index = headers
        .iter()
        .position(|name| name == NODE_COLUMN)
        .expect("node column");
    let rules_index = headers
        .iter()
        .position(|name| name == RULES_COLUMN)
        .expect("rules column");
    let row_index = headers
        .iter()
        .position(|name| name == ROW_COLUMN)
        .expect("row column");
    reader
        .records()
        .map(|record| {
            let record = record.expect("rejected row");
            (
                record[row_index].parse::<u64>().expect("row number"),
                record[rules_index].to_string(),
                record[node_index].to_string(),
            )
        })
        .collect()
}

#[test]
fn warn_keeps_every_row_and_writes_each_failure_once() {
    let path = scratch_path("warn-rejects.csv");
    let _ = std::fs::remove_file(&path);
    let mut pipeline = pipeline_with(
        vec![
            negative_values_rule(ValidationMode::Warn),
            Validation::new("small", "v < 5", "v must stay below 5")
                .with_mode(ValidationMode::Warn),
        ],
        false,
        Some(path.clone()),
    );
    let output = run(&mut pipeline).expect("warn run succeeds");
    assert_eq!(output.height(), 10, "keep keeps every row");

    let mut rows = rejected_rows(&path);
    rows.sort_unstable();
    assert_eq!(
        rows,
        vec![
            (1, "positive".to_string(), NODE_ID.to_string()),
            (3, "positive".to_string(), NODE_ID.to_string()),
            (5, "positive".to_string(), NODE_ID.to_string()),
            (7, "positive".to_string(), NODE_ID.to_string()),
            (8, "small".to_string(), NODE_ID.to_string()),
            (9, "positive".to_string(), NODE_ID.to_string()),
        ]
    );
}

#[test]
fn split_removes_rejected_rows_from_the_main_output() {
    let path = scratch_path("split-rejects.csv");
    let _ = std::fs::remove_file(&path);
    let mut pipeline = pipeline_with(
        vec![negative_values_rule(ValidationMode::Warn)],
        true,
        Some(path.clone()),
    );
    let output = run(&mut pipeline).expect("split run succeeds");
    assert_eq!(output.height(), 5, "the five negative rows are removed");
    let values: Vec<i64> = output
        .column("v")
        .expect("v column")
        .i64()
        .expect("integer values")
        .into_no_null_iter()
        .collect();
    assert_eq!(values, vec![1, 2, 3, 4, 5]);
    assert_eq!(rejected_rows(&path).len(), 5, "rejects are still written");
}

#[test]
fn fail_mode_writes_rejects_before_reporting_the_failure() {
    let path = scratch_path("fail-rejects.csv");
    let _ = std::fs::remove_file(&path);
    let mut pipeline = pipeline_with(
        vec![negative_values_rule(ValidationMode::Fail)],
        false,
        Some(path.clone()),
    );
    let error = run(&mut pipeline).expect_err("fail mode fails the run");
    assert!(matches!(error, ExecutorError::ValidationFailed(_)), "{error}");
    assert_eq!(rejected_rows(&path).len(), 5, "rejects precede the failure");
}

#[test]
fn no_rejected_output_means_no_extra_columns() {
    let mut pipeline = pipeline_with(vec![negative_values_rule(ValidationMode::Warn)], false, None);
    let output = run(&mut pipeline).expect("warn run succeeds");
    assert_eq!(output.height(), 10);
    for reserved in [ROW_COLUMN, NODE_COLUMN, RULES_COLUMN] {
        assert!(
            output
                .get_column_names()
                .iter()
                .all(|name| name.as_str() != reserved),
            "unconfigured runs keep their schema"
        );
    }
}

fn file_pipeline(input: &std::path::Path, output: &str, rejects: &str) -> Pipeline {
    let mut pipeline = Pipeline::new();
    pipeline.io.input = InputEndpoint::Files(vec![input.to_string_lossy().to_string()]);
    pipeline.io.input_format = seaglass_kernel::pipeline::ParsedFileFormat::Csv;
    pipeline.io.has_header = true;
    pipeline.io.output = OutputEndpoint::File(output.to_string());
    pipeline.io.output_format = seaglass_kernel::pipeline::ParsedFileFormat::Csv;
    pipeline.file_loaded = false;
    let mut node = Node::new(NODE_ID.try_into().expect("valid node id"), "Check");
    node.input_source = InputSource::Original;
    node.validations = vec![negative_values_rule(ValidationMode::Warn)];
    pipeline.pipeline.push(node);
    pipeline.validation.rejected_output = Some(rejects.to_string());
    pipeline.validation.on_failure = ValidationFailureMode::Split;
    pipeline
}

fn execution_options(streaming: bool) -> ExecutionOptions {
    let streaming_config = StreamingConfig {
        enabled: streaming,
        chunk_size: 2,
        auto_streaming_threshold_mb: 0,
        show_progress: false,
        max_chunk_memory_mb: 256,
    };
    ExecutionOptions {
        enable_streaming: streaming,
        streaming_config: Some(streaming_config),
        fully_lazy_execution: streaming,
        execution_timestamp: Some(
            chrono::DateTime::parse_from_rfc3339(TIMESTAMP)
                .expect("fixed timestamp")
                .with_timezone(&chrono::Utc),
        ),
        ..ExecutionOptions::default()
    }
}

#[test]
fn streaming_writes_the_same_rejected_rows_as_an_in_memory_run() {
    let input_dir = tempfile::tempdir().expect("input directory");
    let input = input_dir.path().join("input.csv");
    std::fs::write(&input, "id,v\n0,1\n1,-1\n2,2\n3,-2\n4,3\n5,-3\n6,4\n")
        .expect("input file");
    let runs = [
        ("memory", scratch_path("memory-clean.csv"), scratch_path("memory-rejects.csv")),
        ("streaming", scratch_path("streaming-clean.csv"), scratch_path("streaming-rejects.csv")),
    ];
    let mut outputs = Vec::new();
    let mut attested_receipts = Vec::new();
    for (label, clean, rejects) in runs {
        let _ = std::fs::remove_file(&clean);
        let _ = std::fs::remove_file(&rejects);
        let mut pipeline = file_pipeline(&input, &clean, &rejects);
        let result = execute_pipeline_with_options(
            &mut pipeline,
            None,
            execution_options(label == "streaming"),
        )
        .unwrap_or_else(|error| panic!("{label} run failed: {error}"));
        let attested = result
            .receipt
            .rejected_output
            .as_ref()
            .unwrap_or_else(|| panic!("{label} receipt must attest the rejected rows"))
            .clone();

        let mut rejects_rows = rejected_rows(&rejects);
        rejects_rows.sort_unstable();
        let clean_text = std::fs::read_to_string(&clean).expect("clean output");
        let mut clean_lines: Vec<String> =
            clean_text.lines().map(ToString::to_string).collect();
        clean_lines.sort_unstable();
        outputs.push((rejects_rows, clean_lines));
        attested_receipts.push(attested);
    }
    assert_eq!(outputs[0].0, outputs[1].0, "rejected rows match exactly");
    assert_eq!(outputs[0].1, outputs[1].1, "primary output matches exactly");
    assert_eq!(
        attested_receipts[0], attested_receipts[1],
        "streamed and in-memory runs attest the same rejected artifact"
    );
    assert_eq!(attested_receipts[0].rows, 3);
    assert_eq!(outputs[1].0.len(), 3, "the three negative rows are rejected");
}

#[test]
fn an_existing_rejected_file_requires_explicit_overwrite() {
    let path = scratch_path("existing-rejects.csv");
    std::fs::write(&path, "previous run\n").expect("existing rejects file");
    let mut pipeline = pipeline_with(
        vec![negative_values_rule(ValidationMode::Warn)],
        false,
        Some(path.clone()),
    );
    pipeline.io.output = OutputEndpoint::File(scratch_path("overwrite-clean.csv"));
    pipeline.io.output_format = seaglass_kernel::pipeline::ParsedFileFormat::Csv;
    let error = run(&mut pipeline).expect_err("existing rejects must not be replaced silently");
    let text = error.to_string();
    assert!(
        text.contains("overwrite"),
        "the refusal names the overwrite policy: {text}"
    );
    assert_eq!(
        std::fs::read_to_string(&path).expect("existing file survives"),
        "previous run\n"
    );

    let mut pipeline = pipeline_with(
        vec![negative_values_rule(ValidationMode::Warn)],
        false,
        Some(path.clone()),
    );
    pipeline.io.output = OutputEndpoint::File(scratch_path("overwrite-clean.csv"));
    pipeline.io.output_format = seaglass_kernel::pipeline::ParsedFileFormat::Csv;
    run_with(&mut pipeline, true).expect("explicit overwrite replaces the rejects");
    assert!(rejected_rows(&path).len() == 5, "the new rejects replaced the old file");
}

#[test]
fn the_receipt_attests_the_rejected_rows_artifact() {
    let path = scratch_path("receipt-rejects.csv");
    let _ = std::fs::remove_file(&path);
    let mut pipeline = pipeline_with(
        vec![negative_values_rule(ValidationMode::Warn)],
        false,
        Some(path),
    );
    let result = run_result(&mut pipeline, false).expect("warn run succeeds");
    let rejected = result
        .receipt
        .rejected_output
        .expect("receipt records the rejected rows");
    assert_eq!(rejected.rows, 5, "five negative rows were published");
    assert_eq!(rejected.digest.algorithm, "blake3-256");
    assert_eq!(rejected.digest.hex.len(), 64);

    // A pipeline without a rejected output keeps the field absent, and its run id is
    // unchanged from the same pipeline before this field existed.
    let mut plain = pipeline_with(vec![negative_values_rule(ValidationMode::Warn)], false, None);
    let result = run_result(&mut plain, false).expect("plain run succeeds");
    assert!(result.receipt.rejected_output.is_none());
}

#[test]
fn a_run_with_no_failures_writes_no_rejected_file_and_attests_none() {
    let path = scratch_path("no-failures-rejects.csv");
    let _ = std::fs::remove_file(&path);
    let mut pipeline = pipeline_with(
        vec![Validation::new("wide", "v > -100", "v must stay above -100")
            .with_mode(ValidationMode::Warn)],
        false,
        Some(path.clone()),
    );
    let result = run_result(&mut pipeline, false).expect("run succeeds");
    assert!(
        !std::path::Path::new(&path).exists(),
        "no rejected file is created when nothing fails"
    );
    assert!(
        result.receipt.rejected_output.is_none(),
        "the receipt attests no rejected artifact"
    );
}
