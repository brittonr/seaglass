#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use std::collections::HashMap;
use std::fs::{self, File};
use std::path::Path;

use polars::prelude::*;
use tempfile::TempDir;

use seaglass_dataframe_model::shared_df::IntoSharedDataFrame;
use seaglass_pipeline::executor::{execute_pipeline_with_options, ExecutionOptions};
use seaglass_pipeline::parallel::ParallelConfig;
use seaglass_pipeline::streaming::StreamingConfig;
use seaglass_types::parsed::{ParsedFileFormat, TransformationType};
use seaglass_types::pipeline::config::IoConfig;
use seaglass_types::pipeline::input_source::InputSource;
use seaglass_types::pipeline::transformation::OutputMode;
use seaglass_types::pipeline::{Node, Pipeline, Transformation, Validation};
use seaglass_types::validation::ValidationMode;

const MAX_PARALLEL_THREADS: u32 = 2;
const MIN_NODES_FOR_PARALLEL: u32 = 1;
const STREAMING_CHUNK_SIZE: u32 = 2;
const STREAMING_THRESHOLD_MB: u64 = 0;
const STREAMING_MAX_CHUNK_MEMORY_MB: u64 = 16;
const DEFAULT_TRANSFORM_INDEX: u32 = 0;
const DEFAULT_VALIDATION_INDEX: u32 = 0;
const JOIN_ROW_COUNT: usize = 3;
const SPLIT_ROW_COUNT: usize = 4;
const SMALL_PIPELINE_ROW_COUNT: usize = 4;
const FIRST_ID: i64 = 1;
const SECOND_ID: i64 = 2;
const THIRD_ID: i64 = 3;
const FOURTH_ID: i64 = 4;
const ADULT_AGE: i64 = 30;
const TEEN_AGE: i64 = 17;
const YOUNG_ADULT_AGE: i64 = 25;
const MINOR_AGE: i64 = 15;
const NODE_LEFT_ID: &str = "node_left";
const NODE_RIGHT_ID: &str = "node_right";
const NODE_JOIN_ID: &str = "node_join";
const NODE_SPLIT_ID: &str = "node_split";
const NODE_MATCHED_ID: &str = "node_matched";
const NODE_UNMATCHED_ID: &str = "node_unmatched";
const NODE_UPPER_ID: &str = "node_upper";
const NODE_FILTER_ID: &str = "node_filter";
const NODE_VALIDATE_ID: &str = "node_validate";
const LEFT_NAME: &str = "Left";
const RIGHT_NAME: &str = "Right";
const JOIN_NAME: &str = "Join";
const SPLIT_NAME: &str = "Split";
const MATCHED_NAME: &str = "Matched";
const UNMATCHED_NAME: &str = "Unmatched";
const UPPER_NAME: &str = "Upper";
const FILTER_NAME: &str = "Filter";
const VALIDATE_NAME: &str = "Validate";
const ID_COLUMN: &str = "id";
const NAME_COLUMN: &str = "name";
const AGE_COLUMN: &str = "age";
const ALICE_NAME: &str = "alice";
const BOB_NAME: &str = "bob";
const CAROL_NAME: &str = "carol";
const DAVE_NAME: &str = "dave";
const JOIN_TYPE_KEY: &str = "join_type";
const LEFT_ON_KEY: &str = "left_on";
const RIGHT_ON_KEY: &str = "right_on";
const SUFFIX_KEY: &str = "suffix";
const CONDITION_KEY: &str = "condition";
const WHERE_CLAUSE_KEY: &str = "where_clause";
const INNER_JOIN_VALUE: &str = "inner";
const JOIN_KEY_VALUE: &str = r#"["id"]"#;
const JOIN_SUFFIX_VALUE: &str = "_right";
const SPLIT_CONDITION: &str = "age >= 18";
const VALIDATION_EXPRESSION: &str = "age > 40";
const VALIDATION_NAME: &str = "rule";
const VALIDATION_SEVERITY: &str = "error";
const VALIDATION_ERROR_MESSAGE: &str = "validation failed";
const OUTPUT_FILE_NAME: &str = "stream.csv";
const CSV_DELIMITER: &str = ",";
const STREAMING_JOIN_REJECTION_FRAGMENT: &str = "join_source semantics";
const STREAMING_SPLIT_REJECTION_FRAGMENT: &str = "ConditionalSplit unmatched routing";
const STREAMING_SQL_REJECTION_FRAGMENT: &str = "additional table dependency semantics";
const SQL_TABLE_NAME_KEY: &str = "table_name";
const SQL_QUERY_KEY: &str = "query";
const SQL_ADDITIONAL_TABLES_KEY: &str = "additional_tables";
const SQL_INPUT_TABLE: &str = "input";
const SQL_INPUT_QUERY: &str = "SELECT * FROM input";
const SQL_ADDITIONAL_TABLE_REF: &str = "{\"ref\":\"node_upper\"}";
const NODE_SQL_ID: &str = "node_sql";
const SQL_NAME: &str = "SQL";
type FrameSignature = Vec<(String, Vec<String>)>;

