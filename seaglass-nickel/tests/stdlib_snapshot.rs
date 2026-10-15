#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use seaglass_nickel::{evaluate_pipeline_file, evaluate_to_json};
use serde_json::Value;
use std::fmt::Display;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

static TEMP_FILE_COUNTER: AtomicUsize = AtomicUsize::new(0);

fn must_ok<T, E: Display>(result: Result<T, E>, context: &str) -> T {
    match result {
        Ok(value) => value,
        Err(error) => {
            assert!(false, "{context}: {error}");
            std::process::abort();
        }
    }
}

fn must_some<T>(option: Option<T>, context: &str) -> T {
    match option {
        Some(value) => value,
        None => {
            assert!(false, "{context}");
            std::process::abort();
        }
    }
}

fn workspace_root() -> PathBuf {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    must_some(
        manifest_dir.parent(),
        "seaglass-nickel should live under workspace root",
    )
    .to_path_buf()
}

fn snapshot_dir() -> PathBuf {
    workspace_root().join(".tmp/seaglass-stdlib-3013737")
}

#[derive(Clone, Copy)]
struct SnapshotExpression<'a> {
    name: &'a str,
    source: &'a str,
}

struct SnapshotEvaluation<'a> {
    expression: SnapshotExpression<'a>,
    context: &'a str,
}

fn with_snapshot_expr<T>(
    expression: SnapshotExpression<'_>,
    operation: impl FnOnce(&Path) -> T,
) -> T {
    let dir = snapshot_dir();
    let unique = TEMP_FILE_COUNTER.fetch_add(1, Ordering::Relaxed);
    let path = dir.join(format!(".stdlib-test-{}-{unique}.ncl", expression.name));
    must_ok(
        fs::write(&path, expression.source),
        "write Nickel snapshot expression",
    );
    let result = operation(&path);
    must_ok(fs::remove_file(&path), "remove Nickel snapshot expression");
    result
}

fn snapshot_json(input: SnapshotEvaluation<'_>) -> Value {
    with_snapshot_expr(input.expression, |path| {
        must_ok(evaluate_to_json(path), input.context)
    })
}

fn snapshot_pipeline(input: SnapshotEvaluation<'_>) -> Value {
    with_snapshot_expr(input.expression, |path| {
        must_ok(evaluate_pipeline_file::<Value>(path), input.context)
    })
}

fn must_json_array<'a>(value: &'a Value, context: &str) -> &'a [Value] {
    must_some(value.as_array().map(Vec::as_slice), context)
}

fn must_json_i64(value: &Value, context: &str) -> i64 {
    must_some(value.as_i64(), context)
}

fn data_cleaning_snapshot() -> Value {
    snapshot_pipeline(SnapshotEvaluation {
        expression: SnapshotExpression {
            name: "data-cleaning-preset",
            source: r#"
(import "presets/data_cleaning.ncl") & {
  columns = ["name", "email"],
  io = {
    input_files = ["raw.csv"],
    output_file = "clean.csv",
    input_format = "csv",
    output_format = "csv",
    delimiter = ",",
    has_header = true,
  },
}
"#,
        },
        context: "data_cleaning preset should export a pipeline config",
    })
}

fn field_mapping_snapshot() -> Value {
    snapshot_pipeline(SnapshotEvaluation {
        expression: SnapshotExpression {
            name: "field-mapping-preset",
            source: r#"
(import "presets/field_mapping.ncl") & {
  mappings = [
    { from = "fname", to = "first_name" },
    { from = "lname", to = "last_name" },
  ],
  io = {
    input_files = ["raw.csv"],
    output_file = "mapped.csv",
    input_format = "csv",
    output_format = "csv",
    delimiter = ",",
    has_header = true,
  },
}
"#,
        },
        context: "field_mapping preset should export a pipeline config",
    })
}

fn csv_to_parquet_snapshot() -> Value {
    snapshot_pipeline(SnapshotEvaluation {
        expression: SnapshotExpression {
            name: "csv-to-parquet-preset",
            source: r#"
(import "presets/csv_to_parquet.ncl") & {
  src_file = "raw.csv",
  dst_file = "typed.parquet",
}
"#,
        },
        context: "csv_to_parquet preset should export a pipeline config",
    })
}

