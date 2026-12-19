#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use seaglass_kernel::pipeline::{
    InputSource, NodeSpec, OutputMode, PipelineSpec, TransformationSpec, ValidationMode,
    ValidationSpec,
};
use seaglass_pipeline::executor::ExecutionOptions;
use seaglass_pipeline::runtime::{
    execute_in_memory, InMemoryRuntimeRequest, RuntimeBackend, RuntimeColumn, RuntimeTable,
};
use std::collections::BTreeMap;

const CREATED_AT: &str = "2026-04-24T00:00:00Z";
const ID_COLUMN: &str = "id";
const NAME_COLUMN: &str = "name";
const GENERATED_UPPERCASE_COLUMN: &str = "name_UpperCase";
const RIGHT_NAME_COLUMN: &str = "name_right";
const NODE_ID: &str = "node_conformance";
const NODE_NAME: &str = "Conformance Fixture";
const TRANSFORM_DESCRIPTION: &str = "Uppercase names";
const UPPERCASE_TRANSFORM: &str = "UpperCase";
const TRANSFORM_ORDER: u32 = 0;
const VALIDATION_NAME: &str = "name_present";
const VALIDATION_EXPRESSION: &str = "name != ''";
const VALIDATION_ERROR: &str = "Name is required";
const EXPECTED_NAMES: &[&str] = &["ALICE", "BOB"];
const LEFT_NODE_ID: &str = "node_left";
const RIGHT_NODE_ID: &str = "node_right";
const JOIN_NODE_ID: &str = "node_join";
const LEFT_NODE_NAME: &str = "Left";
const RIGHT_NODE_NAME: &str = "Right";
const JOIN_NODE_NAME: &str = "Joined";
const JOIN_TRANSFORM: &str = "Join";
const WILDCARD_COLUMN: &str = "*";
const JOIN_TYPE_INNER: &str = "inner";
const JSON_ID_ARRAY: &str = r#"["id"]"#;
const SUFFIX_RIGHT: &str = "_right";

fn must_ok<T, E: std::fmt::Display>(result: Result<T, E>, context: &str) -> T {
    match result {
        Ok(value) => value,
        Err(error) => {
            assert!(false, "{context}: {error}");
            std::process::abort();
        }
    }
}

fn uppercase_transform() -> TransformationSpec {
    uppercase_transform_with_output_mode(OutputMode::Replace)
}

fn uppercase_transform_with_output_mode(output_mode: OutputMode) -> TransformationSpec {
    TransformationSpec {
        type_name: UPPERCASE_TRANSFORM.to_string(),
        column: NAME_COLUMN.to_string(),
        description: TRANSFORM_DESCRIPTION.to_string(),
        enabled: true,
        params: None,
        where_clause: None,
        validate: None,
        output_mode,
        order: TRANSFORM_ORDER,
    }
}

fn join_transform() -> TransformationSpec {
    let mut params = BTreeMap::new();
    params.insert("join_type".to_string(), JOIN_TYPE_INNER.to_string());
    params.insert("left_on".to_string(), JSON_ID_ARRAY.to_string());
    params.insert("right_on".to_string(), JSON_ID_ARRAY.to_string());
    params.insert("suffix".to_string(), SUFFIX_RIGHT.to_string());

    TransformationSpec {
        type_name: JOIN_TRANSFORM.to_string(),
        column: WILDCARD_COLUMN.to_string(),
        description: "Join conformance fixture".to_string(),
        enabled: true,
        params: Some(params),
        where_clause: None,
        validate: None,
        output_mode: OutputMode::Replace,
        order: TRANSFORM_ORDER,
    }
}

fn validation_spec() -> ValidationSpec {
    ValidationSpec {
        name: VALIDATION_NAME.to_string(),
        description: Some("Name must be present".to_string()),
        expression: Some(VALIDATION_EXPRESSION.to_string()),
        column: Some(NAME_COLUMN.to_string()),
        severity: Some("warning".to_string()),
        active: true,
        where_clause: None,
        enabled: true,
        error_message: VALIDATION_ERROR.to_string(),
        mode: ValidationMode::Warn,
        order: TRANSFORM_ORDER,
        color: None,
        tags: Vec::new(),
    }
}

