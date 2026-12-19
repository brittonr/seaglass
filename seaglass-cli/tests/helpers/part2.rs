fn append_transformations(buffer: &mut NickelBuffer, transformations: &[TransformConfig]) {
    debug_assert!(
        transformations
            .iter()
            .all(|transform| !transform.type_name.is_empty()),
        "transform type names must be present"
    );
    debug_assert!(
        transformations
            .iter()
            .all(|transform| !transform.column.is_empty()),
        "transform columns must be present"
    );
    buffer.push_line("      transformations = [");
    let transform_count = transformations.len();
    for (index, transform) in transformations.iter().enumerate() {
        if let Some(expression) = &transform.nickel_expression {
            let suffix = if index + 1 < transform_count { "," } else { "" };
            buffer.push_line(&format!("        {expression}{suffix}"));
            continue;
        }
        buffer.push_line("        {");
        buffer.push_line(&format!("          column = \"{}\",", transform.column));
        buffer.push_line("          description = \"test transform\",");
        buffer.push_line("          enabled = true,");
        buffer.push_line(&format!("          index = {index},"));
        append_params_block(buffer, &transform.params);
        if let Some(where_clause) = transform.where_clause.as_ref() {
            buffer.push_escaped_line(EscapedLine {
                prefix: "          where_clause = \"",
                value: where_clause,
                suffix: "\",",
            });
        }
        if let Some(output_mode) = transform.output_mode.as_ref() {
            buffer.push_line(&format!("          output_mode = {output_mode},"));
        }
        buffer.push_line(&format!("          type = \"{}\"", transform.type_name));
        let transform_suffix = if index.saturating_add(1) < transform_count {
            ","
        } else {
            ""
        };
        buffer.push_line(&format!("        }}{transform_suffix}"));
    }
    buffer.push_line("      ],");
}

fn append_validations(buffer: &mut NickelBuffer, validations: &[ValidationBlock]) {
    debug_assert!(
        !validations.is_empty(),
        "validations block requires entries"
    );
    debug_assert!(
        validations
            .iter()
            .all(|validation| !validation.name.is_empty()),
        "validation names must be present"
    );
    buffer.push_line("      validations = [");
    let validation_count = validations.len();
    for (index, validation) in validations.iter().enumerate() {
        buffer.push_line("        {");
        buffer.push_line(&format!("          name = \"{}\",", validation.name));
        buffer.push_escaped_line(EscapedLine {
            prefix: "          expression = \"",
            value: &validation.expression,
            suffix: "\",",
        });
        buffer.push_escaped_line(EscapedLine {
            prefix: "          error_message = \"",
            value: &validation.error_message,
            suffix: "\",",
        });
        buffer.push_line(&format!("          mode = \"{}\",", validation.mode));
        buffer.push_line("          enabled = true,");
        buffer.push_line("          active = true,");
        if let Some(severity) = validation.severity.as_ref() {
            buffer.push_line(&format!("          severity = \"{severity}\","));
        }
        if let Some(column) = validation.column.as_ref() {
            buffer.push_line(&format!("          column = \"{column}\","));
        }
        buffer.push_line(&format!("          index = {index}"));
        let validation_suffix = if index.saturating_add(1) < validation_count {
            ","
        } else {
            ""
        };
        buffer.push_line(&format!("        }}{validation_suffix}"));
    }
    buffer.push_line("      ]");
}

fn append_pipeline_nodes(buffer: &mut NickelBuffer, nodes: &[NodeConfig]) {
    debug_assert!(!nodes.is_empty(), "pipeline requires at least one node");
    debug_assert!(
        nodes.iter().all(|node| !node.id.is_empty()),
        "node IDs must be present"
    );
    buffer.push_line("  pipeline = [");
    let node_count = nodes.len();
    for (index, node) in nodes.iter().enumerate() {
        buffer.push_line("    {");
        buffer.push_line(&format!("      id = \"{}\",", node.id));
        buffer.push_line(&format!("      input_source = \"{}\",", node.input_source));
        buffer.push_line(&format!("      name = \"{}\",", node.name));
        append_transformations(buffer, &node.transformations);
        if !node.validations.is_empty() {
            append_validations(buffer, &node.validations);
        }
        let node_suffix = if index.saturating_add(1) < node_count {
            ","
        } else {
            ""
        };
        buffer.push_line(&format!("    }}{node_suffix}"));
    }
    buffer.push_line("  ],");
}

