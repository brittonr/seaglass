#[test]
fn run_json_to_csv() {
    let dir = temp_dir();
    // Polars JsonReader expects a JSON array, not NDJSON
    let json = create_json(
        dir.path(),
        "in.json",
        "[{\"name\":\"Alice\",\"age\":30},{\"name\":\"Bob\",\"age\":25}]",
    );
    let out = dir.path().join("out.csv");

    let config = PipelineConfig {
        input_path: json.clone(),
        output_path: out.clone(),
        input_format: "json".into(),
        output_format: "csv".into(),
        delimiter: None,
        nodes: vec![NodeConfig::single(
            "n1",
            TransformConfig::simple("UpperCase", "name"),
        )],
    };
    let ncl = create_pipeline(dir.path(), &config);

    let result = cli()
        .args([
            "-p",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            json.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            out.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");

    assert!(
        result.status.success(),
        "json→csv failed: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let content = read_text(&out, "read output file");
    assert!(
        content.contains("ALICE"),
        "CSV should contain transformed data: {content}"
    );
}

// ---------------------------------------------------------------------------
// Parquet → CSV  (generate a small parquet first via csv→parquet, then read it back)
// ---------------------------------------------------------------------------

#[test]
fn run_parquet_to_csv() {
    let dir = temp_dir();

    // Step 1: create a parquet file via the CLI
    let csv_in = create_csv(dir.path(), "in.csv", "name,age\nAlice,30\nBob,25\n");
    let parquet = dir.path().join("intermediate.parquet");
    let config1 = PipelineConfig {
        input_path: csv_in.clone(),
        output_path: parquet.clone(),
        input_format: "csv".into(),
        output_format: "parquet".into(),
        delimiter: None,
        nodes: vec![NodeConfig::single(
            "n1",
            TransformConfig::simple("UpperCase", "name"),
        )],
    };
    let ncl1 = create_named_pipeline(dir.path(), "step1.ncl", &config1);
    let r1 = cli()
        .args([
            "-p",
            ncl1.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            csv_in.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            parquet.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");
    assert!(
        r1.status.success(),
        "step1 csv→parquet failed: {}",
        String::from_utf8_lossy(&r1.stderr)
    );

    // Step 2: read the parquet back as CSV
    let csv_out = dir.path().join("out.csv");
    let config2 = PipelineConfig {
        input_path: parquet.clone(),
        output_path: csv_out.clone(),
        input_format: "parquet".into(),
        output_format: "csv".into(),
        delimiter: None,
        nodes: vec![NodeConfig::single(
            "n1",
            TransformConfig::simple("Trim", "name"),
        )],
    };
    let ncl2 = create_named_pipeline(dir.path(), "step2.ncl", &config2);
    let r2 = cli()
        .args([
            "-p",
            ncl2.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            parquet.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            csv_out.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");

    assert!(
        r2.status.success(),
        "step2 parquet→csv failed: {}",
        String::from_utf8_lossy(&r2.stderr)
    );
    let content = read_text(&csv_out, "read output CSV");
    assert!(
        content.contains("ALICE"),
        "round-tripped data should be present: {content}"
    );
    assert!(
        content.contains("name"),
        "CSV header should be present: {content}"
    );
}

// ---------------------------------------------------------------------------
// CSV → JSON → CSV (roundtrip that previously failed)
// ---------------------------------------------------------------------------

#[test]
fn run_csv_json_csv_roundtrip() {
    let dir = temp_dir();

    // Step 1: CSV → JSON
    let csv_in = create_csv(dir.path(), "in.csv", "name,age\nAlice,30\nBob,25\n");
    let json = dir.path().join("intermediate.json");
    let r1 = run_named_format_step(FormatStep {
        dir: dir.path(),
        pipeline_name: "step1.ncl",
        input_path: &csv_in,
        output_path: &json,
        input_format: "csv",
        output_format: "json",
        transform: TransformConfig::simple("UpperCase", "name"),
    });
    assert!(
        r1.status.success(),
        "step1 csv→json failed: {}",
        String::from_utf8_lossy(&r1.stderr)
    );

    // Verify JSON is a valid array (not NDJSON)
    let json_content = read_text(&json, "read JSON output");
    assert!(
        json_content.trim().starts_with('['),
        "JSON output should be array format: {json_content}"
    );

    // Step 2: JSON → CSV
    let csv_out = dir.path().join("out.csv");
    let r2 = run_named_format_step(FormatStep {
        dir: dir.path(),
        pipeline_name: "step2.ncl",
        input_path: &json,
        output_path: &csv_out,
        input_format: "json",
        output_format: "csv",
        transform: TransformConfig::simple("Trim", "name"),
    });
    assert!(
        r2.status.success(),
        "step2 json→csv failed: {}",
        String::from_utf8_lossy(&r2.stderr)
    );
    let content = read_text(&csv_out, "read output CSV");
    assert!(
        content.contains("ALICE"),
        "round-tripped data should be present: {content}"
    );
    assert!(
        content.contains("name"),
        "CSV header should be present: {content}"
    );
}

// ---------------------------------------------------------------------------
// Preserves remains non-tabular interchange
// ---------------------------------------------------------------------------

#[test]
fn cli_rejects_preserves_source_before_existence_or_materialization() {
    let dir = temp_dir();
    let source = dir.path().join("missing-source.pr");
    let output = dir.path().join("should-not-exist.csv");

    let result = run_named_format_step(FormatStep {
        dir: dir.path(),
        pipeline_name: "preserves-source.ncl",
        input_path: &source,
        output_path: &output,
        input_format: "csv",
        output_format: "csv",
        transform: TransformConfig::simple("UpperCase", "name"),
    });
    let stderr = String::from_utf8_lossy(&result.stderr);

    assert!(
        !result.status.success(),
        "Preserves source must fail closed"
    );
    assert!(
        stderr.contains("typed non-tabular interchange only"),
        "{stderr}"
    );
    assert!(!output.exists(), "rejected source must not create output");
}

#[test]
fn cli_rejects_preserves_sink_before_truncation_or_replacement() {
    let dir = temp_dir();
    let source = create_csv(dir.path(), "input.csv", "name,age\nAlice,30\n");
    let output = dir.path().join("existing-sink.prb");
    write_text(&output, "preserve-me", "seed Preserves sink target");

    let result = run_named_format_step(FormatStep {
        dir: dir.path(),
        pipeline_name: "preserves-sink.ncl",
        input_path: &source,
        output_path: &output,
        input_format: "csv",
        output_format: "csv",
        transform: TransformConfig::simple("UpperCase", "name"),
    });
    let stderr = String::from_utf8_lossy(&result.stderr);

    assert!(!result.status.success(), "Preserves sink must fail closed");
    assert!(
        stderr.contains("typed non-tabular interchange only"),
        "{stderr}"
    );
    assert_eq!(
        read_text(&output, "read preserved sink target"),
        "preserve-me"
    );
}

// ---------------------------------------------------------------------------
// NDJSON read (auto-detect)
// ---------------------------------------------------------------------------

#[test]
fn run_ndjson_to_csv() {
    let dir = temp_dir();
    // Write NDJSON (one JSON object per line)
    let ndjson_content = "{\"name\":\"Alice\",\"age\":30}\n{\"name\":\"Bob\",\"age\":25}\n";
    let ndjson = dir.path().join("in.json");
    write_text(&ndjson, ndjson_content, "write NDJSON input");
    let out = dir.path().join("out.csv");

    let config = PipelineConfig {
        input_path: ndjson.clone(),
        output_path: out.clone(),
        input_format: "json".into(),
        output_format: "csv".into(),
        delimiter: None,
        nodes: vec![NodeConfig::single(
            "n1",
            TransformConfig::simple("UpperCase", "name"),
        )],
    };
    let ncl = create_pipeline(dir.path(), &config);

    let result = cli()
        .args([
            "-p",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            ndjson.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            out.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");

    assert!(
        result.status.success(),
        "ndjson→csv failed: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let content = read_text(&out, "read output file");
    assert!(
        content.contains("ALICE"),
        "CSV should contain transformed data: {content}"
    );
}
