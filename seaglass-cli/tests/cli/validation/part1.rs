// Integration tests for error paths and validation exports.
//
// Covers runtime errors, malformed input, and validation export flags.

// ---------------------------------------------------------------------------
// Runtime error: reference a nonexistent column
// ---------------------------------------------------------------------------

#[test]
fn runtime_error_nonexistent_column() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name,age\nAlice,30\n");
    let out = dir.path().join("out.csv");

    let config = PipelineConfig::csv_single(
        &csv,
        &out,
        NodeConfig::single(
            "n1",
            TransformConfig::simple("UpperCase", "nonexistent_col"),
        ),
    );
    let ncl = create_pipeline(dir.path(), &config);
    debug_assert!(
        ncl.exists(),
        "pipeline fixture should exist before error run"
    );
    let result = cli()
        .args([
            "-p",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            csv.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            out.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");
    // Should fail — the column doesn't exist
    assert!(
        !result.status.success(),
        "nonexistent column should fail, but got success"
    );
}

#[test]
fn cli_runtime_failure_writes_failure_audit_receipt() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name,age\nAlice,30\n");
    let out = dir.path().join("out.csv");
    let receipt = dir.path().join("cli-failure-receipt.json");

    let config = PipelineConfig::csv_single(
        &csv,
        &out,
        NodeConfig::single(
            "n1",
            TransformConfig::simple("UpperCase", "nonexistent_col"),
        ),
    );
    let ncl = create_pipeline(dir.path(), &config);
    let result = cli()
        .args([
            "-p",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            csv.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            "out.csv",
            "--audit-receipt",
            receipt.utf8_or_abort("convert receipt path to UTF-8"),
            "--execution-timestamp",
            "2026-05-05T00:00:00Z",
        ])
        .output_or_abort("run cli command");

    assert!(
        !result.status.success(),
        "nonexistent column should fail, but got success"
    );
    assert!(receipt.exists(), "CLI should write failure audit receipt");
    let receipt_json: serde_json::Value = must_ok(
        serde_json::from_str(&read_text(&receipt, "read CLI failure receipt")),
        "CLI failure receipt should be valid JSON",
    );
    assert_eq!(receipt_json["schema_version"], 1);
    assert!(
        receipt_json["failed_phase"].is_string(),
        "CLI receipt should name the failed phase"
    );
    assert!(
        receipt_json["pipeline_digest"]["hex"].is_string(),
        "CLI receipt should include the pipeline digest"
    );
}

// ---------------------------------------------------------------------------
// Empty input (header only)
// ---------------------------------------------------------------------------

#[test]
fn empty_input_file() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name,age\n");
    let out = dir.path().join("out.csv");

    let config = PipelineConfig::csv_single(
        &csv,
        &out,
        NodeConfig::single("n1", TransformConfig::simple("UpperCase", "name")),
    );
    let ncl = create_pipeline(dir.path(), &config);
    debug_assert!(
        ncl.exists(),
        "pipeline fixture should exist before empty input run"
    );
    let result = cli()
        .args([
            "-p",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            csv.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            out.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");
    assert!(
        result.status.success(),
        "empty input: {}",
        String::from_utf8_lossy(&result.stderr)
    );
}

// ---------------------------------------------------------------------------
// Malformed CSV: missing values
// ---------------------------------------------------------------------------

#[test]
fn malformed_csv_missing_values() {
    let dir = temp_dir();
    // Second row has too few fields
    let csv = create_csv(dir.path(), "in.csv", "name,age\nAlice,30\nBob\n");
    let out = dir.path().join("out.csv");

    let config = PipelineConfig::csv_single(
        &csv,
        &out,
        NodeConfig::single("n1", TransformConfig::simple("UpperCase", "name")),
    );
    let ncl = create_pipeline(dir.path(), &config);
    debug_assert!(
        ncl.exists(),
        "pipeline fixture should exist before malformed CSV run"
    );
    let result = cli()
        .args([
            "-p",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            csv.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            out.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");
    // Polars may handle this gracefully (null-fill) or error — either is acceptable.
    // We just document the behavior.
    let status = result.status.code();
    debug_assert!(
        status.is_some(),
        "CLI process should provide an exit status"
    );
    // Key assertion: the CLI doesn't hang or crash without an error message
    if !result.status.success() {
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(
            !stderr.is_empty(),
            "should produce an error message on malformed input"
        );
    }
}

// ---------------------------------------------------------------------------
// Validation CSV export
// ---------------------------------------------------------------------------

#[test]
fn validation_csv_flag_accepted() {
    // Test that the --validation-csv flag is accepted.
    // Node-level validation blocks aren't supported by the Nickel schema,
    // so we test with a plain pipeline (no failures to export).
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name,age\nAlice,30\nBob,25\n");
    let out = dir.path().join("out.csv");
    let failures = dir.path().join("failures.csv");

    let config = PipelineConfig::csv_single(
        &csv,
        &out,
        NodeConfig::single("n1", TransformConfig::simple("UpperCase", "name")),
    );
    let ncl = create_pipeline(dir.path(), &config);

    let result = cli()
        .args([
            "-p",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            csv.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            out.utf8_or_abort("convert test path to UTF-8"),
            "--validation-csv",
            failures.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");
    assert!(
        result.status.success(),
        "validation csv flag: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(out.exists(), "output should exist");
}