// ---------------------------------------------------------------------------
// CLI runner
// ---------------------------------------------------------------------------

pub trait CommandTestExt {
    fn output_or_abort(&mut self, context: &str) -> std::process::Output;
}

impl CommandTestExt for std::process::Command {
    fn output_or_abort(&mut self, context: &str) -> std::process::Output {
        must_ok(self.output(), context)
    }
}

pub trait PathTestExt {
    fn utf8_or_abort(&self, context: &str) -> &str;
}

impl PathTestExt for std::path::Path {
    fn utf8_or_abort(&self, context: &str) -> &str {
        if let Ok(relative) = self.strip_prefix(project_root()) {
            return Box::leak(relative.to_string_lossy().into_owned().into_boxed_str());
        }
        must_some(self.to_str(), context)
    }
}

/// Returns a `std::process::Command` pointing at the compiled CLI binary.
pub fn cli() -> std::process::Command {
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_seaglass-cli"));
    command.current_dir(project_root());
    command
}

/// Returns a `std::process::Command` pointing at the compiled headless runner binary.
pub fn runner() -> std::process::Command {
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_seaglass-run"));
    command.current_dir(project_root());
    command
}

pub fn temp_dir() -> tempfile::TempDir {
    let root = project_root().join(".seaglass-test-tmp/seaglass-cli-tests");
    must_ok(
        std::fs::create_dir_all(&root),
        "create CLI test temporary root",
    );
    must_ok(
        tempfile::Builder::new().prefix("case-").tempdir_in(root),
        "create temporary directory",
    )
}

pub const MAX_REASONABLE_ELAPSED_MS: u64 = 60_000;

pub fn read_text(path: &std::path::Path, context: &str) -> String {
    must_ok(std::fs::read_to_string(path), context)
}

pub fn stdout_text_or_abort(output: &[u8], context: &str) -> String {
    let stdout = must_ok(String::from_utf8(output.to_vec()), context);
    assert!(
        !stdout.trim().is_empty(),
        "{context}: stdout should not be empty"
    );
    stdout
}

pub fn assert_success_report_json_schema(json: &serde_json::Value) {
    assert_eq!(json["schema_version"], 1, "schema_version should be 1");
    assert_eq!(json["status"], "success", "status should be success");

    assert!(
        json["backend"].is_string(),
        "backend should be string on success"
    );
    assert_eq!(json["backend"], "polars");

    assert!(
        json["nodes_executed"].is_number(),
        "nodes_executed should be a number"
    );
    let nodes = must_some(
        json["nodes_executed"].as_u64(),
        "nodes_executed should decode as u64",
    );
    assert!(nodes > 0, "nodes_executed should be positive");

    assert!(
        json["elapsed_ms"].is_number(),
        "elapsed_ms should be a number"
    );
    let elapsed_ms = must_some(
        json["elapsed_ms"].as_u64(),
        "elapsed_ms should decode as u64",
    );
    assert!(
        elapsed_ms < MAX_REASONABLE_ELAPSED_MS,
        "elapsed_ms should be reasonable"
    );

    assert!(
        json["cache_hits"].is_number(),
        "cache_hits should be a number"
    );
    assert!(
        json["cache_misses"].is_number(),
        "cache_misses should be a number"
    );
    assert!(
        json["validation_errors"].is_number(),
        "validation_errors should be a number"
    );
    assert!(
        json["validation_warnings"].is_number(),
        "validation_warnings should be a number"
    );
    assert!(
        json["validation_details_truncated"].is_boolean(),
        "validation_details_truncated should be a boolean"
    );
    assert!(
        json["validation_errors_omitted"].is_number(),
        "validation_errors_omitted should be a number"
    );
    assert!(
        json["validation_warnings_omitted"].is_number(),
        "validation_warnings_omitted should be a number"
    );

    assert!(
        json["plan_outcome"].is_object(),
        "plan_outcome should be an object"
    );
    let plan_status = must_some(
        json["plan_outcome"]["status"].as_str(),
        "plan_outcome.status should decode as string",
    );
    assert!(
        ["supported", "supported_with_barriers", "downgraded"].contains(&plan_status),
        "plan_outcome.status should be a valid enum: {plan_status}"
    );

    assert!(
        json["decision_report"].is_object(),
        "decision_report should be present on success"
    );
    assert!(
        json["output_path"].is_string(),
        "output_path should be present on success"
    );
    assert!(json["error"].is_null(), "error should be null on success");
    assert!(
        json["receipt"].is_object(),
        "receipt should be present on success"
    );
    assert_eq!(json["receipt"]["available"], true);
    assert_eq!(json["receipt"]["kind"], "success");
    assert!(
        json["receipt"]["id"].is_string(),
        "receipt id should be string"
    );
}

