#[test]
fn flag_no_lazy() {
    let fixture = setup_basic();
    debug_assert!(
        fixture.ncl.exists(),
        "pipeline fixture should exist before eager run"
    );
    let result = cli()
        .args([
            "-p",
            PIPELINE_FILE,
            "-i",
            INPUT_FILE,
            "-o",
            OUTPUT_FILE,
            "--no-lazy",
        ])
        .current_dir(fixture.dir_path())
        .output_or_abort("run cli command");
    assert!(
        result.status.success(),
        "no-lazy mode: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    drop(fixture.dir);
}

// ---------------------------------------------------------------------------
// std::process::Output / reporting flags
// ---------------------------------------------------------------------------

#[test]
fn flag_log_file() {
    let fixture = setup_basic();
    debug_assert!(
        fixture.ncl.exists(),
        "pipeline fixture should exist before log run"
    );
    let log = "pipeline.log";
    let result = cli()
        .args([
            "-p",
            PIPELINE_FILE,
            "-i",
            INPUT_FILE,
            "-o",
            OUTPUT_FILE,
            "--log-file",
            log,
        ])
        .current_dir(fixture.dir_path())
        .output_or_abort("run cli command");
    assert!(
        result.status.success(),
        "log-file should succeed: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    // Log file may or may not be created depending on whether there are validation failures.
    // The flag being accepted without error is the key assertion.
    drop(fixture.dir);
}

#[test]
fn flag_validation_csv() {
    // Nickel Node contract doesn't support node-level validation blocks,
    // so we test that the --validation-csv flag is accepted with a plain pipeline.
    let fixture = setup_basic();
    debug_assert!(
        fixture.ncl.exists(),
        "pipeline fixture should exist before validation run"
    );
    let failures = "failures.csv";

    let result = cli()
        .args([
            "-p",
            PIPELINE_FILE,
            "-i",
            INPUT_FILE,
            "-o",
            OUTPUT_FILE,
            "--validation-csv",
            failures,
        ])
        .current_dir(fixture.dir_path())
        .output_or_abort("run cli command");
    assert!(
        result.status.success(),
        "validation-csv should succeed: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    drop(fixture.dir);
}

#[test]
fn flag_validation_report() {
    let fixture = setup_basic();
    debug_assert!(
        fixture.ncl.exists(),
        "pipeline fixture should exist before validation run"
    );
    let summary = "report.txt";

    let result = cli()
        .args([
            "-p",
            PIPELINE_FILE,
            "-i",
            INPUT_FILE,
            "-o",
            OUTPUT_FILE,
            "--validation-report",
            summary,
        ])
        .current_dir(fixture.dir_path())
        .output_or_abort("run cli command");
    assert!(
        result.status.success(),
        "validation-report should succeed: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    drop(fixture.dir);
}
