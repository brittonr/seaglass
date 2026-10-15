#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use seaglass_dataframe_model::shared_df::IntoSharedDataFrame;
use seaglass_pipeline::executor::{execute_pipeline_with_options, ExecutionOptions};
use seaglass_pipeline::validation::pipeline::{
    check_for_cycles, validate_io_config, validate_version,
};
use seaglass_types::parsed::ParsedFileFormat;
use seaglass_types::pipeline::config::IoConfig;
use seaglass_types::pipeline::validation_error::PipelineValidationError;
use seaglass_types::pipeline::{InputSource, Node, Pipeline, Transformation};

const DEFAULT_DELIMITER: &str = ",";
const VALIDATION_INPUT_COLUMN: &str = "name";
const VALIDATION_INPUT_VALUE: &str = "alice";
const INVALID_TRANSFORMATION_NAME: &str = "DefinitelyNotRegistered";
const INVALID_TRANSFORMATION_DESCRIPTION: &str = "bad transform";
const RAW_EXECUTION_CONTEXT: &str = "invalid pipeline should fail validation before execution";
const DATAFRAME_CONTEXT: &str = "validation pipeline input dataframe should build";

fn default_io() -> IoConfig {
    IoConfig {
        input_files: Vec::new(),
        output_file: None,
        input_format: ParsedFileFormat::Csv,
        output_format: ParsedFileFormat::Csv,
        delimiter: DEFAULT_DELIMITER.to_string(),
        excel_sheet_name: None,
        has_header: true,
    }
}

fn data_frame_or_return(
    result: polars::prelude::PolarsResult<polars::prelude::DataFrame>,
) -> Option<polars::prelude::DataFrame> {
    match result {
        Ok(data_frame) => Some(data_frame),
        Err(error) => {
            assert!(false, "{DATAFRAME_CONTEXT}: {error:?}");
            None
        }
    }
}

fn validation_execution_options() -> ExecutionOptions {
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
        execution_timestamp: None,
        execution_facts: None,
        require_explicit_execution_timestamp: false,
        extension_policy: Default::default(),
    }
}

struct NodeSpec<'a> {
    id: &'a str,
    name: &'a str,
    input: InputSource,
}

fn node(spec: NodeSpec<'_>) -> Node {
    debug_assert!(!spec.id.is_empty());
    let mut n = Node::new(spec.id, spec.name);
    n.input_source = spec.input;
    n
}

#[test]
fn version_valid_semver() {
    assert!(validate_version("1.0").is_ok());
    assert!(validate_version("0.1.0").is_ok());
    assert!(validate_version("2.3.4").is_ok());
}

#[test]
fn version_invalid_text() {
    assert!(matches!(
        validate_version("abc"),
        Err(PipelineValidationError::InvalidVersion(_))
    ));
}

#[test]
fn version_invalid_empty() {
    assert!(matches!(
        validate_version(""),
        Err(PipelineValidationError::InvalidVersion(_))
    ));
}

#[test]
fn version_invalid_single_number() {
    assert!(matches!(
        validate_version("1"),
        Err(PipelineValidationError::InvalidVersion(_))
    ));
}

#[test]
fn version_invalid_with_prefix() {
    assert!(matches!(
        validate_version("v1.0"),
        Err(PipelineValidationError::InvalidVersion(_))
    ));
}

#[test]
fn io_config_default_is_valid() {
    assert!(validate_io_config(&default_io()).is_ok());
}

#[test]
fn no_cycles_in_empty_pipeline() {
    assert!(check_for_cycles(&[]).is_ok());
}

#[test]
fn no_cycles_in_linear_pipeline() {
    let nodes = vec![
        node(NodeSpec {
            id: "node_1",
            name: "First",
            input: InputSource::Original,
        }),
        node(NodeSpec {
            id: "node_2",
            name: "Second",
            input: InputSource::Node("node_1".to_string()),
        }),
        node(NodeSpec {
            id: "node_3",
            name: "Third",
            input: InputSource::Node("node_2".to_string()),
        }),
    ];
    assert_eq!(nodes.len(), 3);
    assert!(check_for_cycles(&nodes).is_ok());
}

