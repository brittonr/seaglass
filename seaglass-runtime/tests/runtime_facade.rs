#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use chrono::{TimeZone, Utc};
use seaglass_runtime::executor_compat::{DecisionReportMode, NodeActionCode, NodeReasonCode};
use seaglass_runtime::{
    execute_file, execute_in_memory, preflight_file, preflight_in_memory, preflight_prepared_file,
    prepare_file_runtime_request, ExecutionOptions, FileRuntimeRequest, InMemoryRuntimeRequest,
    InputSource, NodeSpec, OutputMode, PipelineSpec, PreparedFileRuntimeRequest, RuntimeBackend,
    RuntimeColumn, RuntimeError, RuntimeExecutionResult, RuntimeExtensionPolicy, RuntimeFilePolicy,
    RuntimePlanOutcome, RuntimePreflightResult, RuntimeTable, RuntimeTableError, RuntimeValue,
    TransformationSpec,
};
use seaglass_runtime_fixtures::assertions::assert_runtime_observation;
use seaglass_runtime_fixtures::runtime::{
    basic_uppercase_fixture, BudgetExpectation, CacheExpectation, FixtureTable, FixtureValue,
    PlanOutcomeExpectation, RuntimeObservation, ValidationSummaryExpectation,
};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

const CREATED_AT: &str = "2026-04-24T00:00:00Z";
const FIXTURE_PIPELINE_SG: &str = "tests/fixtures/runtime/basic_uppercase_pipeline.sg";
const CSV_DELIMITER: char = ',';
const CSV_LINE_ENDING: &str = "\n";
const FILE_INPUT_NAME: &str = "input.csv";
const FILE_OUTPUT_NAME: &str = "output.csv";
const EMPTY_POLICY_FINGERPRINT: &str = " ";
const POLICY_FINGERPRINT_ERROR: &str = "policy fingerprint";

fn runtime_options() -> ExecutionOptions {
    ExecutionOptions {
        execution_timestamp: Some(Utc.with_ymd_and_hms(2026, 4, 24, 0, 0, 0).unwrap()),
        require_explicit_execution_timestamp: true,
        ..ExecutionOptions::new()
    }
}

fn passthrough_pipeline() -> PipelineSpec {
    PipelineSpec::new(CREATED_AT.to_string())
}

fn uppercase_pipeline() -> PipelineSpec {
    debug_assert_ne!(CREATED_AT, "");

    let mut spec = PipelineSpec::new(CREATED_AT.to_string());
    spec.pipeline.push(NodeSpec {
        id: "upper".to_string().try_into().expect("valid fixture ID"),
        name: "Upper".to_string(),
        role: None,
        input_source: InputSource::Original,
        join_source: None,
        position: None,
        validations: Vec::new(),
        transformations: vec![TransformationSpec {
            type_name: "UpperCase".to_string(),
            column: "name".to_string(),
            description: String::new(),
            enabled: true,
            params: None,
            where_clause: None,
            validate: None,
            output_mode: OutputMode::Replace,
            order: 0,
        }],
    });
    debug_assert_eq!(spec.pipeline.len(), 1);
    spec
}

fn steel_pipeline() -> PipelineSpec {
    steel_pipeline_with(
        "steel_transform_1",
        "(+ amount 1)",
        r#"{"amount":{"Integer":41}}"#,
        r#"{"Scalar":"Integer"}"#,
    )
}

fn steel_pipeline_with(
    id: &str,
    script: &str,
    inputs_json: &str,
    output_contract_json: &str,
) -> PipelineSpec {
    let mut spec = PipelineSpec::new(CREATED_AT.to_string());
    spec.pipeline.push(NodeSpec {
        id: "steel".to_string().try_into().expect("valid fixture ID"),
        name: "Steel".to_string(),
        role: None,
        input_source: InputSource::Original,
        join_source: None,
        position: None,
        validations: Vec::new(),
        transformations: vec![TransformationSpec {
            type_name: "SteelLisp".to_string(),
            column: "name".to_string(),
            description: "bounded Steel scripted transformation".to_string(),
            enabled: true,
            params: Some(BTreeMap::from([
                ("id".to_string(), id.to_string()),
                ("script".to_string(), script.to_string()),
                ("inputs_json".to_string(), inputs_json.to_string()),
                (
                    "output_contract_json".to_string(),
                    output_contract_json.to_string(),
                ),
            ])),
            where_clause: None,
            validate: None,
            output_mode: OutputMode::Replace,
            order: 0,
        }],
    });
    spec
}

fn simple_input() -> Result<RuntimeTable, String> {
    let column = RuntimeColumn::text("name", ["alice", "bob"])
        .map_err(|error| format!("simple input column creation failed: {error}"))?;
    RuntimeTable::new(vec![column])
        .map_err(|error| format!("simple input table creation failed: {error}"))
}

