#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Integration tests for unified streaming pipeline execution.
//!
//! These tests exercise the streaming sink path through
//! `execute_pipeline_with_options()`: file-backed input loading, unified DAG
//! execution, and output writing.

#![allow(unknown_lints)]

use polars::prelude::*;
use seaglass_pipeline::executor::{
    self, ExecutionOptions, ExecutionOutputContract, ExecutionResult, ExecutorError,
};
use seaglass_pipeline::streaming::StreamingConfig;
use seaglass_platform_core::download::payload::CsvFormulaPolicy;
use seaglass_types::parsed::{ParsedFileFormat, TransformationType};
use seaglass_types::pipeline::config::IoConfig;
use seaglass_types::pipeline::input_source::InputSource;
use seaglass_types::pipeline::transformation::OutputMode;
use seaglass_types::pipeline::validation_item::Validation;
use seaglass_types::pipeline::{Node, Pipeline, Transformation};
use seaglass_types::validation::ValidationMode;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::sync::Arc;
use tempfile::TempDir;

/// Fail-mode failures must carry the findings that triggered the abort.
fn failure_with_report(
    failure: executor::ExecutionFailureReceiptError,
) -> (
    Box<executor::ExecutionFailure>,
    Box<seaglass_pipeline::validation::ValidationReport>,
) {
    match failure {
        executor::ExecutionFailureReceiptError::FailureWithValidationReport(failure, report) => {
            (failure, report)
        }
        executor::ExecutionFailureReceiptError::Failure(failure) => {
            panic!("fail-mode failure must carry its findings: {failure:?}")
        }
        executor::ExecutionFailureReceiptError::ReceiptConstruction(error) => {
            panic!("failure receipt construction failed: {error}")
        }
    }
}

const INPUT_FILE_NAME: &str = "input.csv";
const OUTPUT_CSV_FILE_NAME: &str = "out.csv";
const OUTPUT_PARQUET_FILE_NAME: &str = "out.parquet";
const OUTPUT_JSONL_FILE_NAME: &str = "out.jsonl";
const NAME_COLUMN: &str = "name";
const VALUE_COLUMN: &str = "value";
const CSV_INPUT_FORMAT: ParsedFileFormat = ParsedFileFormat::Csv;
const CSV_OUTPUT_FORMAT: ParsedFileFormat = ParsedFileFormat::Csv;
const PARQUET_OUTPUT_FORMAT: ParsedFileFormat = ParsedFileFormat::Parquet;
const JSON_OUTPUT_FORMAT: ParsedFileFormat = ParsedFileFormat::Json;
const CSV_DELIMITER: &str = ",";
const DEFAULT_TRANSFORM_INDEX: u32 = 0;
const SMALL_CHUNK_SIZE: u32 = 2;
const LARGE_CHUNK_SIZE: u32 = 10;
const STREAMING_THRESHOLD_MB: u64 = 0;
const STREAMING_MAX_CHUNK_MEMORY_MB: u64 = 50;
const CSV_READER_CHUNK_SIZE: usize = 1 << 18;
const CSV_SCHEMA_INFER_ROW_COUNT: usize = 100;
const FILTER_THRESHOLD_CONDITION: &str = "value > 100";
const EXPECTED_FILTERED_ROW_COUNT: usize = 2;
const EXPECTED_SAMPLE_ROW_COUNT: usize = 2;
const EXPECTED_CHUNK_BOUNDARY_ROW_COUNT: usize = 5;
const EXPECTED_EMPTY_ROW_COUNT: usize = 0;
const EXPECTED_STREAMING_COLUMN_COUNT: usize = 2;
const SORT_TRANSFORM_ID: &str = "sort";
const PASSTHROUGH_NODE_ID: &str = "pass";
const UPPERCASE_NODE_ID: &str = "uc";
const FILTER_NODE_ID: &str = "n1";

#[derive(Clone, Copy)]
struct PathRead<'a> {
    path: &'a str,
    context: &'a str,
}

struct PipelineSpec<'a> {
    input_path: &'a str,
    output_path: &'a str,
    output_format: ParsedFileFormat,
    nodes: Vec<Node>,
}

#[derive(Clone, Copy)]
struct FilterNodeSpec<'a> {
    id: &'a str,
    condition: &'a str,
}

#[derive(Clone, Copy)]
struct ColumnNodeSpec<'a> {
    id: &'a str,
    column: &'a str,
}

#[derive(Clone, Copy)]
struct ColumnValuesRequest<'a> {
    column: &'a str,
    context: &'a str,
}

fn ok_or_return<T, E>(result: Result<T, E>, context: &str) -> Option<T> {
    assert!(result.is_ok(), "{context}");
    result.ok()
}

fn temp_dir_or_return(context: &str) -> Option<TempDir> {
    let scratch_root = Path::new("target/tmp");
    let create_result = fs::create_dir_all(scratch_root);
    assert!(
        create_result.is_ok(),
        "streaming scratch directory should build: {create_result:?}"
    );
    ok_or_return(tempfile::Builder::new().tempdir_in(scratch_root), context)
}