#[test]
fn detects_cycle_two_nodes() {
    let nodes = vec![
        node(NodeSpec {
            id: "node_1",
            name: "First",
            input: InputSource::Node("node_2".to_string()),
        }),
        node(NodeSpec {
            id: "node_2",
            name: "Second",
            input: InputSource::Node("node_1".to_string()),
        }),
    ];
    assert!(matches!(
        check_for_cycles(&nodes),
        Err(PipelineValidationError::CyclicDependency)
    ));
}

#[test]
fn detects_cycle_three_nodes() {
    let nodes = vec![
        node(NodeSpec {
            id: "node_1",
            name: "A",
            input: InputSource::Node("node_3".to_string()),
        }),
        node(NodeSpec {
            id: "node_2",
            name: "B",
            input: InputSource::Node("node_1".to_string()),
        }),
        node(NodeSpec {
            id: "node_3",
            name: "C",
            input: InputSource::Node("node_2".to_string()),
        }),
    ];
    assert_eq!(nodes.len(), 3);
    assert!(matches!(
        check_for_cycles(&nodes),
        Err(PipelineValidationError::CyclicDependency)
    ));
}

#[test]
fn single_node_no_cycle() {
    let nodes = vec![node(NodeSpec {
        id: "node_1",
        name: "Only",
        input: InputSource::Original,
    })];
    assert!(check_for_cycles(&nodes).is_ok());
}

#[test]
fn diamond_dag_no_cycle() {
    let nodes = vec![
        node(NodeSpec {
            id: "node_1",
            name: "Source",
            input: InputSource::Original,
        }),
        node(NodeSpec {
            id: "node_2",
            name: "Left",
            input: InputSource::Node("node_1".to_string()),
        }),
        node(NodeSpec {
            id: "node_3",
            name: "Right",
            input: InputSource::Node("node_1".to_string()),
        }),
        node(NodeSpec {
            id: "node_4",
            name: "Merge",
            input: InputSource::Node("node_2".to_string()),
        }),
    ];
    assert_eq!(nodes.len(), 4);
    assert!(check_for_cycles(&nodes).is_ok());
}

#[test]
fn raw_execution_wrapper_validates_before_mutation() {
    let Some(original_data_frame) = data_frame_or_return(polars::prelude::DataFrame::new(
        1,
        vec![polars::prelude::Column::new(
            VALIDATION_INPUT_COLUMN.into(),
            &[VALIDATION_INPUT_VALUE],
        )],
    )) else {
        return;
    };

    let Some(runtime_input) = data_frame_or_return(polars::prelude::DataFrame::new(
        1,
        vec![polars::prelude::Column::new(
            VALIDATION_INPUT_COLUMN.into(),
            &[VALIDATION_INPUT_VALUE],
        )],
    )) else {
        return;
    };

    let mut pipeline = Pipeline::new();
    pipeline.original_df = original_data_frame.into_shared();
    pipeline.file_loaded = true;

    let mut node = Node::new("node_1", "InvalidTransform");
    node.input_source = InputSource::Original;
    node.transformations.push(Transformation::new(
        INVALID_TRANSFORMATION_NAME,
        VALIDATION_INPUT_COLUMN,
        INVALID_TRANSFORMATION_DESCRIPTION,
    ));
    pipeline.pipeline.push(node);

    let result = execute_pipeline_with_options(
        &mut pipeline,
        Some(runtime_input),
        validation_execution_options(),
    );
    assert!(result.is_err(), "{RAW_EXECUTION_CONTEXT}");
    let Some(error) = result.err() else {
        return;
    };

    assert!(matches!(
        error,
        seaglass_pipeline::executor::ExecutorError::ValidationFailed(_)
    ));
    assert!(pipeline.pipeline[0].output_df.is_none());
    assert!(pipeline.pipeline[0].validation_report.is_none());
}
