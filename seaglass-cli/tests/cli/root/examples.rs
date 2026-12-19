#[path = "../../helpers/mod.rs"]
mod helpers;
use helpers::*;

const FIXED_EXECUTION_TIMESTAMP: &str = "2026-05-05T00:00:00Z";
const ROOT_EXAMPLE_OUTPUT_ROOT: &str = ".seaglass-test-tmp/cli-root-examples";
const GETTING_STARTED_OUTPUT_ROOT: &str = ".seaglass-test-tmp/getting-started-customer-cleanup";
const GETTING_STARTED_PIPELINE: &str = "examples/getting-started/customer-cleanup/pipeline.ncl";
const GETTING_STARTED_EXPECTED_OUTPUT: &str =
    "examples/getting-started/customer-cleanup/expected-output.csv";
const GETTING_STARTED_OUTPUT_FILE: &str = "customer-cleanup-output.csv";
const TRUE_E2E_DEMO_OUTPUT_ROOT: &str = ".seaglass-test-tmp/true-e2e-demo-cli";
const TRUE_E2E_DEMO_PIPELINE: &str = "examples/true-e2e-demo/pipeline.ncl";
const TRUE_E2E_DEMO_VALIDATIONS: &str = "examples/true-e2e-demo/validations.ncl";
const TRUE_E2E_DEMO_CANONICAL_VALIDATIONS: &str =
    "seaglass-config-nickel/src/stdlib/validations.ncl";
const TRUE_E2E_DEMO_CANONICAL_VALIDATIONS_IMPORT: &str =
    "../../seaglass-config-nickel/src/stdlib/validations.ncl";
const TRUE_E2E_DEMO_EXPECTED_OUTPUT: &str = "examples/true-e2e-demo/expected-output.csv";
const TRUE_E2E_DEMO_EXPECTED_REPORT_FACTS: &str =
    "examples/true-e2e-demo/expected-report-facts.json";
const TRUE_E2E_DEMO_OUTPUT_FILE: &str = "true-e2e-demo-output.csv";
const TRUE_E2E_DEMO_REPORT_FILE: &str = "true-e2e-demo-report.json";
const TRUE_E2E_DEMO_RECEIPT_FILE: &str = "true-e2e-demo-receipt.json";
const TRUE_E2E_DEMO_MISSING_INPUT_FILE: &str = "missing-input.csv";
const TRUE_E2E_DEMO_BAD_PIPELINE_FILE: &str = "true-e2e-demo-missing-input.ncl";
const TRUE_E2E_DEMO_INPUT_PATTERN: &str = "examples/true-e2e-demo/input.csv";
const ZERO_EXIT_STATUS: i32 = 0;

const RUNNABLE_ROOT_EXAMPLES: &[&str] = &[
    "composable_pipeline.ncl",
    "computed_column_pipeline.ncl",
    "customer_data.ncl",
    "example_pipeline.ncl",
    "join_pipeline.ncl",
    "parameterized.ncl",
    "sql_query_pipeline.ncl",
    "test_new_transformations_simple.ncl",
    "validation_demo.ncl",
];

struct DemoRunPaths {
    output: std::path::PathBuf,
    report: std::path::PathBuf,
    receipt: std::path::PathBuf,
    _dir: tempfile::TempDir,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct OutputComparisonError {
    expected_len: usize,
    actual_len: usize,
}

impl std::fmt::Display for OutputComparisonError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "output mismatch: expected {} bytes, actual {} bytes",
            self.expected_len, self.actual_len
        )
    }
}

#[test]
fn root_pipeline_examples_execute_successfully() {
    debug_assert_ne!(RUNNABLE_ROOT_EXAMPLES.len(), 0);

    let mut failures = Vec::with_capacity(RUNNABLE_ROOT_EXAMPLES.len());
    for name in RUNNABLE_ROOT_EXAMPLES {
        let result = run_root_example(name);
        if !result.status.success() {
            failures.push(format_failure(name, &result));
        }
    }

    assert_eq!(
        failures.len(),
        0,
        "root examples should execute successfully:\n{}",
        failures.join("\n")
    );
}