fn path_string(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn file_or_return(request: PathRead<'_>) -> Option<File> {
    ok_or_return(File::open(request.path), request.context)
}

fn write_test_csv(content: &str) -> Option<(TempDir, String)> {
    let dir = temp_dir_or_return("streaming tempdir should build")?;
    let path = dir.path().join(INPUT_FILE_NAME);
    let mut file = ok_or_return(File::create(&path), "streaming input file should create")?;
    let write_result = file.write_all(content.as_bytes());
    assert!(write_result.is_ok(), "streaming input csv should write");
    Some((dir, path_string(&path)))
}

fn write_test_ndjson(content: &str) -> Option<(TempDir, String)> {
    let dir = temp_dir_or_return("NDJSON tempdir should build")?;
    let path = dir.path().join("input.ndjson");
    fs::write(&path, content).expect("NDJSON fixture should write");
    Some((dir, path_string(&path)))
}

fn output_path(dir: &TempDir, file_name: &str) -> String {
    let path = dir.path().join(file_name);
    let Some(current_dir) =
        ok_or_return(std::env::current_dir(), "current directory should resolve")
    else {
        return path_string(&path);
    };
    match path.strip_prefix(&current_dir) {
        Ok(relative_path) => path_string(relative_path),
        Err(_) => path_string(&path),
    }
}

fn make_pipeline(spec: PipelineSpec<'_>) -> Pipeline {
    let mut pipeline = Pipeline::new();
    pipeline.io = IoConfig {
        input: seaglass_kernel::pipeline::InputEndpoint::Files(vec![spec.input_path.to_string()]),
        output: seaglass_kernel::pipeline::OutputEndpoint::File(spec.output_path.to_string()),
        output_format: spec.output_format,
        input_format: CSV_INPUT_FORMAT,
        delimiter: CSV_DELIMITER.to_string(),
        excel_sheet_name: None,
        has_header: true,
        parquet_options: None,
        ..Default::default()
    };
    pipeline.pipeline = spec.nodes;
    pipeline
}

fn filter_transformation(condition: &str) -> Transformation {
    let mut params = HashMap::with_capacity(1);
    params.insert("condition".to_string(), condition.to_string());
    Transformation {
        type_name: TransformationType::Filter,
        column: String::new(),
        description: "Streaming filter test transform".to_string(),
        enabled: true,
        params: Some(params),
        where_clause: None,
        validate: None,
        output_mode: OutputMode::Replace,
        index: DEFAULT_TRANSFORM_INDEX,
    }
}

fn uppercase_transformation(column: &str) -> Transformation {
    Transformation {
        type_name: TransformationType::UpperCase,
        column: column.to_string(),
        description: "Streaming uppercase test transform".to_string(),
        enabled: true,
        params: None,
        where_clause: None,
        validate: None,
        output_mode: OutputMode::Replace,
        index: DEFAULT_TRANSFORM_INDEX,
    }
}

fn sort_transformation(column: &str) -> Transformation {
    Transformation {
        type_name: TransformationType::Sort,
        column: column.to_string(),
        description: "Streaming sort test transform".to_string(),
        enabled: true,
        params: None,
        where_clause: None,
        validate: None,
        output_mode: OutputMode::Replace,
        index: DEFAULT_TRANSFORM_INDEX,
    }
}

fn passthrough_node(id: &str) -> Node {
    let mut node = Node::new((id).try_into().expect("valid fixture ID"), id);
    node.input_source = InputSource::File;
    node
}

fn filter_node(spec: FilterNodeSpec<'_>) -> Node {
    let mut node = passthrough_node(spec.id);
    node.transformations
        .push(filter_transformation(spec.condition));
    node
}

fn uppercase_node(spec: ColumnNodeSpec<'_>) -> Node {
    let mut node = passthrough_node(spec.id);
    node.transformations
        .push(uppercase_transformation(spec.column));
    node
}

fn sort_node(spec: ColumnNodeSpec<'_>) -> Node {
    let mut node = passthrough_node(spec.id);
    node.transformations.push(sort_transformation(spec.column));
    node
}

fn streaming_config(chunk_size: u32) -> StreamingConfig {
    StreamingConfig {
        enabled: true,
        chunk_size,
        auto_streaming_threshold_mb: STREAMING_THRESHOLD_MB,
        show_progress: false,
        max_chunk_memory_mb: STREAMING_MAX_CHUNK_MEMORY_MB,
    }
}

fn exec_options(chunk_size: u32) -> ExecutionOptions {
    ExecutionOptions {
        skip_unchanged: false,
        verbose: false,
        enable_cache: false,
        cache: Default::default(),
        enable_streaming: true,
        streaming_config: Some(streaming_config(chunk_size)),
        track_memory: false,
        enable_type_inference: false,
        dry_run: false,
        enable_memory_budget: false,
        memory_budget_mb: None,
        max_output_rows: None,
        max_output_estimated_bytes: None,
        enable_parallel: false,
        parallel_config: None,
        fully_lazy_execution: true,
        allow_output_overwrite: false,
        input_load_policy: None,
        execution_timestamp: None,
        execution_facts: None,
        require_explicit_execution_timestamp: false,
        extension_policy: Default::default(),
        provider_host: None,
    }
}

fn run_streaming_pipeline(
    pipeline: &mut Pipeline,
    chunk_size: u32,
) -> Result<ExecutionResult, ExecutorError> {
    executor::execute_pipeline_with_options(pipeline, None, exec_options(chunk_size))
}

fn assert_source_bounded_rows(result: &ExecutionResult, expected_row_count: usize) {
    assert_eq!(result.output.height(), 0);
    let ExecutionOutputContract::SourceBoundedFileSink(summary) = &result.output_contract else {
        panic!("streaming file execution should return a bounded artifact summary");
    };
    let expected_row_count =
        u64::try_from(expected_row_count).expect("expected row count should fit in u64");
    assert_eq!(summary.row_count, expected_row_count);
}

fn csv_read_options() -> CsvReadOptions {
    CsvReadOptions {
        path: None,
        rechunk: false,
        n_threads: None,
        low_memory: false,
        n_rows: None,
        row_index: None,
        columns: None,
        projection: None,
        schema: None,
        schema_overwrite: None,
        column_names_overwrite: None,
        dtype_overwrite: None,
        parse_options: Arc::new(CsvParseOptions {
            separator: b',',
            quote_char: Some(b'"'),
            eol_char: b'\n',
            encoding: CsvEncoding::Utf8,
            null_values: None,
            missing_is_null: true,
            truncate_ragged_lines: false,
            comment_prefix: None,
            try_parse_dates: false,
            decimal_comma: false,
        }),
        has_header: true,
        chunk_size: CSV_READER_CHUNK_SIZE,
        skip_rows: 0,
        skip_lines: 0,
        skip_rows_after_header: 0,
        infer_schema_length: Some(CSV_SCHEMA_INFER_ROW_COUNT),
        infer_schema_files: std::num::NonZeroUsize::MAX,
        raise_if_empty: true,
        ignore_errors: false,
        fields_to_cast: Vec::new(),
    }
}

fn read_csv_output(request: PathRead<'_>) -> Option<DataFrame> {
    let file = file_or_return(request)?;
    ok_or_return(
        csv_read_options()
            .into_reader_with_file_handle(file)
            .finish(),
        request.context,
    )
}

fn read_parquet_output(request: PathRead<'_>) -> Option<DataFrame> {
    let file = file_or_return(request)?;
    ok_or_return(ParquetReader::new(file).finish(), request.context)
}

fn read_text_output(request: PathRead<'_>) -> Option<String> {
    ok_or_return(std::fs::read_to_string(request.path), request.context)
}

fn string_column_values(
    dataframe: &DataFrame,
    request: ColumnValuesRequest<'_>,
) -> Option<Vec<String>> {
    let column = ok_or_return(dataframe.column(request.column), request.context)?;
    let strings = ok_or_return(column.str(), request.context)?;
    Some(strings.iter().flatten().map(str::to_string).collect())
}

fn i64_column_values(dataframe: &DataFrame, request: ColumnValuesRequest<'_>) -> Option<Vec<i64>> {
    let column = ok_or_return(dataframe.column(request.column), request.context)?;
    let values = ok_or_return(column.i64(), request.context)?;
    Some(values.into_no_null_iter().collect())
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[test]
fn streaming_csv_filter_round_trip() {
    let csv = "id,name,value\n1,Alice,100\n2,Bob,200\n3,Charlie,300\n";
    let Some((dir, input)) = write_test_csv(csv) else {
        return;
    };
    let output = output_path(&dir, OUTPUT_CSV_FILE_NAME);

    let mut pipeline = make_pipeline(PipelineSpec {
        input_path: &input,
        output_path: &output,
        output_format: CSV_OUTPUT_FORMAT,
        nodes: vec![filter_node(FilterNodeSpec {
            id: FILTER_NODE_ID,
            condition: FILTER_THRESHOLD_CONDITION,
        })],
    });

    let Some(result) = ok_or_return(
        run_streaming_pipeline(&mut pipeline, SMALL_CHUNK_SIZE),
        "streaming csv filter execution should succeed",
    ) else {
        return;
    };

    assert_source_bounded_rows(&result, EXPECTED_FILTERED_ROW_COUNT);
    assert!(Path::new(&output).exists());
    let Some(output_text) = read_text_output(PathRead {
        path: &output,
        context: "streaming csv output text should read",
    }) else {
        return;
    };
    assert!(
        output_text.contains("Bob") && output_text.contains("Charlie"),
        "streaming csv output should contain filtered rows: {output_text:?}"
    );

    let Some(out_df) = read_csv_output(PathRead {
        path: &output,
        context: "streaming csv output should read",
    }) else {
        return;
    };
    assert_eq!(out_df.height(), EXPECTED_FILTERED_ROW_COUNT);
    let Some(values) = i64_column_values(
        &out_df,
        ColumnValuesRequest {
            column: VALUE_COLUMN,
            context: "filtered values should read",
        },
    ) else {
        return;
    };
    assert!(values.iter().all(|&value| value > 100));
}

#[test]
fn source_bounded_receipts_digest_the_streamed_output_not_an_empty_table() {
    // The receipt hashed the empty table the sink never fills, so two different streaming
    // outputs reported the same constant `output_digest`.
    let receipt_of = |csv: &str, output_name: &str, rows: usize| -> ExecutionResult {
        let (dir, input) = write_test_csv(csv).expect("streaming fixture should be created");
        let output = output_path(&dir, output_name);
        let mut pipeline = make_pipeline(PipelineSpec {
            input_path: &input,
            output_path: &output,
            output_format: CSV_OUTPUT_FORMAT,
            nodes: vec![passthrough_node(PASSTHROUGH_NODE_ID)],
        });
        let result = run_streaming_pipeline(&mut pipeline, SMALL_CHUNK_SIZE)
            .expect("source-bounded execution should succeed");
        assert_source_bounded_rows(&result, rows);
        result
    };

    let first = receipt_of("id\n1\n2\n", "first.csv", 2);
    let second = receipt_of("id\n3\n4\n", "second.csv", 2);
    let repeated = receipt_of("id\n1\n2\n", "third.csv", 2);

    assert_ne!(
        first.receipt.output_digest.hex, second.receipt.output_digest.hex,
        "different streamed outputs need different digests"
    );
    assert_eq!(
        first.receipt.output_digest.hex, repeated.receipt.output_digest.hex,
        "the same streamed output needs the same digest"
    );
    assert!(
        first
            .receipt
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.contains("seaglass.streamed-output.v1")),
        "the receipt must name the digest it reports: {:?}",
        first.receipt.diagnostics
    );
}

#[test]
fn streamed_output_digest_depends_on_the_chunk_layout_but_the_artifact_digest_does_not() {
    // The streamed `output_digest` folds per-chunk dataframe digests, so it changes with the
    // chunk size even when the published bytes are identical. `facts.file_artifacts` carries
    // the chunk-independent BLAKE3 of the published file.
    let csv: String = (1..=6).fold(String::new(), |mut text, row| {
        std::fmt::Write::write_fmt(&mut text, format_args!("{row},{row}\n")).expect("writing to a String cannot fail");
        text
    });
    let receipt_for = |chunk_rows: u32| {
        let (dir, input) = write_test_csv(&format!("id,n\n{csv}")).expect("fixture");
        let output = output_path(&dir, OUTPUT_CSV_FILE_NAME);
        let mut pipeline = make_pipeline(PipelineSpec {
            input_path: &input,
            output_path: &output,
            output_format: CSV_OUTPUT_FORMAT,
            nodes: vec![passthrough_node(PASSTHROUGH_NODE_ID)],
        });
        let result = run_streaming_pipeline(&mut pipeline, chunk_rows).expect("stream");
        let sink = result
            .receipt
            .facts
            .file_artifacts
            .iter()
            .find(|artifact| artifact.direction == "sink")
            .expect("the receipt records the sink artifact");
        (
            result.receipt.output_digest.hex,
            sink.digest
                .clone()
                .map(|digest| digest.hex)
                .expect("the sink digest is available"),
        )
    };

    let (small_digest, small_artifact) = receipt_for(2);
    let (large_digest, large_artifact) = receipt_for(6);

    assert_eq!(
        small_artifact, large_artifact,
        "the published file digest must not depend on the chunk size"
    );
    assert_ne!(
        small_digest, large_digest,
        "the streamed output digest folds per-chunk digests, so it follows the layout"
    );
}

#[test]
fn supplied_dataframe_overrides_configured_csv_during_explicit_streaming() {
    let (dir, file_input) = write_test_csv("name,value\nfile-only,1\n")
        .expect("configured CSV fixture should be created");
    let supplied_output = output_path(&dir, "supplied.csv");
    let mut pipeline = make_pipeline(PipelineSpec {
        input_path: &file_input,
        output_path: &supplied_output,
        output_format: CSV_OUTPUT_FORMAT,
        nodes: vec![passthrough_node("supplied_input")],
    });
    let options = exec_options(SMALL_CHUNK_SIZE);

    let supplied = df!("name" => ["supplied-only"], "value" => [7_i64])
        .expect("supplied input should build");
    let result =
        executor::execute_pipeline_with_options(&mut pipeline, Some(supplied), options.clone())
            .expect("explicit streaming should process supplied input");
    assert_eq!(
        result.receipt.plan.streaming_mode,
        "chunked_output_compatibility"
    );
    assert!(matches!(
        result.output_contract,
        ExecutionOutputContract::FullTable { .. }
    ));
    assert_eq!(result.output.height(), 1);
    assert_eq!(
        fs::read_to_string(&supplied_output).expect("supplied sink should publish"),
        "name,value\nsupplied-only,7\n"
    );
    let preflight_output = output_path(&dir, "preflight.csv");
    let mut preflight_pipeline = make_pipeline(PipelineSpec {
        input_path: &file_input,
        output_path: &preflight_output,
        output_format: CSV_OUTPUT_FORMAT,
        nodes: vec![passthrough_node("supplied_preflight")],
    });
    let preflight = executor::preflight_pipeline_with_options(
        &mut preflight_pipeline,
        true,
        options.clone(),
    )
    .expect("supplied input should be admitted");
    assert_eq!(
        preflight.decision_report.plan.streaming_mode.mode,
        executor::decision_report::StreamingModeCode::ChunkedOutputCompatibility
    );

    let file_output = output_path(&dir, "file-only.csv");
    let mut file_pipeline = make_pipeline(PipelineSpec {
        input_path: &file_input,
        output_path: &file_output,
        output_format: CSV_OUTPUT_FORMAT,
        nodes: vec![passthrough_node("file_input")],
    });
    let file_preflight =
        executor::preflight_pipeline_with_options(&mut file_pipeline, false, options.clone())
            .expect("file source should be admitted");
    assert_eq!(
        file_preflight.decision_report.plan.streaming_mode.mode,
        executor::decision_report::StreamingModeCode::SourceBounded
    );
    let file_result = executor::execute_pipeline_with_options(&mut file_pipeline, None, options)
        .expect("file-only input should stream source-bounded");
    assert_source_bounded_rows(&file_result, 1);
    assert_eq!(file_result.receipt.plan.streaming_mode, "source_bounded");
    assert_eq!(
        fs::read_to_string(&file_output).expect("file-only sink should publish"),
        "name,value\nfile-only,1\n"
    );

    let rejected_output = output_path(&dir, "sort.csv");
    let mut sort_pipeline = make_pipeline(PipelineSpec {
        input_path: &file_input,
        output_path: &rejected_output,
        output_format: CSV_OUTPUT_FORMAT,
        nodes: vec![sort_node(ColumnNodeSpec {
            id: "sort_supplied",
            column: NAME_COLUMN,
        })],
    });
    let sort_error = executor::execute_pipeline_with_options(
        &mut sort_pipeline,
        Some(df!("name" => ["supplied-only"], "value" => [7_i64]).expect("sort input")),
        exec_options(SMALL_CHUNK_SIZE),
    )
    .expect_err("unsupported sort must fail closed for supplied input");
    assert!(matches!(sort_error, ExecutorError::UnsupportedFeature(_)));
    assert!(!Path::new(&rejected_output).exists());
}

#[test]
fn supplied_dataframe_ignores_configured_excel_source_streaming_limit() {
    let dir = temp_dir_or_return("Excel source override tempdir").expect("tempdir");
    let file_input = output_path(&dir, "configured.xlsx");
    let supplied_output = output_path(&dir, "supplied-excel-override.csv");
    let mut pipeline = make_pipeline(PipelineSpec {
        input_path: &file_input,
        output_path: &supplied_output,
        output_format: CSV_OUTPUT_FORMAT,
        nodes: vec![passthrough_node("excel_override")],
    });
    pipeline.io.input_format = ParsedFileFormat::Excel;
    let options = exec_options(SMALL_CHUNK_SIZE);

    let preflight = executor::preflight_pipeline_with_options(&mut pipeline, true, options.clone())
        .expect("supplied frame does not read configured Excel source");
    assert_eq!(
        preflight.decision_report.plan.streaming_mode.mode,
        executor::decision_report::StreamingModeCode::ChunkedOutputCompatibility
    );

    let supplied = df!("name" => ["supplied-only"], "value" => [7_i64]).expect("supplied frame");
    let result =
        executor::execute_pipeline_with_options(&mut pipeline, Some(supplied), options.clone())
            .expect("supplied frame should stream to the CSV sink");
    assert_eq!(
        result.receipt.plan.streaming_mode,
        "chunked_output_compatibility"
    );
    assert_eq!(result.output.height(), 1);
    assert_eq!(
        fs::read_to_string(&supplied_output).expect("CSV sink should publish supplied rows"),
        "name,value\nsupplied-only,7\n"
    );

    let file_output = output_path(&dir, "file-excel.csv");
    let mut file_pipeline = make_pipeline(PipelineSpec {
        input_path: &file_input,
        output_path: &file_output,
        output_format: CSV_OUTPUT_FORMAT,
        nodes: vec![passthrough_node("excel_file_only")],
    });
    file_pipeline.io.input_format = ParsedFileFormat::Excel;
    assert!(matches!(
        executor::preflight_pipeline_with_options(&mut file_pipeline, false, options.clone()),
        Err(ExecutorError::UnsupportedFormat(_))
    ));
    assert!(matches!(
        executor::execute_pipeline_with_options(&mut file_pipeline, None, options),
        Err(ExecutorError::UnsupportedFormat(_))
    ));
    assert!(!Path::new(&file_output).exists());
}

#[test]
fn supplied_frame_authority_outweighs_caller_file_facts() {
    use seaglass_pipeline::executor::planner::{ExecutionFacts, FactSource};

    let (dir, input) = write_test_csv("name,value\nfile-only,1\n").expect("file fixture");
    let facts = ExecutionFacts {
        first_input_file_size_bytes: Some(1_000_000),
        first_input_file_size_source: FactSource::CallerSupplied,
        first_input_file_size_unavailable_reason: None,
        ..ExecutionFacts::default()
    };
    let timestamp = chrono::DateTime::<chrono::Utc>::from(std::time::UNIX_EPOCH);
    let explicit_output = output_path(&dir, "explicit-facts.csv");
    let mut explicit_pipeline = make_pipeline(PipelineSpec {
        input_path: &input,
        output_path: &explicit_output,
        output_format: CSV_OUTPUT_FORMAT,
        nodes: vec![passthrough_node("explicit_facts")],
    });
    let explicit_options = exec_options(SMALL_CHUNK_SIZE);
    let explicit_preflight = executor::preflight_pipeline_with_options_and_facts(
        &mut explicit_pipeline,
        true,
        explicit_options.clone(),
        facts.clone(),
    )
    .expect("caller facts must not replace supplied input authority");
    assert_eq!(
        explicit_preflight.decision_report.plan.streaming_mode.mode,
        executor::decision_report::StreamingModeCode::ChunkedOutputCompatibility
    );
    let supplied = df!("name" => ["supplied-only"], "value" => [7_i64]).expect("supplied frame");
    let explicit_result = executor::execute_pipeline_with_options_and_facts_at(
        &mut explicit_pipeline,
        Some(supplied),
        explicit_options,
        facts.clone(),
        chrono::DateTime::<chrono::Utc>::from(std::time::UNIX_EPOCH),
    )
    .expect("explicit caller facts should retain supplied frame");
    assert_eq!(
        explicit_result.receipt.plan.streaming_mode,
        "chunked_output_compatibility"
    );
    assert_eq!(
        fs::read_to_string(&explicit_output).expect("explicit facts sink"),
        "name,value\nsupplied-only,7\n"
    );

    let auto_output = output_path(&dir, "auto-facts.csv");
    let mut auto_pipeline = make_pipeline(PipelineSpec {
        input_path: &input,
        output_path: &auto_output,
        output_format: CSV_OUTPUT_FORMAT,
        nodes: vec![passthrough_node("auto_facts")],
    });
    let mut auto_options = exec_options(SMALL_CHUNK_SIZE);
    auto_options.enable_streaming = false;
    let auto_preflight = executor::preflight_pipeline_with_options_and_facts(
        &mut auto_pipeline,
        true,
        auto_options.clone(),
        facts.clone(),
    )
    .expect("unused configured file size must not auto-select streaming");
    assert_eq!(
        auto_preflight.decision_report.plan.streaming_mode.mode,
        executor::decision_report::StreamingModeCode::Memory
    );
    let supplied = df!("name" => ["supplied-only"], "value" => [7_i64]).expect("supplied frame");
    let auto_result = executor::execute_pipeline_with_options_and_facts_at(
        &mut auto_pipeline,
        Some(supplied),
        auto_options,
        facts,
        timestamp,
    )
    .expect("caller file facts must not auto-select streaming");
    assert_eq!(auto_result.receipt.plan.streaming_mode, "memory");
    assert_eq!(
        fs::read_to_string(&auto_output).expect("in-memory sink"),
        "name,value\nsupplied-only,7\n"
    );
}

#[test]
fn disabled_conditional_split_does_not_reject_explicit_streaming() {
    let dir = tempfile::Builder::new()
        .prefix("seaglass-disabled-split-")
        .tempdir_in(".")
        .expect("contained streaming scratch");
    let input = path_string(&dir.path().join(INPUT_FILE_NAME));
    fs::write(&input, "name,value\n Alice ,1\n Bob ,2\n").expect("streaming source");

    for (label, include_split, split_enabled, unmatched_consumer) in [
        ("absent", false, false, false),
        ("disabled", true, false, false),
        ("enabled", true, true, false),
        ("disabled_with_consumer", true, false, true),
    ] {
        let output = output_path(&dir, &format!("{label}.csv"));
        let mut node = passthrough_node("trim_node");
        node.transformations
            .push(Transformation::new("Trim", NAME_COLUMN, "Trim names"));
        if include_split {
            let mut split = Transformation::new("ConditionalSplit", "", "Split names");
            split.enabled = split_enabled;
            split.params = Some(HashMap::from([(
                "where_clause".to_string(),
                "value > 1".to_string(),
            )]));
            node.transformations.push(split);
        }
        let mut pipeline = make_pipeline(PipelineSpec {
            input_path: &input,
            output_path: &output,
            output_format: CSV_OUTPUT_FORMAT,
            nodes: vec![node],
        });
        if unmatched_consumer {
            let mut consumer =
                Node::new("unmatched_consumer".try_into().expect("valid ID"), "Unmatched");
            consumer.input_source =
                InputSource::NodeUnmatched("trim_node".try_into().expect("valid ID"));
            consumer
                .transformations
                .push(Transformation::new("Trim", NAME_COLUMN, "Trim unmatched"));
            pipeline.pipeline.push(consumer);
        }
        let preflight = executor::preflight_pipeline_with_options(
            &mut pipeline,
            false,
            exec_options(SMALL_CHUNK_SIZE),
        );
        let execution = run_streaming_pipeline(&mut pipeline, SMALL_CHUNK_SIZE);

        if unmatched_consumer && !split_enabled {
            // A disabled split cannot supply an unmatched input, so structure validation refuses
            // the pipeline before the streaming guard looks at the split.
            for error in [preflight.err(), execution.err()] {
                let error = error.expect("a disabled split cannot supply an unmatched input");
                assert!(
                    error
                        .to_string()
                        .contains("has no enabled ConditionalSplit"),
                    "{label}: {error}"
                );
            }
            assert!(!Path::new(&output).exists());
            let error = executor::execute_pipeline_with_options(
                &mut pipeline,
                None,
                ExecutionOptions::default(),
            )
            .expect_err("a disabled split cannot supply an unmatched input");
            assert!(
                error.to_string().contains("has no enabled ConditionalSplit"),
                "{error}"
            );
        } else if split_enabled || unmatched_consumer {
            for error in [preflight.err(), execution.err()] {
                let error = error.expect("unmatched routing must reject explicit streaming");
                assert!(
                    error.to_string().contains("ConditionalSplit unmatched routing"),
                    "{label}: {error}"
                );
            }
            assert!(!Path::new(&output).exists());
        } else {
            assert!(preflight.is_ok(), "{label} preflight: {preflight:?}");
            let result = execution.unwrap_or_else(|error| panic!("{label} execution: {error}"));
            assert_source_bounded_rows(&result, 2);
            let csv = fs::read_to_string(&output).expect("streaming output");
            assert_eq!(csv, "name,value\nAlice,1\nBob,2\n", "{label}");
            assert!(
                pipeline.pipeline[0].split_unmatched_df.is_none(),
                "{label} must not emit an unmatched branch"
            );
        }
    }
}

#[test]
fn streaming_chunk_boundary_all_rows_present() {
    let csv = "id,x\n1,a\n2,b\n3,c\n4,d\n5,e\n";
    let Some((dir, input)) = write_test_csv(csv) else {
        return;
    };
    let output = output_path(&dir, OUTPUT_CSV_FILE_NAME);

    let node = passthrough_node(PASSTHROUGH_NODE_ID);
    let mut pipeline = make_pipeline(PipelineSpec {
        input_path: &input,
        output_path: &output,
        output_format: CSV_OUTPUT_FORMAT,
        nodes: vec![node],
    });

    let Some(result) = ok_or_return(
        run_streaming_pipeline(&mut pipeline, SMALL_CHUNK_SIZE),
        "streaming chunk-boundary execution should succeed",
    ) else {
        return;
    };

    assert_source_bounded_rows(&result, EXPECTED_CHUNK_BOUNDARY_ROW_COUNT);

    let Some(out_df) = read_csv_output(PathRead {
        path: &output,
        context: "chunk-boundary csv output should read",
    }) else {
        return;
    };
    assert_eq!(out_df.height(), EXPECTED_CHUNK_BOUNDARY_ROW_COUNT);
}

#[test]
fn source_bounded_streaming_names_the_binary_input_it_refuses() {
    // The source-bounded guard ran without a label, so the refusal did not say which file
    // was not CSV text.
    let Some((dir, input)) = write_test_csv("") else {
        return;
    };
    let path = std::path::Path::new(&input);
    fs::write(path, b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR")
        .expect("binary fixture should write");
    let output = output_path(&dir, OUTPUT_CSV_FILE_NAME);
    let mut pipeline = make_pipeline(PipelineSpec {
        input_path: &input,
        output_path: &output,
        output_format: CSV_OUTPUT_FORMAT,
        nodes: vec![passthrough_node(PASSTHROUGH_NODE_ID)],
    });

    let error = run_streaming_pipeline(&mut pipeline, SMALL_CHUNK_SIZE)
        .expect_err("a binary CSV input is refused");
    let message = error.to_string();

    assert!(message.contains("CSV input 'input.csv' is not CSV text"), "{message}");
}

#[test]
fn streaming_csv_pipeline_escapes_formula_cells_without_changing_negative_numbers() {
    let csv = "name,value\n\"=SUM(1,2)\",-3\nplain,4\n+lookup,-5\n@command,6\n";
    let (dir, input) = write_test_csv(csv).expect("streaming formula input");
    let output = output_path(&dir, OUTPUT_CSV_FILE_NAME);
    let mut pipeline = make_pipeline(PipelineSpec {
        input_path: &input,
        output_path: &output,
        output_format: CSV_OUTPUT_FORMAT,
        nodes: vec![passthrough_node(PASSTHROUGH_NODE_ID)],
    });

    let result = executor::execute_pipeline_with_options(
        &mut pipeline,
        None,
        exec_options(SMALL_CHUNK_SIZE),
    )
    .expect("CSV pipeline should publish escaped rows");
    assert_source_bounded_rows(&result, 4);
    assert_eq!(
        result.receipt.plan.csv_formula_policy,
        Some(CsvFormulaPolicy::Escape)
    );

    let mut reader = csv::Reader::from_path(&output).expect("published CSV should open");
    let rows = reader
        .records()
        .collect::<Result<Vec<_>, _>>()
        .expect("published CSV should decode");
    assert_eq!(
        rows.iter().map(|row| row.get(0)).collect::<Vec<_>>(),
        [
            Some("'=SUM(1,2)"),
            Some("plain"),
            Some("'+lookup"),
            Some("'@command")
        ],
    );
    let decoded = read_csv_output(PathRead {
        path: &output,
        context: "numeric CSV output should decode",
    })
    .expect("published CSV frame");
    assert_eq!(
        decoded
            .column(VALUE_COLUMN)
            .expect("value column")
            .i64()
            .expect("typed integers")
            .into_no_null_iter()
            .collect::<Vec<_>>(),
        [-3, 4, -5, 6],
    );
}

#[test]
fn streaming_parquet_output() {
    let csv = "id,name\n1,Alice\n2,Bob\n";
    let Some((dir, input)) = write_test_csv(csv) else {
        return;
    };
    let output = output_path(&dir, OUTPUT_PARQUET_FILE_NAME);

    let node = passthrough_node(PASSTHROUGH_NODE_ID);
    let mut pipeline = make_pipeline(PipelineSpec {
        input_path: &input,
        output_path: &output,
        output_format: PARQUET_OUTPUT_FORMAT,
        nodes: vec![node],
    });

    let Some(result) = ok_or_return(
        run_streaming_pipeline(&mut pipeline, LARGE_CHUNK_SIZE),
        "streaming parquet execution should succeed",
    ) else {
        return;
    };

    assert_eq!(result.output.height(), EXPECTED_SAMPLE_ROW_COUNT);

    let Some(out_df) = read_parquet_output(PathRead {
        path: &output,
        context: "streaming parquet output should read",
    }) else {
        return;
    };
    assert_eq!(out_df.height(), EXPECTED_SAMPLE_ROW_COUNT);
    assert_eq!(out_df.width(), EXPECTED_STREAMING_COLUMN_COUNT);
}

#[test]
fn streaming_json_output() {
    let csv = "id,name\n1,Alice\n2,Bob\n";
    let Some((dir, input)) = write_test_csv(csv) else {
        return;
    };
    let output = output_path(&dir, OUTPUT_JSONL_FILE_NAME);

    let node = passthrough_node(PASSTHROUGH_NODE_ID);
    let mut pipeline = make_pipeline(PipelineSpec {
        input_path: &input,
        output_path: &output,
        output_format: JSON_OUTPUT_FORMAT,
        nodes: vec![node],
    });

    let Some(result) = ok_or_return(
        run_streaming_pipeline(&mut pipeline, LARGE_CHUNK_SIZE),
        "streaming json execution should succeed",
    ) else {
        return;
    };

    assert_eq!(result.output.height(), EXPECTED_SAMPLE_ROW_COUNT);

    let Some(content) = read_text_output(PathRead {
        path: &output,
        context: "streaming json output should read",
    }) else {
        return;
    };
    let non_empty_lines: Vec<&str> = content.lines().filter(|line| !line.is_empty()).collect();
    assert_eq!(non_empty_lines.len(), EXPECTED_SAMPLE_ROW_COUNT);
    assert!(non_empty_lines[0].contains("Alice"));
}

#[test]
fn streaming_json_array_from_checked_in_csv_fixture() {
    let fixture = include_str!("../../evidence/red-team/2026-08-21/fixtures/data/basic.csv");
    let (dir, input) = write_test_csv(fixture).expect("fixture scratch input");
    let output = output_path(&dir, "out.json");
    let mut pipeline = make_pipeline(PipelineSpec {
        input_path: &input,
        output_path: &output,
        output_format: JSON_OUTPUT_FORMAT,
        nodes: vec![passthrough_node(PASSTHROUGH_NODE_ID)],
    });
    let result = run_streaming_pipeline(&mut pipeline, SMALL_CHUNK_SIZE).expect("JSON pipeline");
    assert_eq!(result.receipt.plan.sink, "streaming_file");
    assert_eq!(
        result.receipt.plan.streaming_mode, "chunked_output_compatibility",
        "CSV to JSON should materialize in memory rather than claim source-bounded streaming"
    );
    let bytes = fs::read(&output).expect("streaming JSON artifact");
    let rows: Vec<serde_json::Value> =
        serde_json::from_slice(&bytes).expect(".json must be one JSON array document");
    assert_eq!(rows.len(), 3);
    assert_eq!(
        rows.iter()
            .map(|row| row["name"].as_str())
            .collect::<Vec<_>>(),
        vec![Some("alice"), Some("bob"), Some("carol")]
    );
    assert_eq!(rows[0]["age"].as_i64(), Some(30));
    assert_eq!(rows[1]["active"].as_bool(), Some(false));
    assert_eq!(rows[2]["age"].as_i64(), Some(41));
    let readback = executor::data_loading::load_json_from_bytes(&bytes)
        .expect("published JSON array should import");
    assert_eq!(readback.height(), 3);
    assert_eq!(
        readback.column("name").unwrap().str().unwrap().get(2),
        Some("carol")
    );
}

#[test]
fn streaming_json_zero_rows_publish_empty_array() {
    let fixture = include_str!("../../evidence/red-team/2026-08-21/fixtures/data/basic.csv");
    let (dir, input) = write_test_csv(fixture).expect("fixture scratch input");
    let output = output_path(&dir, "empty.json");
    let mut pipeline = make_pipeline(PipelineSpec {
        input_path: &input,
        output_path: &output,
        output_format: JSON_OUTPUT_FORMAT,
        nodes: vec![filter_node(FilterNodeSpec {
            id: FILTER_NODE_ID,
            condition: "age > 100",
        })],
    });
    let result = run_streaming_pipeline(&mut pipeline, SMALL_CHUNK_SIZE)
        .expect("empty-result JSON pipeline");
    assert_eq!(result.receipt.plan.sink, "streaming_file");
    assert_eq!(
        result.receipt.plan.streaming_mode,
        "chunked_output_compatibility"
    );
    let bytes = fs::read(&output).expect("empty-result JSON artifact");
    assert_eq!(bytes, b"[]");
    assert_eq!(
        executor::data_loading::load_json_from_bytes(&bytes)
            .expect("empty JSON array should import")
            .height(),
        0
    );
}

#[test]
fn source_bounded_ndjson_streams_multiple_chunks_and_hashes_published_bytes() {
    let mut content = String::new();
    for age in 1..=101 {
        content.push_str(&format!(
            "{{\"age\":{age},\"name\":\"person {age}\\nnext\"}}\n"
        ));
    }
    let Some((dir, input)) = write_test_ndjson(&content) else {
        return;
    };
    let output = output_path(&dir, "out.ndjson");
    let mut pipeline = make_pipeline(PipelineSpec {
        input_path: &input,
        output_path: &output,
        output_format: JSON_OUTPUT_FORMAT,
        nodes: vec![passthrough_node(PASSTHROUGH_NODE_ID)],
    });
    pipeline.io.input_format = JSON_OUTPUT_FORMAT;
    let mut options = exec_options(25);
    options.input_load_policy = Some(executor::data_loading::FileLoadPolicy::new(
        vec![dir.path().to_path_buf()],
        1,
    ));
    let result = executor::execute_pipeline_with_options(&mut pipeline, None, options)
        .expect("NDJSON should not materialize the whole source");
    assert_source_bounded_rows(&result, 101);
    let ExecutionOutputContract::SourceBoundedFileSink(summary) = &result.output_contract else {
        panic!("NDJSON must return a bounded file artifact");
    };
    assert_eq!(summary.chunk_count, 5);
    let bytes = fs::read(&output).expect("published NDJSON output");
    let rows = bytes
        .split(|byte| *byte == b'\n')
        .filter(|line| !line.is_empty())
        .map(serde_json::from_slice::<serde_json::Value>)
        .collect::<Result<Vec<_>, _>>()
        .expect("every output line must be a JSON object");
    assert_eq!(rows.len(), 101);
    assert_eq!(rows[0]["name"], "person 1\nnext");
    assert_eq!(rows[100]["age"], 101);
    let sink = result
        .receipt
        .facts
        .file_artifacts
        .iter()
        .find(|artifact| artifact.direction == "sink")
        .expect("NDJSON sink receipt fact");
    assert_eq!(sink.artifact_identity, output);
    assert_eq!(
        sink.digest
            .as_ref()
            .expect("staged bytes have a digest")
            .hex,
        blake3::hash(&bytes).to_hex().to_string()
    );
}

#[test]
fn source_bounded_ndjson_late_validation_failure_removes_stage() {
    let Some((dir, input)) =
        write_test_ndjson("{\"age\":30,\"name\":\"alice\"}\n{\"age\":20,\"name\":\"bob\"}\n")
    else {
        return;
    };
    let output = output_path(&dir, "invalid.ndjson");
    let mut node = passthrough_node("validate_age");
    node.validations.push(
        Validation::new("adult", "age > 25", "age must exceed 25").with_mode(ValidationMode::Fail),
    );
    let mut pipeline = make_pipeline(PipelineSpec {
        input_path: &input,
        output_path: &output,
        output_format: JSON_OUTPUT_FORMAT,
        nodes: vec![node],
    });
    pipeline.io.input_format = JSON_OUTPUT_FORMAT;
    let mut options = exec_options(1);
    options.execution_timestamp = Some(
        chrono::DateTime::parse_from_rfc3339("2026-10-04T00:00:00Z")
            .expect("fixed test timestamp")
            .with_timezone(&chrono::Utc),
    );
    let failure = executor::execute_pipeline_with_failure_receipt(&mut pipeline, None, options)
        .expect_err("late NDJSON validation must fail before publication");
    let (failure, report) = failure_with_report(failure);
    assert_eq!(failure.receipt.failed_phase, "validation");
    assert_eq!(failure.receipt.nodes[0].validation_error_count, 1);
    assert_eq!(report.issue_counts().errors, 1);
    assert!(!Path::new(&output).exists());
    assert!(
        !fs::read_dir(dir.path())
            .expect("scratch directory")
            .filter_map(Result::ok)
            .any(|entry| entry
                .file_name()
                .to_string_lossy()
                .contains("streaming-tmp"))
    );
}

#[test]
fn source_bounded_ndjson_rejects_late_type_drift_without_partial_output() {
    let mut content = (0..100).fold(String::new(), |mut text, index| {
            std::fmt::Write::write_fmt(&mut text, format_args!("{{\"age\":{index}}}\n"))
                .expect("writing to a String cannot fail");
            text
        });
    content.push_str("{\"age\":\"wrong\"}\n");
    let Some((dir, input)) = write_test_ndjson(&content) else {
        return;
    };
    let output = output_path(&dir, "drift.ndjson");
    let mut pipeline = make_pipeline(PipelineSpec {
        input_path: &input,
        output_path: &output,
        output_format: JSON_OUTPUT_FORMAT,
        nodes: vec![passthrough_node(PASSTHROUGH_NODE_ID)],
    });
    pipeline.io.input_format = JSON_OUTPUT_FORMAT;
    let error = run_streaming_pipeline(&mut pipeline, 20)
        .expect_err("late NDJSON type drift must reject the staged output");
    assert!(error.to_string().contains("line 101"));
    assert!(!Path::new(&output).exists());
    assert!(
        !fs::read_dir(dir.path())
            .expect("scratch directory")
            .filter_map(Result::ok)
            .any(|entry| entry
                .file_name()
                .to_string_lossy()
                .contains("streaming-tmp"))
    );
}

#[test]
fn source_bounded_ndjson_rejects_field_added_after_schema_sample() {
    let mut content = (0..100).fold(String::new(), |mut text, index| {
            std::fmt::Write::write_fmt(&mut text, format_args!("{{\"age\":{index}}}\n"))
                .expect("writing to a String cannot fail");
            text
        });
    content.push_str("{\"age\":100,\"unseen\":\"surprise\"}\n");
    let Some((dir, input)) = write_test_ndjson(&content) else {
        return;
    };
    let output = output_path(&dir, "unseen.ndjson");
    let mut pipeline = make_pipeline(PipelineSpec {
        input_path: &input,
        output_path: &output,
        output_format: JSON_OUTPUT_FORMAT,
        nodes: vec![passthrough_node(PASSTHROUGH_NODE_ID)],
    });
    pipeline.io.input_format = JSON_OUTPUT_FORMAT;
    let error = run_streaming_pipeline(&mut pipeline, 20)
        .expect_err("unknown field after schema sample must reject output");
    assert!(error.to_string().contains("line 101"));
    assert!(error.to_string().contains("unseen"));
    assert!(!Path::new(&output).exists());
    assert!(
        !fs::read_dir(dir.path())
            .expect("scratch directory")
            .filter_map(Result::ok)
            .any(|entry| entry
                .file_name()
                .to_string_lossy()
                .contains("streaming-tmp"))
    );
}

#[test]
fn source_bounded_ndjson_rejects_oversized_late_record_without_publishing() {
    let mut content = (0..100).fold(String::new(), |mut text, index| {
            std::fmt::Write::write_fmt(&mut text, format_args!("{{\"age\":{index}}}\n"))
                .expect("writing to a String cannot fail");
            text
        });
    content.push_str("{\"age\":100,\"payload\":\"");
    content.push_str(&"x".repeat(8 * 1024 * 1024));
    content.push_str("\"}\n");
    let Some((dir, input)) = write_test_ndjson(&content) else {
        return;
    };
    let output = output_path(&dir, "oversized.ndjson");
    let mut pipeline = make_pipeline(PipelineSpec {
        input_path: &input,
        output_path: &output,
        output_format: JSON_OUTPUT_FORMAT,
        nodes: vec![passthrough_node(PASSTHROUGH_NODE_ID)],
    });
    pipeline.io.input_format = JSON_OUTPUT_FORMAT;
    let error = run_streaming_pipeline(&mut pipeline, 20)
        .expect_err("late oversized NDJSON record must reject before buffering all bytes");
    assert!(error.to_string().contains("line 101"));
    assert!(error.to_string().contains("record limit"));
    assert!(!Path::new(&output).exists());
    assert!(
        !fs::read_dir(dir.path())
            .expect("scratch directory")
            .filter_map(Result::ok)
            .any(|entry| entry
                .file_name()
                .to_string_lossy()
                .contains("streaming-tmp"))
    );
}

#[test]
fn compatibility_streaming_rejects_oversized_source_before_materializing() {
    let Some((dir, input)) = write_test_csv("name\nAlice\nBob\n") else {
        return;
    };
    for explicit in [true, false] {
        let output = output_path(
            &dir,
            if explicit {
                "oversized-explicit.json"
            } else {
                "oversized-auto.json"
            },
        );
        let mut pipeline = make_pipeline(PipelineSpec {
            input_path: &input,
            output_path: &output,
            output_format: JSON_OUTPUT_FORMAT,
            nodes: vec![passthrough_node(PASSTHROUGH_NODE_ID)],
        });
        let mut options = exec_options(1);
        options.enable_streaming = explicit;
        options
            .streaming_config
            .as_mut()
            .expect("streaming configuration")
            .auto_streaming_threshold_mb = 0;
        options.input_load_policy = Some(executor::data_loading::FileLoadPolicy::new(
            vec![dir.path().to_path_buf()],
            1,
        ));
        let error = executor::execute_pipeline_with_options(&mut pipeline, None, options)
            .expect_err("requested streaming fallback must respect bytes before loading");
        assert!(matches!(
            error,
            ExecutorError::WholeFileReadLimitExceeded { .. }
        ));
        assert!(!Path::new(&output).exists());
    }
}

#[test]
fn streaming_rejects_sort_transformation() {
    let csv = "id,name\n1,Alice\n2,Bob\n";
    let Some((dir, input)) = write_test_csv(csv) else {
        return;
    };
    let output = output_path(&dir, OUTPUT_CSV_FILE_NAME);

    let node = sort_node(ColumnNodeSpec {
        id: SORT_TRANSFORM_ID,
        column: NAME_COLUMN,
    });
    let mut pipeline = make_pipeline(PipelineSpec {
        input_path: &input,
        output_path: &output,
        output_format: CSV_OUTPUT_FORMAT,
        nodes: vec![node],
    });

    let result = run_streaming_pipeline(&mut pipeline, LARGE_CHUNK_SIZE);
    assert!(
        result.is_err(),
        "sort transform should be rejected in streaming mode"
    );
    let Some(error) = result.err() else {
        return;
    };
    let error_message = error.to_string();
    assert!(
        error_message.contains("Sort"),
        "expected Sort rejection error, got: {error_message}"
    );
    assert!(
        error_message.contains("not compatible"),
        "expected compatibility explanation, got: {error_message}"
    );
}

#[test]
fn streaming_empty_input_produces_empty_output() {
    let csv = "id,name\n";
    let Some((dir, input)) = write_test_csv(csv) else {
        return;
    };
    let output = output_path(&dir, OUTPUT_CSV_FILE_NAME);

    let node = passthrough_node(PASSTHROUGH_NODE_ID);
    let mut pipeline = make_pipeline(PipelineSpec {
        input_path: &input,
        output_path: &output,
        output_format: CSV_OUTPUT_FORMAT,
        nodes: vec![node],
    });

    let Some(result) = ok_or_return(
        run_streaming_pipeline(&mut pipeline, LARGE_CHUNK_SIZE),
        "streaming empty-input execution should succeed",
    ) else {
        return;
    };

    assert_source_bounded_rows(&result, EXPECTED_EMPTY_ROW_COUNT);
    assert_eq!(
        fs::read_to_string(&output).expect("header-only sink"),
        "id,name\n"
    );
}

#[test]
fn streaming_uppercase_transformation() {
    let csv = "id,name\n1,alice\n2,bob\n";
    let Some((dir, input)) = write_test_csv(csv) else {
        return;
    };
    let output = output_path(&dir, OUTPUT_CSV_FILE_NAME);

    let mut pipeline = make_pipeline(PipelineSpec {
        input_path: &input,
        output_path: &output,
        output_format: CSV_OUTPUT_FORMAT,
        nodes: vec![uppercase_node(ColumnNodeSpec {
            id: UPPERCASE_NODE_ID,
            column: NAME_COLUMN,
        })],
    });

    let streaming_result = run_streaming_pipeline(&mut pipeline, LARGE_CHUNK_SIZE);
    assert!(
        streaming_result.is_ok(),
        "streaming uppercase execution should succeed"
    );

    let Some(out_df) = read_csv_output(PathRead {
        path: &output,
        context: "streaming uppercase csv output should read",
    }) else {
        return;
    };
    let Some(names) = string_column_values(
        &out_df,
        ColumnValuesRequest {
            column: NAME_COLUMN,
            context: "uppercase output names should read",
        },
    ) else {
        return;
    };
    assert_eq!(names, vec!["ALICE".to_string(), "BOB".to_string()]);
}

#[test]
fn source_bounded_fail_mode_rejects_late_chunk_and_removes_staged_output() {
    let Some((dir, input)) = write_test_csv("name,age\nalice,30\nbob,20\n") else {
        return;
    };
    let output = output_path(&dir, OUTPUT_CSV_FILE_NAME);
    let mut node = passthrough_node("validate_age");
    node.validations.push(
        Validation::new("adult", "age > 25", "age must exceed 25").with_mode(ValidationMode::Fail),
    );
    let mut pipeline = make_pipeline(PipelineSpec {
        input_path: &input,
        output_path: &output,
        output_format: CSV_OUTPUT_FORMAT,
        nodes: vec![node],
    });
    let mut options = exec_options(1);
    options.execution_timestamp = Some(
        chrono::DateTime::parse_from_rfc3339("2026-10-04T00:00:00Z")
            .expect("fixed test timestamp")
            .with_timezone(&chrono::Utc),
    );
    let failure = executor::execute_pipeline_with_failure_receipt(&mut pipeline, None, options)
        .expect_err("late fail-mode violation must reject streaming output");
    let (failure, report) = failure_with_report(failure);
    assert_eq!(failure.receipt.failed_phase, "validation");
    assert_eq!(failure.receipt.nodes[0].validation_error_count, 1);
    assert_eq!(report.issue_counts().errors, 1);
    assert!(
        !Path::new(&output).exists(),
        "failed stream published invalid rows"
    );
    let staged = fs::read_dir(dir.path())
        .expect("scratch directory remains accessible")
        .filter_map(Result::ok)
        .any(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .contains("streaming-tmp")
        });
    assert!(!staged, "failed stream left a partial staged CSV");
}

#[test]
fn source_bounded_warn_mode_accumulates_findings_from_every_chunk() {
    let Some((dir, input)) = write_test_csv("name,age\nalice,20\nbob,21\ncharlie,22\n") else {
        return;
    };
    let output = output_path(&dir, OUTPUT_CSV_FILE_NAME);
    let mut node = passthrough_node("warn_age");
    node.validations.push(
        Validation::new("adult", "age > 25", "age must exceed 25").with_mode(ValidationMode::Warn),
    );
    let mut pipeline = make_pipeline(PipelineSpec {
        input_path: &input,
        output_path: &output,
        output_format: CSV_OUTPUT_FORMAT,
        nodes: vec![node],
    });
    let result = run_streaming_pipeline(&mut pipeline, 1)
        .expect("warn-mode streaming should publish all validly parsed rows");
    assert_source_bounded_rows(&result, 3);
    assert_eq!(result.receipt.nodes[0].validation_warning_count, 3);
    assert_eq!(
        pipeline.pipeline[0]
            .validation_report
            .as_ref()
            .expect("node has cumulative validation report")
            .warnings
            .len(),
        3
    );
}

#[test]
fn source_bounded_warn_mode_keeps_exact_counts_with_bounded_details() {
    let mut csv = String::from("age\n");
    for age in 0..150 {
        csv.push_str(&format!("{age}\n"));
    }
    let Some((dir, input)) = write_test_csv(&csv) else {
        return;
    };
    let output = output_path(&dir, OUTPUT_CSV_FILE_NAME);
    let mut node = passthrough_node("warn_age");
    node.validations.push(
        Validation::new("older", "age > 200", "age must exceed 200")
            .with_mode(ValidationMode::Warn),
    );
    let mut pipeline = make_pipeline(PipelineSpec {
        input_path: &input,
        output_path: &output,
        output_format: CSV_OUTPUT_FORMAT,
        nodes: vec![node],
    });
    let result = run_streaming_pipeline(&mut pipeline, 1)
        .expect("warning samples must not prevent publishing the full CSV");
    assert_source_bounded_rows(&result, 150);
    let report = pipeline.pipeline[0]
        .validation_report
        .as_ref()
        .expect("node has bounded cumulative report");
    assert_eq!(report.issue_counts().warnings, 150);
    assert_eq!(report.warnings.len(), 64);
    assert_eq!(report.omitted_issue_counts().warnings, 86);
    assert!(report.format_report().contains("details truncated"));
    assert_eq!(result.receipt.nodes[0].validation_warning_count, 150);
    assert!(result.receipt.nodes[0].validation_details_truncated);
    assert_eq!(
        result.decision_report.nodes[0].validation.warning_count,
        150
    );
}

#[test]
fn source_bounded_details_honor_the_run_wide_limit() {
    // Each chunk applied `max_warnings_count` to its own findings, so the merged report
    // held one detail per violating chunk instead of the single detail an in-memory run
    // records.
    let Some((dir, input)) = write_test_csv("name,age\nalice,20\nbob,21\ncharlie,22\n") else {
        return;
    };
    let output = output_path(&dir, OUTPUT_CSV_FILE_NAME);
    let mut node = passthrough_node("warn_age");
    node.validations.push(
        Validation::new("adult", "age > 25", "age must exceed 25").with_mode(ValidationMode::Warn),
    );
    let mut pipeline = make_pipeline(PipelineSpec {
        input_path: &input,
        output_path: &output,
        output_format: CSV_OUTPUT_FORMAT,
        nodes: vec![node],
    });
    pipeline.validation.max_warnings_count = 1;

    let result = run_streaming_pipeline(&mut pipeline, 1)
        .expect("a small detail limit must not prevent publishing");
    assert_source_bounded_rows(&result, 3);
    let report = pipeline.pipeline[0]
        .validation_report
        .as_ref()
        .expect("node has cumulative validation report");
    assert_eq!(report.issue_counts().warnings, 3);
    assert_eq!(report.warnings.len(), 1);
    assert_eq!(report.omitted_issue_counts().warnings, 2);
}

#[test]
fn source_bounded_late_fail_keeps_exact_warnings_after_sample_limit() {
    let mut csv = String::from("age\n");
    for age in 1..=80 {
        csv.push_str(&format!("{age}\n"));
    }
    csv.push_str("0\n");
    let Some((dir, input)) = write_test_csv(&csv) else {
        return;
    };
    let output = output_path(&dir, OUTPUT_CSV_FILE_NAME);
    let mut node = passthrough_node("warn_then_fail");
    node.validations.push(
        Validation::new("older", "age > 200", "age must exceed 200")
            .with_mode(ValidationMode::Warn),
    );
    node.validations.push(
        Validation::new("positive", "age > 0", "age must be positive")
            .with_mode(ValidationMode::Fail),
    );
    let mut pipeline = make_pipeline(PipelineSpec {
        input_path: &input,
        output_path: &output,
        output_format: CSV_OUTPUT_FORMAT,
        nodes: vec![node],
    });
    let mut options = exec_options(1);
    options.execution_timestamp = Some(
        chrono::DateTime::parse_from_rfc3339("2026-10-04T00:00:00Z")
            .expect("fixed test timestamp")
            .with_timezone(&chrono::Utc),
    );
    let failure = executor::execute_pipeline_with_failure_receipt(&mut pipeline, None, options)
        .expect_err("late fail-mode violation must stop publication");
    let (failure, report) = failure_with_report(failure);
    assert_eq!(failure.receipt.failed_phase, "validation");
    assert_eq!(failure.receipt.nodes[0].validation_error_count, 1);
    assert_eq!(failure.receipt.nodes[0].validation_warning_count, 81);
    assert_eq!(report.issue_counts().errors, 1);
    assert_eq!(report.issue_counts().warnings, 81);
    assert!(failure.receipt.nodes[0].validation_details_truncated);
    assert!(!Path::new(&output).exists());
    assert!(
        !fs::read_dir(dir.path())
            .expect("scratch directory remains accessible")
            .filter_map(Result::ok)
            .any(|entry| entry
                .file_name()
                .to_string_lossy()
                .contains("streaming-tmp"))
    );
}

#[test]
fn configured_semicolon_csv_preserves_quoted_records_in_eager_and_source_bounded() {
    let csv = "name;note;age\r\nalice;\"one;two\";30\r\nbob;\"two\r\nlines\";40\r\ncora;\"say \"\"Hi\"\"\";50\r\n";
    let Some((dir, input)) = write_test_csv(csv) else {
        return;
    };
    let mut outputs = Vec::new();
    for (name, streaming) in [("eager.csv", false), ("stream.csv", true)] {
        let output = output_path(&dir, name);
        let mut pipeline = make_pipeline(PipelineSpec {
            input_path: &input,
            output_path: &output,
            output_format: CSV_OUTPUT_FORMAT,
            nodes: vec![passthrough_node(PASSTHROUGH_NODE_ID)],
        });
        pipeline.io.delimiter = ";".to_string();
        let options = if streaming {
            exec_options(1)
        } else {
            ExecutionOptions::default()
        };
        let result = executor::execute_pipeline_with_options(&mut pipeline, None, options)
            .expect("both CSV policies must parse quoted semicolon records");
        if streaming {
            assert_source_bounded_rows(&result, 3);
            let sink = result
                .receipt
                .facts
                .file_artifacts
                .iter()
                .find(|artifact| artifact.direction == "sink")
                .expect("staged sink fact");
            assert_eq!(sink.artifact_identity, output);
            let digest = sink.digest.as_ref().expect("staged bytes have a digest");
            let published = fs::read(&output).expect("published sink bytes");
            assert_eq!(digest.hex, blake3::hash(&published).to_hex().to_string());
        } else {
            assert_eq!(result.output.width(), 3);
        }
        let mut reader = csv::ReaderBuilder::new()
            .delimiter(b';')
            .from_path(&output)
            .expect("CSV output should use semicolon delimiter");
        let header = reader.headers().expect("output header").clone();
        assert_eq!(header.iter().collect::<Vec<_>>(), ["name", "note", "age"]);
        outputs.push(
            reader
                .records()
                .collect::<Result<Vec<_>, _>>()
                .expect("output rows must be valid CSV"),
        );
    }
    assert_eq!(outputs[0], outputs[1]);
    assert_eq!(outputs[1][1].get(1), Some("two\r\nlines"));
    assert_eq!(outputs[1][2].get(1), Some("say \"Hi\""));
}

#[test]
fn empty_default_csv_delimiter_reads_and_writes_commas_in_both_execution_modes() {
    let Some((dir, input)) = write_test_csv("name,note\nalice,\"one,two\"\n") else {
        return;
    };
    for (name, streaming) in [("eager.csv", false), ("stream.csv", true)] {
        let output = output_path(&dir, name);
        let mut pipeline = make_pipeline(PipelineSpec {
            input_path: &input,
            output_path: &output,
            output_format: CSV_OUTPUT_FORMAT,
            nodes: vec![passthrough_node(PASSTHROUGH_NODE_ID)],
        });
        pipeline.io.delimiter.clear();
        let options = if streaming {
            exec_options(1)
        } else {
            ExecutionOptions::default()
        };
        let result = executor::execute_pipeline_with_options(&mut pipeline, None, options)
            .expect("empty CSV delimiter should use the default comma");
        if streaming {
            assert_source_bounded_rows(&result, 1);
        } else {
            assert_eq!(result.output.height(), 1);
        }
        let mut reader = csv::Reader::from_path(&output).expect("CSV output should be readable");
        assert_eq!(
            reader
                .headers()
                .expect("output header")
                .iter()
                .collect::<Vec<_>>(),
            ["name", "note"]
        );
        let records = reader
            .records()
            .collect::<Result<Vec<_>, _>>()
            .expect("CSV rows");
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].get(1), Some("one,two"));
    }
}

