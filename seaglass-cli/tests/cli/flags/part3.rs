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
#[cfg(target_os = "linux")]
fn an_unwritable_log_destination_fails_before_the_run() {
    // `tracing`'s file layer drops writer errors, so `/dev/full` used to lose every line
    // and still exit 0. The first line is written before the run, so the run must stop
    // there and publish nothing.
    if !std::path::Path::new("/dev/full").exists() {
        return;
    }
    let fixture = setup_basic();
    std::fs::remove_file(&fixture.out).ok();
    let result = cli()
        .args(["-p", PIPELINE_FILE, "--log-file", "/dev/full"])
        .current_dir(fixture.dir_path())
        .output_or_abort("run with an unwritable log");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(result.status.code(), Some(1), "{log}");
    assert!(
        log.contains("Failed to setup logging to '/dev/full'"),
        "{log}"
    );
    assert!(log.contains("No space left on device"), "{log}");
    assert!(!fixture.out.exists(), "nothing is published: {log}");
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

// ---------------------------------------------------------------------------
// Artifact destination collisions
// ---------------------------------------------------------------------------

const ALIASED_DESTINATION_EXIT_CODE: i32 = 3;
const PROTECTED_CONTENT: &str = "operator data that must survive";
const SHARED_DESTINATION: &str = "shared.out";
const ALIASED_SHARED_DESTINATION: &str = "uncreated/../shared.out";
const ARTIFACT_FLAGS: [&str; 6] = [
    "--output",
    "--save-sg",
    "--validation-report",
    "--validation-csv",
    "--audit-receipt",
    "--log-file",
];

fn run_with_artifacts(
    fixture: &BasicFixture,
    artifacts: &[(&str, &str)],
    extra_args: &[&str],
) -> std::process::Output {
    let mut command = cli();
    command.args(["-p", PIPELINE_FILE, "-i", INPUT_FILE]);
    for &(flag, path) in artifacts {
        command.args([flag, path]);
    }
    if artifacts.iter().any(|&(flag, _)| flag == "--audit-receipt") {
        command.args(["--execution-timestamp", REPLAY_TIMESTAMP]);
    }
    command
        .args(extra_args)
        .current_dir(fixture.dir_path())
        .output_or_abort("run cli with artifact flags")
}

#[test]
fn colliding_artifact_flags_are_rejected_before_anything_is_written() {
    for (left_index, &left) in ARTIFACT_FLAGS.iter().enumerate() {
        for &right in ARTIFACT_FLAGS.iter().skip(left_index.saturating_add(1)) {
            let fixture = setup_basic();
            let shared = fixture.dir_path().join(SHARED_DESTINATION);
            write_text(&shared, PROTECTED_CONTENT, "seed protected destination");
            let before = relative_files(fixture.dir_path());

            let result = run_with_artifacts(
                &fixture,
                &[
                    (left, SHARED_DESTINATION),
                    (right, ALIASED_SHARED_DESTINATION),
                ],
                &[],
            );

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
                relative_files(fixture.dir_path()),
                before,
                "{left} and {right} must not create or publish anything"
            );
            assert!(
                !fixture.dir_path().join("uncreated").exists(),
                "{left} and {right} must be rejected before creating parent directories"
            );
        }
    }
}

#[test]
fn artifact_flags_cannot_alias_the_pipeline_declared_output() {
    for flag in ARTIFACT_FLAGS
        .iter()
        .copied()
        .filter(|&flag| flag != "--output")
    {
        let fixture = setup_basic();
        write_text(
            &fixture.out,
            PROTECTED_CONTENT,
            "seed protected declared output",
        );
        let before = relative_files(fixture.dir_path());

        let result = run_with_artifacts(&fixture, &[(flag, "output/../output/out.csv")], &[]);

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
        // `--log-file` opens before the pipeline loads, so only the other
        // artifacts can be proven untouched.
        if flag != "--log-file" {
            assert_eq!(
                read_text(&fixture.out, "read protected declared output"),
                PROTECTED_CONTENT,
                "{flag} replaced the pipeline's output file"
            );
            assert_eq!(
                relative_files(fixture.dir_path()),
                before,
                "{flag} must not create or publish anything"
            );
        }
    }
}

