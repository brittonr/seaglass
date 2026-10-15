// Integration tests for multi-node pipeline execution.
//
// Verifies the CLI correctly chains nodes, applies transforms in dependency order,
// and handles node-level validation blocks.

// ---------------------------------------------------------------------------
// Two-node chain: UpperCase → Trim
// ---------------------------------------------------------------------------

#[test]
fn chain_two_nodes() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name,age\n  alice  ,30\n  bob  ,25\n");
    let out = dir.path().join("out.csv");

    let config = PipelineConfig {
        input_path: csv.clone(),
        output_path: out.clone(),
        input_format: "csv".into(),
        output_format: "csv".into(),
        delimiter: None,
        nodes: vec![
            NodeConfig::single("node_a", TransformConfig::simple("UpperCase", "name")),
            NodeConfig::chained("node_b", "node_a", TransformConfig::simple("Trim", "name")),
        ],
    };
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
        "two-node chain: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let content = read_text(&out, "read chained CSV output");
    assert!(
        content.contains("ALICE"),
        "should be uppercased+trimmed: {content}"
    );
    assert!(
        content.contains("BOB"),
        "should be uppercased+trimmed: {content}"
    );
    // Should NOT have leading/trailing spaces
    assert!(!content.contains("  ALICE"), "should be trimmed: {content}");
}

// ---------------------------------------------------------------------------
// Three-node chain: Trim → UpperCase → Replace
// ---------------------------------------------------------------------------

#[test]
fn chain_three_nodes() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name,age\n  alice  ,30\n  bob  ,25\n");
    let out = dir.path().join("out.csv");

    let config = PipelineConfig {
        input_path: csv.clone(),
        output_path: out.clone(),
        input_format: "csv".into(),
        output_format: "csv".into(),
        delimiter: None,
        nodes: vec![
            NodeConfig::single("node_a", TransformConfig::simple("Trim", "name")),
            NodeConfig::chained(
                "node_b",
                "node_a",
                TransformConfig::simple("UpperCase", "name"),
            ),
            NodeConfig::chained(
                "node_c",
                "node_b",
                TransformConfig::with_params(
                    "Replace",
                    "name",
                    &[("from", "ALICE"), ("to", "ALICIA")],
                ),
            ),
        ],
    };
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
        "three-node chain: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let content = read_text(&out, "read chained CSV output");
    assert!(
        content.contains("ALICIA"),
        "ALICE replaced with ALICIA: {content}"
    );
    assert!(content.contains("BOB"), "BOB should remain: {content}");
}

// ---------------------------------------------------------------------------
// Multi-node with mixed transform types: Filter → Round
// ---------------------------------------------------------------------------

#[test]
fn multi_node_mixed_transforms() {
    let dir = temp_dir();
    let csv = create_csv(
        dir.path(),
        "in.csv",
        "name,amount\nAlice,99.7\nBob,-5.0\nCharlie,50.3\n",
    );
    let out = dir.path().join("out.csv");

    let config = PipelineConfig {
        input_path: csv.clone(),
        output_path: out.clone(),
        input_format: "csv".into(),
        output_format: "csv".into(),
        delimiter: None,
        nodes: vec![
            NodeConfig::single(
                "node_a",
                TransformConfig::with_params("Filter", "_row", &[("where_clause", "amount > 0")]),
            ),
            NodeConfig::chained(
                "node_b",
                "node_a",
                TransformConfig::with_params("Round", "amount", &[("decimals", "0")]),
            ),
        ],
    };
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
        "mixed: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let content = read_text(&out, "read chained CSV output");
    // Bob(-5.0) should be filtered out
    assert!(
        !content.contains("Bob"),
        "Bob should be filtered: {content}"
    );
    assert!(content.contains("Alice"), "Alice should remain: {content}");
    assert!(
        content.contains("Charlie"),
        "Charlie should remain: {content}"
    );
}

// ---------------------------------------------------------------------------
// Node validation: warn mode (all rows pass through)
// ---------------------------------------------------------------------------

// NOTE: Node-level validation blocks are not supported by the Nickel Node contract.
// The `validation` field on NodeConfig is preserved for future use but cannot be
// tested through the CLI until the Nickel schema is updated to accept it.
