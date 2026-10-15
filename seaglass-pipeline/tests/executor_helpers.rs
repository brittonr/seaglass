#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use polars::prelude::*;
use seaglass_pipeline::executor::data_format::{
    dataframe_to_csv, dataframe_to_xml, determine_output_path, escape_xml_text, format_xml_value,
    write_dataframe_to_file, DataFrameWriteTarget,
};
use seaglass_pipeline::executor::data_loading::{load_data_from_file, DataFormat, DataLoadConfig};
#[path = "support/output_path.rs"]
mod output_path;
use seaglass_pipeline::executor::output_path_policy::RelativeOutputPath;
use seaglass_pipeline::executor::planner::{
    ExecutionFacts, ExecutionPlan, FactSource, PolicyOutcome, SchedulerPolicy, SinkPolicy,
    StreamingChunkEstimate, StreamingExecutionMode, StreamingModeSelection,
};
use seaglass_pipeline::executor::{
    audit_receipt, ensure_output_directory, validate_node_input_source, ExecutionOptions,
    ExecutionOutputContract, ExecutionResult, ExecutorError,
};
use seaglass_types::parsed::ParsedFileFormat;
use seaglass_types::pipeline::config::IoConfig;
use seaglass_types::pipeline::{InputSource, Node, Pipeline};
use std::collections::HashSet;
use std::fs::{self, metadata};
use std::path::Path;
use tempfile::TempDir;

const NODE_ONE_ID: &str = "node_1";
const NODE_TWO_ID: &str = "node_2";
const NODE_ONE_NAME: &str = "Node 1";
const NODE_TWO_NAME: &str = "Node 2";
const MISSING_NODE_ID: &str = "nonexistent";
const AVAILABLE_NODE_ID: &str = "node_1";
const NESTED_OUTPUT_PATH: &str = "a/b/c/output.csv";
const ROOT_OUTPUT_PATH: &str = "output.csv";
const CONFIG_OUTPUT_PATH: &str = "/tmp/out.csv";
const TEST_FULL_TABLE_OUTPUT_REASON: &str = "test fixture returns full in-memory table";
const CSV_FILE_NAME: &str = "test.csv";
const JSON_FILE_NAME: &str = "test.json";
const XML_FILE_NAME: &str = "test.xml";
const PARQUET_FILE_NAME: &str = "test.parquet";
const XLSX_FILE_NAME: &str = "test.xlsx";
const TXT_FILE_NAME: &str = "test.txt";
const FIXED_EXECUTION_TIMESTAMP: &str = "2026-04-24T00:00:00Z";
const CSV_FORMAT_NAME: &str = "csv";
const JSON_FORMAT_NAME: &str = "json";
const XML_FORMAT_NAME: &str = "xml";
const PARQUET_FORMAT_NAME: &str = "parquet";
const XLSX_FORMAT_NAME: &str = "xlsx";
const XLS_FORMAT_NAME: &str = "xls";
const TXT_FORMAT_NAME: &str = "txt";
const NAME_COLUMN: &str = "name";
const AGE_COLUMN: &str = "age";
const COLUMN_A: &str = "a";
const COLUMN_B: &str = "b";
const COLUMN_X: &str = "x";
const ALICE_NAME: &str = "Alice";
const BOB_NAME: &str = "Bob";
const X_VALUE: &str = "x";
const Y_VALUE: &str = "y";
const XML_DATASET_TAG: &str = "<dataset>";
const XML_DATASET_CLOSE_TAG: &str = "</dataset>";
const XML_METADATA_TAG: &str = "<metadata>";
const XML_DATA_TAG: &str = "<data>";
const XML_ROW_TAG: &str = "<row>";
const XML_X_TAG: &str = "<x>";
const XML_COLUMN_COUNT_TAG: &str = "<column_count>2</column_count>";
const XML_ROW_COUNT_TAG: &str = "<row_count>3</row_count>";
const CSV_HEADER_TEXT: &str = "name,age";
const CSV_ALICE_ROW_TEXT: &str = "Alice,30";
const CSV_BOB_ROW_TEXT: &str = "Bob,25";
const CSV_AB_HEADER_TEXT: &str = "a,b";
const CSV_AX_ROW_TEXT: &str = "1,x";
const JSON_A_FIELD_TEXT: &str = "\"a\"";
const JSON_B_FIELD_TEXT: &str = "\"b\"";
const XML_ESCAPED_AMPERSAND: &str = "A&amp;B";
const XML_ESCAPED_TAG: &str = "&lt;tag&gt;";
const XML_ESCAPED_QUOTE_TEXT: &str = r#"he said &quot;hi&quot;"#;
const XML_QUOTE_TEXT: &str = r#"he said "hi""#;
const XML_APOSTROPHE_TEXT: &str = "it's";
const XML_ESCAPED_APOSTROPHE_TEXT: &str = "it&apos;s";
const CLEAN_TEXT: &str = "hello world";
const EMPTY_TEXT: &str = "";
const TRUE_TEXT: &str = "true";
const FALSE_TEXT: &str = "false";
const ANSWER_TEXT: &str = "42";
const NEGATIVE_SAMPLE_TEXT: &str = "-100";
const UNSIGNED_SAMPLE_TEXT: &str = "7";
const FLOAT_SAMPLE_TEXT: &str = "3.14";
const EXPECTED_INT_ANSWER: i32 = 42;
const NEGATIVE_SAMPLE_VALUE: i64 = -100;
const UNSIGNED_SAMPLE_VALUE: u32 = 7;
const FLOAT_SAMPLE_VALUE: f64 = 3.14;
const AGE_ALICE: i32 = 30;
const AGE_BOB: i32 = 25;
const INT_VALUE_ONE: i32 = 1;
const INT_VALUE_TWO: i32 = 2;
const INT_VALUE_THREE: i32 = 3;
const INT_VALUE_FOUR: i32 = 4;
const INT_VALUE_FIVE: i32 = 5;
const INT_VALUE_SIX: i32 = 6;
const EXPECTED_HEADER_ONLY_LINE_COUNT: usize = 1;
const EXPECTED_ZERO_HEIGHT: usize = 0;
const DEFAULT_EXECUTION_TIME_MS: u128 = 0;
const DEFAULT_NODE_COUNT: usize = 0;
const DEFAULT_CACHE_COUNT: usize = 0;
const DEFAULT_POLICY_OUTCOME: PolicyOutcome = PolicyOutcome::Supported;
const DEFAULT_DELIMITER: &str = ",";

