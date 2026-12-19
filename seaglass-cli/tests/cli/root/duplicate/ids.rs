const FIXED_EXECUTION_TIMESTAMP: &str = "2026-05-05T00:00:00Z";
const OUTPUT_ROOT: &str = ".seaglass-test-tmp/true-e2e-duplicate-customer-ids";
const OUTPUT_DIRECTORY_PREFIX: &str = "duplicate-customer-ids-";
const PIPELINE_PATH: &str = "examples/true-e2e-demo/pipeline.ncl";
const INPUT_PATH: &str = "examples/true-e2e-demo/input.csv";
const EXPECTED_REPORT_FACTS_PATH: &str = "examples/true-e2e-demo/expected-report-facts.json";
const DUPLICATE_INPUT_FILE: &str = "duplicate-input.csv";
const OUTPUT_FILE: &str = "output.csv";
const REPORT_FILE: &str = "report.json";
const RECEIPT_FILE: &str = "receipt.json";
const ORIGINAL_SECOND_CUSTOMER_ID_PREFIX: &str = "1002,";
const DUPLICATE_CUSTOMER_ID_PREFIX: &str = "1001,";
const EXPECTED_UNIQUE_VIOLATION_INCREMENT: u64 = 1;
const EXPECTED_DUPLICATE_CUSTOMER_ID_ROWS: usize = 2;
const ZERO_EXIT_STATUS: i32 = 0;

struct DemoPaths {
    output_path: std::path::PathBuf,
    report_path: std::path::PathBuf,
    receipt_path: std::path::PathBuf,
    directory: tempfile::TempDir,
}

#[test]
fn duplicate_customer_id_adds_validation_error_and_preserves_rows() {
    let root = project_root();
    let paths = demo_paths(&root);
    let source = read_text(&root.join(INPUT_PATH));
    let duplicate_input = must_some(
        with_duplicate_customer_id(&source),
        "true E2E demo input should contain the second customer identifier",
    );
    let input_path = paths.directory.path().join(DUPLICATE_INPUT_FILE);
    write_text(&input_path, &duplicate_input);

    let result = run_demo_with_input(&paths, &input_path);

    assert_eq!(
        result.status.code(),
        Some(ZERO_EXIT_STATUS),
        "collect-mode duplicate validation should preserve output: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let validation_document = read_json_document(&paths.report_path);
    let baseline_document = read_json_document(&root.join(EXPECTED_REPORT_FACTS_PATH));
    let baseline_error_count = must_some(
        baseline_document["validation_errors"].as_u64(),
        "expected report should include validation error count",
    );
    let actual_error_count = must_some(
        validation_document["validation_errors"].as_u64(),
        "duplicate-customer report should include validation error count",
    );
    assert_eq!(
        actual_error_count,
        baseline_error_count.saturating_add(EXPECTED_UNIQUE_VIOLATION_INCREMENT)
    );

    let output = read_text(&paths.output_path);
    let duplicate_row_count = output
        .lines()
        .filter(|line| line.starts_with(DUPLICATE_CUSTOMER_ID_PREFIX))
        .count();
    assert_eq!(
        duplicate_row_count, EXPECTED_DUPLICATE_CUSTOMER_ID_ROWS,
        "output should retain both duplicate rows for collect-mode review"
    );
}

#[test]
fn duplicate_input_rejects_missing_source_identifier() {
    let input_without_source_identifier = "customer_id,name\n9999,Example\n";

    assert!(with_duplicate_customer_id(input_without_source_identifier).is_none());
}

fn run_demo_with_input(paths: &DemoPaths, input_path: &std::path::Path) -> std::process::Output {
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_seaglass-run"));
    command
        .arg("-p")
        .arg(PIPELINE_PATH)
        .arg("-i")
        .arg(command_path(input_path))
        .arg("-o")
        .arg(command_path(&paths.output_path))
        .arg("--report-json")
        .arg(command_path(&paths.report_path))
        .arg("--audit-receipt")
        .arg(command_path(&paths.receipt_path))
        .arg("--execution-timestamp")
        .arg(FIXED_EXECUTION_TIMESTAMP)
        .current_dir(project_root());
    must_ok(command.output(), "run duplicate-customer validation rail")
}

fn demo_paths(root: &std::path::Path) -> DemoPaths {
    let output_root = root.join(OUTPUT_ROOT);
    must_ok(
        std::fs::create_dir_all(&output_root),
        "create duplicate-customer output root",
    );
    let directory = must_ok(
        tempfile::Builder::new()
            .prefix(OUTPUT_DIRECTORY_PREFIX)
            .tempdir_in(output_root),
        "create duplicate-customer output directory",
    );
    DemoPaths {
        output_path: directory.path().join(OUTPUT_FILE),
        report_path: directory.path().join(REPORT_FILE),
        receipt_path: directory.path().join(RECEIPT_FILE),
        directory,
    }
}

fn command_path(path: &std::path::Path) -> std::path::PathBuf {
    let root = project_root();
    match path.strip_prefix(root) {
        Ok(relative_path) => relative_path.to_path_buf(),
        Err(_) => path.to_path_buf(),
    }
}

fn project_root() -> std::path::PathBuf {
    let manifest_directory = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    must_some(
        manifest_directory.parent(),
        "CARGO_MANIFEST_DIR should have a workspace parent directory",
    )
    .to_path_buf()
}

fn read_text(path: &std::path::Path) -> String {
    must_ok(std::fs::read_to_string(path), "read fixture text")
}

fn read_json_document(path: &std::path::Path) -> serde_json::Value {
    let content = read_text(path);
    must_ok(serde_json::from_str(&content), "parse JSON document")
}

fn write_text(path: &std::path::Path, content: &str) {
    must_ok(std::fs::write(path, content), "write fixture text");
}

fn must_ok<T, E: std::fmt::Display>(result: Result<T, E>, context: &str) -> T {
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

fn with_duplicate_customer_id(input: &str) -> Option<String> {
    let duplicate_input = input.replace(
        ORIGINAL_SECOND_CUSTOMER_ID_PREFIX,
        DUPLICATE_CUSTOMER_ID_PREFIX,
    );
    if duplicate_input == input {
        return None;
    }
    Some(duplicate_input)
}
