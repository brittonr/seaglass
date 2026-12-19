#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use chrono::{DateTime, Utc};
use seaglass_runtime::{
    execute_file, execute_in_memory, ExecutionOptions, FileRuntimeRequest, InMemoryRuntimeRequest,
    InputSource, NodeSpec, OutputMode, PipelineSpec, RuntimeColumn, RuntimeFilePolicy,
    RuntimeTable, TransformationSpec,
};
use std::path::PathBuf;

const CREATED_AT: &str = "2026-04-24T00:00:00Z";
const EXECUTION_AT: &str = "2026-04-24T00:00:00Z";

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn uppercase_spec() -> PipelineSpec {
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

fn simple_input() -> Result<RuntimeTable, String> {
    let column = RuntimeColumn::text("name", ["alice", "bob"])
        .map_err(|error| format!("simple input column creation failed: {error}"))?;
    RuntimeTable::new(vec![column])
        .map_err(|error| format!("simple input table creation failed: {error}"))
}

fn replay_options() -> Result<ExecutionOptions, String> {
    let mut options = ExecutionOptions::new();
    options.execution_timestamp = Some(
        DateTime::parse_from_rfc3339(EXECUTION_AT)
            .map_err(|error| format!("failed to parse execution timestamp: {error}"))?
            .with_timezone(&Utc),
    );
    options.require_explicit_execution_timestamp = true;
    Ok(options)
}

/// File policy for a fixture pipeline that reads an input override and writes no output file.
fn input_only_policy() -> RuntimeFilePolicy {
    RuntimeFilePolicy {
        require_input_file: true,
        require_output_file: false,
        verify_input_paths: true,
        allow_output_overwrite: false,
        input_load_policy: None,
    }
}

#[test]
fn in_memory_and_file_json_produce_same_output() -> Result<(), String> {
    let in_memory_result = execute_in_memory(InMemoryRuntimeRequest {
        pipeline: uppercase_spec(),
        input: simple_input()?,
        options: replay_options()?,
    })
    .map_err(|error| format!("in-memory runtime failed: {error}"))?;

    // The fixture once used the Nickel field `index` instead of the JSON field `order` and had
    // no input, so this run always failed to load and the comparison never happened.
    let file_result = execute_file(FileRuntimeRequest {
        rejected_output_override: None,
        on_failure_override: None,
        pipeline_path: fixture_path("uppercase.json"),
        import_paths: Vec::new(),
        input_path_override: Some(fixture_path("names.csv")),
        output_path_override: None,
        options: replay_options()?,
        file_policy: input_only_policy(),
    })
    .map_err(|error| format!("file runtime failed: {error}"))?;

    let in_memory_names = in_memory_result
        .output
        .column_display_values("name")
        .map_err(|error| format!("failed to read name column: {error}"))?;
    assert_eq!(in_memory_names, vec!["ALICE", "BOB"]);
    let file_names = file_result
        .output
        .column_display_values("name")
        .map_err(|error| format!("failed to read file name column: {error}"))?;
    assert_eq!(
        file_names, in_memory_names,
        "the JSON file matches the in-memory spec"
    );

    assert_eq!(
        in_memory_result.metadata.backend.as_str(),
        "polars",
        "backend should be polars"
    );
    assert_eq!(file_result.metadata.backend.as_str(), "polars");

    Ok(())
}

#[test]
fn json_compatibility_format_loads_successfully() -> Result<(), String> {
    let result = execute_file(FileRuntimeRequest {
        rejected_output_override: None,
        on_failure_override: None,
        pipeline_path: fixture_path("passthrough.json"),
        import_paths: Vec::new(),
        input_path_override: Some(fixture_path("names.csv")),
        output_path_override: None,
        options: replay_options()?,
        file_policy: input_only_policy(),
    })
    .map_err(|error| format!("passthrough JSON runtime failed: {error}"))?;

    let names = result
        .output
        .column_display_values("name")
        .map_err(|error| format!("failed to read name column: {error}"))?;
    assert_eq!(
        names,
        vec!["alice", "bob"],
        "a pipeline with no nodes passes rows through"
    );
    assert_eq!(result.metadata.backend.as_str(), "polars");

    Ok(())
}

#[test]
fn negative_missing_file_returns_structured_error() -> Result<(), String> {
    let result = execute_file(FileRuntimeRequest {
        rejected_output_override: None,
        on_failure_override: None,
        pipeline_path: fixture_path("nonexistent.json"),
        import_paths: Vec::new(),
        input_path_override: None,
        output_path_override: None,
        options: replay_options()?,
        file_policy: RuntimeFilePolicy::new(),
    });

    let err = match result {
        Ok(_) => return Err("missing file unexpectedly succeeded".to_string()),
        Err(error) => error,
    };
    let msg = err.to_string();
    assert!(
        msg.contains("nonexistent"),
        "error should name the missing file: {msg}"
    );
    assert!(
        !msg.contains("Polars"),
        "missing-file errors should not leak backend names: {msg}"
    );

    Ok(())
}

#[test]
fn negative_invalid_syntax_returns_structured_error() -> Result<(), String> {
    debug_assert_ne!(CREATED_AT, "");

    let dir = tempfile::tempdir().map_err(|error| format!("tempdir failed: {error}"))?;
    let bad_path = dir.path().join("bad.json");
    std::fs::write(&bad_path, "not valid json {{{")
        .map_err(|error| format!("failed to write invalid json fixture: {error}"))?;

    let result = execute_file(FileRuntimeRequest {
        rejected_output_override: None,
        on_failure_override: None,
        pipeline_path: bad_path,
        import_paths: Vec::new(),
        input_path_override: None,
        output_path_override: None,
        options: replay_options()?,
        file_policy: RuntimeFilePolicy {
            require_input_file: false,
            require_output_file: false,
            verify_input_paths: false,
            allow_output_overwrite: false,
            input_load_policy: None,
        },
    });

    let err = match result {
        Ok(_) => return Err("invalid json unexpectedly loaded".to_string()),
        Err(error) => error,
    };
    let msg = err.to_string();
    assert!(
        !msg.contains("Polars"),
        "parse errors should not leak Polars backend type: {msg}"
    );
    assert!(
        !msg.contains("DataFrame"),
        "parse errors should not leak DataFrame backend type: {msg}"
    );

    Ok(())
}
