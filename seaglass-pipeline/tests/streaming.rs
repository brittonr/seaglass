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
use seaglass_types::parsed::{ParsedFileFormat, TransformationType};
use seaglass_types::pipeline::config::IoConfig;
use seaglass_types::pipeline::input_source::InputSource;
use seaglass_types::pipeline::transformation::OutputMode;
use seaglass_types::pipeline::{Node, Pipeline, Transformation};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::sync::Arc;
use tempfile::TempDir;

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
        input_files: vec![spec.input_path.to_string()],
        output_file: Some(spec.output_path.to_string()),
        output_format: spec.output_format,
        input_format: CSV_INPUT_FORMAT,
        delimiter: CSV_DELIMITER.to_string(),
        excel_sheet_name: None,
        has_header: true,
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
    let mut node = Node::new(id, id);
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
    assert!(Path::new(&output).exists());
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
        input_files: vec![input_string],
        output_file: Some(output),
        input_format: ParsedFileFormat::Parquet,
        output_format: CSV_OUTPUT_FORMAT,
        delimiter: CSV_DELIMITER.to_string(),
        excel_sheet_name: None,
        has_header: true,
    };
    pipeline.pipeline = vec![passthrough_node(PASSTHROUGH_NODE_ID)];

    let result = run_streaming_pipeline(&mut pipeline, SMALL_CHUNK_SIZE);
    assert!(
        result.is_err(),
        "corrupt Parquet input should return an error, not panic"
    );
}

/// Empty CSV file (header only) streams without panic.
#[test]
fn streaming_header_only_csv_does_not_panic() {
    let Some((dir, input)) = write_test_csv("name,value\n") else {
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
        "header-only CSV should not cause streaming panic: {:?}",
        result.err()
    );
}