#[test]
fn invalid_csv_delimiter_rejects_before_any_output() {
    let Some((dir, input)) = write_test_csv("name,age\nalice,30\n") else {
        return;
    };
    for (name, delimiter) in [
        ("multibyte.csv", "💥"),
        ("quote.csv", "\""),
        ("newline.csv", "\n"),
    ] {
        let output = output_path(&dir, name);
        let mut pipeline = make_pipeline(PipelineSpec {
            input_path: &input,
            output_path: &output,
            output_format: CSV_OUTPUT_FORMAT,
            nodes: vec![passthrough_node(PASSTHROUGH_NODE_ID)],
        });
        pipeline.io.delimiter = delimiter.to_string();
        let error = run_streaming_pipeline(&mut pipeline, 1)
            .expect_err("invalid delimiter must be rejected");
        assert!(error.to_string().contains("delimiter"));
        assert!(!Path::new(&output).exists());
    }
}

#[test]
fn late_csv_type_error_widens_when_eager_and_fails_without_output_when_source_bounded() {
    let mut csv = String::from("value\n");
    for _ in 0..100 {
        csv.push_str("1\n");
    }
    csv.push_str("not-a-number\n");
    let Some((dir, input)) = write_test_csv(&csv) else {
        return;
    };
    let eager_output = output_path(&dir, "eager.csv");
    let mut eager = make_pipeline(PipelineSpec {
        input_path: &input,
        output_path: &eager_output,
        output_format: CSV_OUTPUT_FORMAT,
        nodes: vec![passthrough_node(PASSTHROUGH_NODE_ID)],
    });
    executor::execute_pipeline_with_options(&mut eager, None, ExecutionOptions::default())
        .expect("the eager reader widens the column to text");
    let written = fs::read_to_string(&eager_output).expect("eager output should publish");
    assert!(written.ends_with("1\nnot-a-number\n"), "{written}");

    let streamed_output = output_path(&dir, "stream.csv");
    let mut streamed = make_pipeline(PipelineSpec {
        input_path: &input,
        output_path: &streamed_output,
        output_format: CSV_OUTPUT_FORMAT,
        nodes: vec![passthrough_node(PASSTHROUGH_NODE_ID)],
    });
    let error = executor::execute_pipeline_with_options(&mut streamed, None, exec_options(10))
        .expect_err("source-bounded streaming pins the sampled column types");
    assert!(
        error
            .to_string()
            .contains("rerun without --enable-streaming"),
        "{error}"
    );
    assert!(!Path::new(&streamed_output).exists());
}

