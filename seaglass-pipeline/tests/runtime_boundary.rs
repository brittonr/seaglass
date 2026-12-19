#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use seaglass_kernel::pipeline::{
    InputSource, NodeSpec, OutputMode, PipelineSpec, TransformationSpec,
};
use seaglass_pipeline::executor::ExecutionOptions;
use seaglass_pipeline::runtime::{
    execute_in_memory, InMemoryRuntimeRequest, RuntimeBackend, RuntimeColumn, RuntimeError,
    RuntimeTable, RuntimeTableError,
};
use seaglass_runtime_fixtures::assertions::assert_runtime_observation;
use seaglass_runtime_fixtures::runtime::{
    basic_uppercase_fixture, empty_validation_summary, BudgetExpectation, CacheExpectation,
    FixtureTable, FixtureValue, PlanOutcomeExpectation, RuntimeObservation,
};
use std::collections::BTreeMap;

const CREATED_AT: &str = "2026-04-24T00:00:00Z";
const NAME_COLUMN: &str = "name";
const NODE_ID: &str = "node_runtime";
const NODE_NAME: &str = "Runtime Boundary";
const TRANSFORM_DESCRIPTION: &str = "Uppercase names";
const UPPERCASE_TRANSFORM: &str = "UpperCase";
const FILTER_TRANSFORM: &str = "Filter";
const TRANSFORM_ORDER: u32 = 0;
const EXPECTED_NAMES: &[&str] = &["ALICE", "BOB"];

fn must_ok<T, E: std::fmt::Display>(result: Result<T, E>, context: &str) -> T {
    match result {
        Ok(value) => value,
        Err(error) => {
            assert!(false, "{context}: {error}");
            std::process::abort();
        }
    }
}

fn fixed_execution_timestamp() -> chrono::DateTime<chrono::Utc> {
    chrono::DateTime::parse_from_rfc3339(CREATED_AT)
        .map(|timestamp| timestamp.with_timezone(&chrono::Utc))
        .expect("runtime fixture timestamp should be valid RFC3339")
}

fn runtime_options() -> ExecutionOptions {
    let mut options = ExecutionOptions::new();
    options.fully_lazy_execution = false;
    options.execution_timestamp = Some(fixed_execution_timestamp());
    options
}

fn uppercase_spec() -> PipelineSpec {
    debug_assert_ne!(CREATED_AT.len(), 0);
    debug_assert_ne!(NODE_ID.len(), 0);

    let mut spec = PipelineSpec::new(CREATED_AT.to_string());
    spec.pipeline.push(NodeSpec {
        id: (NODE_ID.to_string()).try_into().expect("valid fixture ID"),
        name: NODE_NAME.to_string(),
        role: None,
        input_source: InputSource::Original,
        join_source: None,
        position: None,
        validations: Vec::new(),
        transformations: vec![TransformationSpec {
            type_name: UPPERCASE_TRANSFORM.to_string(),
            column: NAME_COLUMN.to_string(),
            description: TRANSFORM_DESCRIPTION.to_string(),
            enabled: true,
            params: None,
            where_clause: None,
            validate: None,
            output_mode: OutputMode::Replace,
            order: TRANSFORM_ORDER,
        }],
    });
    spec
}

fn filter_without_predicate_spec() -> PipelineSpec {
    debug_assert_ne!(FILTER_TRANSFORM.len(), 0);
    debug_assert_ne!(NAME_COLUMN.len(), 0);

    let mut spec = PipelineSpec::new(CREATED_AT.to_string());
    spec.pipeline.push(NodeSpec {
        id: (NODE_ID.to_string()).try_into().expect("valid fixture ID"),
        name: NODE_NAME.to_string(),
        role: None,
        input_source: InputSource::Original,
        join_source: None,
        position: None,
        validations: Vec::new(),
        transformations: vec![TransformationSpec {
            type_name: FILTER_TRANSFORM.to_string(),
            column: NAME_COLUMN.to_string(),
            description: "Invalid filter".to_string(),
            enabled: true,
            params: None,
            where_clause: None,
            validate: None,
            output_mode: OutputMode::Replace,
            order: TRANSFORM_ORDER,
        }],
    });
    spec
}

fn sample_runtime_table() -> RuntimeTable {
    let column = must_ok(
        RuntimeColumn::text(NAME_COLUMN, ["alice", "bob"]),
        "build runtime input column",
    );
    must_ok(RuntimeTable::new(vec![column]), "build runtime input table")
}