#[test]
fn helper_modules_parse_and_export_sample_values() {
    let json = snapshot_json(SnapshotEvaluation {
        expression: SnapshotExpression {
            name: "helpers",
            source: r#"
let M = import "mappings.ncl" in
let P = import "patterns.ncl" in
let T = import "transforms.ncl" in
let V = import "validations.ncl" in
let F = import "validations_finance.ncl" in
let Dev = import "environments/development.ncl" in
let Prod = import "environments/production.ncl" in
{
  mapping = M.rename "fname" "first_name",
  pattern_pipeline = P.pipeline "0.1.0" "demo" [
    P.node "n1" "Normalize" [T.trim "name", T.upper "name"]
  ] & P.csv_io "input.csv" "output.csv",
  validations = V.with_indices [
    V.not_null "email" "Email required",
    V.unique "customer_id" "Customer IDs must be unique",
    F.valid_currency "currency",
  ],
  dev = Dev,
  prod = Prod,
}
"#,
        },
        context: "helper modules should evaluate",
    });

    assert_eq!(json["mapping"]["target_field"], "first_name");
    assert_eq!(json["mapping"]["params"]["new_name"], "first_name");
    assert_eq!(json["pattern_pipeline"]["io"]["output_file"], "output.csv");
    assert_eq!(
        json["pattern_pipeline"]["pipeline"][0]["transformations"][1]["index"],
        1
    );
    assert_eq!(json["validations"][0]["name"], "not_null_email");
    assert_eq!(json["validations"][1]["name"], "unique_customer_id");
    assert_eq!(
        json["validations"][1]["expression"],
        "COUNT(customer_id) GROUP BY customer_id <= 1"
    );
    assert_eq!(json["validations"][2]["name"], "currency_currency");
    assert_eq!(json["dev"]["execution"]["log_level"], "debug");
    assert_eq!(json["prod"]["execution"]["cache_enabled"], true);
}

#[test]
fn presets_export_io_in_generated_pipeline_configs() {
    let data_cleaning = data_cleaning_snapshot();
    assert_eq!(data_cleaning["io"]["output_file"], "clean.csv");
    assert_eq!(
        data_cleaning["pipeline"][0]["transformations"][0]["index"],
        0
    );
    assert_eq!(data_cleaning["pipeline"][0]["validations"][1]["index"], 1);

    let field_mapping = field_mapping_snapshot();
    assert_eq!(field_mapping["io"]["output_file"], "mapped.csv");
    assert_eq!(
        field_mapping["pipeline"][0]["transformations"][0]["index"],
        0
    );
    assert_eq!(
        field_mapping["pipeline"][0]["transformations"][1]["index"],
        1
    );

    let csv_to_parquet = csv_to_parquet_snapshot();
    assert_eq!(csv_to_parquet["io"]["input_files"][0], "raw.csv");
    assert_eq!(csv_to_parquet["io"]["output_file"], "typed.parquet");
    assert_eq!(csv_to_parquet["io"]["output_format"], "parquet");
}

#[test]
fn recipes_reindex_once_after_at_concatenation() {
    let json = snapshot_json(SnapshotEvaluation {
        expression: SnapshotExpression {
            name: "recipes",
            source: r#"
let R = import "recipes.ncl" in
R.indexed (
  R.normalize_phone "phone" @ R.clean_email "email"
)
"#,
        },
        context: "recipes should evaluate",
    });

    let transforms = must_json_array(&json, "recipes should export an array");
    let indices: Vec<i64> = transforms
        .iter()
        .map(|transform| must_json_i64(&transform["index"], "transform index should be integer"))
        .collect();

    assert_eq!(indices, vec![0, 1, 2, 3]);
    assert_eq!(transforms[0]["type"], "Trim");
    assert_eq!(transforms[1]["type"], "RegexReplace");
    assert_eq!(transforms[2]["type"], "Trim");
    assert_eq!(transforms[3]["type"], "LowerCase");
}