#[test]
fn source_bounded_csv_type_error_masks_the_cell_of_a_credential_column() {
    for (column, masked) in [("ssn", true), ("zip", false)] {
        let numeric_rows: Vec<String> = (0..300_u32)
            .map(|index| (100_000_000 + index).to_string())
            .collect();
        let csv = format!("{column}\n{}\n123-45-6789\n", numeric_rows.join("\n"));
        let Some((dir, input)) = write_test_csv(&csv) else {
            return;
        };
        let output = output_path(&dir, "stream.csv");
        let mut pipeline = make_pipeline(PipelineSpec {
            input_path: &input,
            output_path: &output,
            output_format: CSV_OUTPUT_FORMAT,
            nodes: vec![passthrough_node(PASSTHROUGH_NODE_ID)],
        });

        let message =
            executor::execute_pipeline_with_options(&mut pipeline, None, exec_options(10))
                .expect_err("a late text cell breaks the pinned integer column")
                .to_string();

        assert!(
            message.contains(&format!("at column '{column}'")),
            "{message}"
        );
        assert_eq!(
            message.contains("123-45-6789"),
            !masked,
            "{column}: {message}"
        );
    }
}

#[test]
fn source_bounded_bare_filename_publishes_in_current_directory() {
    const CHILD_INPUT: &str = "SEAGLASS_BARE_OUTPUT_TEST_INPUT";
    if let Ok(input) = std::env::var(CHILD_INPUT) {
        let mut pipeline = make_pipeline(PipelineSpec {
            input_path: &input,
            output_path: "bare-output.csv",
            output_format: CSV_OUTPUT_FORMAT,
            nodes: vec![passthrough_node(PASSTHROUGH_NODE_ID)],
        });
        let result = run_streaming_pipeline(&mut pipeline, 1)
            .expect("bare output name must be accepted without panic");
        assert_source_bounded_rows(&result, 2);
        let written = fs::read_to_string("bare-output.csv").expect("sink must publish bare file");
        assert!(written.contains("alice") && written.contains("bob"));
        return;
    }
    let Some((dir, input)) = write_test_csv("name\nalice\nbob\n") else {
        return;
    };
    let absolute_input = fs::canonicalize(&input).expect("test input must resolve");
    let child = std::process::Command::new(std::env::current_exe().expect("test binary path"))
        .arg("--exact")
        .arg("source_bounded_bare_filename_publishes_in_current_directory")
        .env(CHILD_INPUT, absolute_input)
        .current_dir(dir.path())
        .output()
        .expect("isolated test process should start");
    assert!(
        child.status.success(),
        "bare output child failed: {}",
        String::from_utf8_lossy(&child.stderr)
    );
    assert!(dir.path().join("bare-output.csv").exists());
}

