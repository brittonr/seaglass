#[test]
fn runner_output_write_failure_preserves_success_receipt_metadata() {
    let dir = temp_dir();
    let input = create_csv(dir.path(), "input.csv", &basic_uppercase_input_csv());
    let output = dir
        .path()
        .join("missing-output-dir")
        .join("absolute-output.csv");
    let status_file = dir.path().join("output-failure-status_file.json");
    let receipt = dir.path().join("output-failure-receipt.json");
    let config = PipelineConfig::csv_single(
        &input,
        &output,
        NodeConfig::single("upper", TransformConfig::simple("UpperCase", "name")),
    );
    let pipeline = create_pipeline(dir.path(), &config);

    let result = runner()
        .args([
            "-p",
            pipeline.utf8_or_abort("pipeline path should be UTF-8"),
            "--report-json",
            status_file.utf8_or_abort("status_file path should be UTF-8"),
            "--audit-receipt",
            receipt.utf8_or_abort("receipt path should be UTF-8"),
            "--execution-timestamp",
            FIXED_EXECUTION_TIMESTAMP,
        ])
        .output_or_abort("runner should start");

    assert_ne!(result.status.code(), Some(SUCCESS_EXIT_CODE));
    assert!(
        receipt.exists(),
        "output failure should write a failure receipt"
    );
    let status_doc: serde_json::Value = must_ok(
        serde_json::from_str(&read_text(&status_file, "read output failure status_file")),
        "output failure status_file should be valid JSON",
    );
    let receipt_doc: serde_json::Value = must_ok(
        serde_json::from_str(&read_text(&receipt, "read output failure receipt")),
        "output failure receipt should be valid JSON",
    );
    assert_eq!(status_doc["status"], "error");
    assert_eq!(status_doc["error"]["kind"], "execution");
    assert_eq!(status_doc["receipt"]["available"], true);
    assert_eq!(status_doc["receipt"]["kind"], "failure");
    assert_eq!(
        status_doc["receipt"]["id"],
        receipt_doc["pipeline_digest"]["hex"]
    );
    assert_eq!(
        status_doc["receipt"]["failed_phase"],
        receipt_doc["failed_phase"]
    );
}

#[test]
fn runner_status_file_records_receipt_write_error() {
    let dir = temp_dir();
    let input = create_csv(dir.path(), "input.csv", &basic_uppercase_input_csv());
    let output = dir.path().join("output.csv");
    let status_file = dir.path().join("receipt-error-status_file.json");
    let bad_receipt = dir.path().join("missing-dir").join("receipt.json");
    let config = PipelineConfig::csv_single(
        &input,
        &output,
        NodeConfig::single("upper", TransformConfig::simple("UpperCase", "name")),
    );
    let pipeline = create_pipeline(dir.path(), &config);

    let result = runner()
        .args([
            "-p",
            pipeline.utf8_or_abort("pipeline path should be UTF-8"),
            "--report-json",
            status_file.utf8_or_abort("status_file path should be UTF-8"),
            "--audit-receipt",
            bad_receipt.utf8_or_abort("receipt path should be UTF-8"),
            "--execution-timestamp",
            FIXED_EXECUTION_TIMESTAMP,
        ])
        .output_or_abort("runner should start");

    assert_eq!(result.status.code(), Some(GENERAL_ERROR_EXIT_CODE));
    let status_doc: serde_json::Value = must_ok(
        serde_json::from_str(&read_text(
            &status_file,
            "read receipt write error status_file",
        )),
        "receipt write error status_file should be valid JSON",
    );
    assert_eq!(status_doc["status"], "success");
    assert_eq!(status_doc["receipt"]["available"], true);
    assert_eq!(status_doc["receipt"]["kind"], "success");
    assert!(
        status_doc["receipt"]["write_error"]
            .as_str()
            .is_some_and(|error| !error.is_empty()),
        "status_file should include receipt write error"
    );
}

const ALIASED_DESTINATION_EXIT_CODE: i32 = 3;
const PROTECTED_CONTENT: &str = "operator data that must survive";

struct AliasFixture {
    pipeline: std::path::PathBuf,
    input: std::path::PathBuf,
    declared_output: std::path::PathBuf,
}

fn alias_fixture(dir: &std::path::Path) -> AliasFixture {
    let input = create_csv(dir, "input.csv", &basic_uppercase_input_csv());
    let declared_output = dir.join("declared.csv");
    let config = PipelineConfig::csv_single(
        &input,
        &declared_output,
        NodeConfig::single("upper", TransformConfig::simple("UpperCase", "name")),
    );
    AliasFixture {
        pipeline: create_pipeline(dir, &config),
        input,
        declared_output,
    }
}

