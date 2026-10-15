#[test]
fn list_transformations_alias_ls() {
    let out = cli().arg("ls").output_or_abort("run cli command");
    assert!(out.status.success(), "ls alias should work");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("UpperCase"));
}

// ---------------------------------------------------------------------------
// contracts subcommand
// ---------------------------------------------------------------------------

#[test]
fn contracts_all() {
    let out = cli().arg("contracts").output_or_abort("run cli command");

    assert!(
        out.status.success(),
        "contracts should succeed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("Transformation Parameter Contracts"),
        "should show header: {stdout}"
    );
}

#[test]
fn contracts_single() {
    let out = cli()
        .args(["contracts", "RegexReplace"])
        .output_or_abort("run cli command");

    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_contains_any(
        &stdout,
        &["pattern", "regex"],
        "RegexReplace contract should mention pattern",
    );
}

#[test]
fn contracts_unknown_type() {
    let out = cli()
        .args(["contracts", "NonexistentTransform"])
        .output_or_abort("run cli command");

    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_contains_any(
        &stderr,
        &["NonexistentTransform", "Unknown"],
        "should mention unknown transform",
    );
}

#[test]
fn contracts_nickel_format() {
    let out = cli()
        .args(["contracts", "--nickel"])
        .output_or_abort("run cli command");

    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("Generated Nickel contracts"),
        "should output Nickel format: {stdout}"
    );
}

// ---------------------------------------------------------------------------
// convert subcommand
// ---------------------------------------------------------------------------

#[test]
fn convert_ncl_to_sg_roundtrip() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name,age\nAlice,30\n");
    let out_csv = dir.path().join("out.csv");
    let ncl = create_pipeline(dir.path(), &csv, &out_csv);
    let sg = dir.path().join("pipeline.sg");

    // ncl → sg
    let out = cli()
        .args([
            "convert",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            sg.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");
    assert!(
        out.status.success(),
        "ncl→sg should succeed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(sg.exists(), ".sg file should be created");

    // sg → ncl (roundtrip)
    let ncl2 = dir.path().join("roundtrip.ncl");
    let out = cli()
        .args([
            "convert",
            sg.utf8_or_abort("convert test path to UTF-8"),
            ncl2.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");
    assert!(
        out.status.success(),
        "sg→ncl should succeed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(ncl2.exists(), "roundtrip .ncl should be created");

    let content = read_text(&ncl2, "read roundtrip Nickel pipeline");
    assert!(
        content.contains("UpperCase"),
        "roundtrip should preserve transformations"
    );
}

#[test]
fn convert_unsupported_format() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name,age\nAlice,30\n");
    let out_csv = dir.path().join("out.csv");
    let ncl = create_pipeline(dir.path(), &csv, &out_csv);
    debug_assert!(
        ncl.exists(),
        "pipeline fixture should exist before convert run"
    );

    let out = cli()
        .args([
            "convert",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            dir.path()
                .join("out.yaml")
                .utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");

    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_contains_any(
        &stderr,
        &["Unsupported", "format"],
        "should mention unsupported format",
    );
}

#[test]
fn convert_missing_input() {
    let dir = temp_dir();

    let out = cli()
        .args([
            "convert",
            "/tmp/nonexistent_sg_pipeline.ncl",
            dir.path()
                .join("out.sg")
                .utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");

    assert!(!out.status.success());
}

// ---------------------------------------------------------------------------
// Main pipeline execution
// ---------------------------------------------------------------------------

#[test]
fn run_pipeline_dry_run() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name,age\nAlice,30\nBob,25\n");
    let out_csv = dir.path().join("out.csv");
    let ncl = create_pipeline(dir.path(), &csv, &out_csv);

    let out = cli()
        .args([
            "-p",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            csv.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            out_csv.utf8_or_abort("convert test path to UTF-8"),
            "--dry-run",
        ])
        .output_or_abort("run cli command");

    assert!(
        out.status.success(),
        "dry-run should succeed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("DRY RUN"),
        "should indicate dry-run: {stdout}"
    );
    assert!(!out_csv.exists(), "dry-run should NOT write output file");
}

#[test]
fn run_pipeline_produces_output() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name,age\nAlice,30\nBob,25\n");
    let out_csv = dir.path().join("out.csv");
    let ncl = create_pipeline(dir.path(), &csv, &out_csv);

    let out = cli()
        .args([
            "-p",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            csv.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            out_csv.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");

    assert!(
        out.status.success(),
        "pipeline should succeed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out_csv.exists(), "output file should be written");

    let result = read_text(&out_csv, "read pipeline output CSV");
    assert!(
        result.contains("ALICE"),
        "UpperCase should transform names: {result}"
    );
    assert!(
        result.contains("BOB"),
        "UpperCase should transform names: {result}"
    );
}
