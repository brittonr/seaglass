const ARG_SECOND_INDEX: usize = 1;
const DEFAULT_INPUT_ROWS: usize = 3;
const DEFAULT_SCHEMA: &str = "fixture:string";
const EXECUTION_OPTIONS_FINGERPRINT: &str = "blake3:execution-options:default";
const MISSING_TRANSFORM_KIND: &str = "MissingTransform";
const RUN_COMPLETED_MESSAGE: &str = "run completed with fixture provenance";
const SCHEMA_FINGERPRINT: &str = "blake3:schema:fixture";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct FixtureError {
    pub code: String,
    pub field: Option<String>,
    pub message: String,
}

#[derive(Debug, Default)]
pub(super) struct Workspace {
    pipeline_id: Option<String>,
    rows: std::collections::BTreeMap<String, usize>,
    schemas: std::collections::BTreeMap<String, String>,
    provenance: std::collections::BTreeMap<String, String>,
}

pub(super) fn execute_command(
    command: &crate::transcript::grammar::Command,
    workspace: &mut Workspace,
    captured_error: Option<&FixtureError>,
) -> std::result::Result<String, FixtureError> {
    debug_assert!(!command.source.is_empty());
    debug_assert!(command.source.split_whitespace().next().is_some());

    let args: Vec<&str> = command.source.split_whitespace().skip(1).collect();
    match command.kind {
        crate::transcript::grammar::CommandKind::PipelineNew => create_pipeline(&args, workspace),
        crate::transcript::grammar::CommandKind::InputCsv => register_csv(&args, workspace),
        crate::transcript::grammar::CommandKind::TransformAdd => add_transform(&args, workspace),
        crate::transcript::grammar::CommandKind::ValidationAdd => {
            Ok(format!("validation registered: {}", args.join(" ")))
        }
        crate::transcript::grammar::CommandKind::Run => run_pipeline(workspace),
        crate::transcript::grammar::CommandKind::AssertOutputSchema => {
            assert_output_schema(&args, workspace)
        }
        crate::transcript::grammar::CommandKind::AssertRows => assert_rows(&args, workspace),
        crate::transcript::grammar::CommandKind::AssertContains => {
            assert_contains(&args, captured_error)
        }
        crate::transcript::grammar::CommandKind::AssertProvenance => {
            assert_provenance(&args, workspace)
        }
        crate::transcript::grammar::CommandKind::AssertError => assert_error(&args, captured_error),
    }
}

fn create_pipeline(
    args: &[&str],
    workspace: &mut Workspace,
) -> std::result::Result<String, FixtureError> {
    let Some(pipeline_id) = args.first() else {
        return Err(fixture_error("missing-argument", Some("pipeline-id")));
    };

    workspace.pipeline_id = Some((*pipeline_id).to_string());
    workspace.rows.clear();
    workspace.schemas.clear();
    workspace.provenance.clear();
    workspace.provenance.insert(
        "pipeline.fingerprint".to_string(),
        format!("blake3:pipeline:{pipeline_id}"),
    );
    Ok(format!("pipeline created: {pipeline_id}"))
}

fn register_csv(
    args: &[&str],
    workspace: &mut Workspace,
) -> std::result::Result<String, FixtureError> {
    require_pipeline(workspace)?;
    let Some(input_id) = args.first() else {
        return Err(fixture_error("missing-argument", Some("input-id")));
    };
    let Some(path) = args.get(ARG_SECOND_INDEX) else {
        return Err(fixture_error("missing-argument", Some("path")));
    };
    debug_assert!(!input_id.is_empty());
    debug_assert!(!path.is_empty());

    let rows = argument_value(args, "rows")
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(DEFAULT_INPUT_ROWS);
    let schema = argument_value(args, "schema").unwrap_or(DEFAULT_SCHEMA);
    workspace.rows.insert((*input_id).to_string(), rows);
    workspace
        .schemas
        .insert((*input_id).to_string(), schema.to_string());
    workspace.provenance.insert(
        "input.fingerprint".to_string(),
        format!("blake3:input:{input_id}:{path}"),
    );
    Ok(format!("input registered: {input_id}"))
}

fn add_transform(
    args: &[&str],
    workspace: &mut Workspace,
) -> std::result::Result<String, FixtureError> {
    require_pipeline(workspace)?;
    let Some(node_id) = args.first() else {
        return Err(fixture_error("missing-argument", Some("node-id")));
    };
    let Some(transform_kind) = args.get(ARG_SECOND_INDEX) else {
        return Err(fixture_error("missing-argument", Some("transform-kind")));
    };
    debug_assert!(!node_id.is_empty());
    debug_assert!(!transform_kind.is_empty());
    if *transform_kind == MISSING_TRANSFORM_KIND {
        return Err(fixture_error(
            "unsupported-transformation",
            Some("transform.kind"),
        ));
    }

    let source_id = argument_value(args, "source").unwrap_or("customers");
    let rows = workspace.rows.get(source_id).copied().unwrap_or_default();
    let schema = workspace
        .schemas
        .get(source_id)
        .cloned()
        .unwrap_or_else(|| DEFAULT_SCHEMA.to_string());
    workspace.rows.insert((*node_id).to_string(), rows);
    workspace.schemas.insert((*node_id).to_string(), schema);
    workspace.provenance.insert(
        "node.fingerprint".to_string(),
        format!("blake3:node:{node_id}:{transform_kind}"),
    );
    Ok(format!("transform registered: {node_id}"))
}

