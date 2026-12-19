#[test]
fn e2e_numeric_processing() {
    let dir = temp_dir();
    let csv = "item,price,tax_rate\nApple,1.50,0.08\nBanana,0.75,0.08\nCherry,3.25,0.10\n";

    let (ok, _stdout, stderr, content) = run_pipeline(
        dir.path(),
        csv,
        vec![NodeConfig::multi(
            "calc",
            vec![
                // Multiply price by 100 (cents)
                TransformConfig::with_params("Multiply", "price", &[("value", "100")]),
                // Round to integer
                TransformConfig::with_params("Round", "price", &[("decimals", "0")]),
            ],
        )],
    );

    assert!(ok, "numeric processing should succeed: {stderr}");
    let content = must_some(content, "expected pipeline output content");
    // 1.50 * 100 = 150.0, rounded to 150
    assert!(content.contains("150"), "Apple price in cents: {content}");
    // 0.75 * 100 = 75.0
    assert!(content.contains("75"), "Banana price in cents: {content}");
    // 3.25 * 100 = 325.0
    assert!(content.contains("325"), "Cherry price in cents: {content}");
}

// ===========================================================================
// 4. std::process::Output mode: NewColumn
// ===========================================================================

#[test]
fn e2e_output_mode_new_column() {
    let dir = temp_dir();
    let csv = "name,age\nalice,30\nbob,25\n";

    let csv_path = create_csv(dir.path(), "in.csv", csv);
    let out = dir.path().join("out.csv");
    let config = PipelineConfig {
        input_path: csv_path.clone(),
        output_path: out.clone(),
        input_format: "csv".into(),
        output_format: "csv".into(),
        delimiter: None,
        nodes: vec![NodeConfig::single(
            "n1",
            TransformConfig::simple("UpperCase", "name").new_column(),
        )],
    };
    let ncl = create_pipeline(dir.path(), &config);
    let result = cli()
        .args([
            "-p",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            csv_path.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            out.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");

    assert!(
        result.status.success(),
        "newcolumn mode: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let content = read_text(&out, "read output CSV");
    // Original column preserved, new column added
    assert!(
        content.contains("alice"),
        "original name preserved: {content}"
    );
    assert!(
        content.contains("ALICE"),
        "new uppercase column added: {content}"
    );
}

// ===========================================================================
// 5. std::process::Output mode: CustomColumn
// ===========================================================================

#[test]
fn e2e_output_mode_custom_column() {
    let dir = temp_dir();
    let csv = "name,age\nalice,30\nbob,25\n";

    let csv_path = create_csv(dir.path(), "in.csv", csv);
    let out = dir.path().join("out.csv");
    let config = PipelineConfig {
        input_path: csv_path.clone(),
        output_path: out.clone(),
        input_format: "csv".into(),
        output_format: "csv".into(),
        delimiter: None,
        nodes: vec![NodeConfig::single(
            "n1",
            TransformConfig::simple("UpperCase", "name").custom_column("name_upper"),
        )],
    };
    let ncl = create_pipeline(dir.path(), &config);
    let result = cli()
        .args([
            "-p",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            csv_path.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            out.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");

    assert!(
        result.status.success(),
        "customcolumn mode: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let content = read_text(&out, "read output CSV");
    assert!(
        content.contains("name_upper"),
        "custom column name in header: {content}"
    );
    assert!(
        content.contains("alice"),
        "original name preserved: {content}"
    );
    assert!(
        content.contains("ALICE"),
        "uppercased value in custom column: {content}"
    );
}

// ===========================================================================
// 6. Where clause on non-Filter transform
// ===========================================================================

#[test]
fn e2e_where_clause_on_non_filter_transform_is_refused() {
    let dir = temp_dir();
    let csv = "name,role,salary\nalice,manager,80000\nbob,intern,30000\ncharlie,manager,90000\n";

    let (ok, _stdout, stderr, content) = run_pipeline(
        dir.path(),
        csv,
        vec![NodeConfig::single(
            "n1",
            // Only Filter reads a top-level where_clause, so UpperCase would change every row.
            TransformConfig::simple("UpperCase", "name").with_where("role = manager"),
        )],
    );

    assert!(!ok, "a top-level where_clause on UpperCase must not run");
    assert!(
        stderr.contains("top-level where_clause, which only Filter reads"),
        "the refusal names the rule: {stderr}"
    );
    assert!(
        content.is_none(),
        "a refused load writes no output: {content:?}"
    );
}

// ===========================================================================
// 7. Regex pipeline: extract + validate + replace
// ===========================================================================

#[test]
fn e2e_regex_pipeline() {
    let dir = temp_dir();
    let csv = "email\njohn@example.com\nbad-email\njane@test.org\n";

    let (ok, _stdout, stderr, content) = run_pipeline(
        dir.path(),
        csv,
        vec![NodeConfig::multi(
            "regex",
            vec![
                // Extract domain part
                TransformConfig::with_params("RegexExtract", "email", &[("pattern", "@(.+)")])
                    .custom_column("domain"),
                // Replace @ with [at]
                TransformConfig::with_params(
                    "RegexReplace",
                    "email",
                    &[("pattern", "@"), ("replacement", "[at]")],
                ),
            ],
        )],
    );

    assert!(ok, "regex pipeline: {stderr}");
    let content = must_some(content, "expected pipeline output content");
    assert!(content.contains("[at]"), "@ should be replaced: {content}");
    assert!(
        content.contains("domain"),
        "domain column should exist: {content}"
    );
}

// ===========================================================================
// 8. String operations pipeline
// ===========================================================================