#[test]
fn colliding_artifact_flags_are_rejected_in_dry_run_too() {
    let fixture = setup_basic();

    let result = run_with_artifacts(
        &fixture,
        &[
            ("--save-sg", SHARED_DESTINATION),
            ("--validation-report", SHARED_DESTINATION),
        ],
        &["--dry-run"],
    );

    assert_eq!(
        result.status.code(),
        Some(ALIASED_DESTINATION_EXIT_CODE),
        "a dry run previews the real invocation, so it must reject the same aliases: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(!fixture.dir_path().join(SHARED_DESTINATION).exists());
}

#[test]
fn distinct_artifact_flags_all_publish() {
    let fixture = setup_basic();
    let artifacts = [
        ("--output", "output/result.csv"),
        ("--save-sg", "saved.sg"),
        ("--validation-report", "report.txt"),
        ("--validation-csv", "failures.csv"),
        ("--audit-receipt", "receipt.json"),
        ("--log-file", "run.log"),
    ];

    let result = run_with_artifacts(&fixture, &artifacts, &[]);

    assert!(
        result.status.success(),
        "distinct destinations must not be mistaken for collisions: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    for (flag, path) in artifacts {
        assert!(
            fixture.dir_path().join(path).exists(),
            "{flag} must publish {path}"
        );
    }
}

#[test]
fn destination_parents_follow_the_documented_matrix() {
    // `docs/cli-output-publication.md`: only `--log-file` (and `generate-data`) create a
    // missing parent. `--output` is refused before execution (exit 4, nothing published), while
    // a report or `.sg` parent is discovered after the rows ran (exit 1, output published).
    let fixture = setup_basic();

    let out = run_with_artifacts(&fixture, &[], &["-o", "missing-out/result.csv"]);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(4), "{stderr}");
    assert!(stderr.contains("output parent is unavailable"), "{stderr}");
    assert!(!fixture.dir_path().join("missing-out").exists());

    for (flag, path, parent) in [
        ("--save-sg", "missing-sg/pipeline.sg", "missing-sg"),
        ("--validation-report", "missing-report/report.txt", "missing-report"),
    ] {
        let out = run_with_artifacts(&fixture, &[(flag, path)], &[]);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(1), "{flag}: {stderr}");
        assert!(
            stderr.contains("cannot open output parent") || stderr.contains("No such file"),
            "{flag}: {stderr}"
        );
        assert!(
            fixture.dir_path().join(OUTPUT_FILE).exists(),
            "{flag}: the primary output is already published when the artifact write fails"
        );
        assert!(!fixture.dir_path().join(parent).exists(), "{flag}");
        must_ok(
            std::fs::remove_file(fixture.dir_path().join(OUTPUT_FILE)),
            "clear the published output between cases",
        );
    }

    let log = run_with_artifacts(&fixture, &[("--log-file", "missing-log/run.log")], &[]);
    assert!(
        log.status.success(),
        "{}",
        String::from_utf8_lossy(&log.stderr)
    );
    assert!(fixture.dir_path().join("missing-log").is_dir());
}

#[test]
fn artifact_flags_replace_an_existing_file_every_run_while_the_log_appends() {
    // `docs/cli-output-publication.md`: the run's artifact flags rewrite a seeded file on
    // every run, while `--log-file` appends. Neither reads `--overwrite`; that flag gates the
    // data output the create-only commands use.
    for flag in ARTIFACT_FLAGS
        .iter()
        .copied()
        .filter(|&flag| flag != "--output")
    {
        let fixture = setup_basic();
        let path = fixture.dir_path().join("seeded-artifact");
        write_text(&path, "SEEDED\n", "seed the artifact destination");

        let result = run_with_artifacts(&fixture, &[(flag, "seeded-artifact")], &[]);
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(result.status.success(), "{flag}: {stderr}");

        let content = std::fs::read(&path).expect("read the artifact");
        if flag == "--log-file" {
            assert!(
                content.starts_with(b"SEEDED\n"),
                "{flag} must append rather than replace"
            );
        } else {
            assert_ne!(
                content, b"SEEDED\n",
                "{flag} must rewrite its destination on every run"
            );
        }
    }
}