// ── Error Scenario Tests ────────────────────────────────────────────

const TRUNCATED_CSV_CONTENT: &str = "name,value\nalice,100\nbob,200\ncharlie,30";
const CORRUPT_PARQUET_BYTES: &[u8] = b"PAR1this-is-not-valid-parquet-data";

/// Truncated CSV (no trailing newline, ragged) still processes without panic.
#[test]
fn streaming_truncated_csv_does_not_panic() {
    let Some((dir, input)) = write_test_csv(TRUNCATED_CSV_CONTENT) else {
        return;
    };
    let output = output_path(&dir, OUTPUT_CSV_FILE_NAME);

    let mut pipeline = make_pipeline(PipelineSpec {
        input_path: &input,
        output_path: &output,
        output_format: CSV_OUTPUT_FORMAT,
        nodes: vec![passthrough_node(PASSTHROUGH_NODE_ID)],
    });

    let result = run_streaming_pipeline(&mut pipeline, SMALL_CHUNK_SIZE);
    assert!(
        result.is_ok(),
        "truncated CSV should not cause streaming panic: {:?}",
        result.err()
    );
}

/// Corrupt Parquet file (invalid header) fails with an error, not a panic.
#[test]
fn streaming_corrupt_parquet_input_fails_gracefully() {
    let Some(dir) = temp_dir_or_return("corrupt parquet tempdir") else {
        return;
    };
    let corrupt_path = dir.path().join("corrupt.parquet");
    {
        let mut f = File::create(&corrupt_path).expect("create corrupt parquet file");
        f.write_all(CORRUPT_PARQUET_BYTES)
            .expect("write corrupt parquet data");
    }
    let output = output_path(&dir, OUTPUT_CSV_FILE_NAME);
    let input_string = path_string(&corrupt_path);

    let mut pipeline = Pipeline::new();
    pipeline.io = IoConfig {
        input: seaglass_kernel::pipeline::InputEndpoint::Files(vec![input_string]),
        output: seaglass_kernel::pipeline::OutputEndpoint::File(output),
        input_format: ParsedFileFormat::Parquet,
        output_format: CSV_OUTPUT_FORMAT,
        delimiter: CSV_DELIMITER.to_string(),
        excel_sheet_name: None,
        has_header: true,
        parquet_options: None,
        ..Default::default()
    };
    pipeline.pipeline = vec![passthrough_node(PASSTHROUGH_NODE_ID)];

    let result = run_streaming_pipeline(&mut pipeline, SMALL_CHUNK_SIZE);
    assert!(
        result.is_err(),
        "corrupt Parquet input should return an error, not panic"
    );
}
