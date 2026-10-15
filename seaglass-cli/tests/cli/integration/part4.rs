#[test]
fn run_pipeline_missing_pipeline_file() {
    let out = cli()
        .args([
            "-p",
            "/tmp/nonexistent_seaglass_pipeline.ncl",
            "-i",
            "whatever.csv",
            "-o",
            "out.csv",
        ])
        .output_or_abort("run cli command");

    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!stderr.is_empty(), "should print an error: {stderr}");
}

#[test]
fn run_pipeline_missing_input_file() {
    let dir = temp_dir();
    // Pipeline points to a non-existent input CSV
    let missing_csv = dir.path().join("missing.csv");
    let out_csv = dir.path().join("out.csv");
    let ncl = create_pipeline(dir.path(), &missing_csv, &out_csv);

    let out = cli()
        .args(["-p", ncl.utf8_or_abort("convert test path to UTF-8")])
        .output_or_abort("run cli command");

    assert!(!out.status.success());
}

#[test]
fn run_pipeline_verbose() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name,age\nAlice,30\n");
    let out_csv = dir.path().join("out.csv");
    let ncl = create_pipeline(dir.path(), &csv, &out_csv);
    debug_assert!(
        ncl.exists(),
        "pipeline fixture should exist before verbose run"
    );

    let out = cli()
        .args([
            "-p",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            csv.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            out_csv.utf8_or_abort("convert test path to UTF-8"),
            "-v",
        ])
        .output_or_abort("run cli command");

    assert!(
        out.status.success(),
        "verbose run should succeed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_contains_any(
        &stdout,
        &["Input data loaded", "execution complete"],
        "verbose should show details",
    );
}

#[test]
fn run_pipeline_save_sg() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name,age\nAlice,30\n");
    let out_csv = dir.path().join("out.csv");
    let sg_path = dir.path().join("saved.sg");
    let ncl = create_pipeline(dir.path(), &csv, &out_csv);

    let out = cli()
        .args([
            "-p",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            csv.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            out_csv.utf8_or_abort("convert test path to UTF-8"),
            "--save-sg",
            sg_path.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");

    assert!(
        out.status.success(),
        "save-sg should succeed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(sg_path.exists(), ".sg file should be saved");
    assert!(
        metadata_len(&sg_path, "read saved .sg metadata") > 0,
        ".sg file should not be empty"
    );
}

#[test]
fn run_pipeline_validate_contracts() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name,age\nAlice,30\n");
    let out_csv = dir.path().join("out.csv");
    let ncl = create_pipeline(dir.path(), &csv, &out_csv);
    debug_assert!(
        ncl.exists(),
        "pipeline fixture should exist before contract run"
    );

    let out = cli()
        .args([
            "-p",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            csv.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            out_csv.utf8_or_abort("convert test path to UTF-8"),
            "--validate-contracts",
        ])
        .output_or_abort("run cli command");

    assert!(
        out.status.success(),
        "contract validation should pass for valid pipeline: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_contains_any(
        &stdout,
        &["Contract validation passed", "OK"],
        "should show contract validation result",
    );
}

// ---------------------------------------------------------------------------
// validate subcommand with .sg format
// ---------------------------------------------------------------------------

#[test]
fn validate_sg_file() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name,age\nAlice,30\n");
    let out_csv = dir.path().join("out.csv");
    let ncl = create_pipeline(dir.path(), &csv, &out_csv);
    let sg = dir.path().join("pipeline.sg");

    // First convert to .sg
    let convert_out = cli()
        .args([
            "convert",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            sg.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");
    assert!(convert_out.status.success(), "convert should succeed first");

    // Then validate the .sg
    let out = cli()
        .args([
            "validate",
            "-p",
            sg.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");

    assert!(
        out.status.success(),
        "validate .sg should succeed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_contains_any(&stdout, &["OK", "valid"], "validate .sg should succeed");
}