#[test]
fn runner_rejects_aliased_artifact_destinations_before_publishing() {
    for (left, right) in [
        ("--output", "--report-json"),
        ("--output", "--audit-receipt"),
        ("--report-json", "--audit-receipt"),
    ] {
        let dir = temp_dir();
        let fixture = alias_fixture(dir.path());
        let shared = dir.path().join("shared.out");
        write_text(&shared, PROTECTED_CONTENT, "seed protected destination");
        let before = relative_files(dir.path());
        let shared_arg = shared.utf8_or_abort("shared path should be UTF-8");

        let result = runner()
            .args([
                "-p",
                fixture
                    .pipeline
                    .utf8_or_abort("pipeline path should be UTF-8"),
                "-i",
                fixture.input.utf8_or_abort("input path should be UTF-8"),
                left,
                shared_arg,
                right,
                shared_arg,
                "--execution-timestamp",
                FIXED_EXECUTION_TIMESTAMP,
            ])
            .output_or_abort("runner should start");

        let stderr = String::from_utf8_lossy(&result.stderr);
        assert_eq!(
            result.status.code(),
            Some(ALIASED_DESTINATION_EXIT_CODE),
            "{left} and {right} must not share a destination: {stderr}"
        );
        assert!(
            stderr.contains(left) && stderr.contains(right),
            "the diagnostic must name both flags: {stderr}"
        );
        assert_eq!(
            read_text(&shared, "read protected destination"),
            PROTECTED_CONTENT,
            "{left} and {right} replaced the protected destination"
        );
        assert_eq!(
            relative_files(dir.path()),
            before,
            "{left} and {right} must not create or publish anything"
        );
    }
}

#[test]
fn runner_rejects_artifacts_that_alias_the_pipeline_declared_output() {
    for flag in ["--report-json", "--audit-receipt"] {
        let dir = temp_dir();
        let fixture = alias_fixture(dir.path());
        let declared_arg = fixture
            .declared_output
            .utf8_or_abort("declared output path should be UTF-8");

        let result = runner()
            .args([
                "-p",
                fixture
                    .pipeline
                    .utf8_or_abort("pipeline path should be UTF-8"),
                "-i",
                fixture.input.utf8_or_abort("input path should be UTF-8"),
                flag,
                declared_arg,
                "--execution-timestamp",
                FIXED_EXECUTION_TIMESTAMP,
            ])
            .output_or_abort("runner should start");

        let stderr = String::from_utf8_lossy(&result.stderr);
        assert_eq!(
            result.status.code(),
            Some(ALIASED_DESTINATION_EXIT_CODE),
            "{flag} must not alias the pipeline's output file: {stderr}"
        );
        assert!(
            stderr.contains(flag) && stderr.contains("the pipeline output file"),
            "the diagnostic must name both requests: {stderr}"
        );
        assert!(
            !fixture.declared_output.exists(),
            "{flag} must be rejected before a failure report, receipt, or output is published"
        );
    }
}

#[test]
fn runner_rejects_artifacts_that_replace_a_file_it_reads() {
    for flag in ["--report-json", "--audit-receipt"] {
        for source in ["input", "pipeline"] {
            let dir = temp_dir();
            let fixture = alias_fixture(dir.path());
            let protected = if source == "input" {
                &fixture.input
            } else {
                &fixture.pipeline
            };
            let original = must_ok(std::fs::read(protected), "read protected source");
            let before = relative_files(dir.path());

            let result = runner()
                .args([
                    "-p",
                    fixture
                        .pipeline
                        .utf8_or_abort("pipeline path should be UTF-8"),
                    "-i",
                    fixture.input.utf8_or_abort("input path should be UTF-8"),
                    flag,
                    protected.utf8_or_abort("protected path should be UTF-8"),
                    "--execution-timestamp",
                    FIXED_EXECUTION_TIMESTAMP,
                ])
                .output_or_abort("runner should start");

            let stderr = String::from_utf8_lossy(&result.stderr);
            assert_eq!(
                result.status.code(),
                Some(ALIASED_DESTINATION_EXIT_CODE),
                "{flag} must not replace the {source} file: {stderr}"
            );
            assert!(
                stderr.contains(flag),
                "the diagnostic must name the flag: {stderr}"
            );
            assert_eq!(
                must_ok(std::fs::read(protected), "read protected source"),
                original,
                "{flag} replaced the {source} file"
            );
            assert_eq!(
                relative_files(dir.path()),
                before,
                "{flag} must not create or publish anything"
            );
        }
    }
}

#[test]
fn runner_rejects_artifacts_that_replace_the_pipeline_declared_input() {
    for flag in ["--report-json", "--audit-receipt"] {
        let dir = temp_dir();
        let fixture = alias_fixture(dir.path());
        let original = must_ok(std::fs::read(&fixture.input), "read declared input");
        let before = relative_files(dir.path());

        let result = runner()
            .args([
                "-p",
                fixture
                    .pipeline
                    .utf8_or_abort("pipeline path should be UTF-8"),
                flag,
                fixture.input.utf8_or_abort("input path should be UTF-8"),
                "--execution-timestamp",
                FIXED_EXECUTION_TIMESTAMP,
            ])
            .output_or_abort("runner should start");

        let stderr = String::from_utf8_lossy(&result.stderr);
        assert_eq!(
            result.status.code(),
            Some(ALIASED_DESTINATION_EXIT_CODE),
            "{flag} must not replace the pipeline's input file: {stderr}"
        );
        assert!(
            stderr.contains(flag) && stderr.contains("the pipeline input file"),
            "the diagnostic must name both requests: {stderr}"
        );
        assert_eq!(
            must_ok(std::fs::read(&fixture.input), "read declared input"),
            original,
            "{flag} replaced the pipeline's input file"
        );
        assert_eq!(
            relative_files(dir.path()),
            before,
            "{flag} must not create or publish anything"
        );
    }
}

