// Integration tests for transformation categories via the CLI.
//
// At least one representative transformation from each of the 7 categories.

// ---------------------------------------------------------------------------
// String: Trim + LowerCase
// ---------------------------------------------------------------------------

#[test]
fn transform_string_trim_and_lowercase() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name,age\n  ALICE  ,30\n  BOB  ,25\n");
    let out = dir.path().join("out.csv");

    let config = PipelineConfig::csv_single(
        &csv,
        &out,
        NodeConfig::multi(
            "n1",
            vec![
                TransformConfig::simple("Trim", "name"),
                TransformConfig::simple("LowerCase", "name"),
            ],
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
            out.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");
    assert!(
        result.status.success(),
        "trim+lowercase: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let content = read_text(&out, "read output CSV");
    assert!(
        content.contains("alice"),
        "should be trimmed+lowercased: {content}"
    );
    assert!(
        content.contains("bob"),
        "should be trimmed+lowercased: {content}"
    );
}

// ---------------------------------------------------------------------------
// Numeric: Round
// ---------------------------------------------------------------------------

#[test]
fn transform_numeric_round() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "value\n3.14159\n2.71828\n");
    let out = dir.path().join("out.csv");

    let config = PipelineConfig::csv_single(
        &csv,
        &out,
        NodeConfig::single(
            "n1",
            TransformConfig::with_params("Round", "value", &[("decimals", "2")]),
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
            out.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");
    assert!(
        result.status.success(),
        "round: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let content = read_text(&out, "read output CSV");
    assert!(
        content.contains("3.14"),
        "should round to 2 decimals: {content}"
    );
    assert!(
        content.contains("2.72"),
        "should round to 2 decimals: {content}"
    );
}

// ---------------------------------------------------------------------------
// Numeric: Abs
// ---------------------------------------------------------------------------

#[test]
fn transform_numeric_abs() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "value\n-5\n3\n-10\n");
    let out = dir.path().join("out.csv");

    let config = PipelineConfig::csv_single(
        &csv,
        &out,
        NodeConfig::single("n1", TransformConfig::simple("Abs", "value")),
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
        ])
        .output_or_abort("run cli command");
    assert!(
        result.status.success(),
        "abs: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let content = read_text(&out, "read output CSV");
    // Should have absolute values; no negative sign
    assert!(!content.contains("-5"), "should not contain -5: {content}");
    assert!(
        !content.contains("-10"),
        "should not contain -10: {content}"
    );
}

// ---------------------------------------------------------------------------
// Regex: RegexReplace
// ---------------------------------------------------------------------------

#[test]
fn transform_regex_replace() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "phone\n555-123-4567\n555-987-6543\n");
    let out = dir.path().join("out.csv");

    let config = PipelineConfig::csv_single(
        &csv,
        &out,
        NodeConfig::single(
            "n1",
            TransformConfig::with_params(
                "RegexReplace",
                "phone",
                &[("pattern", "-"), ("replacement", "")],
            ),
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
            out.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");
    assert!(
        result.status.success(),
        "regex: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let content = read_text(&out, "read output CSV");
    assert!(
        content.contains("5551234567"),
        "dashes should be removed: {content}"
    );
}

// ---------------------------------------------------------------------------
// Data: Filter
// ---------------------------------------------------------------------------

#[test]
fn transform_filter() {
    let dir = temp_dir();
    let csv = create_csv(
        dir.path(),
        "in.csv",
        "name,age\nAlice,30\nBob,17\nCharlie,25\n",
    );
    let out = dir.path().join("out.csv");

    // where_clause in params only — the lazy executor falls back to params.where_clause
    let filter = TransformConfig::filter("age >= 18");
    let config = PipelineConfig::csv_single(&csv, &out, NodeConfig::single("n1", filter));
    let ncl = create_pipeline(dir.path(), &config);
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
        "filter: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let content = read_text(&out, "read output CSV");
    assert!(
        content.contains("Alice"),
        "Alice (30) should pass: {content}"
    );
    assert!(
        content.contains("Charlie"),
        "Charlie (25) should pass: {content}"
    );
    assert!(
        !content.contains("Bob"),
        "Bob (17) should be filtered: {content}"
    );
}

// ---------------------------------------------------------------------------
// Data: Sort
// ---------------------------------------------------------------------------
