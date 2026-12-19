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
        input_format: ParsedFileFormat::Csv,
        output_format: ParsedFileFormat::Csv,
        delimiter: DEFAULT_DELIMITER.to_string(),
        excel_sheet_name: None,
        has_header: true,
        parquet_options: None,
        ..Default::default()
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
        provider_host: None,
    }
}

struct NodeSpec<'a> {
    id: &'a str,
    name: &'a str,
    input: InputSource,
}

fn node(spec: NodeSpec<'_>) -> Node {
    debug_assert_ne!(spec.id.len(), 0);
    let mut n = Node::new((spec.id).try_into().expect("valid fixture ID"), spec.name);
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
            input: InputSource::Node("node_1".try_into().expect("valid fixture ID")),
        }),
        node(NodeSpec {
            id: "node_3",
            name: "Third",
            input: InputSource::Node("node_2".try_into().expect("valid fixture ID")),
        }),
    ];
    assert_eq!(nodes.len(), 3);
    assert!(check_for_cycles(&nodes).is_ok());
}

#[test]
fn detects_a_node_that_reads_itself() {
    // A self edge is dropped from the execution plan, so the run used to fail with
    // "logical plan has 1 nodes but execution plan has 0 nodes" instead of a cycle error.
    let nodes = vec![node(NodeSpec {
        id: "node_1",
        name: "Self",
        input: InputSource::Node("node_1".try_into().expect("valid fixture ID")),
    })];

    assert!(matches!(
        seaglass_pipeline::validation::node::validate_nodes(&nodes),
        Err(PipelineValidationError::CyclicDependency)
    ));
    assert!(matches!(
        check_for_cycles(&nodes),
        Err(PipelineValidationError::CyclicDependency)
    ));
}

