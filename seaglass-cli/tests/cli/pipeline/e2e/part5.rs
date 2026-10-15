#[test]
fn e2e_string_operations() {
    let dir = temp_dir();
    let csv = "first_name,last_name\n  John  ,  Doe  \n  Jane  ,  Smith  \n";

    let (ok, _stdout, stderr, content) = run_pipeline(
        dir.path(),
        csv,
        vec![NodeConfig::multi(
            "strings",
            vec![
                TransformConfig::simple("Trim", "first_name"),
                TransformConfig::simple("Trim", "last_name"),
                TransformConfig::with_params(
                    "Concatenate",
                    "first_name",
                    &[("other_column", "last_name"), ("separator", " ")],
                )
                .custom_column("full_name"),
                TransformConfig::simple("Length", "first_name").custom_column("name_len"),
            ],
        )],
    );

    assert!(ok, "string operations: {stderr}");
    let content = must_some(content, "expected pipeline output content");
    assert!(content.contains("full_name"), "full_name column: {content}");
    assert!(content.contains("name_len"), "name_len column: {content}");
    assert!(content.contains("John Doe"), "concatenated name: {content}");
}

// ===========================================================================
// 9. Dedup + sort pipeline
// ===========================================================================

#[test]
fn e2e_dedup_and_sort() {
    let dir = temp_dir();
    let csv = "id,name,score\n1,Alice,90\n2,Bob,85\n1,Alice,90\n3,Charlie,95\n2,Bob,85\n";

    let (ok, _stdout, stderr, content) = run_pipeline(
        dir.path(),
        csv,
        vec![
            NodeConfig::single(
                "dedup",
                TransformConfig::with_params(
                    "Deduplicate",
                    "_row",
                    &[("keep", "first"), ("columns", "id")],
                ),
            ),
            NodeConfig::chained(
                "sort",
                "dedup",
                TransformConfig::with_params(
                    "Sort",
                    "_row",
                    &[("columns", "score"), ("descending", "true")],
                ),
            ),
        ],
    );

    assert!(ok, "dedup+sort: {stderr}");
    let content = must_some(content, "expected pipeline output content");
    // Each person should appear once
    assert_eq!(content.matches("Alice").count(), 1, "Alice once: {content}");
    assert_eq!(content.matches("Bob").count(), 1, "Bob once: {content}");
    assert_eq!(
        content.matches("Charlie").count(),
        1,
        "Charlie once: {content}"
    );
}

// ===========================================================================
// 10. CSV → Parquet → CSV round trip
// ===========================================================================

#[test]
fn e2e_csv_parquet_csv_roundtrip() {
    let dir = temp_dir();
    let csv = create_csv(
        dir.path(),
        "in.csv",
        "name,age\nAlice,30\nBob,25\nCharlie,40\n",
    );
    let parquet_mid = dir.path().join("mid.parquet");
    let csv_out = dir.path().join("out.csv");

    // Step 1: CSV → Parquet with transform
    let r1 = run_named_single_node_step(SingleNodeStep {
        dir: dir.path(),
        pipeline_name: "step1.ncl",
        input_path: &csv,
        output_path: &parquet_mid,
        input_format: "csv",
        output_format: "parquet",
        transform: TransformConfig::simple("UpperCase", "name"),
    });
    assert!(
        r1.status.success(),
        "csv→parquet: {}",
        String::from_utf8_lossy(&r1.stderr)
    );

    // Step 2: Parquet → CSV with another transform
    let r2 = run_named_single_node_step(SingleNodeStep {
        dir: dir.path(),
        pipeline_name: "step2.ncl",
        input_path: &parquet_mid,
        output_path: &csv_out,
        input_format: "parquet",
        output_format: "csv",
        transform: TransformConfig::simple("LowerCase", "name"),
    });
    assert!(
        r2.status.success(),
        "parquet→csv: {}",
        String::from_utf8_lossy(&r2.stderr)
    );

    let content = read_text(&csv_out, "read roundtrip CSV");
    // Upper then Lower = original lowercase
    assert!(
        content.contains("alice"),
        "round-tripped to lowercase: {content}"
    );
    assert!(
        content.contains("bob"),
        "round-tripped to lowercase: {content}"
    );
}

// ===========================================================================
// 11. Empty data passthrough
// ===========================================================================

#[test]
fn e2e_empty_data_passthrough() {
    let dir = temp_dir();
    let csv = "name,age\n"; // header only

    let (ok, _stdout, stderr, content) = run_pipeline(
        dir.path(),
        csv,
        vec![
            NodeConfig::single("n1", TransformConfig::simple("UpperCase", "name")),
            NodeConfig::chained("n2", "n1", TransformConfig::simple("Trim", "name")),
        ],
    );

    assert!(ok, "empty data passthrough: {stderr}");
    let content = must_some(content, "expected pipeline output content");
    assert!(content.contains("name"), "header preserved: {content}");
}

// ===========================================================================
// 12. Large-ish dataset (100 rows)
// ===========================================================================

#[test]
fn e2e_larger_dataset() {
    let dir = temp_dir();
    let mut csv = String::from("id,name,value\n");
    for i in 0..100 {
        csv.push_str(&format!("{i},item_{i},{}\n", i as f64 * 1.1));
    }

    let (ok, _stdout, stderr, content) = run_pipeline(
        dir.path(),
        &csv,
        vec![
            NodeConfig::multi(
                "process",
                vec![
                    TransformConfig::simple("UpperCase", "name"),
                    TransformConfig::with_params("Round", "value", &[("decimals", "1")]),
                ],
            ),
            NodeConfig::chained(
                "filter_high",
                "process",
                TransformConfig::filter("value > 50"),
            ),
        ],
    );

    assert!(ok, "larger dataset: {stderr}");
    let content = must_some(content, "expected pipeline output content");
    // Items with value > 50 should remain. item_46 has value 50.6, item_45 has 49.5
    assert!(
        content.contains("ITEM_46"),
        "item_46 (50.6) should pass: {content}"
    );
    assert!(
        !content.contains("ITEM_0,"),
        "item_0 (0.0) should be filtered: {content}"
    );
    // Count data rows (lines minus header)
    const MINIMUM_EXPECTED_ROWS: usize = 40;
    const MAXIMUM_EXPECTED_ROWS: usize = 60;
    let data_rows = content.lines().count().saturating_sub(1);
    assert!(
        data_rows > MINIMUM_EXPECTED_ROWS,
        "expected more than {MINIMUM_EXPECTED_ROWS} rows after filter, got {data_rows}"
    );
    assert!(
        data_rows < MAXIMUM_EXPECTED_ROWS,
        "expected fewer than {MAXIMUM_EXPECTED_ROWS} rows after filter, got {data_rows}"
    );
}

// ===========================================================================
// 13. Null handling across transforms
// ===========================================================================
