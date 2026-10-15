// Integration tests for input/output format support.
//
// Verifies the CLI can read and write CSV, JSON, Parquet, and XML formats.

struct FormatStep<'a> {
    dir: &'a std::path::Path,
    pipeline_name: &'a str,
    input_path: &'a std::path::Path,
    output_path: &'a std::path::Path,
    input_format: &'a str,
    output_format: &'a str,
    transform: TransformConfig,
}

fn build_single_node_format_config(step: &FormatStep<'_>) -> PipelineConfig {
    PipelineConfig {
        input_path: step.input_path.to_path_buf(),
        output_path: step.output_path.to_path_buf(),
        input_format: step.input_format.into(),
        output_format: step.output_format.into(),
        delimiter: None,
        nodes: vec![NodeConfig::single("n1", step.transform.clone())],
    }
}

fn run_named_format_step(step: FormatStep<'_>) -> std::process::Output {
    let config = build_single_node_format_config(&step);
    let ncl = create_named_pipeline(step.dir, step.pipeline_name, &config);
    cli()
        .args([
            "-p",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            step.input_path.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            step.output_path.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command")
}

// ---------------------------------------------------------------------------
// CSV → JSON
// ---------------------------------------------------------------------------

#[test]
fn run_csv_to_json() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name,age\nAlice,30\nBob,25\n");
    let out = dir.path().join("out.json");

    let config = PipelineConfig {
        input_path: csv.clone(),
        output_path: out.clone(),
        input_format: "csv".into(),
        output_format: "json".into(),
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
            csv.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            out.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");

    assert!(
        result.status.success(),
        "csv→json failed: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(out.exists(), "output file should exist");
    let content = read_text(&out, "read output file");
    assert!(
        content.contains("ALICE"),
        "JSON should contain transformed data: {content}"
    );
}

// ---------------------------------------------------------------------------
// CSV → Parquet
// ---------------------------------------------------------------------------

#[test]
fn run_csv_to_parquet() {
    let dir = temp_dir();
    // Use enough rows to avoid debug_assert on execution time being too fast
    let csv = create_csv(
        dir.path(),
        "in.csv",
        "name,age\nAlice,30\nBob,25\nCharlie,40\nDiana,35\nEve,28\n",
    );
    let out = dir.path().join("out.parquet");

    let config = PipelineConfig {
        input_path: csv.clone(),
        output_path: out.clone(),
        input_format: "csv".into(),
        output_format: "parquet".into(),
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
            csv.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            out.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");

    assert!(
        result.status.success(),
        "csv→parquet failed: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(out.exists(), "parquet output should exist");

    // Parquet files start with the magic bytes "PAR1"
    let bytes = must_ok(std::fs::read(&out), "read parquet output");
    assert!(bytes.len() > 4, "parquet file too small");
    assert_eq!(
        &bytes[..4],
        b"PAR1",
        "file should start with PAR1 magic bytes"
    );
}

// ---------------------------------------------------------------------------
// CSV → XML
// ---------------------------------------------------------------------------

#[test]
fn run_csv_to_xml() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name,age\nAlice,30\nBob,25\n");
    let out = dir.path().join("out.xml");

    let config = PipelineConfig {
        input_path: csv.clone(),
        output_path: out.clone(),
        input_format: "csv".into(),
        output_format: "xml".into(),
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
            csv.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            out.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");

    assert!(
        result.status.success(),
        "csv→xml failed: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(out.exists(), "xml output should exist");
    let content = read_text(&out, "read output file");
    assert!(
        content.contains("ALICE"),
        "XML should contain transformed name: {content}"
    );
    assert!(
        content.contains('<'),
        "XML should contain angle brackets: {content}"
    );
}

// ---------------------------------------------------------------------------
// JSON → CSV
// ---------------------------------------------------------------------------