const INVALID_RUNTIME_OPTION_EXIT_CODE: i32 = 3;

#[test]
fn runner_reports_runtime_option_failures_as_runtime_errors() {
    let dir = temp_dir();
    let fixture = alias_fixture(dir.path());
    let status_file = dir.path().join("runtime-option-report.json");
    let input_arg = fixture.input.utf8_or_abort("input path should be UTF-8");

    let result = runner()
        .args([
            "-p",
            fixture
                .pipeline
                .utf8_or_abort("pipeline path should be UTF-8"),
            "-i",
            input_arg,
            "--enable-cache",
            // A regular file cannot be a cache directory.
            "--cache-dir",
            input_arg,
            "--report-json",
            status_file.utf8_or_abort("status_file path should be UTF-8"),
        ])
        .output_or_abort("runner should start");

    let stderr = String::from_utf8_lossy(&result.stderr);
    assert_eq!(
        result.status.code(),
        Some(INVALID_RUNTIME_OPTION_EXIT_CODE),
        "{stderr}"
    );
    assert!(
        stderr.contains("Invalid runtime options"),
        "an unusable option must not read as a pipeline parse failure: {stderr}"
    );
    let report: serde_json::Value = must_ok(
        serde_json::from_str(&read_text(&status_file, "read runtime option report")),
        "runtime option report should be valid JSON",
    );
    assert_eq!(report["status"], "error");
    assert_eq!(report["error"]["kind"], "runtime");
}

#[test]
fn runner_hints_lib_path_for_unresolved_imports() {
    let dir = temp_dir();
    let input = create_csv(dir.path(), "input.csv", &basic_uppercase_input_csv());
    let config = PipelineConfig::csv_single(
        &input,
        &dir.path().join("out.csv"),
        NodeConfig::single("upper", TransformConfig::simple("UpperCase", "name")),
    );
    let authored = format!(
        "let helper = import \"missing_module.ncl\" in\n{}",
        build_pipeline_ncl(&config)
    );
    let pipeline = dir.path().join("unresolved-import.ncl");
    write_text(
        &pipeline,
        &authored,
        "write pipeline with an unresolved import",
    );

    let result = runner()
        .args([
            "-p",
            pipeline.utf8_or_abort("pipeline path should be UTF-8"),
        ])
        .output_or_abort("runner should start");

    let stderr = String::from_utf8_lossy(&result.stderr);
    assert_eq!(
        result.status.code(),
        Some(LOAD_FAILURE_EXIT_CODE),
        "{stderr}"
    );
    assert!(
        stderr.contains("--lib-path"),
        "the runner accepts --lib-path, so it must name the flag that resolves the import: {stderr}"
    );
}

#[test]
fn runner_refuses_static_parameter_errors_at_load() {
    // These checks live in pipeline validation, so the runner refuses before reading rows
    // (exit 3) instead of failing in the executor (exit 4).
    let dir = temp_dir();
    let input = create_csv(dir.path(), "input.csv", "s,n\nabc,10\n");
    let output = dir.path().join("output.csv");
    for (type_name, column, params, expected) in [
        (
            "Log",
            "n",
            serde_json::json!({ "base": "1" }),
            "Log parameter 'base': must be positive and not equal to 1",
        ),
        (
            "Divide",
            "n",
            serde_json::json!({ "value": "0" }),
            "Divide parameter 'value': must not be zero",
        ),
        (
            "Split",
            "s",
            serde_json::json!({ "delimiter": "" }),
            "Split parameter 'delimiter': must not be empty",
        ),
        (
            "FormatDate",
            "n",
            serde_json::json!({ "format": "" }),
            "FormatDate parameter 'format'",
        ),
    ] {
        write_text(
            &dir.path().join("pipeline.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": [input.utf8_or_abort("input path")],
                        "output_file": output.utf8_or_abort("output path") },
                "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                               "transformations": [{ "type": type_name, "column": column,
                                   "description": "", "enabled": true,
                                   "params": params, "order": 0 }] }],
            })
            .to_string(),
            "write a pipeline with a static parameter error",
        );
        let result = runner()
            .args(["-p", "pipeline.json"])
            .current_dir(dir.path())
            .output_or_abort("runner should start");
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert_eq!(
            result.status.code(),
            Some(LOAD_FAILURE_EXIT_CODE),
            "{type_name}: {stderr}"
        );
        assert!(stderr.contains(expected), "{type_name}: {stderr}");
        assert!(!output.exists(), "{type_name}: a refused run writes nothing");
    }
}
