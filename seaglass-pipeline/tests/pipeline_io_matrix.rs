#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Explicit pipeline I/O matrix coverage for local file-backed execution.
//!
//! The matrix distinguishes supported, unsupported, and not-product pipeline
//! source/sink states so file I/O coverage is reviewable from one place instead
//! of inferred from scattered format tests.
//!
//! r[verify pipeline-execution.streaming-io-port-boundary.verification]

#![allow(unknown_lints)]

use polars::prelude::*;
use seaglass_pipeline::executor::data_format::{write_dataframe_to_file, DataFrameWriteTarget};
use seaglass_pipeline::executor::data_loading::{load_data_from_file, DataFormat, DataLoadConfig};
use seaglass_pipeline::executor::{
    self, ExecutionOptions, ExecutionOutputContract, ExecutionResult, ExecutorError,
    RelativeOutputPath,
};
use seaglass_pipeline::streaming::StreamingConfig;
use seaglass_sample_data_provider::synthetic_data::{
    generate_synthetic_dataset, infer_synthetic_dataset_spec_from_pipeline_adapter,
    synthetic_dataset_to_csv, SyntheticColumnSpec, SyntheticDatasetSpec, SyntheticGenerationMode,
    SyntheticGenerationRequest, SyntheticIntegerRange, SyntheticPrimitiveType,
};
use seaglass_types::parsed::ParsedFileFormat;
use seaglass_types::parsed::TransformationType;
use seaglass_types::pipeline::config::IoConfig;
use seaglass_types::pipeline::input_source::InputSource;
use seaglass_types::pipeline::transformation::OutputMode;
use seaglass_types::pipeline::validation_item::Validation;
use seaglass_types::pipeline::{Node, Pipeline, Transformation};
use std::fs;
use std::path::Path;
use tempfile::TempDir;

