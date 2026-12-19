const SUCCESS_EXIT_CODE: i32 = 0;
// A rejected flag is an invalid argument, which the help documents as 3; clap's own
// parse-error code (2) is reserved for a missing file.
const INVALID_ARGUMENTS_EXIT_CODE: i32 = 3;
const FIXED_EXECUTION_TIMESTAMP: &str = "2026-05-05T00:00:00Z";
const CONFIGURED_OUTPUT_FILE_NAME: &str = "configured-output.csv";
const RUNTIME_OUTPUT_FILE_NAME: &str = "runtime-output.csv";
const CLI_OUTPUT_FILE_NAME: &str = "cli-output.csv";
const RUNTIME_CACHE_DIR_NAME: &str = "runtime-cache";
const CLI_CACHE_DIR_NAME: &str = "cli-cache";
const HELP_SUPPORTED_NEEDLES: [&str; 7] = [
    "SUPPORTED SURFACE",
    "--report-json",
    "--audit-receipt",
    "--enable-cache",
    "--enable-streaming",
    "--no-lazy",
    "--verbose",
];
const HELP_EXCLUDED_NEEDLES: [&str; 4] = [
    "compatibility-only controls stay on seaglass-cli",
    "--dry-run",
    "--track-memory",
    "--parallel-threads",
];

fn uppercase_node() -> NodeConfig {
    NodeConfig::single("upper", TransformConfig::simple("UpperCase", "name"))
}

fn shared_surface_pipeline(
    dir: &std::path::Path,
) -> (std::path::PathBuf, std::path::PathBuf, std::path::PathBuf) {
    let input = create_csv(dir, "input.csv", &basic_uppercase_input_csv());
    let configured_output = dir.join(CONFIGURED_OUTPUT_FILE_NAME);
    let config = PipelineConfig::csv_single(&input, &configured_output, uppercase_node());
    let pipeline = create_pipeline(dir, &config);
    let runtime_output = dir.join(RUNTIME_OUTPUT_FILE_NAME);
    let cli_output = dir.join(CLI_OUTPUT_FILE_NAME);
    (pipeline, runtime_output, cli_output)
}

#[test]
fn runner_help_surfaces_supported_and_excluded_controls() {
    let result = runner().arg("--help").output_or_abort("runner help should start");

    assert_eq!(result.status.code(), Some(SUCCESS_EXIT_CODE));
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );

    for needle in HELP_SUPPORTED_NEEDLES {
        assert!(
            combined.contains(needle),
            "headless runner help should mention supported control {needle}: {combined}"
        );
    }
    for needle in HELP_EXCLUDED_NEEDLES {
        assert!(
            combined.contains(needle),
            "headless runner help should mention excluded control {needle}: {combined}"
        );
    }
    // The runner applies these flags, so the productized list may not omit them; the flag
    // section alone does not say whether a control is supported.
    let productized = combined
        .lines()
        .find(|line| line.contains("productized controls:"))
        .expect("runner help should have a productized controls line");
    for control in ["--overwrite", "--max-output-rows"] {
        assert!(
            productized.contains(control),
            "productized controls should name {control}: {productized}"
        );
    }
}

#[test]
fn runner_and_compatibility_cli_agree_on_shared_controls() {
    let dir = temp_dir();
    let (pipeline, runtime_output, cli_output) = shared_surface_pipeline(dir.path());
    let runtime_cache_dir = dir.path().join(RUNTIME_CACHE_DIR_NAME);
    let cli_cache_dir = dir.path().join(CLI_CACHE_DIR_NAME);

    let runtime_result = runner()
        .args([
            "-p",
            pipeline.utf8_or_abort("runtime pipeline path should be UTF-8"),
            "-o",
            runtime_output.utf8_or_abort("runtime output path should be UTF-8"),
            "--enable-cache",
            "--cache-dir",
            runtime_cache_dir.utf8_or_abort("runtime cache path should be UTF-8"),
            "--enable-streaming",
            "--execution-timestamp",
            FIXED_EXECUTION_TIMESTAMP,
            "--no-lazy",
            "--verbose",
        ])
        .output_or_abort("run headless runner parity fixture");

    let cli_result = cli()
        .args([
            "-p",
            pipeline.utf8_or_abort("compatibility pipeline path should be UTF-8"),
            "-o",
            cli_output.utf8_or_abort("compatibility output path should be UTF-8"),
            "--enable-cache",
            "--cache-dir",
            cli_cache_dir.utf8_or_abort("compatibility cache path should be UTF-8"),
            "--enable-streaming",
            "--execution-timestamp",
            FIXED_EXECUTION_TIMESTAMP,
            "--no-lazy",
            "--verbose",
        ])
        .output_or_abort("run compatibility CLI parity fixture");

    assert_eq!(
        runtime_result.status.code(),
        Some(SUCCESS_EXIT_CODE),
        "runner stderr={}",
        String::from_utf8_lossy(&runtime_result.stderr)
    );
    assert_eq!(
        cli_result.status.code(),
        Some(SUCCESS_EXIT_CODE),
        "cli stderr={}",
        String::from_utf8_lossy(&cli_result.stderr)
    );

    let runtime_content = read_text(&runtime_output, "read runner output");
    let cli_content = read_text(&cli_output, "read compatibility CLI output");
    assert_eq!(runtime_content, cli_content);
    assert_text_contains_fixture_output(&runtime_content);
}

#[test]
fn runner_rejects_compatibility_only_dry_run() {
    let dir = temp_dir();
    let input = create_csv(dir.path(), "input.csv", &basic_uppercase_input_csv());
    let output = dir.path().join("output.csv");
    let config = PipelineConfig::csv_single(&input, &output, uppercase_node());
    let pipeline = create_pipeline(dir.path(), &config);

    let result = runner()
        .args([
            "-p",
            pipeline.utf8_or_abort("pipeline path should be UTF-8"),
            "--dry-run",
        ])
        .output_or_abort("runner should start");

    assert_eq!(
        result.status.code(),
        Some(INVALID_ARGUMENTS_EXIT_CODE),
        "stderr={}",
        String::from_utf8_lossy(&result.stderr)
    );
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(
        stderr.contains("--dry-run"),
        "rejected compatibility flag should be named in the error: {stderr}"
    );
    assert!(
        !output.exists(),
        "rejected compatibility-only flag should stop before writing output"
    );
}