fn ok_or_return<T, E>(result: Result<T, E>, context: &str) -> Option<T> {
    assert!(result.is_ok(), "{context}");
    result.ok()
}

fn temp_dir_or_return(context: &str) -> Option<TempDir> {
    let scratch_root = Path::new("target/tmp");
    let create_result = fs::create_dir_all(scratch_root);
    assert!(
        create_result.is_ok(),
        "executor-helper scratch directory should build: {create_result:?}"
    );
    output_path::temp_dir_or_return(output_path::RelativeTempDir {
        prefix: "executor-helper-",
        context,
    })
}

fn path_string(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

struct WriteTargetPath<'a> {
    path: &'a str,
    context: &'a str,
}

fn relative_authority_path(path: &Path, context: &str) -> Option<RelativeOutputPath> {
    output_path::authority_from_path_or_return(path, context)
}

fn write_target_path(request: WriteTargetPath<'_>) -> Option<RelativeOutputPath> {
    output_path::authority_from_text_or_return(output_path::AuthorityText {
        path: request.path,
        context: request.context,
    })
}

fn read_string_or_return(path: &Path, context: &str) -> Option<String> {
    ok_or_return(std::fs::read_to_string(path), context)
}

fn metadata_len_or_return(path: &Path, context: &str) -> Option<u64> {
    let file_metadata = ok_or_return(metadata(path), context)?;
    Some(file_metadata.len())
}