#[test]
fn typed_join_keys_execute_and_invalid_keys_fail_closed() {
    const PIPELINE: &str = r#"let T = import "transforms.ncl" in
{
  version = "0.1.0",
  metadata = { description = "Typed join keys" },
  io = {
    input_files = ["input.csv"],
    output_file = "output.csv",
    input_format = "csv",
    output_format = "csv",
  },
  pipeline = [
    {
      id = "left",
      name = "Left",
      input_source = "original",
      transformations = [{
        type = "Filter",
        column = "*",
        description = "Keep left records",
        enabled = true,
        index = 0,
        params = { where_clause = "side = 'left'" },
      }],
    },
    {
      id = "right",
      name = "Right",
      input_source = "original",
      transformations = [{
        type = "Filter",
        column = "*",
        description = "Keep right records",
        enabled = true,
        index = 0,
        params = { where_clause = "side = 'right'" },
      }],
    },
    {
      id = "joined",
      name = "Joined",
      input_source = "left",
      join_source = "right",
      transformations = [JOIN_TRANSFORM],
    },
  ],
}"#;
    const MATCHING_KEYS: &str = r#"T.join_with_suffix "inner" ["customer 名", "region\\key"] ["customer 名", "region\\key"] "_rhs""#;
    const MISMATCHED_KEYS: &str =
        r#"T.join "inner" ["customer 名", "region\\key"] ["customer 名"]"#;
    const NON_STRING_KEY: &str = r#"T.join "inner" ["customer 名", 42] ["customer 名"]"#;
    let root = project_root();
    let tmp_root = root.join(ROOT_EXAMPLE_OUTPUT_ROOT);
    must_ok(
        std::fs::create_dir_all(&tmp_root),
        "create join test output root",
    );
    let dir = must_ok(
        tempfile::Builder::new()
            .prefix("typed-join-")
            .tempdir_in(&tmp_root),
        "create join test output directory",
    );
    let input = dir.path().join("input.csv");
    must_ok(
        std::fs::write(
            &input,
            "customer 名,region\\key,side\nA,east,left\nA,east,right\nA,west,right\nB,east,left\n",
        ),
        "write typed join input",
    );

    let run = |name: &str, join: &str| {
        let pipeline = dir.path().join(format!("{name}.ncl"));
        let output = dir.path().join(format!("{name}.csv"));
        must_ok(
            std::fs::write(&pipeline, PIPELINE.replace("JOIN_TRANSFORM", join)),
            "write typed join pipeline",
        );
        let relative_output = must_ok(
            output.strip_prefix(&root),
            "join output should be under workspace root",
        );
        let result = cli()
            .args([
                "-p",
                pipeline.utf8_or_abort("convert join pipeline path to UTF-8"),
                "-i",
                input.utf8_or_abort("convert join input path to UTF-8"),
                "-o",
                relative_output.utf8_or_abort("convert join output path to UTF-8"),
                "--no-lazy",
            ])
            .current_dir(&root)
            .output_or_abort("run typed join pipeline");
        (result, output)
    };

    let (matched, output) = run("matching", MATCHING_KEYS);
    assert!(
        matched.status.success(),
        "typed join must execute: {}",
        format_failure("matching", &matched)
    );
    assert_eq!(
        read_text(&output, "read typed join output"),
        "customer 名,region\\key,side,side_rhs\nA,east,left,right\n"
    );

    let (mismatched, output) = run("mismatched", MISMATCHED_KEYS);
    assert!(
        !mismatched.status.success(),
        "mismatched join keys must fail authored graph validation"
    );
    let diagnostic = String::from_utf8_lossy(&mismatched.stderr);
    assert!(
        diagnostic.contains("left_on") && diagnostic.contains("right_on"),
        "{diagnostic}"
    );
    assert!(!output.exists(), "failed join must not write output");

    let (non_string, output) = run("non-string", NON_STRING_KEY);
    assert_eq!(
        non_string.status.code(),
        Some(3),
        "non-string join key must fail Nickel evaluation"
    );
    assert!(!output.exists(), "invalid Nickel must not write output");
}