fn conformance_spec(validations: Vec<ValidationSpec>) -> PipelineSpec {
    let mut spec = PipelineSpec::new(CREATED_AT.to_string());
    spec.pipeline.push(NodeSpec {
        id: (NODE_ID.to_string()).try_into().expect("valid fixture ID"),
        name: NODE_NAME.to_string(),
        role: None,
        input_source: InputSource::Original,
        join_source: None,
        position: None,
        validations,
        transformations: vec![uppercase_transform()],
    });
    spec
}

fn output_mode_spec() -> PipelineSpec {
    let mut spec = PipelineSpec::new(CREATED_AT.to_string());
    spec.pipeline.push(NodeSpec {
        id: (NODE_ID.to_string()).try_into().expect("valid fixture ID"),
        name: NODE_NAME.to_string(),
        role: None,
        input_source: InputSource::Original,
        join_source: None,
        position: None,
        validations: Vec::new(),
        transformations: vec![uppercase_transform_with_output_mode(OutputMode::NewColumn)],
    });
    spec
}

fn join_spec() -> PipelineSpec {
    debug_assert_ne!(LEFT_NODE_ID.len(), 0);
    debug_assert_ne!(RIGHT_NODE_ID.len(), 0);

    let mut spec = PipelineSpec::new(CREATED_AT.to_string());
    spec.pipeline.push(NodeSpec {
        id: (LEFT_NODE_ID.to_string())
            .try_into()
            .expect("valid fixture ID"),
        name: LEFT_NODE_NAME.to_string(),
        role: None,
        input_source: InputSource::Original,
        join_source: None,
        position: None,
        validations: Vec::new(),
        transformations: Vec::new(),
    });
    spec.pipeline.push(NodeSpec {
        id: (RIGHT_NODE_ID.to_string())
            .try_into()
            .expect("valid fixture ID"),
        name: RIGHT_NODE_NAME.to_string(),
        role: None,
        input_source: InputSource::Original,
        join_source: None,
        position: None,
        validations: Vec::new(),
        transformations: Vec::new(),
    });
    spec.pipeline.push(NodeSpec {
        id: (JOIN_NODE_ID.to_string())
            .try_into()
            .expect("valid fixture ID"),
        name: JOIN_NODE_NAME.to_string(),
        role: None,
        input_source: InputSource::Node(
            (LEFT_NODE_ID.to_string())
                .try_into()
                .expect("valid fixture ID"),
        ),
        join_source: Some(InputSource::Node(
            (RIGHT_NODE_ID.to_string())
                .try_into()
                .expect("valid fixture ID"),
        )),
        position: None,
        validations: Vec::new(),
        transformations: vec![join_transform()],
    });
    spec
}

fn fixed_execution_timestamp() -> chrono::DateTime<chrono::Utc> {
    chrono::DateTime::parse_from_rfc3339(CREATED_AT)
        .map(|timestamp| timestamp.with_timezone(&chrono::Utc))
        .expect("conformance fixture timestamp should be valid RFC3339")
}

fn runtime_options(fully_lazy_execution: bool) -> ExecutionOptions {
    let mut options = ExecutionOptions::new();
    options.fully_lazy_execution = fully_lazy_execution;
    options.execution_timestamp = Some(fixed_execution_timestamp());
    options
}

fn names_table() -> RuntimeTable {
    let column = must_ok(
        RuntimeColumn::text(NAME_COLUMN, ["alice", "bob"]),
        "build conformance input column",
    );
    must_ok(
        RuntimeTable::new(vec![column]),
        "build conformance input table",
    )
}

fn join_table() -> RuntimeTable {
    let ids = must_ok(
        RuntimeColumn::integers(ID_COLUMN, [1, 2]),
        "build join id column",
    );
    let names = must_ok(
        RuntimeColumn::text(NAME_COLUMN, ["alice", "bob"]),
        "build join name column",
    );
    must_ok(RuntimeTable::new(vec![ids, names]), "build join table")
}

fn validation_table() -> RuntimeTable {
    let column = must_ok(
        RuntimeColumn::text(NAME_COLUMN, ["alice", ""]),
        "build validation input column",
    );
    must_ok(
        RuntimeTable::new(vec![column]),
        "build validation input table",
    )
}

fn output_names(table: &RuntimeTable) -> Vec<String> {
    must_ok(
        table.column_display_values(NAME_COLUMN),
        "read output names",
    )
}

fn expected_names() -> Vec<String> {
    EXPECTED_NAMES
        .iter()
        .map(|name| (*name).to_string())
        .collect()
}