fn run_pipeline(workspace: &mut Workspace) -> std::result::Result<String, FixtureError> {
    require_pipeline(workspace)?;
    workspace.provenance.insert(
        "schema.fingerprint".to_string(),
        SCHEMA_FINGERPRINT.to_string(),
    );
    workspace.provenance.insert(
        "execution-options.fingerprint".to_string(),
        EXECUTION_OPTIONS_FINGERPRINT.to_string(),
    );
    Ok(RUN_COMPLETED_MESSAGE.to_string())
}

fn assert_output_schema(
    args: &[&str],
    workspace: &Workspace,
) -> std::result::Result<String, FixtureError> {
    let Some(target_id) = args.first() else {
        return Err(fixture_error("missing-argument", Some("target-id")));
    };
    let Some(expected_schema) = args.get(ARG_SECOND_INDEX) else {
        return Err(fixture_error("missing-argument", Some("schema")));
    };
    let actual_schema = workspace.schemas.get(*target_id).map(String::as_str);
    if actual_schema == Some(*expected_schema) {
        Ok(format!("schema matched: {target_id}"))
    } else {
        Err(fixture_error("assertion-failed", Some("output-schema")))
    }
}

fn assert_rows(args: &[&str], workspace: &Workspace) -> std::result::Result<String, FixtureError> {
    let Some(target_id) = args.first() else {
        return Err(fixture_error("missing-argument", Some("target-id")));
    };
    let Some(expected_rows) = args
        .get(ARG_SECOND_INDEX)
        .and_then(|raw_rows| raw_rows.parse::<usize>().ok())
    else {
        return Err(fixture_error("missing-argument", Some("expected-count")));
    };
    if workspace.rows.get(*target_id).copied() == Some(expected_rows) {
        Ok(format!("rows matched: {target_id}={expected_rows}"))
    } else {
        Err(fixture_error("assertion-failed", Some("rows")))
    }
}

fn assert_contains(
    args: &[&str],
    captured_error: Option<&FixtureError>,
) -> std::result::Result<String, FixtureError> {
    let expected_text = args.join(" ");
    if expected_text.is_empty() {
        return Err(fixture_error("missing-argument", Some("stable-text")));
    }
    if let Some(error) = captured_error {
        if error.message.contains(&expected_text) || error.code.contains(&expected_text) {
            return Ok(format!("diagnostic contained: {expected_text}"));
        }
    } else if RUN_COMPLETED_MESSAGE.contains(&expected_text)
        || "pipeline created".contains(&expected_text)
    {
        return Ok(format!("output contained: {expected_text}"));
    }

    Err(fixture_error("assertion-failed", Some("contains")))
}

fn assert_provenance(
    args: &[&str],
    workspace: &Workspace,
) -> std::result::Result<String, FixtureError> {
    let Some(field_path) = args.first() else {
        return Err(fixture_error("missing-argument", Some("field-path")));
    };
    let Some(expected_value) = args.get(ARG_SECOND_INDEX) else {
        return Err(fixture_error("missing-argument", Some("expected-value")));
    };
    if workspace.provenance.get(*field_path).map(String::as_str) == Some(*expected_value) {
        Ok(format!("provenance matched: {field_path}"))
    } else {
        Err(fixture_error("assertion-failed", Some(*field_path)))
    }
}

fn assert_error(
    args: &[&str],
    captured_error: Option<&FixtureError>,
) -> std::result::Result<String, FixtureError> {
    let Some(expected_code_or_field) = args.first() else {
        return Err(fixture_error("missing-argument", Some("code-or-field")));
    };
    let Some(error) = captured_error else {
        return Err(fixture_error("missing-error", Some("assert.error")));
    };

    if error.code == *expected_code_or_field
        || error.field.as_deref() == Some(*expected_code_or_field)
    {
        Ok(format!("error matched: {expected_code_or_field}"))
    } else {
        Err(fixture_error("assertion-failed", Some("error")))
    }
}

fn require_pipeline(workspace: &Workspace) -> std::result::Result<(), FixtureError> {
    if workspace.pipeline_id.is_some() {
        Ok(())
    } else {
        Err(fixture_error("missing-pipeline", Some("pipeline")))
    }
}

fn argument_value<'a>(args: &'a [&str], key: &str) -> Option<&'a str> {
    let prefix = format!("{key}=");
    args.iter()
        .find_map(|argument| argument.strip_prefix(&prefix))
}

fn fixture_error(code: &str, field: Option<&str>) -> FixtureError {
    let message = match field {
        Some(field) => format!("{code} for {field}"),
        None => code.to_string(),
    };
    FixtureError {
        code: code.to_string(),
        field: field.map(str::to_string),
        message,
    }
}