#[test]
fn detects_cycle_two_nodes() {
    let nodes = vec![
        node(NodeSpec {
            id: "node_1",
            name: "First",
            input: InputSource::Node("node_2".try_into().expect("valid fixture ID")),
        }),
        node(NodeSpec {
            id: "node_2",
            name: "Second",
            input: InputSource::Node("node_1".try_into().expect("valid fixture ID")),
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
            input: InputSource::Node("node_3".try_into().expect("valid fixture ID")),
        }),
        node(NodeSpec {
            id: "node_2",
            name: "B",
            input: InputSource::Node("node_1".try_into().expect("valid fixture ID")),
        }),
        node(NodeSpec {
            id: "node_3",
            name: "C",
            input: InputSource::Node("node_2".try_into().expect("valid fixture ID")),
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
            input: InputSource::Node("node_1".try_into().expect("valid fixture ID")),
        }),
        node(NodeSpec {
            id: "node_3",
            name: "Right",
            input: InputSource::Node("node_1".try_into().expect("valid fixture ID")),
        }),
        node(NodeSpec {
            id: "node_4",
            name: "Merge",
            input: InputSource::Node("node_2".try_into().expect("valid fixture ID")),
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

    let mut node = Node::new(
        ("node_1").try_into().expect("valid fixture ID"),
        "InvalidTransform",
    );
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

#[test]
fn load_and_validate_accepts_json_and_sg_pipeline_files() {
    let mut pipeline = Pipeline::new();
    let mut node = Node::new(
        ("node_1").try_into().expect("valid fixture ID"),
        "PassThrough",
    );
    node.input_source = InputSource::Original;
    pipeline.pipeline.push(node);

    let directory = tempfile::tempdir().expect("temp directory should be created");
    for (extension, format) in [
        (
            "json",
            seaglass_pipeline_io::interchange::PipelineFormat::Json,
        ),
        (
            "sg",
            seaglass_pipeline_io::interchange::PipelineFormat::SeaglassBinary,
        ),
    ] {
        let bytes = seaglass_pipeline_io::interchange::serialize_pipeline(&pipeline, format)
            .expect("pipeline should serialize");
        let path = directory.path().join(format!("pipeline.{extension}"));
        std::fs::write(&path, bytes).expect("pipeline bytes should write");

        let loaded = seaglass_pipeline::validation::load_and_validate(path.to_str().unwrap())
            .expect("durable pipelines must validate like Nickel pipelines");
        assert_eq!(loaded.pipeline.len(), 1, "{extension} should keep its node");
        assert_eq!(
            loaded.pipeline[0].id.as_str(),
            "node_1",
            "{extension} should preserve node identity"
        );
    }
}

#[test]
fn load_and_validate_rejects_unknown_extensions_with_supported_formats() {
    let directory = tempfile::tempdir().expect("temp directory should be created");
    let path = directory.path().join("pipeline.yaml");
    std::fs::write(&path, b"version: 0.1.0").expect("fixture should write");

    let error = seaglass_pipeline::validation::load_and_validate(path.to_str().unwrap())
        .expect_err("unknown pipeline extensions must be rejected");
    let message = error.to_string();
    assert!(
        message.contains(".yaml"),
        "error should name the extension: {message}"
    );
    assert!(
        message.contains(".json") && message.contains(".sg"),
        "error should list the supported formats: {message}"
    );
}

#[test]
fn io_config_reports_a_bad_delimiter_as_a_delimiter_error() {
    // A delimiter typo used to be reported as `Invalid file path: Unsupported format: ...`.
    for (delimiter, expected) in [
        ("semi", "Invalid CSV delimiter: Invalid delimiter: 'semi'"),
        (
            "\"",
            "Invalid CSV delimiter: Invalid delimiter character: '\"'",
        ),
    ] {
        let io = IoConfig {
            input: seaglass_kernel::pipeline::InputEndpoint::Files(vec!["in.csv".to_string()]),
            delimiter: delimiter.to_string(),
            ..default_io()
        };
        assert_eq!(io.input_files().len(), 1, "fixture input should be a file");
        assert_eq!(io.input_format.as_str(), "csv");
        let error = validate_io_config(&io).expect_err("bad delimiter is refused");
        assert_eq!(error.to_string(), expected);
    }
}

#[test]
fn io_config_validates_the_excel_sheet_name_for_excel_output() {
    for (output_format, name) in [
        (ParsedFileFormat::Excel, "x".repeat(32)),
        (ParsedFileFormat::Excel, "bad[name]".to_string()),
        (ParsedFileFormat::Excel, "a:b".to_string()),
    ] {
        let io = IoConfig {
            input: seaglass_kernel::pipeline::InputEndpoint::Files(vec!["in.csv".to_string()]),
            output: seaglass_kernel::pipeline::OutputEndpoint::File("out.xlsx".to_string()),
            output_format,
            excel_sheet_name: Some(name),
            ..default_io()
        };
        let error = validate_io_config(&io).expect_err("bad sheet name is refused");
        assert!(matches!(
            error,
            PipelineValidationError::InvalidSheetName(_)
        ));
    }

    // The default sheet, an empty name, and a valid name all pass.
    for name in [None, Some(String::new()), Some("Report".to_string())] {
        let io = IoConfig {
            input: seaglass_kernel::pipeline::InputEndpoint::Files(vec!["in.csv".to_string()]),
            output: seaglass_kernel::pipeline::OutputEndpoint::File("out.xlsx".to_string()),
            output_format: ParsedFileFormat::Excel,
            excel_sheet_name: name,
            ..default_io()
        };
        assert!(validate_io_config(&io).is_ok());
    }

    // A CSV output ignores the field entirely.
    let io = IoConfig {
        input: seaglass_kernel::pipeline::InputEndpoint::Files(vec!["in.csv".to_string()]),
        excel_sheet_name: Some("x".repeat(32)),
        ..default_io()
    };
    assert!(validate_io_config(&io).is_ok());
}

#[test]
fn io_config_accepts_the_arrow_file_format() {
    // Arrow IPC is a real native file format; the web build refuses it at read and
    // write time, so structural validation accepts the name.
    for io in [
        IoConfig {
            input_format: ParsedFileFormat::Arrow,
            ..default_io()
        },
        IoConfig {
            output_format: ParsedFileFormat::Arrow,
            ..default_io()
        },
    ] {
        validate_io_config(&io).expect("arrow is an accepted file format");
    }
}

#[test]
fn rejected_output_paths_are_checked_at_validation_time() {
    let pipeline_with = |path: Option<&str>| {
        let mut pipeline = Pipeline::new();
        let mut node = Node::new(("node_1").try_into().expect("valid fixture ID"), "Check");
        node.input_source = InputSource::Original;
        pipeline.pipeline.push(node);
        pipeline.validation.rejected_output = path.map(str::to_string);
        pipeline
    };

    seaglass_pipeline::validation::pipeline::validate_pipeline(&pipeline_with(Some("rejects.csv")))
        .expect("a relative rejected path is accepted");

    for (path, needle) in [
        ("/tmp/rejects.csv", "absolute"),
        ("  ", "must not be blank"),
        ("rejects.txt", "extension"),
    ] {
        let error =
            seaglass_pipeline::validation::pipeline::validate_pipeline(&pipeline_with(Some(path)))
                .expect_err("invalid rejected path must fail validation");
        assert!(
            error.to_string().contains(needle),
            "{path}: unexpected diagnostic {error}"
        );
    }

    seaglass_pipeline::validation::pipeline::validate_pipeline(&pipeline_with(None))
        .expect("no rejected output is fine");
}