fn runtime_table_to_fixture_table(table: &RuntimeTable) -> FixtureTable {
    debug_assert!(table.row_count() > 0);

    let columns = table.column_names();
    debug_assert_ne!(columns.len(), 0);

    let column_values: Vec<Vec<String>> = columns
        .iter()
        .map(|column| {
            must_ok(
                table.column_display_values(column),
                "read runtime output column",
            )
        })
        .collect();
    let row_count = must_ok(
        usize::try_from(table.row_count()),
        "runtime row count should fit usize",
    );
    let mut rows = Vec::with_capacity(row_count);
    for row_index in 0..row_count {
        let row = column_values
            .iter()
            .map(|values| FixtureValue::Text(values[row_index].clone()))
            .collect();
        rows.push(row);
    }
    FixtureTable { columns, rows }
}

fn runtime_observation_from_output(output: &RuntimeTable) -> RuntimeObservation {
    RuntimeObservation {
        output: Some(runtime_table_to_fixture_table(output)),
        retained_outputs: BTreeMap::new(),
        validation: empty_validation_summary(),
        plan: PlanOutcomeExpectation {
            supported: true,
            downgrade_reason: None,
        },
        cache: CacheExpectation {
            lookup_performed: false,
            hit: false,
            write_performed: false,
        },
        budget: BudgetExpectation {
            within_budget: true,
            failure_label: None,
        },
        error_label: None,
    }
}

fn expected_names() -> Vec<String> {
    EXPECTED_NAMES
        .iter()
        .map(|name| (*name).to_string())
        .collect()
}

#[test]
fn runtime_boundary_matches_shared_fixture_observation() {
    let fixture = basic_uppercase_fixture();
    let result = must_ok(
        execute_in_memory(InMemoryRuntimeRequest {
            pipeline: uppercase_spec(),
            input: sample_runtime_table(),
            options: runtime_options(),
        }),
        "shared fixture runtime execution should pass",
    );
    let actual = runtime_observation_from_output(&result.output);
    assert!(
        assert_runtime_observation(&fixture.expected, &actual).is_ok(),
        "runtime output should match shared fixture observation"
    );
}

#[test]
fn runtime_boundary_executes_without_host_backend_types() {
    let result = must_ok(
        execute_in_memory(InMemoryRuntimeRequest {
            pipeline: uppercase_spec(),
            input: sample_runtime_table(),
            options: runtime_options(),
        }),
        "backend-neutral runtime execution should pass",
    );

    assert_eq!(result.output.column_names(), vec![NAME_COLUMN.to_string()]);
    assert_eq!(
        must_ok(
            result.output.column_display_values(NAME_COLUMN),
            "read runtime output names",
        ),
        expected_names()
    );
    assert_eq!(
        result.metadata.nodes_executed,
        result.pipeline.pipeline.len()
    );
}

#[test]
fn arrow_interchange_adapter_does_not_select_compute_backend() {
    let table = sample_runtime_table();
    let arrow_table = table.to_arrow_interchange();
    let roundtrip = RuntimeTable::from_arrow_interchange(arrow_table);

    assert_eq!(roundtrip.column_names(), vec![NAME_COLUMN.to_string()]);
    assert_eq!(roundtrip.row_count(), table.row_count());
}

#[test]
fn runtime_boundary_error_names_backend_and_operation() {
    let result = execute_in_memory(InMemoryRuntimeRequest {
        pipeline: filter_without_predicate_spec(),
        input: sample_runtime_table(),
        options: runtime_options(),
    });

    match result {
        Err(RuntimeError::ExecutionFailed { backend, reason })
        | Err(RuntimeError::ExecutionFailedWithReceipt {
            backend, reason, ..
        }) => {
            assert_eq!(backend, RuntimeBackend::Polars);
            assert!(
                reason.contains("Filter"),
                "runtime error should name operation: {reason}"
            );
            assert!(
                reason.contains("predicate"),
                "runtime error should name missing predicate: {reason}"
            );
        }
        Err(other) => {
            assert!(false, "expected backend execution failure, got {other:?}");
        }
        Ok(_) => {
            assert!(false, "invalid filter should fail");
        }
    }
}

#[test]
fn runtime_boundary_rejects_invalid_table_shape() {
    let names = must_ok(
        RuntimeColumn::text(NAME_COLUMN, ["alice", "bob"]),
        "build names column",
    );
    let ids = must_ok(RuntimeColumn::integers("id", [1]), "build ids column");
    let error = RuntimeTable::new(vec![names, ids]).unwrap_err();

    assert!(matches!(
        error,
        RuntimeTableError::ColumnLengthMismatch { .. }
    ));
}
