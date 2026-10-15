#[test]
fn transform_sort() {
    let dir = temp_dir();
    let csv = create_csv(
        dir.path(),
        "in.csv",
        "name,score\nCharlie,90\nAlice,85\nBob,95\n",
    );
    let out = dir.path().join("out.csv");

    let config = PipelineConfig::csv_single(
        &csv,
        &out,
        NodeConfig::single(
            "n1",
            TransformConfig::with_params(
                "Sort",
                "_row",
                &[("columns", "score"), ("descending", "true")],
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
        "sort: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let content = read_text(&out, "read output CSV");
    // Default sort is ascending: Alice(85) < Charlie(90) < Bob(95)
    let alice_pos = must_some(content.find("Alice"), "find Alice in sort output");
    let bob_pos = must_some(content.find("Bob"), "find Bob in sort output");
    assert!(
        alice_pos < bob_pos,
        "Alice(85) should come before Bob(95) in ascending sort: {content}"
    );
}

// ---------------------------------------------------------------------------
// Data: Deduplicate
// ---------------------------------------------------------------------------

#[test]
fn transform_deduplicate() {
    let dir = temp_dir();
    let csv = create_csv(
        dir.path(),
        "in.csv",
        "id,name\n1,Alice\n2,Bob\n1,Alice\n3,Charlie\n",
    );
    let out = dir.path().join("out.csv");

    let config = PipelineConfig::csv_single(
        &csv,
        &out,
        NodeConfig::single(
            "n1",
            TransformConfig::with_params(
                "Deduplicate",
                "_row",
                &[("keep", "first"), ("columns", "id")],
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
        "dedup: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let content = read_text(&out, "read output CSV");
    // Count occurrences of "Alice" — should be 1 (deduplicated)
    let alice_count = content.matches("Alice").count();
    assert_eq!(
        alice_count, 1,
        "Alice should appear once after dedup: {content}"
    );
    assert!(
        content.contains("Charlie"),
        "Charlie should survive: {content}"
    );
}

// ---------------------------------------------------------------------------
// Data: FillNull
// ---------------------------------------------------------------------------

#[test]
fn transform_fill_null() {
    let dir = temp_dir();
    let csv = create_csv(
        dir.path(),
        "in.csv",
        "name,city\nAlice,NYC\nBob,\nCharlie,LA\n",
    );
    let out = dir.path().join("out.csv");

    let config = PipelineConfig::csv_single(
        &csv,
        &out,
        NodeConfig::single(
            "n1",
            TransformConfig::with_params("FillNull", "city", &[("value", "Unknown")]),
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
        "fill_null: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let content = read_text(&out, "read output CSV");
    assert!(
        content.contains("Unknown"),
        "null city should be filled: {content}"
    );
}

// ---------------------------------------------------------------------------
// Type conversion: ToString
// ---------------------------------------------------------------------------

#[test]
fn transform_to_string() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "score\n100\n200\n300\n");
    let out = dir.path().join("out.csv");

    let config = PipelineConfig::csv_single(
        &csv,
        &out,
        NodeConfig::single("n1", TransformConfig::simple("ToString", "score")),
    );
    let ncl = create_pipeline(dir.path(), &config);
    debug_assert!(
        ncl.exists(),
        "pipeline fixture should exist before to_string run"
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
        "to_string: {}",
        String::from_utf8_lossy(&result.stderr)
    );
}

// ---------------------------------------------------------------------------
// String: Replace
// ---------------------------------------------------------------------------

#[test]
fn transform_replace() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "text\nhello world\nfoo world\n");
    let out = dir.path().join("out.csv");

    let config = PipelineConfig::csv_single(
        &csv,
        &out,
        NodeConfig::single(
            "n1",
            TransformConfig::with_params("Replace", "text", &[("from", "world"), ("to", "earth")]),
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
        "replace: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let content = read_text(&out, "read output CSV");
    assert!(
        content.contains("earth"),
        "world should be replaced with earth: {content}"
    );
    assert!(
        !content.contains("world"),
        "world should not remain: {content}"
    );
}