const CSV: &str = "csv";
const JSON: &str = "json";
const PARQUET: &str = "parquet";
const PRESERVES_TEXT: &str = "pr";
const PRESERVES_PACKED: &str = "prb";
const EXCEL: &str = "xlsx";
const XML: &str = "xml";
const YAML: &str = "yaml";
const TOML: &str = "toml";
const PASSTHROUGH_NODE_ID: &str = "matrix-pass";
const NAME_COLUMN: &str = "name";
const VALUE_COLUMN: &str = "value";
const AMOUNT_COLUMN: &str = "amount";
const STATUS_COLUMN: &str = "status";
const ALICE: &str = "alice";
const BOB: &str = "bob";
const ALICE_UPPER: &str = "ALICE";
const BOB_UPPER: &str = "BOB";
const STATUS_NEW: &str = "new";
const STATUS_PAID: &str = "paid";
const VALUE_ONE: i64 = 1;
const VALUE_TWO: i64 = 2;
const INFERRED_AMOUNT_MIN: i64 = 10;
const INFERRED_AMOUNT_MAX: i64 = 12;
const EXPECTED_ROW_COUNT: usize = 2;
const EXPECTED_COLUMN_COUNT: usize = 2;
const INFERRED_SYNTHETIC_COLUMN_COUNT: usize = 3;
const STREAMING_CHUNK_SIZE: u32 = 2;
const STREAMING_THRESHOLD_MB: u64 = 0;
const STREAMING_MAX_CHUNK_MEMORY_MB: u64 = 50;
const SYNTHETIC_ROW_COUNT: usize = 4;
const SYNTHETIC_SEED: u64 = 9_001;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum MatrixStatus {
    Supported,
    Unsupported,
    NotProductPipelineIo,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ExecutionPolicy {
    Eager,
    Streaming,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct MatrixRow {
    format: &'static str,
    policy: ExecutionPolicy,
    source: MatrixStatus,
    sink: MatrixStatus,
    oracle: &'static str,
}

const MATRIX_ROWS: &[MatrixRow] = &[
    MatrixRow {
        format: CSV,
        policy: ExecutionPolicy::Eager,
        source: MatrixStatus::Supported,
        sink: MatrixStatus::Supported,
        oracle: "pipeline_io_matrix_eager_supported_sources_and_sinks_round_trip",
    },
    MatrixRow {
        format: CSV,
        policy: ExecutionPolicy::Streaming,
        source: MatrixStatus::Supported,
        sink: MatrixStatus::Supported,
        oracle: "pipeline_io_matrix_streaming_supported_sources_and_sinks_round_trip",
    },
    MatrixRow {
        format: JSON,
        policy: ExecutionPolicy::Eager,
        source: MatrixStatus::Supported,
        sink: MatrixStatus::Supported,
        oracle: "pipeline_io_matrix_eager_supported_sources_and_sinks_round_trip",
    },
    MatrixRow {
        format: JSON,
        policy: ExecutionPolicy::Streaming,
        source: MatrixStatus::Supported,
        sink: MatrixStatus::Supported,
        oracle: "pipeline_io_matrix_streaming_supported_sources_and_sinks_round_trip",
    },
    MatrixRow {
        format: PARQUET,
        policy: ExecutionPolicy::Eager,
        source: MatrixStatus::Supported,
        sink: MatrixStatus::Supported,
        oracle: "pipeline_io_matrix_eager_supported_sources_and_sinks_round_trip",
    },
    MatrixRow {
        format: PARQUET,
        policy: ExecutionPolicy::Streaming,
        source: MatrixStatus::Supported,
        sink: MatrixStatus::Supported,
        oracle: "pipeline_io_matrix_streaming_supported_sources_and_sinks_round_trip",
    },
    MatrixRow {
        format: PRESERVES_TEXT,
        policy: ExecutionPolicy::Eager,
        source: MatrixStatus::NotProductPipelineIo,
        sink: MatrixStatus::Unsupported,
        oracle: "pipeline_io_matrix_preserves_rows_reject_before_effects",
    },
    MatrixRow {
        format: PRESERVES_TEXT,
        policy: ExecutionPolicy::Streaming,
        source: MatrixStatus::NotProductPipelineIo,
        sink: MatrixStatus::Unsupported,
        oracle: "pipeline_io_matrix_preserves_rows_reject_before_effects",
    },
    MatrixRow {
        format: PRESERVES_PACKED,
        policy: ExecutionPolicy::Eager,
        source: MatrixStatus::NotProductPipelineIo,
        sink: MatrixStatus::Unsupported,
        oracle: "pipeline_io_matrix_preserves_rows_reject_before_effects",
    },
    MatrixRow {
        format: PRESERVES_PACKED,
        policy: ExecutionPolicy::Streaming,
        source: MatrixStatus::NotProductPipelineIo,
        sink: MatrixStatus::Unsupported,
        oracle: "pipeline_io_matrix_preserves_rows_reject_before_effects",
    },
    MatrixRow {
        format: TOML,
        policy: ExecutionPolicy::Eager,
        source: MatrixStatus::NotProductPipelineIo,
        sink: MatrixStatus::Unsupported,
        oracle: "pipeline_io_matrix_unsupported_and_semantic_sink_rows_are_explicit",
    },
    MatrixRow {
        format: TOML,
        policy: ExecutionPolicy::Streaming,
        source: MatrixStatus::NotProductPipelineIo,
        sink: MatrixStatus::Unsupported,
        oracle: "pipeline_io_matrix_streaming_unsupported_rows_are_explicit",
    },
    MatrixRow {
        format: EXCEL,
        policy: ExecutionPolicy::Eager,
        source: MatrixStatus::Supported,
        sink: MatrixStatus::Supported,
        oracle: "pipeline_io_matrix_eager_supported_sources_and_sinks_round_trip",
    },
    MatrixRow {
        format: EXCEL,
        policy: ExecutionPolicy::Streaming,
        source: MatrixStatus::Unsupported,
        sink: MatrixStatus::Supported,
        oracle: "pipeline_io_matrix_streaming_xlsx_sink_uses_semantic_oracle",
    },
    MatrixRow {
        format: XML,
        policy: ExecutionPolicy::Eager,
        source: MatrixStatus::Supported,
        sink: MatrixStatus::Supported,
        oracle: "pipeline_io_matrix_eager_supported_sources_and_sinks_round_trip",
    },
    MatrixRow {
        format: XML,
        policy: ExecutionPolicy::Streaming,
        source: MatrixStatus::Supported,
        sink: MatrixStatus::Supported,
        oracle: "pipeline_io_matrix_streaming_supported_sources_and_sinks_round_trip",
    },
    MatrixRow {
        format: YAML,
        policy: ExecutionPolicy::Eager,
        source: MatrixStatus::NotProductPipelineIo,
        sink: MatrixStatus::Unsupported,
        oracle: "pipeline_io_matrix_unsupported_and_semantic_sink_rows_are_explicit",
    },
    MatrixRow {
        format: YAML,
        policy: ExecutionPolicy::Streaming,
        source: MatrixStatus::NotProductPipelineIo,
        sink: MatrixStatus::Unsupported,
        oracle: "pipeline_io_matrix_streaming_unsupported_rows_are_explicit",
    },
];

#[derive(Clone)]
struct FormatCase {
    name: &'static str,
    parsed: ParsedFileFormat,
    load_format: DataFormat,
    extension: &'static str,
    writer_format: &'static str,
}

const SUPPORTED_EAGER_FORMATS: &[FormatCase] = &[
    FormatCase {
        name: CSV,
        parsed: ParsedFileFormat::Csv,
        load_format: DataFormat::Csv,
        extension: "csv",
        writer_format: "csv",
    },
    FormatCase {
        name: JSON,
        parsed: ParsedFileFormat::Json,
        load_format: DataFormat::Json,
        extension: "json",
        writer_format: "json",
    },
    FormatCase {
        name: PARQUET,
        parsed: ParsedFileFormat::Parquet,
        load_format: DataFormat::Parquet,
        extension: "parquet",
        writer_format: "parquet",
    },
    FormatCase {
        name: EXCEL,
        parsed: ParsedFileFormat::Excel,
        load_format: DataFormat::Excel,
        extension: "xlsx",
        writer_format: "xlsx",
    },
    FormatCase {
        name: XML,
        parsed: ParsedFileFormat::Xml,
        load_format: DataFormat::Xml,
        extension: "xml",
        writer_format: "xml",
    },
];

fn ok_or_return<T, E: std::fmt::Debug>(result: Result<T, E>, context: &str) -> Option<T> {
    assert!(result.is_ok(), "{context}: {:?}", result.as_ref().err());
    result.ok()
}

fn temp_dir_or_return(context: &str) -> Option<TempDir> {
    let scratch_root = Path::new("target/tmp");
    let create_result = fs::create_dir_all(scratch_root);
    assert!(
        create_result.is_ok(),
        "pipeline I/O matrix scratch directory should build: {create_result:?}"
    );
    ok_or_return(tempfile::Builder::new().tempdir_in(scratch_root), context)
}

fn path_string(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn relative_output_path(path: &Path) -> String {
    let current_dir = match std::env::current_dir() {
        Ok(dir) => dir,
        Err(_) => return path_string(path),
    };
    match path.strip_prefix(current_dir) {
        Ok(relative) => path_string(relative),
        Err(_) => path_string(path),
    }
}

fn sample_dataframe() -> Option<DataFrame> {
    ok_or_return(
        df!(
            NAME_COLUMN => &[ALICE, BOB],
            VALUE_COLUMN => &[VALUE_ONE, VALUE_TWO],
        ),
        "sample dataframe should build",
    )
}

fn write_dataframe_fixture(path: &Path, writer_format: &str) -> Option<()> {
    let mut dataframe = sample_dataframe()?;
    let output_path = RelativeOutputPath::try_from(relative_output_path(path)).ok()?;
    ok_or_return(
        write_dataframe_to_file(
            &mut dataframe,
            DataFrameWriteTarget::new(&output_path, writer_format),
        ),
        "fixture dataframe should write",
    )?;
    Some(())
}

fn synthetic_fixture_spec() -> SyntheticDatasetSpec {
    SyntheticDatasetSpec::new(
        "pipeline-io-synthetic-fixture",
        vec![
            SyntheticColumnSpec {
                name: NAME_COLUMN.to_string(),
                primitive_type: SyntheticPrimitiveType::String,
                nullable: false,
                integer_range: None,
                float_range: None,
                enum_values: vec![ALICE.to_string(), BOB.to_string()],
                date_range: None,
                numeric_enum: false,
            },
            SyntheticColumnSpec {
                name: VALUE_COLUMN.to_string(),
                primitive_type: SyntheticPrimitiveType::Integer,
                nullable: false,
                integer_range: Some(SyntheticIntegerRange {
                    min: VALUE_ONE,
                    max: 9,
                }),
                float_range: None,
                enum_values: Vec::new(),
                date_range: None,
                numeric_enum: false,
            },
        ],
    )
}

fn write_synthetic_csv_fixture(path: &Path) -> Option<()> {
    let spec = synthetic_fixture_spec();
    write_generated_csv_from_spec(&spec, path, "synthetic fixture")
}

fn write_generated_csv_from_spec(
    spec: &SyntheticDatasetSpec,
    path: &Path,
    context: &str,
) -> Option<()> {
    let generated = ok_or_return(
        generate_synthetic_dataset(SyntheticGenerationRequest {
            spec: spec.clone(),
            seed: SYNTHETIC_SEED,
            rows: SYNTHETIC_ROW_COUNT,
            mode: SyntheticGenerationMode::Valid,
        }),
        &format!("{context} should generate valid rows"),
    )?;
    let csv = ok_or_return(
        synthetic_dataset_to_csv(spec, &generated.rows),
        &format!("{context} should serialize as csv"),
    )?;
    ok_or_return(
        fs::write(path, csv.content),
        &format!("{context} csv should write"),
    )?;
    Some(())
}

fn data_load_config(format: DataFormat) -> DataLoadConfig {
    DataLoadConfig {
        format,
        has_header: true,
        csv_delimiter: b',',
        excel_sheet_name: None,
        json_row_pointer: None,
        json_column_paths: None,
        xml_row_path: None,
        xml_column_paths: None,
    }
}

fn uppercase_transformation() -> Transformation {
    Transformation {
        type_name: TransformationType::UpperCase,
        column: NAME_COLUMN.to_string(),
        description: "Pipeline I/O matrix uppercase proof".to_string(),
        enabled: true,
        params: None,
        where_clause: None,
        validate: None,
        output_mode: OutputMode::Replace,
        index: 0,
    }
}

fn passthrough_pipeline(
    input_path: &Path,
    output_path: &Path,
    format: ParsedFileFormat,
) -> Pipeline {
    let mut pipeline = Pipeline::new();
    pipeline.io = IoConfig {
        input: seaglass_kernel::pipeline::InputEndpoint::Files(vec![path_string(input_path)]),
        output: seaglass_kernel::pipeline::OutputEndpoint::File(relative_output_path(output_path)),
        input_format: format.clone(),
        output_format: format,
        delimiter: ",".to_string(),
        excel_sheet_name: None,
        has_header: true,
        parquet_options: None,
        ..Default::default()
    };
    let mut node = Node::new(
        (PASSTHROUGH_NODE_ID).try_into().expect("valid fixture ID"),
        PASSTHROUGH_NODE_ID,
    );
    node.input_source = InputSource::File;
    node.transformations.push(uppercase_transformation());
    pipeline.pipeline = vec![node];
    pipeline
}

fn pipeline_inferred_synthetic_pipeline(input_path: &Path, output_path: &Path) -> Pipeline {
    let mut pipeline = passthrough_pipeline(input_path, output_path, ParsedFileFormat::Csv);
    let Some(node) = pipeline.pipeline.first_mut() else {
        return pipeline;
    };
    node.add_validation(Validation::new(
        "inferred amount range",
        "amount >= 10 AND amount <= 12",
        "amount must stay within supported synthetic range",
    ));
    node.add_validation(Validation::new(
        "inferred status enum",
        "status IN ('new', 'paid')",
        "status must stay in supported synthetic enum values",
    ));
    node.add_validation(Validation::new(
        "inferred name present",
        "name IS NOT NULL",
        "name must be present for the runtime smoke transform",
    ));
    pipeline
}

fn infer_pipeline_synthetic_spec(pipeline: &Pipeline) -> Option<SyntheticDatasetSpec> {
    let (spec, warnings) = infer_synthetic_dataset_spec_from_pipeline_adapter(pipeline);
    assert_eq!(
        warnings.len(),
        0,
        "supported pipeline fixture should infer without warnings: {warnings:?}"
    );
    assert_inferred_synthetic_spec(&spec);
    Some(spec)
}

fn assert_source_bounded_rows(result: &ExecutionResult, expected_row_count: usize) {
    assert_eq!(result.output.height(), 0);
    let ExecutionOutputContract::SourceBoundedFileSink(summary) = &result.output_contract else {
        panic!("source-bounded execution should return a bounded artifact summary");
    };
    let expected_row_count =
        u64::try_from(expected_row_count).expect("expected row count should fit in u64");
    assert_eq!(summary.row_count, expected_row_count);
    assert_eq!(result.receipt.plan.streaming_mode, "source_bounded");
}

fn execute_eager_round_trip(case: FormatCase, dir: &TempDir) -> Option<DataFrame> {
    let input_path = dir.path().join(format!("input.{}", case.extension));
    let output_path = dir.path().join(format!("output.{}", case.extension));
    write_dataframe_fixture(&input_path, case.writer_format)?;

    let mut pipeline = passthrough_pipeline(&input_path, &output_path, case.parsed);
    let result = ok_or_return(
        executor::execute_pipeline_with_options(&mut pipeline, None, eager_options()),
        "matrix eager pipeline should load source and execute",
    )?;
    assert_transformed_sample(result.output.as_ref());

    let readback = ok_or_return(
        load_data_from_file(
            &path_string(&output_path),
            &data_load_config(case.load_format.clone()),
        ),
        "matrix output should read back",
    )?;
    assert_transformed_sample(&readback);
    Some(readback)
}

fn eager_options() -> ExecutionOptions {
    ExecutionOptions {
        skip_unchanged: false,
        verbose: false,
        enable_cache: false,
        cache: Default::default(),
        enable_streaming: false,
        streaming_config: None,
        track_memory: false,
        enable_type_inference: false,
        dry_run: false,
        enable_memory_budget: false,
        memory_budget_mb: None,
        max_output_rows: None,
        max_output_estimated_bytes: None,
        enable_parallel: false,
        parallel_config: None,
        fully_lazy_execution: false,
        allow_output_overwrite: false,
        input_load_policy: None,
        execution_timestamp: None,
        execution_facts: None,
        require_explicit_execution_timestamp: false,
        extension_policy: Default::default(),
        provider_host: None,
    }
}

fn streaming_options() -> ExecutionOptions {
    ExecutionOptions {
        skip_unchanged: false,
        verbose: false,
        enable_cache: false,
        cache: Default::default(),
        enable_streaming: true,
        streaming_config: Some(StreamingConfig {
            enabled: true,
            chunk_size: STREAMING_CHUNK_SIZE,
            auto_streaming_threshold_mb: STREAMING_THRESHOLD_MB,
            show_progress: false,
            max_chunk_memory_mb: STREAMING_MAX_CHUNK_MEMORY_MB,
        }),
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

fn execute_streaming_round_trip(case: FormatCase, dir: &TempDir) -> Option<DataFrame> {
    let input_path = dir
        .path()
        .join(format!("streaming-input.{}", case.extension));
    let output_path = dir
        .path()
        .join(format!("streaming-output.{}", case.extension));
    write_dataframe_fixture(&input_path, case.writer_format)?;

    let mut pipeline = passthrough_pipeline(&input_path, &output_path, case.parsed.clone());
    let result = ok_or_return(
        executor::execute_pipeline_with_options(&mut pipeline, None, streaming_options()),
        "matrix streaming pipeline should execute",
    )?;
    if matches!(case.name, CSV | PARQUET) {
        assert_source_bounded_rows(&result, EXPECTED_ROW_COUNT);
    } else {
        assert_transformed_sample(result.output.as_ref());
    }

    let readback = ok_or_return(
        load_data_from_file(
            &path_string(&output_path),
            &data_load_config(case.load_format.clone()),
        ),
        "matrix streaming output should read back",
    )?;
    assert_transformed_sample(&readback);
    Some(readback)
}

fn assert_sample_shape(dataframe: &DataFrame) {
    assert_eq!(dataframe.height(), EXPECTED_ROW_COUNT);
    assert_eq!(dataframe.width(), EXPECTED_COLUMN_COUNT);
}

fn assert_transformed_sample(dataframe: &DataFrame) {
    assert_sample_shape(dataframe);
    let name_column = dataframe.column(NAME_COLUMN);
    assert!(
        name_column.is_ok(),
        "transformed output should include name column"
    );
    let value_column = dataframe.column(VALUE_COLUMN);
    assert!(
        value_column.is_ok(),
        "transformed output should include value column"
    );
    let Ok(column) = name_column else {
        return;
    };
    let names = column.str();
    assert!(names.is_ok(), "name column should be string typed");
    let Ok(names) = names else {
        return;
    };
    assert_eq!(names.get(0), Some(ALICE_UPPER));
    assert_eq!(names.get(1), Some(BOB_UPPER));
}

fn assert_inferred_synthetic_spec(spec: &SyntheticDatasetSpec) {
    assert_eq!(spec.name, "pipeline-input");
    assert_eq!(spec.columns.len(), INFERRED_SYNTHETIC_COLUMN_COUNT);
    assert_eq!(
        spec.columns
            .iter()
            .map(|column| column.name.as_str())
            .collect::<Vec<_>>(),
        vec![AMOUNT_COLUMN, NAME_COLUMN, STATUS_COLUMN]
    );

    let amount = spec
        .columns
        .iter()
        .find(|column| column.name == AMOUNT_COLUMN);
    let Some(amount) = amount else {
        return;
    };
    assert_eq!(amount.primitive_type, SyntheticPrimitiveType::Integer);
    assert_eq!(
        amount.integer_range,
        Some(SyntheticIntegerRange {
            min: INFERRED_AMOUNT_MIN,
            max: INFERRED_AMOUNT_MAX,
        })
    );

    let status = spec
        .columns
        .iter()
        .find(|column| column.name == STATUS_COLUMN);
    let Some(status) = status else {
        return;
    };
    assert_eq!(status.primitive_type, SyntheticPrimitiveType::String);
    assert_eq!(status.enum_values, vec![STATUS_NEW, STATUS_PAID]);
}

fn assert_transformed_synthetic_fixture(dataframe: &DataFrame) {
    assert_eq!(dataframe.height(), SYNTHETIC_ROW_COUNT);
    assert_eq!(dataframe.width(), EXPECTED_COLUMN_COUNT);

    let name_column = dataframe.column(NAME_COLUMN);
    assert!(
        name_column.is_ok(),
        "synthetic runtime output should include name column"
    );
    let Ok(name_column) = name_column else {
        return;
    };
    let names = name_column.str();
    assert!(
        names.is_ok(),
        "synthetic name column should be string typed"
    );
    let Ok(names) = names else {
        return;
    };
    for name in names.iter().flatten() {
        assert!(
            matches!(name, ALICE_UPPER | BOB_UPPER),
            "synthetic enum names should be uppercased by live pipeline execution: {name}"
        );
    }

    let value_column = dataframe.column(VALUE_COLUMN);
    assert!(
        value_column.is_ok(),
        "synthetic runtime output should include value column"
    );
    let Ok(value_column) = value_column else {
        return;
    };
    let values = value_column.i64();
    assert!(values.is_ok(), "synthetic value column should load as i64");
    let Ok(values) = values else {
        return;
    };
    for value in values.into_no_null_iter() {
        assert!(
            (VALUE_ONE..=9).contains(&value),
            "synthetic integer values should survive file-backed execution: {value}"
        );
    }
}

fn assert_pipeline_inferred_synthetic_fixture(dataframe: &DataFrame) {
    assert_eq!(dataframe.height(), SYNTHETIC_ROW_COUNT);
    assert_eq!(dataframe.width(), INFERRED_SYNTHETIC_COLUMN_COUNT);

    let name_column = dataframe.column(NAME_COLUMN);
    assert!(
        name_column.is_ok(),
        "pipeline-inferred output should include transformed name column"
    );
    let Ok(name_column) = name_column else {
        return;
    };
    let names = name_column.str();
    assert!(
        names.is_ok(),
        "pipeline-inferred name column should be string typed"
    );
    let Ok(names) = names else {
        return;
    };
    for name in names.iter().flatten() {
        assert_eq!(
            name,
            name.to_ascii_uppercase(),
            "pipeline-inferred name values should be uppercased by runtime execution"
        );
    }

    let amount_column = dataframe.column(AMOUNT_COLUMN);
    assert!(
        amount_column.is_ok(),
        "pipeline-inferred output should include amount column"
    );
    let Ok(amount_column) = amount_column else {
        return;
    };
    let amounts = amount_column.i64();
    assert!(
        amounts.is_ok(),
        "pipeline-inferred amount column should load as i64"
    );
    let Ok(amounts) = amounts else {
        return;
    };
    for amount in amounts.into_no_null_iter() {
        assert!(
            (INFERRED_AMOUNT_MIN..=INFERRED_AMOUNT_MAX).contains(&amount),
            "pipeline-inferred amount should satisfy supported inferred range: {amount}"
        );
    }

    let status_column = dataframe.column(STATUS_COLUMN);
    assert!(
        status_column.is_ok(),
        "pipeline-inferred output should include status column"
    );
    let Ok(status_column) = status_column else {
        return;
    };
    let statuses = status_column.str();
    assert!(
        statuses.is_ok(),
        "pipeline-inferred status column should be string typed"
    );
    let Ok(statuses) = statuses else {
        return;
    };
    for status in statuses.iter().flatten() {
        assert!(
            matches!(status, STATUS_NEW | STATUS_PAID),
            "pipeline-inferred status should satisfy supported inferred enum: {status}"
        );
    }
}

fn assert_xml_semantics(xml_content: &str) {
    assert!(xml_content.contains("<dataset>"));
    assert!(xml_content.contains(NAME_COLUMN));
    assert!(xml_content.contains(VALUE_COLUMN));
    assert!(xml_content.contains(ALICE_UPPER));
    assert!(xml_content.contains(BOB_UPPER));
    assert!(xml_content.contains(&VALUE_ONE.to_string()));
    assert!(xml_content.contains(&VALUE_TWO.to_string()));
    assert_eq!(xml_content.matches("<row>").count(), EXPECTED_ROW_COUNT);
}

fn assert_matrix_contains(format: &str, policy: ExecutionPolicy) {
    assert!(
        MATRIX_ROWS
            .iter()
            .any(|row| row.format == format && row.policy == policy),
        "matrix should include {policy:?} row for {format}"
    );
}

#[test]
fn pipeline_io_matrix_declares_required_rows() {
    let mut rows = MATRIX_ROWS.to_vec();
    rows.sort_by_key(|row| (row.format, format!("{:?}", row.policy)));
    assert_eq!(rows, MATRIX_ROWS, "matrix rows should stay deterministic");

    for format in [
        CSV,
        JSON,
        PARQUET,
        PRESERVES_TEXT,
        PRESERVES_PACKED,
        EXCEL,
        XML,
        YAML,
        TOML,
    ] {
        assert_matrix_contains(format, ExecutionPolicy::Eager);
        assert_matrix_contains(format, ExecutionPolicy::Streaming);
    }

    assert!(MATRIX_ROWS.iter().all(|row| !row.oracle.trim().is_empty()));
}

fn assert_supported_source_and_sink_row(format: &str, policy: ExecutionPolicy) {
    assert!(
        MATRIX_ROWS.iter().any(|row| {
            row.format == format
                && row.policy == policy
                && row.source == MatrixStatus::Supported
                && row.sink == MatrixStatus::Supported
        }),
        "supported {policy:?} source/sink row should be declared for {format}"
    );
}

#[test]
fn pipeline_io_matrix_eager_supported_sources_and_sinks_round_trip() {
    let Some(dir) = temp_dir_or_return("pipeline I/O matrix tempdir should build") else {
        return;
    };

    for case in SUPPORTED_EAGER_FORMATS {
        let Some(readback) = execute_eager_round_trip(case.clone(), &dir) else {
            return;
        };
        assert_transformed_sample(&readback);
        assert_supported_source_and_sink_row(case.name, ExecutionPolicy::Eager);
    }
}

#[test]
fn pipeline_io_matrix_csv_and_native_parquet_sources_and_sinks_are_locked() {
    let Some(eager_dir) = temp_dir_or_return("tabular positive eager tempdir should build") else {
        return;
    };
    let Some(streaming_dir) = temp_dir_or_return("tabular positive streaming tempdir should build")
    else {
        return;
    };

    for case in SUPPORTED_EAGER_FORMATS
        .iter()
        .filter(|case| matches!(case.name, CSV | PARQUET))
    {
        let Some(eager_readback) = execute_eager_round_trip(case.clone(), &eager_dir) else {
            return;
        };
        assert_transformed_sample(&eager_readback);
        assert_supported_source_and_sink_row(case.name, ExecutionPolicy::Eager);

        let Some(streaming_readback) = execute_streaming_round_trip(case.clone(), &streaming_dir)
        else {
            return;
        };
        assert_transformed_sample(&streaming_readback);
        assert_supported_source_and_sink_row(case.name, ExecutionPolicy::Streaming);
    }
}

#[test]
fn pipeline_io_matrix_legacy_excel_xls_round_trips_through_independent_reader() {
    use calamine::{Data, Reader, Xls};
    let Some(dir) = temp_dir_or_return("BIFF8 pipeline tempdir should build") else {
        return;
    };
    let csv_input_path = dir.path().join("legacy-excel-sink-input.csv");
    let xls_output_path = dir.path().join("legacy-excel-sink-output.xls");
    let csv_readback_path = dir.path().join("legacy-excel-source-output.csv");
    write_dataframe_fixture(&csv_input_path, CSV);
    let mut sink_pipeline =
        passthrough_pipeline(&csv_input_path, &xls_output_path, ParsedFileFormat::Csv);
    sink_pipeline.io.output_format = ParsedFileFormat::Excel;
    executor::execute_pipeline_with_options(&mut sink_pipeline, None, eager_options())
        .expect("CSV to native BIFF8 pipeline should succeed");

    let bytes = fs::read(&xls_output_path).unwrap();
    assert!(bytes.starts_with(&seaglass_data_io::spreadsheet::XLS_COMPOUND_FILE_SIGNATURE));
    let mut workbook = Xls::new(std::io::Cursor::new(bytes)).unwrap();
    let rows = workbook.worksheet_range("Data").unwrap();
    assert_eq!(
        rows.get((1, 0)),
        Some(&Data::String(ALICE_UPPER.to_string()))
    );
    assert_eq!(rows.get((2, 0)), Some(&Data::String(BOB_UPPER.to_string())));

    let mut source_pipeline = passthrough_pipeline(
        &xls_output_path,
        &csv_readback_path,
        ParsedFileFormat::Excel,
    );
    source_pipeline.io.output_format = ParsedFileFormat::Csv;
    executor::execute_pipeline_with_options(&mut source_pipeline, None, eager_options())
        .expect("native BIFF8 source should load exported workbook");
    let frame = load_data_from_file(
        &path_string(&csv_readback_path),
        &data_load_config(DataFormat::Csv),
    )
    .expect("BIFF8 source readback should parse CSV");
    assert_transformed_sample(&frame);
}

#[test]
fn synthetic_generated_csv_fixture_executes_through_pipeline_io() {
    let Some(dir) = temp_dir_or_return("synthetic pipeline I/O tempdir should build") else {
        return;
    };
    let input_path = dir.path().join("synthetic-input.csv");
    let output_path = dir.path().join("synthetic-output.csv");
    let Some(()) = write_synthetic_csv_fixture(&input_path) else {
        return;
    };

    let mut pipeline = passthrough_pipeline(&input_path, &output_path, ParsedFileFormat::Csv);
    let result = ok_or_return(
        executor::execute_pipeline_with_options(&mut pipeline, None, eager_options()),
        "synthetic generated csv should execute through pipeline I/O",
    );
    let Some(result) = result else {
        return;
    };
    assert_transformed_synthetic_fixture(result.output.as_ref());

    let readback = ok_or_return(
        load_data_from_file(
            &path_string(&output_path),
            &data_load_config(DataFormat::Csv),
        ),
        "synthetic pipeline output should read back as csv",
    );
    let Some(readback) = readback else {
        return;
    };
    assert_transformed_synthetic_fixture(&readback);
}

#[test]
fn pipeline_inferred_synthetic_csv_executes_through_pipeline_io() {
    let Some(dir) = temp_dir_or_return("pipeline-inferred synthetic I/O tempdir should build")
    else {
        return;
    };
    let input_path = dir.path().join("pipeline-inferred-synthetic-input.csv");
    let output_path = dir.path().join("pipeline-inferred-synthetic-output.csv");
    let mut pipeline = pipeline_inferred_synthetic_pipeline(&input_path, &output_path);
    let Some(spec) = infer_pipeline_synthetic_spec(&pipeline) else {
        return;
    };
    let Some(()) = write_generated_csv_from_spec(&spec, &input_path, "pipeline-inferred fixture")
    else {
        return;
    };

    let result = ok_or_return(
        executor::execute_pipeline_with_options(&mut pipeline, None, eager_options()),
        "pipeline-inferred synthetic csv should execute through pipeline I/O",
    );
    let Some(result) = result else {
        return;
    };
    assert_pipeline_inferred_synthetic_fixture(result.output.as_ref());

    let readback = ok_or_return(
        load_data_from_file(
            &path_string(&output_path),
            &data_load_config(DataFormat::Csv),
        ),
        "pipeline-inferred synthetic output should read back as csv",
    );
    let Some(readback) = readback else {
        return;
    };
    assert_pipeline_inferred_synthetic_fixture(&readback);
}

#[test]
fn pipeline_io_matrix_streaming_supported_sources_and_sinks_round_trip() {
    let Some(dir) = temp_dir_or_return("pipeline I/O matrix streaming tempdir should build") else {
        return;
    };

    for case in SUPPORTED_EAGER_FORMATS
        .iter()
        .filter(|case| matches!(case.name, CSV | JSON | PARQUET | XML))
    {
        let Some(readback) = execute_streaming_round_trip(case.clone(), &dir) else {
            return;
        };
        assert_transformed_sample(&readback);
        assert!(
            MATRIX_ROWS.iter().any(|row| {
                row.format == case.name
                    && row.policy == ExecutionPolicy::Streaming
                    && row.source == MatrixStatus::Supported
                    && row.sink == MatrixStatus::Supported
            }),
            "supported streaming row should be declared for {}",
            case.name
        );
    }
}

#[test]
fn pipeline_io_matrix_preserves_rows_reject_before_effects() {
    use seaglass_pipeline::streaming::data_source::StreamingSourceFactory;
    use seaglass_pipeline::streaming::writer::StreamingWriter;

    let Some(dir) = temp_dir_or_return("Preserves matrix tempdir should build") else {
        return;
    };
    let config = data_load_config(DataFormat::Csv);

    for extension in [PRESERVES_TEXT, PRESERVES_PACKED] {
        let source_path = dir.path().join(format!("missing-source.{extension}"));
        let source_result = load_data_from_file(&path_string(&source_path), &config);
        assert!(matches!(
            source_result,
            Err(ExecutorError::UnsupportedFormat(ref message))
                if message == seaglass_data_io::file_formats::PRESERVES_TABULAR_DATA_IO_UNSUPPORTED_REASON
        ));

        let streaming_source =
            StreamingSourceFactory::create_source(&path_string(&source_path), &config);
        assert!(matches!(
            streaming_source,
            Err(ExecutorError::UnsupportedFormat(ref message))
                if message == seaglass_data_io::file_formats::PRESERVES_TABULAR_DATA_IO_UNSUPPORTED_REASON
        ));

        let sink_path = dir.path().join(format!("missing-sink.{extension}"));
        let relative = match RelativeOutputPath::try_from(relative_output_path(&sink_path)) {
            Ok(path) => path,
            Err(_) => return,
        };
        let mut dataframe = match sample_dataframe() {
            Some(dataframe) => dataframe,
            None => return,
        };
        let sink_result =
            write_dataframe_to_file(&mut dataframe, DataFrameWriteTarget::new(&relative, CSV));
        assert!(matches!(
            sink_result,
            Err(ExecutorError::UnsupportedFormat(ref message))
                if message == seaglass_data_io::file_formats::PRESERVES_TABULAR_DATA_IO_UNSUPPORTED_REASON
        ));
        assert!(!sink_path.exists());

        let streaming_sink = StreamingWriter::new(relative.clone(), CSV);
        assert!(matches!(
            streaming_sink,
            Err(ExecutorError::UnsupportedFormat(ref message))
                if message == seaglass_data_io::file_formats::PRESERVES_TABULAR_DATA_IO_UNSUPPORTED_REASON
        ));
        assert!(!sink_path.exists());
    }
}

#[test]
fn pipeline_io_matrix_unsupported_and_semantic_sink_rows_are_explicit() {
    let Some(dir) = temp_dir_or_return("pipeline I/O matrix unsupported tempdir should build")
    else {
        return;
    };

    let legacy_excel_input_config = data_load_config(DataFormat::Excel);
    let legacy_excel_input = dir.path().join("input.xls");
    let legacy_excel_write = fs::write(&legacy_excel_input, "legacy-workbook-placeholder");
    assert!(
        legacy_excel_write.is_ok(),
        "legacy Excel detection fixture should write"
    );
    let legacy_excel_load = load_data_from_file(
        &path_string(&legacy_excel_input),
        &legacy_excel_input_config,
    );
    assert!(
        legacy_excel_load.is_err(),
        "spoofed BIFF8 content must reject"
    );

    let xml_input_config = data_load_config(DataFormat::Xml);
    let xml_input = dir.path().join("input.xml");
    let xml_write = fs::write(&xml_input, "<dataset />");
    assert!(xml_write.is_ok(), "xml input fixture should write");
    let xml_load = load_data_from_file(&path_string(&xml_input), &xml_input_config);
    assert!(matches!(xml_load, Err(ExecutorError::UnsupportedFormat(_))));

    let xml_source = dir.path().join("xml-sink-input.csv");
    let xml_output = dir.path().join("output.xml");
    write_dataframe_fixture(&xml_source, CSV);
    let mut xml_pipeline = passthrough_pipeline(&xml_source, &xml_output, ParsedFileFormat::Csv);
    xml_pipeline.io.output_format = ParsedFileFormat::Xml;
    let xml_result = ok_or_return(
        executor::execute_pipeline_with_options(&mut xml_pipeline, None, eager_options()),
        "eager XML sink pipeline should execute",
    );
    let Some(xml_result) = xml_result else {
        return;
    };
    assert_transformed_sample(xml_result.output.as_ref());
    let xml_content = ok_or_return(fs::read_to_string(&xml_output), "xml output should read");
    let Some(xml_content) = xml_content else {
        return;
    };
    assert_xml_semantics(&xml_content);

    for unsupported in [YAML, TOML] {
        let output_path = dir.path().join(format!("output.{unsupported}"));
        let mut dataframe = match sample_dataframe() {
            Some(dataframe) => dataframe,
            None => return,
        };
        let relative = match RelativeOutputPath::try_from(relative_output_path(&output_path)) {
            Ok(path) => path,
            Err(_) => return,
        };
        let result = write_dataframe_to_file(
            &mut dataframe,
            DataFrameWriteTarget::new(&relative, unsupported),
        );
        assert!(matches!(result, Err(ExecutorError::UnsupportedFormat(_))));
    }
}

#[test]
fn pipeline_io_matrix_streaming_xml_sink_uses_semantic_oracle() {
    let Some(dir) = temp_dir_or_return("pipeline I/O matrix streaming XML tempdir should build")
    else {
        return;
    };

    let input_path = dir.path().join("streaming-input.csv");
    let output_path = dir.path().join("streaming-output.xml");
    write_dataframe_fixture(&input_path, CSV);

    let mut pipeline = passthrough_pipeline(&input_path, &output_path, ParsedFileFormat::Csv);
    pipeline.io.output_format = ParsedFileFormat::Xml;
    let result = ok_or_return(
        executor::execute_pipeline_with_options(&mut pipeline, None, streaming_options()),
        "matrix streaming XML sink pipeline should execute",
    );
    let Some(result) = result else {
        return;
    };
    assert_source_bounded_rows(&result, EXPECTED_ROW_COUNT);

    let xml_content = ok_or_return(
        fs::read_to_string(&output_path),
        "streaming XML output should be readable",
    );
    let Some(xml_content) = xml_content else {
        return;
    };
    assert_xml_semantics(&xml_content);
}

#[test]
fn pipeline_io_matrix_streaming_xlsx_sink_uses_semantic_oracle() {
    let Some(dir) = temp_dir_or_return("pipeline I/O matrix streaming XLSX tempdir should build")
    else {
        return;
    };
    let input_path = dir.path().join("streaming-excel-input.csv");
    let output_path = dir.path().join("streaming-output.xlsx");
    write_dataframe_fixture(&input_path, CSV);

    let mut pipeline = passthrough_pipeline(&input_path, &output_path, ParsedFileFormat::Csv);
    pipeline.io.output_format = ParsedFileFormat::Excel;
    let result = ok_or_return(
        executor::execute_pipeline_with_options(&mut pipeline, None, streaming_options()),
        "matrix source-bounded XLSX sink should execute",
    );
    let Some(result) = result else {
        return;
    };
    assert_source_bounded_rows(&result, EXPECTED_ROW_COUNT);
    let readback = ok_or_return(
        load_data_from_file(
            &path_string(&output_path),
            &data_load_config(DataFormat::Excel),
        ),
        "matrix XLSX output should parse",
    );
    let Some(readback) = readback else {
        return;
    };
    assert_transformed_sample(&readback);
}

#[test]
fn pipeline_io_matrix_streaming_unsupported_rows_are_explicit() {
    use seaglass_pipeline::streaming::data_source::StreamingSourceFactory;

    let Some(dir) =
        temp_dir_or_return("pipeline I/O matrix unsupported streaming tempdir should build")
    else {
        return;
    };

    let excel_input = dir.path().join("unsupported-streaming-input.xlsx");
    let excel_output = dir.path().join("unsupported-streaming-output.csv");
    write_dataframe_fixture(&excel_input, EXCEL);
    let mut excel_pipeline =
        passthrough_pipeline(&excel_input, &excel_output, ParsedFileFormat::Excel);
    excel_pipeline.io.output_format = ParsedFileFormat::Csv;
    let excel_result =
        executor::execute_pipeline_with_options(&mut excel_pipeline, None, streaming_options());
    assert!(matches!(
        excel_result,
        Err(ExecutorError::UnsupportedFormat(ref message)) if message.contains("Excel files don't support streaming")
    ));
    assert!(
        !excel_output.exists(),
        "unsupported streaming Excel source must not create an output artifact"
    );

    let config = data_load_config(DataFormat::Csv);
    for (extension, expected_message) in [
        (
            "yaml",
            "not part of the CSV/Parquet/Excel/JSON/generated XML tabular source/sink matrix",
        ),
        (
            "toml",
            "not part of the CSV/Parquet/Excel/JSON/generated XML tabular source/sink matrix",
        ),
    ] {
        let path = format!("input.{extension}");
        let result = StreamingSourceFactory::create_source(&path, &config);
        assert!(
            result.is_err(),
            "streaming source should reject {extension}"
        );
        let Some(error) = result.err() else {
            return;
        };
        let message = error.to_string();
        assert!(
            message.contains(expected_message),
            "expected {expected_message:?}, got {message:?}"
        );
    }
}
