//! Output bounds requested for a run must reach every file writer, not only the
//! execution sink that admits the result first.

use std::fs;
use std::path::Path;

use polars::prelude::{Column, DataFrame};
use seaglass_pipeline::executor::{ExecutionOptions, ExecutorError, execute_pipeline_with_options};
use seaglass_pipeline::streaming::StreamingConfig;
use seaglass_types::parsed::ParsedFileFormat;
use seaglass_types::pipeline::config::IoConfig;
use seaglass_types::pipeline::input_source::InputSource;
use seaglass_types::pipeline::{Node, Pipeline};
use tempfile::TempDir;

/// One row more than every writer admits by default.
const ROWS_ABOVE_DEFAULT: usize = 1_000_001;
const DEFAULT_ROW_LIMIT: u64 = 1_000_000;
const RAISED_ROW_LIMIT: usize = 2_000_000;
const SMALL_ROW_LIMIT: usize = 3;
const SMALL_CHUNK_ROWS: u32 = 2;
const LARGE_CHUNK_ROWS: u32 = 100_000;
const FIVE_ROW_CSV: &str = "id\n1\n2\n3\n4\n5\n";

fn scratch_dir() -> TempDir {
    let root = Path::new("target/tmp");
    fs::create_dir_all(root).expect("scratch root");
    tempfile::Builder::new()
        .tempdir_in(root)
        .expect("scratch directory")
}

/// Output paths must be relative to the working directory.
fn relative_to_working_directory(dir: &TempDir, name: &str) -> String {
    let path = dir.path().join(name);
    let working_directory = std::env::current_dir().expect("working directory");
    path.strip_prefix(&working_directory)
        .unwrap_or(&path)
        .to_string_lossy()
        .into_owned()
}

fn passthrough_pipeline(input: Option<&str>, output: &str, format: ParsedFileFormat) -> Pipeline {
    let mut pipeline = Pipeline::new();
    pipeline.io = IoConfig {
        input: seaglass_kernel::pipeline::InputEndpoint::Files(
            input.map(str::to_string).into_iter().collect(),
        ),
        output: seaglass_kernel::pipeline::OutputEndpoint::File(output.to_string()),
        input_format: ParsedFileFormat::Csv,
        output_format: format,
        delimiter: ",".to_string(),
        has_header: true,
        ..Default::default()
    };
    let mut node = Node::new("pass".try_into().expect("valid node id"), "Pass");
    node.input_source = InputSource::File;
    pipeline.pipeline = vec![node];
    pipeline
}

fn ids(rows: usize) -> DataFrame {
    let values: Vec<i64> = (0..rows)
        .map(|row| i64::try_from(row).expect("row index fits"))
        .collect();
    DataFrame::new(rows, vec![Column::new("id".into(), values)]).expect("id frame")
}

fn streaming_options(max_output_rows: usize, chunk_size: u32) -> ExecutionOptions {
    ExecutionOptions {
        enable_streaming: true,
        streaming_config: Some(StreamingConfig {
            enabled: true,
            chunk_size,
            auto_streaming_threshold_mb: 0,
            show_progress: false,
            max_chunk_memory_mb: 50,
        }),
        max_output_rows: Some(max_output_rows),
        ..ExecutionOptions::default()
    }
}

#[test]
fn default_row_limit_is_reported_as_rows() {
    let dir = scratch_dir();
    let output = relative_to_working_directory(&dir, "default.csv");
    let mut pipeline = passthrough_pipeline(None, &output, ParsedFileFormat::Csv);

    let error = execute_pipeline_with_options(
        &mut pipeline,
        Some(ids(ROWS_ABOVE_DEFAULT)),
        ExecutionOptions::default(),
    )
    .expect_err("one row over the default limit must be refused");

    assert!(
        matches!(error, ExecutorError::OutputRowLimitExceeded { limit, .. } if limit == DEFAULT_ROW_LIMIT),
        "{error}"
    );
    assert!(
        !Path::new(&output).exists(),
        "a refused output is not published"
    );
}

#[test]
fn raised_row_limit_reaches_the_native_file_sink() {
    let dir = scratch_dir();
    let output = relative_to_working_directory(&dir, "native.csv");
    let mut pipeline = passthrough_pipeline(None, &output, ParsedFileFormat::Csv);
    let options = ExecutionOptions {
        max_output_rows: Some(RAISED_ROW_LIMIT),
        ..ExecutionOptions::default()
    };

    let result =
        execute_pipeline_with_options(&mut pipeline, Some(ids(ROWS_ABOVE_DEFAULT)), options)
            .expect("a raised row limit must admit the output");

    assert_eq!(result.output.height(), ROWS_ABOVE_DEFAULT);
    let written = fs::read_to_string(&output).expect("published output");
    assert_eq!(
        written.lines().count(),
        ROWS_ABOVE_DEFAULT + 1,
        "header plus rows"
    );
}

#[test]
fn raised_row_limit_reaches_the_streaming_file_writer() {
    let dir = scratch_dir();
    let output = relative_to_working_directory(&dir, "streamed.csv");
    let mut pipeline = passthrough_pipeline(None, &output, ParsedFileFormat::Csv);

    execute_pipeline_with_options(
        &mut pipeline,
        Some(ids(ROWS_ABOVE_DEFAULT)),
        streaming_options(RAISED_ROW_LIMIT, LARGE_CHUNK_ROWS),
    )
    .expect("a raised row limit must admit the streamed output");

    let written = fs::read_to_string(&output).expect("published output");
    assert_eq!(
        written.lines().count(),
        ROWS_ABOVE_DEFAULT + 1,
        "header plus rows"
    );
}

#[test]
fn requested_row_limit_reaches_the_source_bounded_writers() {
    for (format, name) in [
        (ParsedFileFormat::Csv, "bounded.csv"),
        (ParsedFileFormat::Parquet, "bounded.parquet"),
    ] {
        let dir = scratch_dir();
        let input = relative_to_working_directory(&dir, "input.csv");
        fs::write(&input, FIVE_ROW_CSV).expect("input fixture");
        let output = relative_to_working_directory(&dir, name);
        let mut pipeline = passthrough_pipeline(Some(input.as_str()), &output, format);

        let error = execute_pipeline_with_options(
            &mut pipeline,
            None,
            streaming_options(SMALL_ROW_LIMIT, SMALL_CHUNK_ROWS),
        )
        .expect_err("five rows exceed a limit of three");

        assert!(
            matches!(
                error,
                ExecutorError::OutputRowLimitExceeded { limit: 3, .. }
            ),
            "{name}: {error}"
        );
        assert!(!Path::new(&output).exists(), "{name}: nothing is published");
    }
}