struct TransformationSpec<'a> {
    type_name: TransformationType,
    column: &'a str,
    description: &'a str,
    params: Option<HashMap<String, String>>,
}

struct NodeSpec<'a> {
    id: &'a str,
    name: &'a str,
    source: InputSource,
}

#[derive(Clone, Copy)]
struct NodeLookup<'a> {
    node_id: &'a str,
    context: &'a str,
}

const SEQ_SPLIT_UNMATCHED_LOOKUP: NodeLookup<'static> = NodeLookup {
    node_id: NODE_SPLIT_ID,
    context: "sequential split node should expose unmatched dataframe",
};
const PAR_SPLIT_UNMATCHED_LOOKUP: NodeLookup<'static> = NodeLookup {
    node_id: NODE_SPLIT_ID,
    context: "parallel split node should expose unmatched dataframe",
};
const SEQ_MATCHED_LOOKUP: NodeLookup<'static> = NodeLookup {
    node_id: NODE_MATCHED_ID,
    context: "sequential matched node should exist",
};
const PAR_MATCHED_LOOKUP: NodeLookup<'static> = NodeLookup {
    node_id: NODE_MATCHED_ID,
    context: "parallel matched node should exist",
};

#[derive(Clone, Copy)]
struct OutputRead<'a> {
    path: &'a str,
    context: &'a str,
}

#[derive(Clone, Copy)]
struct ExecutionContexts<'a> {
    execution: &'a str,
    signature: &'a str,
}

fn ok_or_return<T, E: std::fmt::Debug>(result: Result<T, E>, context: &str) -> Option<T> {
    assert!(result.is_ok(), "{context}: {:?}", result.as_ref().err());
    result.ok()
}

fn some_or_return<T>(value: Option<T>, context: &str) -> Option<T> {
    assert!(value.is_some(), "{context}");
    value
}

fn temp_dir_or_return(context: &str) -> Option<TempDir> {
    let scratch_root = Path::new("target/tmp");
    let create_result = fs::create_dir_all(scratch_root);
    assert!(
        create_result.is_ok(),
        "policy-parity scratch directory should build: {create_result:?}"
    );
    ok_or_return(tempfile::Builder::new().tempdir_in(scratch_root), context)
}

