#[test]
fn new_basic_template() {
    let dir = temp_dir();
    let output_path = dir.path().join("new_pipe.ncl");

    let out = cli()
        .args([
            "new",
            "--output",
            output_path.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");

    assert!(
        out.status.success(),
        "new should succeed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(output_path.exists(), "template file should be created");

    let content = read_text(&output_path, "read generated template");
    assert!(
        content.contains("pipeline"),
        "template should contain pipeline definition"
    );
}

#[test]
fn new_composed_template() {
    let dir = temp_dir();
    let output_path = dir.path().join("composed.ncl");

    let out = cli()
        .args([
            "new",
            "--template",
            "composed",
            "--output",
            output_path.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");

    assert!(out.status.success(), "composed template should succeed");
    assert!(output_path.exists());
}

#[test]
fn new_parameterized_template() {
    let dir = temp_dir();
    let output_path = dir.path().join("param.ncl");

    let out = cli()
        .args([
            "new",
            "--template",
            "parameterized",
            "--output",
            output_path.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");

    assert!(
        out.status.success(),
        "parameterized template should succeed"
    );
    assert!(output_path.exists());
}

#[test]
fn new_existing_file_error() {
    let dir = temp_dir();
    let output_path = dir.path().join("exists.ncl");
    write_text(&output_path, "already here", "seed existing output file");

    let out = cli()
        .args([
            "new",
            "--output",
            output_path.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");

    assert!(!out.status.success(), "should fail when file exists");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("already exists"),
        "should mention existing file: {stderr}"
    );
}

#[test]
fn new_unknown_template_error() {
    let dir = temp_dir();
    let output_path = dir.path().join("x.ncl");
    debug_assert!(
        output_path.parent().is_some(),
        "template output should have parent directory"
    );

    let out = cli()
        .args([
            "new",
            "--template",
            "nonexistent",
            "--output",
            output_path.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");

    assert!(!out.status.success(), "unknown template should fail");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_contains_any(
        &stderr,
        &["nonexistent", "Unknown template"],
        "should mention bad template",
    );
}

// ---------------------------------------------------------------------------
// validate subcommand
// ---------------------------------------------------------------------------

#[test]
fn validate_valid_pipeline() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name,age\nAlice,30\n");
    let out_csv = dir.path().join("out.csv");
    let pipeline = create_pipeline(dir.path(), &csv, &out_csv);
    debug_assert!(
        pipeline.exists(),
        "pipeline fixture should exist before validate run"
    );

    let out = cli()
        .args([
            "validate",
            "-p",
            pipeline.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");

    assert!(
        out.status.success(),
        "validate should succeed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_contains_any(&stdout, &["OK", "valid"], "should indicate success");
}

#[test]
fn validate_verbose() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name,age\nAlice,30\n");
    let out_csv = dir.path().join("out.csv");
    let pipeline = create_pipeline(dir.path(), &csv, &out_csv);
    debug_assert!(
        pipeline.exists(),
        "pipeline fixture should exist before verbose validate run"
    );

    let out = cli()
        .args([
            "validate",
            "-p",
            pipeline.utf8_or_abort("convert test path to UTF-8"),
            "-v",
        ])
        .output_or_abort("run cli command");

    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_contains_any(
        &stdout,
        &["Node", "node"],
        "verbose output should include node details",
    );
}

#[test]
fn validate_missing_file_exit_2() {
    let out = cli()
        .args(["validate", "-p", "/tmp/nonexistent_seaglass_pipeline.ncl"])
        .output_or_abort("run cli command");

    assert!(!out.status.success());
    // Exit code 2 = missing file (but platform differences may map to other codes)
    let code = out.status.code().unwrap_or(-1);
    assert_eq!(code, 2, "missing file should exit with code 2, got {code}");
}

#[test]
fn validate_invalid_syntax_exit_3() {
    let dir = temp_dir();
    let bad_pipeline = create_invalid_pipeline(dir.path());

    let out = cli()
        .args([
            "validate",
            "-p",
            bad_pipeline.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");

    assert!(!out.status.success());
    let code = out.status.code().unwrap_or(-1);
    assert_eq!(code, 3, "syntax error should exit with code 3, got {code}");
}

// ---------------------------------------------------------------------------
// list-transformations subcommand
// ---------------------------------------------------------------------------

#[test]
fn list_transformations() {
    let out = cli()
        .arg("list-transformations")
        .output_or_abort("run cli command");

    assert!(
        out.status.success(),
        "list-transformations should succeed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("UpperCase"),
        "should list UpperCase: {stdout}"
    );
    assert!(stdout.contains("Trim"), "should list Trim: {stdout}");
    assert!(
        stdout.contains("Total:"),
        "should show total count: {stdout}"
    );
}