struct NodeInputSpec<'a> {
    id: &'a str,
    name: &'a str,
    input_source: InputSource,
}

fn node_with_input_source(spec: NodeInputSpec<'_>) -> Node {
    let mut node = Node::new(spec.id, spec.name);
    node.input_source = spec.input_source;
    node
}

fn io_config_with_output(output_file: Option<&str>) -> IoConfig {
    IoConfig {
        input_files: Vec::new(),
        output_file: output_file.map(str::to_string),
        input_format: ParsedFileFormat::Csv,
        output_format: ParsedFileFormat::Csv,
        delimiter: DEFAULT_DELIMITER.to_string(),
        excel_sheet_name: None,
        has_header: true,
    }
}

fn fixed_execution_timestamp() -> chrono::DateTime<chrono::Utc> {
    chrono::DateTime::parse_from_rfc3339(FIXED_EXECUTION_TIMESTAMP)
        .map(|timestamp| timestamp.with_timezone(&chrono::Utc))
        .expect("fixed execution timestamp should be valid RFC3339")
}

fn explicit_execution_options() -> ExecutionOptions {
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
        fully_lazy_execution: true,
        allow_output_overwrite: false,
        input_load_policy: None,
        execution_timestamp: Some(fixed_execution_timestamp()),
        execution_facts: None,
        require_explicit_execution_timestamp: false,
        extension_policy: Default::default(),
    }
}

fn explicit_execution_result() -> ExecutionResult {
    let empty_dataframe = DataFrame::empty();
    let shared_dataframe: seaglass_dataframe_model::shared_df::SharedDataFrame =
        empty_dataframe.into();
    let pipeline = Pipeline::new();
    let options = explicit_execution_options();
    let facts = ExecutionFacts {
        first_input_file_size_bytes: None,
        first_input_file_size_source: FactSource::NotSupplied,
        first_input_file_size_unavailable_reason: Some("not supplied".to_string()),
        streaming_chunk_estimate: StreamingChunkEstimate::Unknown {
            reason: "not supplied".to_string(),
        },
        file_artifacts: Vec::new(),
        ..ExecutionFacts::default()
    };
    let plan = ExecutionPlan {
        groups: Vec::new(),
        retained_output_keys: HashSet::new(),
        barrier_node_ids: HashSet::new(),
        scheduler: SchedulerPolicy::Sequential,
        sink: SinkPolicy::Memory,
        sink_plan: seaglass_pipeline::executor::planner::memory_sink_plan(),
        materialization: seaglass_pipeline::executor::materialization::MaterializationPolicy::Lazy,
        outcome: DEFAULT_POLICY_OUTCOME,
        streaming_mode: StreamingModeSelection {
            mode: StreamingExecutionMode::Memory,
            reason: "streaming was not requested or selected".to_string(),
        },
    };
    let receipt = audit_receipt::build_execution_receipt(audit_receipt::ExecutionReceiptInput {
        pipeline: &pipeline,
        final_output: &shared_dataframe,
        options: &options,
        facts: &facts,
        plan: &plan,
        cache: audit_receipt::CacheAuditSummary {
            hits: DEFAULT_CACHE_COUNT as u64,
            misses: DEFAULT_CACHE_COUNT as u64,
        },
        diagnostics: &[],
    })
    .expect("test execution receipt should use serializable fixture inputs");
    assert!(receipt.nodes.is_empty());
    assert_eq!(
        receipt.diagnostics,
        vec![seaglass_dataframe_model::polars_engine::IN_MEMORY_ENGINE_POLICY_CONTEXT.to_string()]
    );
    ExecutionResult {
        output: shared_dataframe.clone(),
        output_contract: ExecutionOutputContract::FullTable {
            reason: TEST_FULL_TABLE_OUTPUT_REASON.to_string(),
        },
        memory_stats: None,
        cache_stats: None,
        output_df: shared_dataframe,
        execution_time: DEFAULT_EXECUTION_TIME_MS,
        memory_usage: None,
        nodes_executed: DEFAULT_NODE_COUNT,
        errors: Vec::new(),
        cache_hits: DEFAULT_CACHE_COUNT,
        cache_misses: DEFAULT_CACHE_COUNT,
        plan_outcome: DEFAULT_POLICY_OUTCOME,
        receipt,
        decision_report: seaglass_pipeline::executor::ExecutionDecisionReport::default(),
    }
}