fn path_string(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn relative_output_path(dir: &TempDir, file_name: &str) -> String {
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

fn base_execution_options() -> ExecutionOptions {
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

fn eager_options() -> ExecutionOptions {
    base_execution_options()
}

fn parallel_options() -> ExecutionOptions {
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
        enable_parallel: true,
        parallel_config: Some(ParallelConfig {
            enabled: true,
            max_threads: Some(MAX_PARALLEL_THREADS),
            min_nodes_for_parallel: MIN_NODES_FOR_PARALLEL,
            work_stealing: true,
        }),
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

fn explicit_streaming_options() -> ExecutionOptions {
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

fn row_value_text(column: &Column, row_index: usize, context: &str) -> Option<String> {
    let value = ok_or_return(column.get(row_index), context)?;
    Some(value.to_string())
}

fn column_signature(column: &Column, row_count: usize, context: &str) -> Option<Vec<String>> {
    let mut values = Vec::with_capacity(row_count);
    for row_index in 0..row_count {
        let text = row_value_text(column, row_index, context)?;
        values.push(text);
    }
    Some(values)
}

fn frame_signature(dataframe: &DataFrame, context: &str) -> Option<FrameSignature> {
    let mut signature = Vec::with_capacity(dataframe.width());
    for column in dataframe.columns() {
        let values = column_signature(column, dataframe.height(), context)?;
        signature.push((column.name().to_string(), values));
    }
    Some(signature)
}

fn base_transformation(spec: TransformationSpec<'_>) -> Transformation {
    Transformation {
        type_name: spec.type_name,
        column: spec.column.to_string(),
        description: spec.description.to_string(),
        enabled: true,
        params: spec.params,
        where_clause: None,
        validate: None,
        output_mode: OutputMode::Replace,
        index: DEFAULT_TRANSFORM_INDEX,
    }
}

fn join_transform() -> Transformation {
    let mut params = HashMap::with_capacity(4);
    params.insert(JOIN_TYPE_KEY.to_string(), INNER_JOIN_VALUE.to_string());
    params.insert(LEFT_ON_KEY.to_string(), JOIN_KEY_VALUE.to_string());
    params.insert(RIGHT_ON_KEY.to_string(), JOIN_KEY_VALUE.to_string());
    params.insert(SUFFIX_KEY.to_string(), JOIN_SUFFIX_VALUE.to_string());
    base_transformation(TransformationSpec {
        type_name: TransformationType::Join,
        column: "",
        description: "Policy parity join transform",
        params: Some(params),
    })
}

fn uppercase_transform(column: &str) -> Transformation {
    base_transformation(TransformationSpec {
        type_name: TransformationType::UpperCase,
        column,
        description: "Policy parity uppercase transform",
        params: None,
    })
}

fn filter_transform(condition: &str) -> Transformation {
    let mut params = HashMap::with_capacity(1);
    params.insert(CONDITION_KEY.to_string(), condition.to_string());
    base_transformation(TransformationSpec {
        type_name: TransformationType::Filter,
        column: "",
        description: "Policy parity filter transform",
        params: Some(params),
    })
}

fn conditional_split_transform(condition: &str) -> Transformation {
    let mut params = HashMap::with_capacity(1);
    params.insert(WHERE_CLAUSE_KEY.to_string(), condition.to_string());
    base_transformation(TransformationSpec {
        type_name: TransformationType::ConditionalSplit,
        column: "",
        description: "Policy parity conditional split transform",
        params: Some(params),
    })
}

fn validation_rule(expression: &str) -> Validation {
    Validation {
        name: VALIDATION_NAME.to_string(),
        description: None,
        expression: Some(expression.to_string()),
        column: Some(AGE_COLUMN.to_string()),
        severity: Some(VALIDATION_SEVERITY.to_string()),
        active: true,
        where_clause: None,
        enabled: true,
        error_message: VALIDATION_ERROR_MESSAGE.to_string(),
        mode: ValidationMode::Warn,
        index: DEFAULT_VALIDATION_INDEX,
        color: None,
        tags: Vec::new(),
    }
}

fn io_config_with_output(output_file: String) -> IoConfig {
    IoConfig {
        input: seaglass_kernel::pipeline::InputEndpoint::None,
        output: seaglass_kernel::pipeline::OutputEndpoint::File(output_file),
        input_format: ParsedFileFormat::Csv,
        output_format: ParsedFileFormat::Csv,
        delimiter: CSV_DELIMITER.to_string(),
        excel_sheet_name: None,
        has_header: true,
        parquet_options: None,
        ..Default::default()
    }
}

fn node_with_source(spec: NodeSpec<'_>) -> Node {
    let mut node = Node::new((spec.id).try_into().expect("valid fixture ID"), spec.name);
    node.input_source = spec.source;
    node
}

fn join_source_dataframe() -> Option<DataFrame> {
    ok_or_return(
        DataFrame::new(
            JOIN_ROW_COUNT,
            vec![
                Column::new(ID_COLUMN.into(), &[FIRST_ID, SECOND_ID, THIRD_ID]),
                Column::new(NAME_COLUMN.into(), &[ALICE_NAME, BOB_NAME, CAROL_NAME]),
            ],
        ),
        "join-source dataframe should build",
    )
}

fn split_source_dataframe() -> Option<DataFrame> {
    ok_or_return(
        DataFrame::new(
            SPLIT_ROW_COUNT,
            vec![
                Column::new(
                    NAME_COLUMN.into(),
                    &[ALICE_NAME, BOB_NAME, CAROL_NAME, DAVE_NAME],
                ),
                Column::new(
                    AGE_COLUMN.into(),
                    &[ADULT_AGE, TEEN_AGE, YOUNG_ADULT_AGE, MINOR_AGE],
                ),
            ],
        ),
        "split-source dataframe should build",
    )
}

fn streaming_source_dataframe() -> Option<DataFrame> {
    ok_or_return(
        DataFrame::new(
            SMALL_PIPELINE_ROW_COUNT,
            vec![
                Column::new(
                    ID_COLUMN.into(),
                    &[FIRST_ID, SECOND_ID, THIRD_ID, FOURTH_ID],
                ),
                Column::new(
                    NAME_COLUMN.into(),
                    &[ALICE_NAME, BOB_NAME, CAROL_NAME, DAVE_NAME],
                ),
                Column::new(
                    AGE_COLUMN.into(),
                    &[ADULT_AGE, TEEN_AGE, YOUNG_ADULT_AGE, MINOR_AGE],
                ),
            ],
        ),
        "streaming-source dataframe should build",
    )
}

fn join_pipeline() -> Option<Pipeline> {
    debug_assert_ne!(NODE_LEFT_ID.len(), 0);
    debug_assert_ne!(NODE_JOIN_ID.len(), 0);

    let original_dataframe = join_source_dataframe()?;
    let mut pipeline = Pipeline::new();
    pipeline.original_df = original_dataframe.into_shared();
    pipeline.file_loaded = true;

    let node_left = node_with_source(NodeSpec {
        id: NODE_LEFT_ID,
        name: LEFT_NAME,
        source: InputSource::Original,
    });
    let node_right = node_with_source(NodeSpec {
        id: NODE_RIGHT_ID,
        name: RIGHT_NAME,
        source: InputSource::Original,
    });
    let mut node_join = node_with_source(NodeSpec {
        id: NODE_JOIN_ID,
        name: JOIN_NAME,
        source: InputSource::Node(
            (NODE_LEFT_ID.to_string())
                .try_into()
                .expect("valid fixture ID"),
        ),
    });
    node_join.join_source = Some(InputSource::Node(
        (NODE_RIGHT_ID.to_string())
            .try_into()
            .expect("valid fixture ID"),
    ));
    node_join.transformations = vec![join_transform()];

    pipeline.pipeline = vec![node_left, node_right, node_join];
    Some(pipeline)
}

fn split_pipeline() -> Option<Pipeline> {
    debug_assert_ne!(SPLIT_CONDITION.len(), 0);
    debug_assert_ne!(VALIDATION_EXPRESSION.len(), 0);

    let original_dataframe = split_source_dataframe()?;
    let mut pipeline = Pipeline::new();
    pipeline.original_df = original_dataframe.into_shared();
    pipeline.file_loaded = true;

    let mut node_split = node_with_source(NodeSpec {
        id: NODE_SPLIT_ID,
        name: SPLIT_NAME,
        source: InputSource::Original,
    });
    node_split.transformations = vec![conditional_split_transform(SPLIT_CONDITION)];

    let mut node_matched = node_with_source(NodeSpec {
        id: NODE_MATCHED_ID,
        name: MATCHED_NAME,
        source: InputSource::Node(
            (NODE_SPLIT_ID.to_string())
                .try_into()
                .expect("valid fixture ID"),
        ),
    });
    node_matched.transformations = vec![uppercase_transform(NAME_COLUMN)];
    node_matched
        .validations
        .push(validation_rule(VALIDATION_EXPRESSION));

    let mut node_unmatched = node_with_source(NodeSpec {
        id: NODE_UNMATCHED_ID,
        name: UNMATCHED_NAME,
        source: InputSource::NodeUnmatched(
            (NODE_SPLIT_ID.to_string())
                .try_into()
                .expect("valid fixture ID"),
        ),
    });
    node_unmatched.transformations = vec![uppercase_transform(NAME_COLUMN)];

    pipeline.pipeline = vec![node_split, node_matched, node_unmatched];
    Some(pipeline)
}

fn cross_node_sql_pipeline() -> Option<Pipeline> {
    let original_dataframe = streaming_source_dataframe()?;
    let mut pipeline = Pipeline::new();
    pipeline.original_df = original_dataframe.into_shared();
    pipeline.file_loaded = true;

    let node_upper = node_with_source(NodeSpec {
        id: NODE_UPPER_ID,
        name: UPPER_NAME,
        source: InputSource::Original,
    });
    let mut node_sql = node_with_source(NodeSpec {
        id: NODE_SQL_ID,
        name: SQL_NAME,
        source: InputSource::Node(
            (NODE_UPPER_ID.to_string())
                .try_into()
                .expect("valid fixture ID"),
        ),
    });
    node_sql.transformations = vec![base_transformation(TransformationSpec {
        type_name: TransformationType::SqlQuery,
        column: "",
        description: "Policy parity cross-node SQL transform",
        params: Some(HashMap::from([
            (SQL_QUERY_KEY.to_string(), SQL_INPUT_QUERY.to_string()),
            (SQL_TABLE_NAME_KEY.to_string(), SQL_INPUT_TABLE.to_string()),
            (
                SQL_ADDITIONAL_TABLES_KEY.to_string(),
                SQL_ADDITIONAL_TABLE_REF.to_string(),
            ),
        ])),
    })];

    pipeline.pipeline = vec![node_upper, node_sql];
    Some(pipeline)
}

fn supported_streaming_pipeline(output_dir: &TempDir) -> Option<Pipeline> {
    debug_assert!(output_dir.path().is_dir());
    debug_assert_ne!(OUTPUT_FILE_NAME.len(), 0);

    let original_dataframe = streaming_source_dataframe()?;
    let mut pipeline = Pipeline::new();
    pipeline.original_df = original_dataframe.into_shared();
    pipeline.file_loaded = true;
    pipeline.io = io_config_with_output(relative_output_path(output_dir, OUTPUT_FILE_NAME));

    let mut node_upper = node_with_source(NodeSpec {
        id: NODE_UPPER_ID,
        name: UPPER_NAME,
        source: InputSource::Original,
    });
    node_upper.transformations = vec![uppercase_transform(NAME_COLUMN)];

    let mut node_filter = node_with_source(NodeSpec {
        id: NODE_FILTER_ID,
        name: FILTER_NAME,
        source: InputSource::Node(
            (NODE_UPPER_ID.to_string())
                .try_into()
                .expect("valid fixture ID"),
        ),
    });
    node_filter.transformations = vec![filter_transform(SPLIT_CONDITION)];

    let mut node_validate = node_with_source(NodeSpec {
        id: NODE_VALIDATE_ID,
        name: VALIDATE_NAME,
        source: InputSource::Node(
            (NODE_FILTER_ID.to_string())
                .try_into()
                .expect("valid fixture ID"),
        ),
    });
    node_validate
        .validations
        .push(validation_rule(VALIDATION_EXPRESSION));

    pipeline.pipeline = vec![node_upper, node_filter, node_validate];
    Some(pipeline)
}

fn node_or_return<'a>(pipeline: &'a Pipeline, lookup: NodeLookup<'_>) -> Option<&'a Node> {
    some_or_return(pipeline.get_node_by_id(lookup.node_id), lookup.context)
}

fn node_output_signature(pipeline: &Pipeline, lookup: NodeLookup<'_>) -> Option<FrameSignature> {
    let node = node_or_return(pipeline, lookup)?;
    let output_dataframe = some_or_return(node.output_df.as_ref(), lookup.context)?;
    frame_signature(output_dataframe, lookup.context)
}

fn node_unmatched_signature(pipeline: &Pipeline, lookup: NodeLookup<'_>) -> Option<FrameSignature> {
    let node = node_or_return(pipeline, lookup)?;
    let unmatched_dataframe = some_or_return(node.split_unmatched_df.as_ref(), lookup.context)?;
    frame_signature(unmatched_dataframe, lookup.context)
}

fn read_written_streaming_output(request: OutputRead<'_>) -> Option<DataFrame> {
    let file = ok_or_return(File::open(request.path), request.context)?;
    ok_or_return(CsvReader::new(file).finish(), request.context)
}

#[test]
fn parallel_join_matches_sequential_output() {
    let Some(mut sequential) = join_pipeline() else {
        return;
    };
    let Some(sequential_result) = ok_or_return(
        execute_pipeline_with_options(&mut sequential, None, eager_options()),
        "sequential join execution should succeed",
    ) else {
        return;
    };

    let Some(mut parallel) = join_pipeline() else {
        return;
    };
    let Some(parallel_result) = ok_or_return(
        execute_pipeline_with_options(&mut parallel, None, parallel_options()),
        "parallel join execution should succeed",
    ) else {
        return;
    };

    let Some(sequential_signature) = frame_signature(
        &sequential_result.output,
        "sequential join output should expose all rows",
    ) else {
        return;
    };
    let Some(parallel_signature) = frame_signature(
        &parallel_result.output,
        "parallel join output should expose all rows",
    ) else {
        return;
    };
    assert_eq!(sequential_signature, parallel_signature);

    let Some(sequential_node_signature) = node_output_signature(
        &sequential,
        NodeLookup {
            node_id: NODE_JOIN_ID,
            context: "sequential join node should expose output dataframe",
        },
    ) else {
        return;
    };
    let Some(parallel_node_signature) = node_output_signature(
        &parallel,
        NodeLookup {
            node_id: NODE_JOIN_ID,
            context: "parallel join node should expose output dataframe",
        },
    ) else {
        return;
    };
    assert_eq!(sequential_node_signature, parallel_node_signature);
}

#[test]
fn parallel_split_preserves_unmatched_outputs_and_validation_reports() {
    let Some(mut sequential) = split_pipeline() else {
        return;
    };
    let Some(sequential_result) = ok_or_return(
        execute_pipeline_with_options(&mut sequential, None, eager_options()),
        "sequential split execution should succeed",
    ) else {
        return;
    };

    let Some(mut parallel) = split_pipeline() else {
        return;
    };
    let Some(parallel_result) = ok_or_return(
        execute_pipeline_with_options(&mut parallel, None, parallel_options()),
        "parallel split execution should succeed",
    ) else {
        return;
    };

    let Some(sequential_signature) = frame_signature(
        &sequential_result.output,
        "sequential split output should expose all rows",
    ) else {
        return;
    };
    let Some(parallel_signature) = frame_signature(
        &parallel_result.output,
        "parallel split output should expose all rows",
    ) else {
        return;
    };
    assert_eq!(sequential_signature, parallel_signature);

    let Some(sequential_unmatched_signature) =
        node_unmatched_signature(&sequential, SEQ_SPLIT_UNMATCHED_LOOKUP)
    else {
        return;
    };
    let Some(parallel_unmatched_signature) =
        node_unmatched_signature(&parallel, PAR_SPLIT_UNMATCHED_LOOKUP)
    else {
        return;
    };
    assert_eq!(sequential_unmatched_signature, parallel_unmatched_signature);

    let Some(sequential_node) = node_or_return(&sequential, SEQ_MATCHED_LOOKUP) else {
        return;
    };
    let Some(parallel_node) = node_or_return(&parallel, PAR_MATCHED_LOOKUP) else {
        return;
    };
    assert_eq!(
        sequential_node.validation_report,
        parallel_node.validation_report
    );
}

fn execute_supported_pipeline_with_signature(
    output_dir: &TempDir,
    options: ExecutionOptions,
    contexts: ExecutionContexts<'_>,
) -> Option<(Pipeline, FrameSignature)> {
    let mut pipeline = supported_streaming_pipeline(output_dir)?;
    let result = ok_or_return(
        execute_pipeline_with_options(&mut pipeline, None, options),
        contexts.execution,
    )?;
    let signature = frame_signature(&result.output, contexts.signature)?;
    Some((pipeline, signature))
}

#[test]
fn supported_streaming_matches_standard_output_and_validation_reports() {
    let Some(output_dir) = temp_dir_or_return("streaming output temp dir should build") else {
        return;
    };

    let Some((standard, standard_signature)) = execute_supported_pipeline_with_signature(
        &output_dir,
        eager_options(),
        ExecutionContexts {
            execution: "standard streaming-policy pipeline should execute",
            signature: "standard execution output should expose all rows",
        },
    ) else {
        return;
    };
    let Some(streaming_output_dir) =
        temp_dir_or_return("separate streaming output temp dir should build")
    else {
        return;
    };
    let Some((streaming, streaming_signature)) = execute_supported_pipeline_with_signature(
        &streaming_output_dir,
        explicit_streaming_options(),
        ExecutionContexts {
            execution: "streaming-policy pipeline should execute",
            signature: "streaming execution output should expose all rows",
        },
    ) else {
        return;
    };
    assert_eq!(standard_signature, streaming_signature);

    let Some(standard_node) = node_or_return(
        &standard,
        NodeLookup {
            node_id: NODE_VALIDATE_ID,
            context: "standard validate node should exist",
        },
    ) else {
        return;
    };
    let Some(streaming_node) = node_or_return(
        &streaming,
        NodeLookup {
            node_id: NODE_VALIDATE_ID,
            context: "streaming validate node should exist",
        },
    ) else {
        return;
    };
    assert_eq!(
        standard_node.validation_report,
        streaming_node.validation_report
    );

    let Some(output_path) = some_or_return(
        streaming.io.output_file(),
        "streaming pipeline should set output path",
    ) else {
        return;
    };
    let Some(written_dataframe) = read_written_streaming_output(OutputRead {
        path: output_path,
        context: "written streaming csv should read back",
    }) else {
        return;
    };
    let Some(written_signature) = frame_signature(
        &written_dataframe,
        "written streaming csv should expose all rows",
    ) else {
        return;
    };
    assert_eq!(written_signature, streaming_signature);
}

#[test]
fn unsupported_streaming_join_pipeline_fails_before_execution() {
    let Some(output_dir) = temp_dir_or_return("join streaming output temp dir should build") else {
        return;
    };
    let output_path = relative_output_path(&output_dir, OUTPUT_FILE_NAME);
    let Some(mut pipeline) = join_pipeline() else {
        return;
    };
    pipeline.io = io_config_with_output(output_path.clone());

    let error = execute_pipeline_with_options(&mut pipeline, None, explicit_streaming_options());

    assert!(error.is_err(), "streaming join pipeline should be rejected");
    let Some(executor_error) = error.err() else {
        return;
    };
    assert!(
        executor_error
            .to_string()
            .contains(STREAMING_JOIN_REJECTION_FRAGMENT),
        "unexpected error: {executor_error}"
    );
    assert!(
        !Path::new(&output_path).exists(),
        "join rejection should happen before output artifact creation"
    );
    let Some(join_node) = node_or_return(
        &pipeline,
        NodeLookup {
            node_id: NODE_JOIN_ID,
            context: "join node should still exist after rejection",
        },
    ) else {
        return;
    };
    assert!(join_node.output_df.is_none());
}

#[test]
fn unsupported_streaming_split_pipeline_fails_before_execution() {
    let Some(output_dir) = temp_dir_or_return("split streaming output temp dir should build")
    else {
        return;
    };
    let output_path = relative_output_path(&output_dir, OUTPUT_FILE_NAME);
    let Some(mut pipeline) = split_pipeline() else {
        return;
    };
    pipeline.io = io_config_with_output(output_path.clone());

    let error = execute_pipeline_with_options(&mut pipeline, None, explicit_streaming_options());
    assert!(
        error.is_err(),
        "streaming split pipeline should be rejected"
    );
    let Some(executor_error) = error.err() else {
        return;
    };

    assert!(
        executor_error
            .to_string()
            .contains(STREAMING_SPLIT_REJECTION_FRAGMENT),
        "unexpected error: {executor_error}"
    );
    assert!(
        !Path::new(&output_path).exists(),
        "split rejection should happen before output artifact creation"
    );
    let Some(split_node) = node_or_return(
        &pipeline,
        NodeLookup {
            node_id: NODE_SPLIT_ID,
            context: "split node should still exist after rejection",
        },
    ) else {
        return;
    };
    assert!(split_node.output_df.is_none());
    assert!(split_node.split_unmatched_df.is_none());
}

#[test]
fn unsupported_streaming_cross_node_sql_pipeline_fails_before_execution() {
    let Some(output_dir) = temp_dir_or_return("SQL streaming output temp dir should build") else {
        return;
    };
    let output_path = relative_output_path(&output_dir, OUTPUT_FILE_NAME);
    let Some(mut pipeline) = cross_node_sql_pipeline() else {
        return;
    };
    pipeline.io = io_config_with_output(output_path.clone());

    let error = execute_pipeline_with_options(&mut pipeline, None, explicit_streaming_options());

    assert!(
        error.is_err(),
        "streaming cross-node SQL pipeline should be rejected"
    );
    let Some(executor_error) = error.err() else {
        return;
    };
    assert!(
        executor_error
            .to_string()
            .contains(STREAMING_SQL_REJECTION_FRAGMENT),
        "unexpected error: {executor_error}"
    );
    assert!(
        !Path::new(&output_path).exists(),
        "SQL rejection should happen before output artifact creation"
    );
    let Some(sql_node) = node_or_return(
        &pipeline,
        NodeLookup {
            node_id: NODE_SQL_ID,
            context: "SQL node should still exist after rejection",
        },
    ) else {
        return;
    };
    assert!(sql_node.output_df.is_none());
}