#[test]
fn new_transformations_matches_expected_output() {
    let root = project_root();
    let tmp_root = root.join(ROOT_EXAMPLE_OUTPUT_ROOT);
    must_ok(
        std::fs::create_dir_all(&tmp_root),
        "create transformation example output root",
    );
    let dir = must_ok(
        tempfile::Builder::new()
            .prefix("new-transformations-")
            .tempdir_in(&tmp_root),
        "create transformation example output directory",
    );
    let output = dir.path().join("new-transformations.csv");
    let relative_output = must_ok(
        output.strip_prefix(&root),
        "transformation example output path should be under workspace root",
    );
    let result = cli()
        .args([
            "-p",
            "examples/test_new_transformations.ncl",
            "-o",
            relative_output.utf8_or_abort("convert transformation output path to UTF-8"),
            "--execution-timestamp",
            FIXED_EXECUTION_TIMESTAMP,
        ])
        .current_dir(&root)
        .output_or_abort("run new transformations example");

    assert!(
        result.status.success(),
        "new transformations example should pass: {}",
        format_failure("test_new_transformations.ncl", &result)
    );
    let actual = read_text(&output, "read new transformations output");
    let expected = read_text(
        &root.join("examples/test_new_transformations.expected-output.csv"),
        "read new transformations expected output",
    );
    assert_eq!(
        actual, expected,
        "transformation output must match numeric, padded-string, regex, and date results"
    );
}