fn runtime_value_from_fixture(value: &FixtureValue) -> RuntimeValue {
    match value {
        FixtureValue::Null => RuntimeValue::Null,
        FixtureValue::Boolean(value) => RuntimeValue::Boolean(*value),
        FixtureValue::Integer(value) => RuntimeValue::Integer(*value),
        FixtureValue::FloatBits(bits) => RuntimeValue::Float(f64::from_bits(*bits)),
        FixtureValue::Text(value) => RuntimeValue::Text(value.clone()),
    }
}

fn fixture_value_from_runtime(value: &RuntimeValue) -> FixtureValue {
    match value {
        RuntimeValue::Null => FixtureValue::Null,
        RuntimeValue::Boolean(value) => FixtureValue::Boolean(*value),
        RuntimeValue::Integer(value) => FixtureValue::Integer(*value),
        RuntimeValue::Float(value) => FixtureValue::FloatBits(value.to_bits()),
        RuntimeValue::Text(value) => FixtureValue::Text(value.clone()),
    }
}

fn runtime_table_from_fixture(table: &FixtureTable) -> Result<RuntimeTable, String> {
    let mut columns = Vec::with_capacity(table.columns.len());
    for (column_index, column_name) in table.columns.iter().enumerate() {
        let values = table
            .rows
            .iter()
            .map(|row| {
                row.get(column_index)
                    .map(runtime_value_from_fixture)
                    .ok_or_else(|| format!("row missing fixture column {column_name}"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        columns.push(
            RuntimeColumn::new(column_name.clone(), values)
                .map_err(|error| format!("fixture column conversion failed: {error}"))?,
        );
    }
    RuntimeTable::new(columns).map_err(|error| format!("fixture table conversion failed: {error}"))
}

fn fixture_table_from_runtime(table: &RuntimeTable) -> FixtureTable {
    let columns = table.column_names();
    let rows = (0..table.row_count())
        .map(|row_index| {
            table
                .columns()
                .iter()
                .map(|column| {
                    let idx = match usize::try_from(row_index) {
                        Ok(i) => i,
                        Err(_) => {
                            debug_assert!(false, "row index out of usize range");
                            0
                        }
                    };
                    fixture_value_from_runtime(&column.values()[idx])
                })
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    FixtureTable { columns, rows }
}

fn plan_expectation_from_runtime(plan: &RuntimePlanOutcome) -> PlanOutcomeExpectation {
    match plan {
        RuntimePlanOutcome::Supported | RuntimePlanOutcome::SupportedWithBarriers => {
            PlanOutcomeExpectation {
                supported: true,
                downgrade_reason: None,
            }
        }
        RuntimePlanOutcome::Downgraded { reason } => PlanOutcomeExpectation {
            supported: false,
            downgrade_reason: Some(reason.clone()),
        },
    }
}

fn assert_preflight_metadata(
    result: &RuntimePreflightResult,
    expected_node_count: usize,
) -> Result<(), String> {
    assert_eq!(result.metadata.backend, RuntimeBackend::Polars);
    assert_eq!(result.metadata.plan_outcome, RuntimePlanOutcome::Supported);
    assert_eq!(
        result.metadata.decision_report.mode,
        DecisionReportMode::Preflight
    );
    assert_eq!(
        result.metadata.decision_report.nodes.len(),
        expected_node_count
    );
    assert_eq!(result.pipeline.pipeline.len(), expected_node_count);
    for node in &result.metadata.decision_report.nodes {
        assert_eq!(node.action, NodeActionCode::WouldRun);
        assert_eq!(node.reason, NodeReasonCode::PreflightPlanned);
    }
    Ok(())
}

fn observation_from_runtime(result: &RuntimeExecutionResult) -> RuntimeObservation {
    debug_assert_ne!(result.metadata.backend.as_str(), "");

    let cache_events = result
        .metadata
        .cache_hits
        .saturating_add(result.metadata.cache_misses);
    debug_assert!(cache_events >= result.metadata.cache_hits);
    RuntimeObservation {
        output: Some(fixture_table_from_runtime(&result.output)),
        retained_outputs: BTreeMap::new(),
        validation: ValidationSummaryExpectation {
            warnings: result.validation.warning_count,
            failures: result.validation.error_count,
        },
        plan: plan_expectation_from_runtime(&result.metadata.plan_outcome),
        cache: CacheExpectation {
            lookup_performed: cache_events > 0,
            hit: result.metadata.cache_hits > 0,
            write_performed: false,
        },
        budget: BudgetExpectation {
            within_budget: true,
            failure_label: None,
        },
        error_label: None,
    }
}

fn write_fixture_csv(path: &Path, table: &FixtureTable) -> Result<(), String> {
    debug_assert!(path.file_name().is_some());
    debug_assert!(
        table
            .rows
            .iter()
            .all(|row| row.len() == table.columns.len()),
        "fixture rows must match header width"
    );

    let mut lines = Vec::with_capacity(table.rows.len().saturating_add(1));
    lines.push(table.columns.join(&CSV_DELIMITER.to_string()));
    for row in &table.rows {
        let values = row
            .iter()
            .map(|value| match value {
                FixtureValue::Null => String::new(),
                FixtureValue::Boolean(value) => value.to_string(),
                FixtureValue::Integer(value) => value.to_string(),
                FixtureValue::FloatBits(bits) => f64::from_bits(*bits).to_string(),
                FixtureValue::Text(value) => value.clone(),
            })
            .collect::<Vec<_>>();
        lines.push(values.join(&CSV_DELIMITER.to_string()));
    }
    let content = lines.join(CSV_LINE_ENDING);
    fs::write(path, content).map_err(|error| format!("failed to write fixture csv: {error}"))
}

fn relative_output_path_in(dir: &tempfile::TempDir) -> Result<PathBuf, String> {
    let current_dir = std::env::current_dir()
        .map_err(|error| format!("failed to locate output policy root: {error}"))?;
    dir.path()
        .strip_prefix(current_dir)
        .map(|path| path.join(FILE_OUTPUT_NAME))
        .map_err(|error| format!("temporary sink is outside output policy root: {error}"))
}

fn fixture_pipeline_path() -> PathBuf {
    let runtime_crate_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let Some(workspace_root) = runtime_crate_dir.parent() else {
        return runtime_crate_dir.join(FIXTURE_PIPELINE_SG);
    };
    workspace_root
        .join("seaglass-pipeline")
        .join(FIXTURE_PIPELINE_SG)
}

#[test]
fn in_memory_facade_matches_shared_uppercase_fixture() -> Result<(), String> {
    let fixture = basic_uppercase_fixture();
    let input = runtime_table_from_fixture(&fixture.input)?;
    let result = execute_in_memory(InMemoryRuntimeRequest {
        pipeline: uppercase_pipeline(),
        input,
        options: runtime_options(),
    })
    .map_err(|error| format!("in-memory fixture execution failed: {error}"))?;
    let observation = observation_from_runtime(&result);

    assert_runtime_observation(&fixture.expected, &observation).map_err(|error| error.to_string())
}

#[test]
fn imported_legacy_and_colon_node_ids_execute_in_memory() -> Result<(), Box<dyn std::error::Error>>
{
    let mut serialized = serde_json::to_value(uppercase_pipeline())?;
    let nodes = serialized["pipeline"]
        .as_array_mut()
        .expect("serialized fixture has a node array");
    let mut first = nodes.pop().expect("uppercase fixture has one node");
    first["id"] = serde_json::json!("legacy-process");
    let mut colon = first.clone();
    colon["id"] = serde_json::json!("node:with:colon");
    colon["input_source"] = serde_json::json!("legacy-process");
    let mut final_node = colon.clone();
    final_node["id"] = serde_json::json!("final");
    final_node["input_source"] = serde_json::json!({"Node": "node:with:colon"});
    nodes.extend([first, colon, final_node]);

    let imported: PipelineSpec = serde_json::from_value(serialized)?;
    let input = RuntimeTable::new(vec![RuntimeColumn::text("name", ["alice", "bob"])?])?;
    let result = execute_in_memory(InMemoryRuntimeRequest {
        pipeline: imported,
        input,
        options: runtime_options(),
    })?;
    let values = result.output.column_display_values("name")?;
    assert_eq!(values, vec!["ALICE", "BOB"]);
    assert_eq!(result.metadata.nodes_executed, 3);
    Ok(())
}

#[test]
fn file_facade_matches_shared_uppercase_fixture() -> Result<(), String> {
    debug_assert!(FILE_INPUT_NAME.ends_with(".csv"));
    debug_assert!(FILE_OUTPUT_NAME.ends_with(".csv"));

    let fixture = basic_uppercase_fixture();
    let temp_dir = tempfile::tempdir().map_err(|error| format!("tempdir failed: {error}"))?;
    let input_path = temp_dir.path().join(FILE_INPUT_NAME);
    let output_dir = tempfile::tempdir_in(".")
        .map_err(|error| format!("failed to create contained output directory: {error}"))?;
    let output_path = relative_output_path_in(&output_dir)?;
    write_fixture_csv(&input_path, &fixture.input)?;

    let result = execute_file(FileRuntimeRequest {
        rejected_output_override: None,
        on_failure_override: None,
        pipeline_path: fixture_pipeline_path(),
        import_paths: Vec::new(),
        input_path_override: Some(input_path),
        output_path_override: Some(output_path.clone()),
        options: runtime_options(),
        file_policy: RuntimeFilePolicy {
            require_input_file: true,
            require_output_file: false,
            verify_input_paths: true,
            allow_output_overwrite: false,
            input_load_policy: None,
        },
    })
    .map_err(|error| format!("file fixture execution failed: {error}"))?;
    let observation = observation_from_runtime(&result);

    assert_runtime_observation(&fixture.expected, &observation)
        .map_err(|error| error.to_string())?;
    let written_csv = fs::read_to_string(&output_path)
        .map_err(|error| format!("file facade did not write its output: {error}"))?;
    assert_eq!(written_csv, "name\nALICE\nBOB\n");
    Ok(())
}

#[test]
fn file_facade_rejects_absolute_sink_after_side_effect_free_preflight() -> Result<(), String> {
    let fixture = basic_uppercase_fixture();
    let temp_dir = tempfile::tempdir().map_err(|error| format!("tempdir failed: {error}"))?;
    let input_path = temp_dir.path().join(FILE_INPUT_NAME);
    let output_path = temp_dir.path().join(FILE_OUTPUT_NAME);
    write_fixture_csv(&input_path, &fixture.input)?;

    let request = FileRuntimeRequest {
        rejected_output_override: None,
        on_failure_override: None,
        pipeline_path: fixture_pipeline_path(),
        import_paths: Vec::new(),
        input_path_override: Some(input_path),
        output_path_override: Some(output_path.clone()),
        options: runtime_options(),
        file_policy: RuntimeFilePolicy::default(),
    };
    let preflight_error = preflight_file(request.clone())
        .expect_err("absolute sink must not pass this file plan's native sink policy");
    assert!(
        matches!(
            &preflight_error,
            RuntimeError::ExecutionFailed { .. } | RuntimeError::ExecutionFailedWithReceipt { .. }
        ),
        "expected structured preflight rejection, got {preflight_error:?}"
    );
    assert!(!output_path.exists(), "preflight must not write a sink");

    let error = execute_file(request)
        .expect_err("an absolute sink must not acquire filesystem write authority");
    assert!(
        matches!(
            &error,
            RuntimeError::ExecutionFailed { .. } | RuntimeError::ExecutionFailedWithReceipt { .. }
        ),
        "expected structured sink rejection, got {error:?}"
    );
    assert!(!output_path.exists(), "rejected sink must not be written");
    Ok(())
}

#[test]
fn sg_file_facade_rejects_corrupt_binary_fixture() -> Result<(), String> {
    let dir = tempfile::tempdir().map_err(|error| format!("tempdir failed: {error}"))?;
    let bad_path = dir.path().join("corrupt.sg");
    fs::write(&bad_path, b"not-an-automerge-document")
        .map_err(|error| format!("failed to write corrupt sg fixture: {error}"))?;

    let result = execute_file(FileRuntimeRequest {
        rejected_output_override: None,
        on_failure_override: None,
        pipeline_path: bad_path,
        import_paths: Vec::new(),
        input_path_override: None,
        output_path_override: None,
        options: runtime_options(),
        file_policy: RuntimeFilePolicy::new(),
    });

    let err = match result {
        Ok(_) => return Err("corrupt sg unexpectedly executed".to_string()),
        Err(error) => error,
    };
    assert!(
        matches!(
            &err,
            RuntimeError::PipelineRead { .. } | RuntimeError::PipelineLoad { .. }
        ),
        "expected PipelineRead or PipelineLoad, got: {err:?}"
    );
    let msg = err.to_string();
    assert!(
        msg.contains("Automerge"),
        "error should identify the corrupt sg document: {msg}"
    );
    assert!(
        !msg.contains("Polars"),
        "corrupt sg errors should not leak backend names: {msg}"
    );
    Ok(())
}

#[test]
fn preflight_file_matches_shared_uppercase_fixture_without_side_effects() -> Result<(), String> {
    debug_assert!(FILE_INPUT_NAME.ends_with(".csv"));
    debug_assert!(FILE_OUTPUT_NAME.ends_with(".csv"));

    let fixture = basic_uppercase_fixture();
    let temp_dir = tempfile::tempdir().map_err(|error| format!("tempdir failed: {error}"))?;
    let input_path = temp_dir.path().join(FILE_INPUT_NAME);
    let output_dir = tempfile::tempdir_in(".")
        .map_err(|error| format!("failed to create contained output directory: {error}"))?;
    let output_path = relative_output_path_in(&output_dir)?;
    write_fixture_csv(&input_path, &fixture.input)?;

    let result = preflight_file(FileRuntimeRequest {
        rejected_output_override: None,
        on_failure_override: None,
        pipeline_path: fixture_pipeline_path(),
        import_paths: Vec::new(),
        input_path_override: Some(input_path),
        output_path_override: Some(output_path.clone()),
        options: ExecutionOptions::default(),
        file_policy: RuntimeFilePolicy {
            require_input_file: true,
            require_output_file: false,
            verify_input_paths: true,
            allow_output_overwrite: false,
            input_load_policy: None,
        },
    })
    .map_err(|error| format!("file preflight failed: {error}"))?;

    assert_preflight_metadata(&result, 1)?;
    assert!(
        !output_path.exists(),
        "preflight must not write the configured output path: {output_path:?}"
    );
    Ok(())
}

#[test]
fn preflight_file_rejects_missing_input_file() -> Result<(), String> {
    let dir = tempfile::tempdir().map_err(|error| format!("tempdir failed: {error}"))?;
    let missing_input_path = dir.path().join("missing.csv");
    let output_dir = tempfile::tempdir_in(".")
        .map_err(|error| format!("failed to create contained output directory: {error}"))?;
    let output_path = relative_output_path_in(&output_dir)?;

    let result = preflight_file(FileRuntimeRequest {
        rejected_output_override: None,
        on_failure_override: None,
        pipeline_path: fixture_pipeline_path(),
        import_paths: Vec::new(),
        input_path_override: Some(missing_input_path),
        output_path_override: Some(output_path),
        options: ExecutionOptions::default(),
        file_policy: RuntimeFilePolicy {
            require_input_file: true,
            require_output_file: false,
            verify_input_paths: true,
            allow_output_overwrite: false,
            input_load_policy: None,
        },
    });

    let err = match result {
        Ok(_) => return Err("missing input unexpectedly preflighted".to_string()),
        Err(error) => error,
    };
    let msg = err.to_string();
    let msg_lower = msg.to_ascii_lowercase();
    assert!(
        msg_lower.contains("input"),
        "missing-input error should mention input: {msg}"
    );
    assert!(
        !msg.contains("Polars"),
        "missing-input preflight errors should not leak backend names: {msg}"
    );
    Ok(())
}

#[test]
fn preflight_prepared_file_matches_shared_uppercase_fixture_without_side_effects(
) -> Result<(), String> {
    debug_assert!(FILE_INPUT_NAME.ends_with(".csv"));
    debug_assert!(FILE_OUTPUT_NAME.ends_with(".csv"));

    let fixture = basic_uppercase_fixture();
    let temp_dir = tempfile::tempdir().map_err(|error| format!("tempdir failed: {error}"))?;
    let input_path = temp_dir.path().join(FILE_INPUT_NAME);
    let output_dir = tempfile::tempdir_in(".")
        .map_err(|error| format!("failed to create contained output directory: {error}"))?;
    let output_path = relative_output_path_in(&output_dir)?;
    write_fixture_csv(&input_path, &fixture.input)?;

    let prepared = prepare_file_runtime_request(FileRuntimeRequest {
        rejected_output_override: None,
        on_failure_override: None,
        pipeline_path: fixture_pipeline_path(),
        import_paths: Vec::new(),
        input_path_override: Some(input_path),
        output_path_override: Some(output_path.clone()),
        options: ExecutionOptions::default(),
        file_policy: RuntimeFilePolicy {
            require_input_file: true,
            require_output_file: false,
            verify_input_paths: true,
            allow_output_overwrite: false,
            input_load_policy: None,
        },
    })
    .map_err(|error| format!("file preparation failed: {error}"))?;

    let result = preflight_prepared_file(prepared)
        .map_err(|error| format!("prepared-file preflight failed: {error}"))?;

    assert_preflight_metadata(&result, 1)?;
    assert!(
        !output_path.exists(),
        "preflight must not write the configured output path: {output_path:?}"
    );
    Ok(())
}

#[test]
fn preflight_prepared_file_rejects_invalid_spec() -> Result<(), String> {
    let mut pipeline = uppercase_pipeline();
    pipeline.pipeline.push(NodeSpec {
        id: "upper".to_string().try_into().expect("valid fixture ID"),
        name: "Duplicate Upper".to_string(),
        role: None,
        input_source: InputSource::Original,
        join_source: None,
        position: None,
        validations: Vec::new(),
        transformations: Vec::new(),
    });

    let result = preflight_prepared_file(PreparedFileRuntimeRequest {
        pipeline,
        options: ExecutionOptions::default(),
        cache_config: None,
    });

    let err = match result {
        Ok(_) => return Err("invalid prepared spec unexpectedly preflighted".to_string()),
        Err(error) => error,
    };
    let msg = err.to_string();
    let msg_lower = msg.to_ascii_lowercase();
    assert!(
        msg_lower.contains("node id not unique") || msg_lower.contains("duplicate"),
        "invalid prepared-spec error should mention the duplicate node: {msg}"
    );
    assert!(
        !msg.contains("Polars"),
        "invalid-spec preflight errors should not leak backend names: {msg}"
    );
    Ok(())
}

#[test]
fn in_memory_passthrough_returns_input_data() -> Result<(), String> {
    let result = execute_in_memory(InMemoryRuntimeRequest {
        pipeline: passthrough_pipeline(),
        input: simple_input()?,
        options: runtime_options(),
    })
    .map_err(|error| format!("passthrough execution failed: {error}"))?;

    assert_eq!(result.output.row_count(), 2);
    assert_eq!(result.output.column_count(), 1);
    assert_eq!(result.metadata.backend.as_str(), "polars");
    Ok(())
}

#[test]
fn in_memory_uppercase_transforms_data() -> Result<(), String> {
    let result = execute_in_memory(InMemoryRuntimeRequest {
        pipeline: uppercase_pipeline(),
        input: simple_input()?,
        options: runtime_options(),
    })
    .map_err(|error| format!("uppercase execution failed: {error}"))?;

    let values = result
        .output
        .column_display_values("name")
        .map_err(|error| format!("failed to read uppercase column values: {error}"))?;
    assert_eq!(values, vec!["ALICE", "BOB"]);
    assert!(result.metadata.nodes_executed > 0);
    Ok(())
}

#[test]
fn preflight_in_memory_matches_shared_decision_shape() -> Result<(), String> {
    let result = preflight_in_memory(InMemoryRuntimeRequest {
        pipeline: uppercase_pipeline(),
        input: simple_input()?,
        options: ExecutionOptions::default(),
    })
    .map_err(|error| format!("in-memory preflight failed: {error}"))?;

    assert_preflight_metadata(&result, 1)?;
    Ok(())
}

#[test]
fn preflight_in_memory_rejects_steel_without_policy() -> Result<(), String> {
    let error = preflight_in_memory(InMemoryRuntimeRequest {
        pipeline: steel_pipeline(),
        input: simple_input()?,
        options: ExecutionOptions::default(),
    })
    .expect_err("default runtime policy should reject Steel before preflight planning");

    match error {
        RuntimeError::SteelUnsupportedPolicy { reason } => {
            assert!(reason.contains("Steel scripted transformations"));
            assert!(reason.contains("policy"));
        }
        other => return Err(format!("expected SteelUnsupportedPolicy, got {other:?}")),
    }
    Ok(())
}

#[test]
fn in_memory_default_policy_rejects_steel_scripted_transformation() -> Result<(), String> {
    let error = execute_in_memory(InMemoryRuntimeRequest {
        pipeline: steel_pipeline(),
        input: simple_input()?,
        options: runtime_options(),
    })
    .expect_err("default runtime policy should reject Steel before execution");

    match error {
        RuntimeError::SteelUnsupportedPolicy { reason } => {
            assert!(reason.contains("Steel scripted transformations"));
            assert!(reason.contains("policy"));
        }
        other => return Err(format!("expected SteelUnsupportedPolicy, got {other:?}")),
    }
    Ok(())
}

#[test]
fn in_memory_empty_runtime_policy_fingerprint_fails_closed() -> Result<(), String> {
    let mut options = runtime_options();
    options.extension_policy =
        RuntimeExtensionPolicy::allow_steel_scripted_transformations(EMPTY_POLICY_FINGERPRINT);

    let error = execute_in_memory(InMemoryRuntimeRequest {
        pipeline: passthrough_pipeline(),
        input: simple_input()?,
        options,
    })
    .expect_err("empty runtime policy fingerprint should fail before execution");

    match error {
        RuntimeError::InvalidRequest { reason } => {
            assert!(reason.contains(POLICY_FINGERPRINT_ERROR));
        }
        other => return Err(format!("expected InvalidRequest, got {other:?}")),
    }
    Ok(())
}

#[cfg(not(feature = "steel-engine"))]
#[test]
fn in_memory_explicit_policy_reaches_steel_boundary() -> Result<(), String> {
    let mut options = runtime_options();
    options.extension_policy =
        RuntimeExtensionPolicy::allow_steel_scripted_transformations("facade-test-policy-v1");

    let error = execute_in_memory(InMemoryRuntimeRequest {
        pipeline: steel_pipeline(),
        input: simple_input()?,
        options,
    })
    .expect_err("default build should surface seaglass-steel engine diagnostic");

    match error {
        RuntimeError::SteelExecution { reason } => {
            assert!(reason.contains("failed to evaluate Steel transformation"));
            assert!(reason.contains("seaglass-steel `engine` feature"));
        }
        other => return Err(format!("expected SteelExecution, got {other:?}")),
    }
    Ok(())
}

#[cfg(feature = "steel-engine")]
#[test]
fn in_memory_explicit_policy_materializes_steel_output() -> Result<(), String> {
    let mut options = runtime_options();
    options.extension_policy =
        RuntimeExtensionPolicy::allow_steel_scripted_transformations("facade-test-policy-v1");

    let result = execute_in_memory(InMemoryRuntimeRequest {
        pipeline: steel_pipeline(),
        input: simple_input()?,
        options,
    })
    .map_err(|error| format!("enabled Steel execution failed: {error}"))?;

    assert_eq!(result.output.column_names(), vec!["value"]);
    assert_eq!(
        result
            .output
            .column_display_values("value")
            .map_err(|error| format!("failed to read Steel output: {error}"))?,
        vec!["42"]
    );
    assert_eq!(result.metadata.steel_transformations.len(), 1);
    assert_eq!(
        result.metadata.steel_transformations[0].transformation_id,
        "steel_transform_1"
    );
    Ok(())
}

#[cfg(feature = "steel-engine")]
#[test]
fn in_memory_explicit_policy_materializes_steel_row_output() -> Result<(), String> {
    let mut options = runtime_options();
    options.extension_policy =
        RuntimeExtensionPolicy::allow_steel_scripted_transformations("facade-test-policy-v1");

    let result = execute_in_memory(InMemoryRuntimeRequest {
        pipeline: steel_pipeline_with(
            "steel_row_transform",
            r#"(list (+ amount 1) "ok")"#,
            r#"{"amount":{"Integer":41}}"#,
            r#"{"Row":{"answer":"Integer","label":"String"}}"#,
        ),
        input: simple_input()?,
        options,
    })
    .map_err(|error| format!("enabled Steel row execution failed: {error}"))?;

    assert_eq!(result.output.column_names(), vec!["answer", "label"]);
    assert_eq!(
        result
            .output
            .column_display_values("answer")
            .map_err(|error| format!("failed to read Steel row answer: {error}"))?,
        vec!["42"]
    );
    assert_eq!(
        result
            .output
            .column_display_values("label")
            .map_err(|error| format!("failed to read Steel row label: {error}"))?,
        vec!["ok"]
    );
    assert_eq!(result.metadata.steel_transformations.len(), 1);
    Ok(())
}

#[cfg(feature = "steel-engine")]
#[test]
fn in_memory_explicit_policy_materializes_steel_table_output() -> Result<(), String> {
    let mut options = runtime_options();
    options.extension_policy =
        RuntimeExtensionPolicy::allow_steel_scripted_transformations("facade-test-policy-v1");

    let result = execute_in_memory(InMemoryRuntimeRequest {
        pipeline: steel_pipeline_with(
            "steel_table_transform",
            r#"(list (list 1 "a") (list 2 "b"))"#,
            r#"{}"#,
            r#"{"Table":{"id":"Integer","label":"String"}}"#,
        ),
        input: simple_input()?,
        options,
    })
    .map_err(|error| format!("enabled Steel table execution failed: {error}"))?;

    assert_eq!(result.output.column_names(), vec!["id", "label"]);
    assert_eq!(
        result
            .output
            .column_display_values("id")
            .map_err(|error| format!("failed to read Steel table id: {error}"))?,
        vec!["1", "2"]
    );
    assert_eq!(
        result
            .output
            .column_display_values("label")
            .map_err(|error| format!("failed to read Steel table label: {error}"))?,
        vec!["a", "b"]
    );
    assert_eq!(result.metadata.steel_transformations.len(), 1);
    Ok(())
}

#[test]
fn public_runtime_extension_policy_fingerprint_is_stable_and_policy_sensitive() {
    let reject = RuntimeExtensionPolicy::default();
    let allow = RuntimeExtensionPolicy::allow_steel_scripted_transformations("policy-v1");

    assert_eq!(
        reject.fingerprint(),
        RuntimeExtensionPolicy::default().fingerprint()
    );
    assert_ne!(reject.fingerprint(), allow.fingerprint());
}

#[test]
fn in_memory_empty_table_succeeds() -> Result<(), String> {
    let result = execute_in_memory(InMemoryRuntimeRequest {
        pipeline: passthrough_pipeline(),
        input: RuntimeTable::empty(),
        options: runtime_options(),
    })
    .map_err(|error| format!("empty-table execution failed: {error}"))?;

    assert_eq!(result.output.row_count(), 0);
    Ok(())
}

#[test]
fn malformed_table_column_length_mismatch() -> Result<(), String> {
    let col_a = RuntimeColumn::text("a", ["x", "y"])
        .map_err(|error| format!("valid column a failed: {error}"))?;
    let col_b = RuntimeColumn::text("b", ["z"])
        .map_err(|error| format!("valid column b failed: {error}"))?;
    let err = match RuntimeTable::new(vec![col_a, col_b]) {
        Ok(_) => return Err("mismatched columns unexpectedly built a table".to_string()),
        Err(error) => error,
    };

    assert!(matches!(
        err,
        RuntimeTableError::ColumnLengthMismatch { .. }
    ));
    let msg = err.to_string();
    assert!(
        msg.contains("b"),
        "error should name the invalid column: {msg}"
    );
    Ok(())
}

#[test]
fn malformed_table_empty_column_name() -> Result<(), String> {
    let err = match RuntimeColumn::text("", ["x"]) {
        Ok(_) => return Err("empty column name unexpectedly succeeded".to_string()),
        Err(error) => error,
    };
    assert!(matches!(err, RuntimeTableError::EmptyColumnName));
    Ok(())
}

#[test]
fn file_runtime_missing_pipeline_returns_structured_error() -> Result<(), String> {
    let result = execute_file(FileRuntimeRequest {
        rejected_output_override: None,
        on_failure_override: None,
        pipeline_path: PathBuf::from("/nonexistent/pipeline.ncl"),
        import_paths: Vec::new(),
        input_path_override: None,
        output_path_override: None,
        options: runtime_options(),
        file_policy: RuntimeFilePolicy::new(),
    });

    let err = match result {
        Ok(_) => return Err("missing pipeline unexpectedly executed".to_string()),
        Err(error) => error,
    };
    assert!(
        matches!(
            err,
            RuntimeError::PipelineRead { .. } | RuntimeError::PipelineLoad { .. }
        ),
        "expected PipelineRead or PipelineLoad, got: {err:?}"
    );
    let msg = err.to_string();
    assert!(
        msg.contains("nonexistent"),
        "error should name the missing path: {msg}"
    );
    assert!(
        !msg.contains("Polars"),
        "product error should not leak backend names: {msg}"
    );
    Ok(())
}

#[test]
fn file_runtime_unsupported_extension_returns_structured_error() -> Result<(), String> {
    let result = execute_file(FileRuntimeRequest {
        rejected_output_override: None,
        on_failure_override: None,
        pipeline_path: PathBuf::from("pipeline.toml"),
        import_paths: Vec::new(),
        input_path_override: None,
        output_path_override: None,
        options: runtime_options(),
        file_policy: RuntimeFilePolicy::new(),
    });

    let err = match result {
        Ok(_) => return Err("unsupported extension unexpectedly executed".to_string()),
        Err(error) => error,
    };
    assert!(matches!(
        err,
        RuntimeError::UnsupportedPipelineFormat { .. }
    ));
    let msg = err.to_string();
    assert!(
        msg.contains(".ncl"),
        "error should hint at supported formats: {msg}"
    );
    Ok(())
}

#[test]
fn file_runtime_missing_input_file_policy_error() -> Result<(), String> {
    let dir = tempfile::tempdir().map_err(|error| format!("tempdir failed: {error}"))?;
    let pipeline_path = dir.path().join("pipeline.json");
    std::fs::write(
        &pipeline_path,
        serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": [], "output_file": "out.csv" },
            "pipeline": []
        })
        .to_string(),
    )
    .map_err(|error| format!("failed to write missing-input fixture: {error}"))?;

    let result = prepare_file_runtime_request(FileRuntimeRequest {
        rejected_output_override: None,
        on_failure_override: None,
        pipeline_path,
        import_paths: Vec::new(),
        input_path_override: None,
        output_path_override: None,
        options: runtime_options(),
        file_policy: RuntimeFilePolicy {
            require_input_file: true,
            require_output_file: false,
            verify_input_paths: false,
            allow_output_overwrite: false,
            input_load_policy: None,
        },
    });

    let err = match result {
        Ok(_) => return Err("missing input policy unexpectedly passed".to_string()),
        Err(error) => error,
    };
    assert!(matches!(
        err,
        RuntimeError::PipelineValidationWithReceipt { .. }
    ));
    let msg = err.to_string();
    assert!(
        msg.contains("input file"),
        "error should identify the issue: {msg}"
    );
    Ok(())
}

#[test]
fn in_memory_result_includes_validation_summary() -> Result<(), String> {
    let result = execute_in_memory(InMemoryRuntimeRequest {
        pipeline: passthrough_pipeline(),
        input: simple_input()?,
        options: runtime_options(),
    })
    .map_err(|error| format!("validation summary execution failed: {error}"))?;

    assert_eq!(result.validation.error_count, 0);
    assert_eq!(result.validation.warning_count, 0);
    Ok(())
}

#[test]
fn in_memory_result_includes_plan_outcome() -> Result<(), String> {
    let result = execute_in_memory(InMemoryRuntimeRequest {
        pipeline: passthrough_pipeline(),
        input: simple_input()?,
        options: runtime_options(),
    })
    .map_err(|error| format!("plan outcome execution failed: {error}"))?;

    assert!(
        matches!(
            result.metadata.plan_outcome,
            seaglass_runtime::RuntimePlanOutcome::Supported
                | seaglass_runtime::RuntimePlanOutcome::SupportedWithBarriers
                | seaglass_runtime::RuntimePlanOutcome::Downgraded { .. }
        ),
        "plan_outcome should be a valid variant"
    );
    assert_eq!(
        result.metadata.steel_transformations.len(),
        0,
        "non-Steel pipeline should not report Steel provenance identity"
    );
    Ok(())
}
