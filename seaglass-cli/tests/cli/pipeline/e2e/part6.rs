#[test]
fn e2e_null_handling() {
    let dir = temp_dir();
    let csv = "name,city,score\nAlice,,90\nBob,NYC,\nCharlie,LA,85\n";

    let (ok, _stdout, stderr, content) = run_pipeline(
        dir.path(),
        csv,
        vec![NodeConfig::multi(
            "fix_nulls",
            vec![
                TransformConfig::with_params("FillNull", "city", &[("value", "Unknown")]),
                TransformConfig::with_params("FillNull", "score", &[("value", "0")]),
                TransformConfig::simple("UpperCase", "city"),
            ],
        )],
    );

    assert!(ok, "null handling: {stderr}");
    let content = must_some(content, "expected pipeline output content");
    assert!(
        content.contains("UNKNOWN"),
        "null city filled + uppercased: {content}"
    );
    assert!(content.contains("NYC"), "NYC uppercased: {content}");
}

// ===========================================================================
// 14. Multi-transform per node with mixed categories
// ===========================================================================

#[test]
fn e2e_mixed_category_transforms() {
    let dir = temp_dir();
    let csv = "name,phone,amount\n  alice  ,555-123-4567,-42.50\n  bob  ,555-987-6543,100.75\n";

    let (ok, _stdout, stderr, content) = run_pipeline(
        dir.path(),
        csv,
        vec![NodeConfig::multi(
            "mixed",
            vec![
                // String: trim + uppercase
                TransformConfig::simple("Trim", "name"),
                TransformConfig::simple("UpperCase", "name"),
                // Regex: remove dashes from phone
                TransformConfig::with_params(
                    "RegexReplace",
                    "phone",
                    &[("pattern", "-"), ("replacement", "")],
                ),
                // Numeric: absolute value
                TransformConfig::simple("Abs", "amount"),
                // Numeric: round
                TransformConfig::with_params("Round", "amount", &[("decimals", "0")]),
            ],
        )],
    );

    assert!(ok, "mixed transforms: {stderr}");
    let content = must_some(content, "expected pipeline output content");
    assert!(
        content.contains("ALICE"),
        "name trimmed+uppercased: {content}"
    );
    assert!(
        content.contains("5551234567"),
        "phone dashes removed: {content}"
    );
    assert!(
        !content.contains("-42"),
        "amount should be absolute: {content}"
    );
}

// ===========================================================================
// 15. Pipeline with validation (warn mode — should still succeed)
// ===========================================================================

#[test]
fn e2e_pipeline_with_warn_validation() {
    let dir = temp_dir();
    let csv = "name,age\nAlice,30\nBob,15\nCharlie,25\n";

    let csv_path = create_csv(dir.path(), "in.csv", csv);
    let out = dir.path().join("out.csv");
    let config = PipelineConfig {
        input_path: csv_path.clone(),
        output_path: out.clone(),
        input_format: "csv".into(),
        output_format: "csv".into(),
        delimiter: None,
        nodes: vec![
            NodeConfig::single("n1", TransformConfig::simple("UpperCase", "name"))
                .with_validations(vec![ValidationBlock::warn(
                    "age_check",
                    "age >= 18",
                    "Age must be at least 18",
                )]),
        ],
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

    // Warn mode should not cause failure
    assert!(
        result.status.success(),
        "warn validation: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let content = read_text(&out, "read output CSV");
    // All rows should still be present
    assert!(content.contains("ALICE"), "Alice present: {content}");
    assert!(
        content.contains("BOB"),
        "Bob present (warn doesn't remove): {content}"
    );
}

// ===========================================================================
// 16. Idempotent double-run produces same output
// ===========================================================================

#[test]
fn e2e_idempotent_execution() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name,age\nAlice,30\nBob,25\n");
    let out1 = dir.path().join("out1.csv");
    let out2 = dir.path().join("out2.csv");

    let make_config = |out: &std::path::Path| PipelineConfig {
        input_path: csv.clone(),
        output_path: out.to_path_buf(),
        input_format: "csv".into(),
        output_format: "csv".into(),
        delimiter: None,
        nodes: vec![NodeConfig::multi(
            "n1",
            vec![
                TransformConfig::simple("UpperCase", "name"),
                TransformConfig::with_params("Add", "age", &[("value", "1")]),
            ],
        )],
    };

    for (label, out) in [("run1", &out1), ("run2", &out2)] {
        let config = make_config(out);
        let ncl = create_named_pipeline(dir.path(), &format!("{label}.ncl"), &config);
        let r = cli()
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
            r.status.success(),
            "{label}: {}",
            String::from_utf8_lossy(&r.stderr)
        );
    }

    let c1 = read_text(&out1, "read first output CSV");
    let c2 = read_text(&out2, "read second output CSV");
    assert_eq!(c1, c2, "two runs should produce identical output");
}

// ===========================================================================
// 17. Row count preserved across transforms (non-filtering)
// ===========================================================================

#[test]
fn e2e_row_count_preserved() {
    let dir = temp_dir();
    let csv = "name,age\nAlice,30\nBob,25\nCharlie,40\nDiana,35\nEve,28\n";
    let input_rows = 5;

    let (ok, _stdout, stderr, content) = run_pipeline(
        dir.path(),
        csv,
        vec![
            NodeConfig::multi(
                "n1",
                vec![
                    TransformConfig::simple("UpperCase", "name"),
                    TransformConfig::simple("Trim", "name"),
                    TransformConfig::with_params("Add", "age", &[("value", "1")]),
                ],
            ),
            NodeConfig::chained("n2", "n1", TransformConfig::simple("LowerCase", "name")),
        ],
    );

    assert!(ok, "row count preserved: {stderr}");
    let content = must_some(content, "expected pipeline output content");
    let output_rows = content.lines().count().saturating_sub(1); // minus header
    assert_eq!(
        output_rows, input_rows,
        "row count should match: {output_rows} != {input_rows}"
    );
}

// ===========================================================================
// 18. Column count with NewColumn output mode
// ===========================================================================