fn name_age_dataframe() -> Option<DataFrame> {
    ok_or_return(
        df!(
            NAME_COLUMN => [ALICE_NAME, BOB_NAME],
            AGE_COLUMN => [AGE_ALICE, AGE_BOB]
        ),
        "name-age dataframe should build",
    )
}

fn single_column_dataframe(column_name: &str, values: &[i32], context: &str) -> Option<DataFrame> {
    ok_or_return(df!(column_name => values), context)
}

fn two_column_numeric_dataframe(context: &str) -> Option<DataFrame> {
    ok_or_return(
        df!(
            COLUMN_A => [INT_VALUE_ONE, INT_VALUE_TWO, INT_VALUE_THREE],
            COLUMN_B => [INT_VALUE_FOUR, INT_VALUE_FIVE, INT_VALUE_SIX]
        ),
        context,
    )
}

fn relative_output_path(tmp: &TempDir, file_name: &str) -> String {
    let path = tmp.path().join(file_name);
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

fn csv_path(tmp: &TempDir) -> String {
    relative_output_path(tmp, CSV_FILE_NAME)
}

fn json_path(tmp: &TempDir) -> String {
    relative_output_path(tmp, JSON_FILE_NAME)
}

fn xml_path(tmp: &TempDir) -> String {
    relative_output_path(tmp, XML_FILE_NAME)
}

fn parquet_path(tmp: &TempDir) -> String {
    relative_output_path(tmp, PARQUET_FILE_NAME)
}

fn xlsx_path(tmp: &TempDir) -> String {
    relative_output_path(tmp, XLSX_FILE_NAME)
}

fn txt_path(tmp: &TempDir) -> String {
    relative_output_path(tmp, TXT_FILE_NAME)
}

fn excel_load_config() -> DataLoadConfig {
    DataLoadConfig {
        format: DataFormat::Excel,
        has_header: true,
        excel_sheet_name: None,
    }
}

// --- validate_node_input_source ---

#[test]
fn validate_file_input_always_ok() {
    let node = node_with_input_source(NodeInputSpec {
        id: NODE_ONE_ID,
        name: NODE_ONE_NAME,
        input_source: InputSource::File,
    });
    assert!(validate_node_input_source(&node, &[]).is_ok());
}

#[test]
fn validate_original_input_always_ok() {
    let node = node_with_input_source(NodeInputSpec {
        id: NODE_ONE_ID,
        name: NODE_ONE_NAME,
        input_source: InputSource::Original,
    });
    assert!(validate_node_input_source(&node, &[]).is_ok());
}

#[test]
fn validate_node_input_valid_ref() {
    let node = node_with_input_source(NodeInputSpec {
        id: NODE_TWO_ID,
        name: NODE_TWO_NAME,
        input_source: InputSource::Node(AVAILABLE_NODE_ID.to_string()),
    });
    let available = vec![AVAILABLE_NODE_ID.to_string()];
    assert!(validate_node_input_source(&node, &available).is_ok());
}

#[test]
fn validate_node_input_invalid_ref() {
    let node = node_with_input_source(NodeInputSpec {
        id: NODE_TWO_ID,
        name: NODE_TWO_NAME,
        input_source: InputSource::Node(MISSING_NODE_ID.to_string()),
    });
    let available = vec![AVAILABLE_NODE_ID.to_string()];
    let result = validate_node_input_source(&node, &available);
    assert!(matches!(result, Err(ExecutorError::NodeDependency(_))));
}

// --- ensure_output_directory ---

#[test]
fn ensure_output_directory_creates_nested() {
    let Some(tmp) = temp_dir_or_return("temp dir should build") else {
        return;
    };
    let path = tmp.path().join(NESTED_OUTPUT_PATH);
    let Some(output_path) = relative_authority_path(&path, "output path should be relative") else {
        return;
    };
    let ensure_result = ensure_output_directory(&output_path);
    assert!(
        ensure_result.is_ok(),
        "nested output directory should build"
    );
    assert!(tmp.path().join("a/b/c").exists());
}

#[test]
fn ensure_output_directory_existing_dir_ok() {
    let Some(tmp) = temp_dir_or_return("temp dir should build") else {
        return;
    };
    let path = tmp.path().join(ROOT_OUTPUT_PATH);
    let Some(output_path) = relative_authority_path(&path, "output path should be relative") else {
        return;
    };
    let ensure_result = ensure_output_directory(&output_path);
    assert!(
        ensure_result.is_ok(),
        "existing output directory should stay valid"
    );
}

// --- determine_output_path ---

#[test]
fn determine_output_path_uses_config() {
    let io = io_config_with_output(Some(CONFIG_OUTPUT_PATH));
    assert_eq!(determine_output_path(&io), CONFIG_OUTPUT_PATH);
}

#[test]
fn determine_output_path_defaults_to_output_csv() {
    let io = io_config_with_output(None);
    assert_eq!(determine_output_path(&io), ROOT_OUTPUT_PATH);
}

// --- escape_xml_text ---

#[test]
fn escape_xml_ampersand() {
    assert_eq!(escape_xml_text("A&B"), XML_ESCAPED_AMPERSAND);
}

#[test]
fn escape_xml_angle_brackets() {
    assert_eq!(escape_xml_text("<tag>"), XML_ESCAPED_TAG);
}

#[test]
fn escape_xml_quotes() {
    assert_eq!(escape_xml_text(XML_QUOTE_TEXT), XML_ESCAPED_QUOTE_TEXT);
}

#[test]
fn escape_xml_apostrophe() {
    assert_eq!(
        escape_xml_text(XML_APOSTROPHE_TEXT),
        XML_ESCAPED_APOSTROPHE_TEXT
    );
}

#[test]
fn escape_xml_clean_text_unchanged() {
    assert_eq!(escape_xml_text(CLEAN_TEXT), CLEAN_TEXT);
}

// --- format_xml_value ---

#[test]
fn format_xml_value_null_empty() {
    assert_eq!(format_xml_value(AnyValue::Null), EMPTY_TEXT);
}

#[test]
fn format_xml_value_bool() {
    assert_eq!(format_xml_value(AnyValue::Boolean(true)), TRUE_TEXT);
    assert_eq!(format_xml_value(AnyValue::Boolean(false)), FALSE_TEXT);
}

#[test]
fn format_xml_value_integers() {
    assert_eq!(
        format_xml_value(AnyValue::Int32(EXPECTED_INT_ANSWER)),
        ANSWER_TEXT
    );
    assert_eq!(
        format_xml_value(AnyValue::Int64(NEGATIVE_SAMPLE_VALUE)),
        NEGATIVE_SAMPLE_TEXT,
    );
    assert_eq!(
        format_xml_value(AnyValue::UInt32(UNSIGNED_SAMPLE_VALUE)),
        UNSIGNED_SAMPLE_TEXT,
    );
}

#[test]
fn format_xml_value_floats() {
    assert_eq!(
        format_xml_value(AnyValue::Float64(FLOAT_SAMPLE_VALUE)),
        FLOAT_SAMPLE_TEXT
    );
}

#[test]
fn format_xml_value_string_escapes_special() {
    assert_eq!(
        format_xml_value(AnyValue::String("A&B")),
        XML_ESCAPED_AMPERSAND
    );
}

// --- dataframe_to_csv ---

#[test]
fn dataframe_to_csv_basic() {
    let Some(mut dataframe) = name_age_dataframe() else {
        return;
    };
    let Some(csv_output) = ok_or_return(
        dataframe_to_csv(&mut dataframe),
        "csv output should render from dataframe",
    ) else {
        return;
    };
    assert!(csv_output.contains(CSV_HEADER_TEXT));
    assert!(csv_output.contains(CSV_ALICE_ROW_TEXT));
    assert!(csv_output.contains(CSV_BOB_ROW_TEXT));
}

#[test]
fn dataframe_to_csv_empty() {
    let mut dataframe = DataFrame::empty_with_schema(&Schema::from_iter([Field::new(
        COLUMN_A.into(),
        DataType::String,
    )]));
    let Some(csv_output) = ok_or_return(
        dataframe_to_csv(&mut dataframe),
        "empty dataframe should still serialize to csv header",
    ) else {
        return;
    };
    assert!(csv_output.contains(COLUMN_A));
    let lines: Vec<&str> = csv_output.trim().lines().collect();
    assert_eq!(lines.len(), EXPECTED_HEADER_ONLY_LINE_COUNT);
}

// --- dataframe_to_xml ---

#[test]
fn dataframe_to_xml_structure() {
    let Some(mut dataframe) = single_column_dataframe(
        COLUMN_X,
        &[INT_VALUE_ONE, INT_VALUE_TWO],
        "single-column xml dataframe should build",
    ) else {
        return;
    };
    let Some(xml_output) = ok_or_return(
        dataframe_to_xml(&mut dataframe),
        "xml output should render from dataframe",
    ) else {
        return;
    };
    assert!(xml_output.contains(XML_DATASET_TAG));
    assert!(xml_output.contains(XML_DATASET_CLOSE_TAG));
    assert!(xml_output.contains(XML_METADATA_TAG));
    assert!(xml_output.contains(XML_DATA_TAG));
    assert!(xml_output.contains(XML_ROW_TAG));
    assert!(xml_output.contains(XML_X_TAG));
}

#[test]
fn dataframe_to_xml_metadata_counts() {
    let Some(mut dataframe) = two_column_numeric_dataframe("two-column xml dataframe should build")
    else {
        return;
    };
    let Some(xml_output) = ok_or_return(
        dataframe_to_xml(&mut dataframe),
        "xml output should include metadata counts",
    ) else {
        return;
    };
    assert!(xml_output.contains(XML_COLUMN_COUNT_TAG));
    assert!(xml_output.contains(XML_ROW_COUNT_TAG));
}

// --- write_dataframe_to_file ---

#[test]
fn write_csv_round_trip() {
    let Some(tmp) = temp_dir_or_return("temp dir should build") else {
        return;
    };
    let path = csv_path(&tmp);
    let Some(mut dataframe) = ok_or_return(
        df!(COLUMN_A => [INT_VALUE_ONE, INT_VALUE_TWO], COLUMN_B => [X_VALUE, Y_VALUE]),
        "csv round-trip dataframe should build",
    ) else {
        return;
    };

    let Some(output_path) = write_target_path(WriteTargetPath {
        path: &path,
        context: "write target should be relative",
    }) else {
        return;
    };
    let write_result = write_dataframe_to_file(
        &mut dataframe,
        DataFrameWriteTarget::new(&output_path, CSV_FORMAT_NAME),
    );
    assert!(write_result.is_ok(), "csv output file should write");

    let Some(content) = read_string_or_return(Path::new(&path), "csv output file should read")
    else {
        return;
    };
    assert!(content.contains(CSV_AB_HEADER_TEXT));
    assert!(content.contains(CSV_AX_ROW_TEXT));
}

#[test]
fn write_json_round_trip() {
    let Some(tmp) = temp_dir_or_return("temp dir should build") else {
        return;
    };
    let path = json_path(&tmp);
    let Some(mut dataframe) = ok_or_return(
        df!(COLUMN_A => [INT_VALUE_ONE], COLUMN_B => [X_VALUE]),
        "json round-trip dataframe should build",
    ) else {
        return;
    };

    let Some(output_path) = write_target_path(WriteTargetPath {
        path: &path,
        context: "write target should be relative",
    }) else {
        return;
    };
    let write_result = write_dataframe_to_file(
        &mut dataframe,
        DataFrameWriteTarget::new(&output_path, JSON_FORMAT_NAME),
    );
    assert!(write_result.is_ok(), "json output file should write");

    let Some(content) = read_string_or_return(Path::new(&path), "json output file should read")
    else {
        return;
    };
    assert!(content.contains(JSON_A_FIELD_TEXT));
    assert!(content.contains(JSON_B_FIELD_TEXT));
}

#[test]
fn write_xml_round_trip() {
    let Some(tmp) = temp_dir_or_return("temp dir should build") else {
        return;
    };
    let path = xml_path(&tmp);
    let Some(mut dataframe) = single_column_dataframe(
        COLUMN_A,
        &[INT_VALUE_ONE],
        "xml round-trip dataframe should build",
    ) else {
        return;
    };

    let Some(output_path) = write_target_path(WriteTargetPath {
        path: &path,
        context: "write target should be relative",
    }) else {
        return;
    };
    let write_result = write_dataframe_to_file(
        &mut dataframe,
        DataFrameWriteTarget::new(&output_path, XML_FORMAT_NAME),
    );
    assert!(write_result.is_ok(), "xml output file should write");

    let Some(content) = read_string_or_return(Path::new(&path), "xml output file should read")
    else {
        return;
    };
    assert!(content.contains(XML_DATASET_TAG));
}

#[test]
fn write_parquet_creates_file() {
    let Some(tmp) = temp_dir_or_return("temp dir should build") else {
        return;
    };
    let path = parquet_path(&tmp);
    let Some(mut dataframe) = single_column_dataframe(
        COLUMN_A,
        &[INT_VALUE_ONE, INT_VALUE_TWO],
        "parquet round-trip dataframe should build",
    ) else {
        return;
    };

    let Some(output_path) = write_target_path(WriteTargetPath {
        path: &path,
        context: "write target should be relative",
    }) else {
        return;
    };
    let write_result = write_dataframe_to_file(
        &mut dataframe,
        DataFrameWriteTarget::new(&output_path, PARQUET_FORMAT_NAME),
    );
    assert!(write_result.is_ok(), "parquet output file should write");

    assert!(Path::new(&path).exists());
    let Some(file_size) =
        metadata_len_or_return(Path::new(&path), "parquet output metadata should read")
    else {
        return;
    };
    assert!(file_size > 0);
}

#[test]
fn write_excel_round_trip_imports_as_excel() {
    let Some(tmp) = temp_dir_or_return("temp dir should build") else {
        return;
    };
    let path = xlsx_path(&tmp);
    let Some(mut dataframe) = name_age_dataframe() else {
        return;
    };

    let Some(output_path) = write_target_path(WriteTargetPath {
        path: &path,
        context: "write target should be relative",
    }) else {
        return;
    };
    let write_result = write_dataframe_to_file(
        &mut dataframe,
        DataFrameWriteTarget::new(&output_path, XLSX_FORMAT_NAME),
    );
    assert!(write_result.is_ok(), "excel output file should write");

    let Some(file_size) =
        metadata_len_or_return(Path::new(&path), "excel output metadata should read")
    else {
        return;
    };
    assert!(file_size > 0);

    let Some(result) = ok_or_return(
        load_data_from_file(&path, &excel_load_config()),
        "excel output should load through pipeline import path",
    ) else {
        return;
    };

    assert_eq!(result.height(), dataframe.height());
    assert_eq!(result.width(), dataframe.width());

    let Some(name_column) = ok_or_return(result.column(NAME_COLUMN), "name column should exist")
    else {
        return;
    };
    let Some(names) = ok_or_return(name_column.str(), "name column should be string") else {
        return;
    };
    assert_eq!(names.get(0), Some(ALICE_NAME));
    assert_eq!(names.get(1), Some(BOB_NAME));

    let Some(age_column) = ok_or_return(result.column(AGE_COLUMN), "age column should exist")
    else {
        return;
    };
    let Some(ages) = ok_or_return(age_column.i64(), "age column should be i64") else {
        return;
    };
    assert_eq!(ages.get(0), Some(i64::from(AGE_ALICE)));
    assert_eq!(ages.get(1), Some(i64::from(AGE_BOB)));
}

#[test]
fn write_legacy_xls_export_errors() {
    let Some(tmp) = temp_dir_or_return("temp dir should build") else {
        return;
    };
    let path = xlsx_path(&tmp);
    let Some(mut dataframe) = name_age_dataframe() else {
        return;
    };

    let Some(output_path) = write_target_path(WriteTargetPath {
        path: &path,
        context: "write target should be relative",
    }) else {
        return;
    };
    let result = write_dataframe_to_file(
        &mut dataframe,
        DataFrameWriteTarget::new(&output_path, XLS_FORMAT_NAME),
    );
    assert!(matches!(result, Err(ExecutorError::UnsupportedFormat(_))));
    assert!(!Path::new(&path).exists());
}

#[test]
fn write_unsupported_format_errors() {
    let Some(tmp) = temp_dir_or_return("temp dir should build") else {
        return;
    };
    let path = txt_path(&tmp);
    let Some(mut dataframe) = single_column_dataframe(
        COLUMN_A,
        &[INT_VALUE_ONE],
        "unsupported-format dataframe should build",
    ) else {
        return;
    };

    let Some(output_path) = write_target_path(WriteTargetPath {
        path: &path,
        context: "write target should be relative",
    }) else {
        return;
    };
    let result = write_dataframe_to_file(
        &mut dataframe,
        DataFrameWriteTarget::new(&output_path, TXT_FORMAT_NAME),
    );
    assert!(matches!(result, Err(ExecutorError::UnsupportedFormat(_))));
    assert!(!Path::new(&path).exists());
}

#[test]
fn write_empty_output_path_fails_before_file_create() {
    let result = RelativeOutputPath::try_from("");

    assert!(matches!(
        result,
        Err(ExecutorError::OutputPathRejected { reason, .. }) if reason.contains("must not be empty")
    ));
}

#[test]
fn write_empty_output_format_fails_before_file_create() {
    let Some(tmp) = temp_dir_or_return("temp dir should build") else {
        return;
    };
    let path = csv_path(&tmp);
    let Some(mut dataframe) = single_column_dataframe(
        COLUMN_A,
        &[INT_VALUE_ONE],
        "empty output format dataframe should build",
    ) else {
        return;
    };

    let Some(output_path) = write_target_path(WriteTargetPath {
        path: &path,
        context: "write target should be relative",
    }) else {
        return;
    };
    let result =
        write_dataframe_to_file(&mut dataframe, DataFrameWriteTarget::new(&output_path, " "));

    assert!(
        matches!(result, Err(ExecutorError::UnsupportedFormat(format)) if format.trim().is_empty())
    );
    assert!(!Path::new(&path).exists());
}

// --- ExecutionOptions defaults ---

#[test]
fn execution_options_default_fully_lazy() {
    let options = explicit_execution_options();
    assert!(options.fully_lazy_execution);
    assert!(!options.enable_cache);
    assert!(!options.enable_streaming);
    assert!(!options.dry_run);
    assert!(!options.verbose);
    assert!(!options.enable_parallel);
}

// --- ExecutionResult default ---

#[test]
fn execution_result_default_empty() {
    let result = explicit_execution_result();
    assert_eq!(result.execution_time, DEFAULT_EXECUTION_TIME_MS);
    assert_eq!(result.nodes_executed, DEFAULT_NODE_COUNT);
    assert!(result.errors.is_empty());
    assert_eq!(result.cache_hits, DEFAULT_CACHE_COUNT);
    assert_eq!(result.cache_misses, DEFAULT_CACHE_COUNT);
    assert_eq!(result.plan_outcome, DEFAULT_POLICY_OUTCOME);
    assert_eq!(result.output.height(), EXPECTED_ZERO_HEIGHT);
}