#[test]
fn getting_started_customer_cleanup_matches_expected_output() {
    let root = project_root();
    let tmp_root = root.join(GETTING_STARTED_OUTPUT_ROOT);
    must_ok(
        std::fs::create_dir_all(&tmp_root),
        "create getting-started output root",
    );
    let dir = must_ok(
        tempfile::Builder::new()
            .prefix("getting-started-")
            .tempdir_in(&tmp_root),
        "create getting-started output directory",
    );
    let output = dir.path().join(GETTING_STARTED_OUTPUT_FILE);
    let relative_output = must_ok(
        output.strip_prefix(&root),
        "getting-started output path should be under workspace root",
    );

    let result = cli()
        .args([
            "-p",
            GETTING_STARTED_PIPELINE,
            "-o",
            relative_output.utf8_or_abort("convert getting-started output path to UTF-8"),
            "--execution-timestamp",
            FIXED_EXECUTION_TIMESTAMP,
        ])
        .current_dir(&root)
        .output_or_abort("run getting-started customer cleanup example");

    assert!(
        result.status.success(),
        "getting-started customer cleanup should pass: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let actual = read_text(&output, "read getting-started output");
    let expected = read_text(
        &root.join(GETTING_STARTED_EXPECTED_OUTPUT),
        "read getting-started expected output",
    );
    assert_eq!(actual, expected);
}

#[test]
fn true_e2e_demo_includes_local_validation_entry_point() {
    let root = project_root();
    let source = read_text(
        &root.join(TRUE_E2E_DEMO_VALIDATIONS),
        "read true E2E demo validation entry point",
    );

    assert!(
        source.contains(TRUE_E2E_DEMO_CANONICAL_VALIDATIONS_IMPORT),
        "true E2E demo validation entry point should import canonical helpers"
    );
}

#[test]
fn true_e2e_demo_matches_expected_output_and_report() {
    let root = project_root();
    let paths = true_e2e_demo_run_paths(&root);

    let result = runner()
        .args([
            "-p",
            TRUE_E2E_DEMO_PIPELINE,
            "-o",
            paths
                .output
                .utf8_or_abort("convert true E2E demo output path to UTF-8"),
            "--report-json",
            paths
                .report
                .utf8_or_abort("convert true E2E demo report path to UTF-8"),
            "--audit-receipt",
            paths
                .receipt
                .utf8_or_abort("convert true E2E demo receipt path to UTF-8"),
            "--execution-timestamp",
            FIXED_EXECUTION_TIMESTAMP,
        ])
        .current_dir(&root)
        .output_or_abort("run true E2E demo headless rail");

    assert_eq!(
        result.status.code(),
        Some(ZERO_EXIT_STATUS),
        "true E2E demo should pass: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let actual = read_text(&paths.output, "read true E2E demo output");
    let expected = read_text(
        &root.join(TRUE_E2E_DEMO_EXPECTED_OUTPUT),
        "read true E2E demo expected output",
    );
    must_ok(
        compare_demo_output(&actual, &expected),
        "true E2E demo output should match expected fixture",
    );

    let report = read_json(&paths.report, "read true E2E demo report");
    let expected_report = read_json(
        &root.join(TRUE_E2E_DEMO_EXPECTED_REPORT_FACTS),
        "read true E2E demo expected report facts",
    );
    assert_demo_report_matches_expected(&report, &expected_report);
}

#[test]
fn true_e2e_demo_missing_input_fails_closed() {
    let root = project_root();
    let dir = temp_dir();
    let source = read_text(
        &root.join(TRUE_E2E_DEMO_PIPELINE),
        "read true E2E demo pipeline source",
    );
    let validation_source = read_text(
        &root.join(TRUE_E2E_DEMO_CANONICAL_VALIDATIONS),
        "read canonical validation helpers",
    );
    let validation_file = create_file(dir.path(), "validations.ncl", &validation_source);
    assert!(validation_file.exists());
    let missing_input_pipeline = source.replace(
        TRUE_E2E_DEMO_INPUT_PATTERN,
        TRUE_E2E_DEMO_MISSING_INPUT_FILE,
    );
    assert_ne!(
        missing_input_pipeline, source,
        "test pipeline should replace the demo input path"
    );
    let pipeline = create_file(
        dir.path(),
        TRUE_E2E_DEMO_BAD_PIPELINE_FILE,
        &missing_input_pipeline,
    );
    let report = dir.path().join(TRUE_E2E_DEMO_REPORT_FILE);
    let receipt = dir.path().join(TRUE_E2E_DEMO_RECEIPT_FILE);
    let output = dir.path().join(TRUE_E2E_DEMO_OUTPUT_FILE);

    let result = runner()
        .args([
            "-p",
            pipeline.utf8_or_abort("missing input pipeline path should be UTF-8"),
            "-o",
            output.utf8_or_abort("missing input output path should be UTF-8"),
            "--report-json",
            report.utf8_or_abort("missing input report path should be UTF-8"),
            "--audit-receipt",
            receipt.utf8_or_abort("missing input receipt path should be UTF-8"),
            "--execution-timestamp",
            FIXED_EXECUTION_TIMESTAMP,
        ])
        .current_dir(&root)
        .output_or_abort("run true E2E demo missing-input rail");

    assert!(
        !result.status.success(),
        "missing demo input should fail closed"
    );
    let json = read_json(&report, "read missing-input report");
    assert_eq!(json["status"], "error");
    let message = must_some(
        json["error"]["message"].as_str(),
        "missing-input report should include error message",
    );
    assert!(
        message.contains(TRUE_E2E_DEMO_MISSING_INPUT_FILE),
        "missing-input diagnostic should name the missing fixture: {message}"
    );
}

#[test]
fn true_e2e_demo_output_comparison_rejects_stale_expected_output() {
    let actual = "customer_id,name\n1001,ADA\n";
    let stale_expected = "customer_id,name\n1001,Ada\n";

    let error = compare_demo_output(actual, stale_expected)
        .expect_err("stale expected output should be rejected");

    assert_eq!(error.actual_len, actual.len());
    assert_eq!(error.expected_len, stale_expected.len());
}

fn true_e2e_demo_run_paths(root: &std::path::Path) -> DemoRunPaths {
    let tmp_root = root.join(TRUE_E2E_DEMO_OUTPUT_ROOT);
    must_ok(
        std::fs::create_dir_all(&tmp_root),
        "create true E2E demo output root",
    );
    let dir = must_ok(
        tempfile::Builder::new()
            .prefix("true-e2e-demo-")
            .tempdir_in(&tmp_root),
        "create true E2E demo output directory",
    );
    let output = dir.path().join(TRUE_E2E_DEMO_OUTPUT_FILE);
    let report = dir.path().join(TRUE_E2E_DEMO_REPORT_FILE);
    let receipt = dir.path().join(TRUE_E2E_DEMO_RECEIPT_FILE);

    DemoRunPaths {
        output,
        report,
        receipt,
        _dir: dir,
    }
}

fn compare_demo_output(actual: &str, expected: &str) -> Result<(), OutputComparisonError> {
    if actual == expected {
        return Ok(());
    }
    Err(OutputComparisonError {
        actual_len: actual.len(),
        expected_len: expected.len(),
    })
}

fn read_json(path: &std::path::Path, context: &str) -> serde_json::Value {
    let content = read_text(path, context);
    must_ok(serde_json::from_str(&content), context)
}

fn assert_demo_report_matches_expected(report: &serde_json::Value, expected: &serde_json::Value) {
    assert_eq!(report["schema_version"], expected["schema_version"]);
    assert_eq!(report["status"], expected["status"]);
    assert_eq!(report["backend"], expected["backend"]);
    assert_eq!(report["nodes_executed"], expected["nodes_executed"]);
    assert_eq!(report["validation_errors"], expected["validation_errors"]);
    assert_eq!(
        report["validation_warnings"],
        expected["validation_warnings"]
    );
    assert_eq!(
        report["plan_outcome"]["status"],
        expected["plan_outcome_status"]
    );
    assert_eq!(
        report["receipt"]["available"],
        expected["receipt_available"]
    );
    assert_eq!(report["receipt"]["kind"], expected["receipt_kind"]);
    assert_eq!(report["error"], serde_json::Value::Null);
    assert!(
        report["output_path"]
            .as_str()
            .is_some_and(|path| !path.is_empty()),
        "true E2E demo report should include output_path"
    );
}

fn run_root_example(name: &str) -> std::process::Output {
    debug_assert_ne!(name, "");
    debug_assert!(name.ends_with(".ncl"));
    debug_assert_ne!(ROOT_EXAMPLE_OUTPUT_ROOT, "");

    let root = project_root();
    let ncl = root.join("examples").join(name);
    let tmp_root = root.join(ROOT_EXAMPLE_OUTPUT_ROOT);
    must_ok(
        std::fs::create_dir_all(&tmp_root),
        "create root example output root",
    );
    let dir = must_ok(
        tempfile::Builder::new()
            .prefix("root-example-")
            .tempdir_in(&tmp_root),
        "create root example output directory",
    );
    let output_name = format!("{}.csv", name.trim_end_matches(".ncl"));
    let out = dir.path().join(output_name);
    let relative_out = must_ok(
        out.strip_prefix(&root),
        "root example output path should be under workspace root",
    );

    cli()
        .args([
            "-p",
            ncl.utf8_or_abort("convert root example pipeline path to UTF-8"),
            "-o",
            relative_out.utf8_or_abort("convert root example output path to UTF-8"),
            "--execution-timestamp",
            FIXED_EXECUTION_TIMESTAMP,
        ])
        .current_dir(&root)
        .output_or_abort("run root example pipeline")
}

fn format_failure(name: &str, output: &std::process::Output) -> String {
    debug_assert_ne!(name, "");

    format!(
        "{name}: status={:?}\nstdout:\n{}\nstderr:\n{}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}