#[test]
fn execution_metadata_records_input_rows() {
    let table = names_table();
    let input_rows = usize::try_from(table.row_count()).expect("fixture rows fit usize");
    for lazy in [false, true] {
        let result = must_ok(
            execute_in_memory(InMemoryRuntimeRequest {
                pipeline: conformance_spec(Vec::new()),
                input: names_table(),
                options: runtime_options(lazy),
            }),
            "in-memory execution should report its input size",
        );

        assert_eq!(
            result.metadata.input_rows,
            Some(input_rows),
            "lazy={lazy} must report the loaded input row count"
        );
        assert!(input_rows > 0, "fixture must carry rows");
    }
}

#[test]
fn conformance_fixture_preserves_fully_lazy_output_parity() {
    let spec = conformance_spec(Vec::new());
    let eager = must_ok(
        execute_in_memory(InMemoryRuntimeRequest {
            pipeline: spec.clone(),
            input: names_table(),
            options: runtime_options(false),
        }),
        "eager conformance fixture should pass",
    );
    let fully_lazy = must_ok(
        execute_in_memory(InMemoryRuntimeRequest {
            pipeline: spec,
            input: names_table(),
            options: runtime_options(true),
        }),
        "fully-lazy conformance fixture should pass",
    );

    assert_eq!(output_names(&eager.output), expected_names());
    assert_eq!(output_names(&fully_lazy.output), expected_names());
    assert_eq!(
        output_names(&eager.output),
        output_names(&fully_lazy.output)
    );
    assert_eq!(fully_lazy.metadata.backend, RuntimeBackend::Polars);
}

#[test]
fn conformance_fixture_records_output_mode_columns() {
    let result = must_ok(
        execute_in_memory(InMemoryRuntimeRequest {
            pipeline: output_mode_spec(),
            input: names_table(),
            options: runtime_options(false),
        }),
        "output-mode conformance fixture should pass",
    );

    assert_eq!(
        must_ok(
            result
                .output
                .column_display_values(GENERATED_UPPERCASE_COLUMN),
            "read generated uppercase column",
        ),
        expected_names()
    );
    assert_eq!(result.metadata.backend, RuntimeBackend::Polars);
}

#[test]
fn conformance_fixture_records_join_columns() {
    let result = must_ok(
        execute_in_memory(InMemoryRuntimeRequest {
            pipeline: join_spec(),
            input: join_table(),
            options: runtime_options(false),
        }),
        "join conformance fixture should pass",
    );

    assert_eq!(result.output.row_count(), join_table().row_count());
    assert!(
        result.output.column(RIGHT_NAME_COLUMN).is_ok(),
        "join output should include suffixed right column"
    );
    assert_eq!(result.metadata.backend, RuntimeBackend::Polars);
}

#[test]
fn conformance_fixture_records_validation_summary() {
    let result = must_ok(
        execute_in_memory(InMemoryRuntimeRequest {
            pipeline: conformance_spec(vec![validation_spec()]),
            input: validation_table(),
            options: runtime_options(false),
        }),
        "validation conformance fixture should pass",
    );

    let validation_count = result
        .validation
        .error_count
        .saturating_add(result.validation.warning_count);
    assert!(
        validation_count > 0,
        "validation summary should record violation"
    );
    let detailed_count = result
        .validation_report
        .errors
        .len()
        .saturating_add(result.validation_report.warnings.len());
    assert!(
        detailed_count > 0,
        "runtime result should retain detailed validation findings"
    );
    assert_eq!(detailed_count, validation_count);
    assert_eq!(result.metadata.backend, RuntimeBackend::Polars);
}

#[test]
fn conformance_fixture_rejects_invalid_duplicate_node_spec() {
    debug_assert_ne!(NODE_ID.len(), 0);

    let mut spec = conformance_spec(Vec::new());
    spec.pipeline.push(NodeSpec {
        id: (NODE_ID.to_string()).try_into().expect("valid fixture ID"),
        name: "duplicate".to_string(),
        role: None,
        input_source: InputSource::Original,
        join_source: None,
        position: None,
        validations: Vec::new(),
        transformations: Vec::new(),
    });

    let result = execute_in_memory(InMemoryRuntimeRequest {
        pipeline: spec,
        input: names_table(),
        options: runtime_options(false),
    });

    assert!(
        result.is_err(),
        "duplicate node ids should fail conformance"
    );
}