pub fn assert_error_report_json_schema(json: &serde_json::Value) {
    assert_eq!(json["schema_version"], 1, "schema_version should be 1");
    assert_eq!(json["status"], "error", "status should be error");

    assert!(json["backend"].is_null(), "backend should be null on error");
    assert!(
        json["nodes_executed"].is_null(),
        "nodes_executed should be null on error"
    );
    assert!(
        json["elapsed_ms"].is_null(),
        "elapsed_ms should be null on error"
    );
    assert!(
        json["cache_hits"].is_null(),
        "cache_hits should be null on error"
    );
    assert!(
        json["cache_misses"].is_null(),
        "cache_misses should be null on error"
    );
    assert!(
        json["validation_errors"].is_null(),
        "validation_errors should be null"
    );
    assert!(
        json["validation_warnings"].is_null(),
        "validation_warnings should be null"
    );
    assert!(
        json["validation_details_truncated"].is_null(),
        "validation_details_truncated should be null without a receipt"
    );
    assert!(
        json["plan_outcome"].is_null(),
        "plan_outcome should be null on error"
    );
    assert!(
        json["decision_report"].is_null(),
        "decision_report should be null on error"
    );
    assert!(
        json["output_path"].is_null(),
        "output_path should be null on error"
    );

    assert!(json["error"].is_object(), "error should be an object");
    assert!(
        json["receipt"].is_object(),
        "receipt should be present on error reports"
    );
    assert_eq!(json["receipt"]["available"], false);
    assert_eq!(
        json["receipt"]["unavailable_reason"],
        "execution did not reach core receipt boundary"
    );
    assert!(
        json["error"]["kind"].is_string(),
        "error.kind should be string"
    );
    assert!(
        json["error"]["message"].is_string(),
        "error.message should be string"
    );
    let msg = must_some(
        json["error"]["message"].as_str(),
        "error message should decode as string",
    );
    assert!(!msg.is_empty(), "error message should not be empty");
}

// ---------------------------------------------------------------------------
// File creation helpers
// ---------------------------------------------------------------------------

/// Write arbitrary content to a file, returning its path.
pub fn create_file<'a, N, B>(dir: &std::path::Path, name: N, content: B) -> std::path::PathBuf
where
    N: Into<FixtureName<'a>>,
    B: Into<FixtureBody<'a>>,
{
    let name = name.into();
    let content = content.into();
    let path = dir.join(name.0);
    write_text(&path, content.0, "write CLI test fixture file");
    path
}

/// Write a CSV file.
pub fn create_csv<'a, N, B>(dir: &std::path::Path, name: N, content: B) -> std::path::PathBuf
where
    N: Into<FixtureName<'a>>,
    B: Into<FixtureBody<'a>>,
{
    create_file(dir, name, content)
}

/// Write a JSON / NDJSON file.
pub fn create_json<'a, N, B>(dir: &std::path::Path, name: N, content: B) -> std::path::PathBuf
where
    N: Into<FixtureName<'a>>,
    B: Into<FixtureBody<'a>>,
{
    create_file(dir, name, content)
}

// ---------------------------------------------------------------------------
// Project root
// ---------------------------------------------------------------------------

/// Resolve the workspace root (the directory that contains `data/` and `examples/`).
pub fn project_root() -> std::path::PathBuf {
    let manifest = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    must_some(
        manifest.parent(),
        "CARGO_MANIFEST_DIR should have workspace parent directory",
    )
    .to_path_buf()
}

// ---------------------------------------------------------------------------
// Pipeline config types
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct TransformConfig {
    pub type_name: String,
    pub column: String,
    pub params: std::collections::HashMap<String, String>,
    /// If set, specifies the where_clause directly on the transform (used by Filter).
    pub where_clause: Option<String>,
    /// If set, specifies an output_mode block (e.g., `{ customcolumn = "col_name" }`).
    pub output_mode: Option<String>,
    /// Authored Nickel helper call instead of a raw transformation record.
    pub nickel_expression: Option<String>,
}