#[test]
fn artifact_flags_cannot_replace_a_file_the_run_reads() {
    for flag in ARTIFACT_FLAGS
        .iter()
        .copied()
        .filter(|&flag| flag != "--output")
    {
        for (source, alias) in [
            (INPUT_FILE, "./in.csv"),
            (PIPELINE_FILE, "uncreated/../pipeline.ncl"),
        ] {
            let fixture = setup_basic();
            let protected = fixture.dir_path().join(source);
            let original = must_ok(std::fs::read(&protected), "read protected source");
            let before = relative_files(fixture.dir_path());

            let result = run_with_artifacts(&fixture, &[(flag, alias)], &[]);

            let stderr = String::from_utf8_lossy(&result.stderr);
            assert_eq!(
                result.status.code(),
                Some(ALIASED_DESTINATION_EXIT_CODE),
                "{flag} must not replace {source}: {stderr}"
            );
            assert!(
                stderr.contains(flag) && stderr.contains(source),
                "the diagnostic must name the writer and the file it would replace: {stderr}"
            );
            assert_eq!(
                must_ok(std::fs::read(&protected), "read protected source"),
                original,
                "{flag} replaced {source}"
            );
            assert_eq!(
                relative_files(fixture.dir_path()),
                before,
                "{flag} must not create or publish anything"
            );
            assert!(
                !fixture.dir_path().join("uncreated").exists(),
                "{flag} must be rejected before creating parent directories"
            );
        }
    }
}

#[test]
fn artifact_flags_cannot_replace_the_pipeline_declared_input() {
    // `--log-file` opens before the pipeline loads, so a log aliasing the
    // declared input is only detectable once it has been created.
    for flag in ARTIFACT_FLAGS
        .iter()
        .copied()
        .filter(|&flag| flag != "--output" && flag != "--log-file")
    {
        let fixture = setup_basic();
        let protected = fixture.dir_path().join(INPUT_FILE);
        let original = must_ok(std::fs::read(&protected), "read declared input");
        let before = relative_files(fixture.dir_path());
        let mut command = cli();
        command.args(["-p", PIPELINE_FILE, flag, INPUT_FILE]);
        if flag == "--audit-receipt" {
            command.args(["--execution-timestamp", REPLAY_TIMESTAMP]);
        }

        let result = command
            .current_dir(fixture.dir_path())
            .output_or_abort("run cli with an artifact aliasing the declared input");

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
            must_ok(std::fs::read(&protected), "read declared input"),
            original,
            "{flag} replaced the pipeline's input file"
        );
        assert_eq!(
            relative_files(fixture.dir_path()),
            before,
            "{flag} must not create or publish anything"
        );
    }
}

#[test]
fn output_replaces_the_input_only_with_overwrite() {
    let fixture = setup_basic();
    let input = fixture.dir_path().join(INPUT_FILE);
    let original = read_text(&input, "read input");

    let refused = cli()
        .args([
            "-p",
            PIPELINE_FILE,
            "-i",
            INPUT_FILE,
            "--output",
            INPUT_FILE,
        ])
        .current_dir(fixture.dir_path())
        .output_or_abort("run cli replacing its input without overwrite");
    assert!(
        !refused.status.success(),
        "replacing the input in place needs an explicit --overwrite"
    );
    assert_eq!(
        read_text(&input, "read refused input"),
        original,
        "a refused run must leave the input untouched"
    );

    let replaced = cli()
        .args([
            "-p",
            PIPELINE_FILE,
            "-i",
            INPUT_FILE,
            "--output",
            INPUT_FILE,
            "--overwrite",
        ])
        .current_dir(fixture.dir_path())
        .output_or_abort("run cli replacing its input with overwrite");
    assert!(
        replaced.status.success(),
        "--overwrite is the explicit opt-in for in-place output: {}",
        String::from_utf8_lossy(&replaced.stderr)
    );
    let transformed = read_text(&input, "read replaced input");
    assert!(
        transformed.contains("ALICE") && !transformed.contains("Alice"),
        "the input must hold the transformed output: {transformed}"
    );
}
