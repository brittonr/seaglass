#[test]
fn validation_report_flag_accepted() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name,age\nAlice,30\nBob,25\n");
    let out = dir.path().join("out.csv");
    let summary = dir.path().join("report.txt");

    let config = PipelineConfig::csv_single(
        &csv,
        &out,
        NodeConfig::single("n1", TransformConfig::simple("UpperCase", "name")),
    );
    let ncl = create_pipeline(dir.path(), &config);
    debug_assert!(
        ncl.exists(),
        "pipeline fixture should exist before validation report run"
    );

    let result = cli()
        .args([
            "-p",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            csv.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            out.utf8_or_abort("convert test path to UTF-8"),
            "--validation-report",
            summary.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");
    assert!(
        result.status.success(),
        "validation report: {}",
        String::from_utf8_lossy(&result.stderr)
    );
}

// ---------------------------------------------------------------------------
// Validation helpers: not_null detects missing values
// ---------------------------------------------------------------------------

#[test]
fn validation_not_null_detects_missing() {
    let dir = temp_dir();
    // Row 3 has empty email — should fail not_null
    let csv = create_csv(
        dir.path(),
        "in.csv",
        "name,email\nAlice,alice@example.com\nBob,bob@test.com\nCharlie,\n",
    );
    let out = dir.path().join("out.csv");
    let failures = dir.path().join("failures.csv");

    let node = NodeConfig {
        id: "v1".to_string(),
        name: "Validate".to_string(),
        input_source: "Original".to_string(),
        transformations: vec![],
        validations: vec![ValidationBlock::warn(
            "email_required",
            "email IS NOT NULL AND email != ''",
            "Email is required",
        )],
    };
    let config = PipelineConfig::csv_nodes(&csv, &out, vec![node]);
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
        "validation run: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    // std::process::Output should still exist — warn mode doesn't stop execution
    assert!(
        out.exists(),
        "output should exist even with validation warnings"
    );
    // Validation CSV should contain the violation
    assert!(failures.exists(), "failures CSV should be written");
    let content = read_text(&failures, "read validation CSV");
    assert!(
        content.contains("Email is required"),
        "failures CSV should contain the error message: {content}"
    );
    assert_eq!(
        content.lines().count(),
        2,
        "one missing email should produce exactly one CSV finding"
    );
}

// ---------------------------------------------------------------------------
// Validation helpers: in_range detects out-of-bounds values
// ---------------------------------------------------------------------------

#[test]
fn validation_in_range_detects_violations() {
    let dir = temp_dir();
    // Row 3 has age=-5, row 4 has age=200
    let csv = create_csv(
        dir.path(),
        "in.csv",
        "name,age\nAlice,30\nBob,25\nCharlie,-5\nDiana,200\n",
    );
    let out = dir.path().join("out.csv");
    let failures = dir.path().join("failures.csv");

    let node = NodeConfig {
        id: "v1".to_string(),
        name: "Validate".to_string(),
        input_source: "Original".to_string(),
        transformations: vec![],
        validations: vec![ValidationBlock::warn(
            "age_range",
            "age BETWEEN 0 AND 150",
            "Age out of range",
        )],
    };
    let config = PipelineConfig::csv_nodes(&csv, &out, vec![node]);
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
        "range validation: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(failures.exists(), "failures CSV should be written");
    let content = read_text(&failures, "read validation CSV");
    assert!(
        content.contains("Age out of range"),
        "failures CSV should contain the error message: {content}"
    );
    assert_eq!(
        content.lines().count(),
        3,
        "both out-of-range ages should appear in the CSV"
    );
}

// ---------------------------------------------------------------------------
// Validation helpers: one_of detects invalid values
// ---------------------------------------------------------------------------

#[test]
fn validation_one_of_detects_invalid_values() {
    let dir = temp_dir();
    // Row 3 has status=unknown
    let csv = create_csv(
        dir.path(),
        "in.csv",
        "name,status\nAlice,active\nBob,inactive\nCharlie,unknown\n",
    );
    let out = dir.path().join("out.csv");
    let failures = dir.path().join("failures.csv");

    let node = NodeConfig {
        id: "v1".to_string(),
        name: "Validate".to_string(),
        input_source: "Original".to_string(),
        transformations: vec![],
        validations: vec![ValidationBlock::warn(
            "valid_status",
            "status IN ('active', 'inactive')",
            "Unknown status",
        )],
    };
    let config = PipelineConfig::csv_nodes(&csv, &out, vec![node]);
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
        "one_of validation: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(failures.exists(), "failures CSV should be written");
    let content = read_text(&failures, "read validation CSV");
    assert!(
        content.contains("Unknown status"),
        "failures CSV should contain the error message: {content}"
    );
    assert_eq!(
        content.lines().count(),
        2,
        "one invalid status should produce exactly one CSV finding"
    );
}
