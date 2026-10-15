#[test]
fn e2e_column_count_with_new_columns() {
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
        nodes: vec![NodeConfig::multi(
            "n1",
            vec![
                TransformConfig::simple("UpperCase", "name").custom_column("name_upper"),
                TransformConfig::simple("Length", "name").custom_column("name_len"),
            ],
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
        "column count: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let content = read_text(&out, "read output CSV");
    let header = must_some(content.lines().next(), "expected CSV header line");
    let col_count = header.split(',').count();
    // Original 2 + 2 new columns = 4
    assert_eq!(
        col_count, 4,
        "expected 4 columns, got {col_count}: {header}"
    );
}

// ===========================================================================
// 19. Contract validation on well-formed pipeline
// ===========================================================================

#[test]
fn e2e_contract_validation_passes() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name,age\nAlice,30\n");
    let out = dir.path().join("out.csv");
    let config = PipelineConfig::csv_single(
        &csv,
        &out,
        NodeConfig::single(
            "n1",
            TransformConfig::with_params(
                "RegexReplace",
                "name",
                &[("pattern", "A"), ("replacement", "X")],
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
            "--validate-contracts",
        ])
        .output_or_abort("run cli command");

    assert!(
        result.status.success(),
        "contract validation: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let stdout = String::from_utf8_lossy(&result.stdout);
    assert!(
        stdout.contains("Contract validation passed"),
        "should pass: {stdout}"
    );
}

// ===========================================================================
// 20. Dry-run preserves no side effects
// ===========================================================================

#[test]
fn e2e_dry_run_no_output_file() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name,age\nAlice,30\n");
    let out = dir.path().join("out.csv");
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
            "--dry-run",
        ])
        .output_or_abort("run cli command");

    assert!(
        result.status.success(),
        "dry-run: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(!out.exists(), "dry-run should not create output file");
}

// ===========================================================================
// 21. Save as Automerge .sg alongside CSV output
// ===========================================================================

#[test]
fn e2e_save_sg_alongside_csv() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name,age\nAlice,30\n");
    let out = dir.path().join("out.csv");
    let sg = dir.path().join("pipeline.sg");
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
            "--save-sg",
            sg.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");

    assert!(
        result.status.success(),
        "save-sg: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(out.exists(), "CSV output created");
    assert!(sg.exists(), ".sg file created");
    assert!(
        must_ok(sg.metadata(), "read .sg metadata").len() > 0,
        ".sg file not empty"
    );
    // CSV output should have the transformed data
    let content = read_text(&out, "read output CSV");
    assert!(
        content.contains("ALICE"),
        "CSV has transformed data: {content}"
    );
}
