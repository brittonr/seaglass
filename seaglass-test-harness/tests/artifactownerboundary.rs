#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

const OWNER_TEST_FILE_NAME: &str = "owner-boundary.txt";
const UNSAFE_ARTIFACT_FILE_NAME: &str = "../owner-boundary.txt";
const ARTIFACT_LIMIT_BYTES: u64 = 64;
const SECRET_TEXT: &str = "visible token=secret";
const EXPECTED_REDACTED_TEXT: &str = "visible [REDACTED]";
const SOURCE_LINE_START: usize = 1;
const OWNER_IMPORT_MARKER: &str = "artifact_owner";
const BROAD_IMPORT_USE_PREFIX: &str = "use ";
const CARGO_MANIFEST_DIR_ENV: &str = "CARGO_MANIFEST_DIR";

const BROAD_ARTIFACT_IMPORTS: &[&str] = &["crate::artifacts", "seaglass_test_harness::artifacts"];

fn fail_test(message: impl std::fmt::Display) -> ! {
    assert!(false, "{message}");
    std::process::abort();
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "the pinned compiler rejects const evaluation because the generic test helper formats structured failures and drops Result values"
    )
)]
fn must_ok<T, E: std::fmt::Display>(result: Result<T, E>, context: &str) -> T {
    match result {
        Ok(value) => value,
        Err(error) => fail_test(format!("{context}: {error}")),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ImportClassification {
    OwnerBoundary,
    UnreviewedBroadArtifactImport,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ReviewedSource {
    relative_path: &'static str,
    rationale: &'static str,
}

const SELECTED_ARTIFACT_CALLERS: &[ReviewedSource] = &[
    ReviewedSource {
        relative_path: "src/runner/part01.rs",
        rationale: "artifact failure capture context uses the selected owner boundary",
    },
    ReviewedSource {
        relative_path: "src/runner/part02.rs",
        rationale: "artifact failure capture shell uses the selected owner boundary",
    },
    ReviewedSource {
        relative_path: "src/runner/part03.rs",
        rationale: "artifact failure evidence mapping uses the selected owner boundary",
    },
    ReviewedSource {
        relative_path: "tests/dogfooduiparity.rs",
        rationale: "dogfood artifact caller uses the selected owner boundary",
    },
    ReviewedSource {
        relative_path: "tests/harnessunit.rs",
        rationale: "artifact diagnostic tests use the selected owner boundary",
    },
];

fn classify_import_line(line: &str) -> ImportClassification {
    let trimmed = line.trim();
    if !trimmed.starts_with(BROAD_IMPORT_USE_PREFIX) {
        return ImportClassification::Other;
    }
    if trimmed.contains(OWNER_IMPORT_MARKER) {
        return ImportClassification::OwnerBoundary;
    }
    if BROAD_ARTIFACT_IMPORTS
        .iter()
        .any(|marker| trimmed.contains(marker))
    {
        return ImportClassification::UnreviewedBroadArtifactImport;
    }
    ImportClassification::Other
}

fn selected_source_path(crate_root: &str, reviewed: ReviewedSource) -> std::path::PathBuf {
    std::path::PathBuf::from(crate_root).join(reviewed.relative_path)
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "the repository guard helper returns deterministic violation rows while its positive and negative callers assert policy outcomes"
    )
)]
fn unreviewed_artifact_imports(crate_root: &str, reviewed: ReviewedSource) -> Vec<String> {
    let path = selected_source_path(crate_root, reviewed);
    let content = match std::fs::read_to_string(&path) {
        Ok(content) => content,
        Err(error) => fail_test(format!(
            "artifact import guard could not read {} ({}): {error}",
            path.display(),
            reviewed.rationale
        )),
    };
    content
        .lines()
        .enumerate()
        .filter_map(|(line_index, line)| {
            if classify_import_line(line) == ImportClassification::UnreviewedBroadArtifactImport {
                Some(format!(
                    "{}:{} uses broad artifact import; route through artifact_owner or document a test-only compatibility exception ({})",
                    reviewed.relative_path,
                    line_index.saturating_add(SOURCE_LINE_START),
                    reviewed.rationale
                ))
            } else {
                None
            }
        })
        .collect()
}

#[test]
fn artifact_owner_plans_redacted_text_artifacts() {
    let artifact = must_ok(
        seaglass_test_harness::artifact_owner::plan_text_artifact(
            OWNER_TEST_FILE_NAME,
            SECRET_TEXT,
            ARTIFACT_LIMIT_BYTES,
        ),
        "artifact owner should plan redacted text artifact",
    );

    assert_eq!(artifact.file_name, OWNER_TEST_FILE_NAME);
    assert_eq!(artifact.contents, EXPECTED_REDACTED_TEXT.as_bytes());
}

#[test]
fn artifact_owner_preserves_legacy_artifacts_compatibility() {
    let owner_artifact = must_ok(
        seaglass_test_harness::artifact_owner::plan_text_artifact(
            OWNER_TEST_FILE_NAME,
            SECRET_TEXT,
            ARTIFACT_LIMIT_BYTES,
        ),
        "owner path should plan artifact",
    );
    let compatibility_artifact = must_ok(
        seaglass_test_harness::artifacts::plan_text_artifact(
            OWNER_TEST_FILE_NAME,
            SECRET_TEXT,
            ARTIFACT_LIMIT_BYTES,
        ),
        "compatibility path should plan artifact",
    );

    assert_eq!(owner_artifact, compatibility_artifact);
}

#[test]
fn artifact_owner_rejects_unsafe_artifact_paths_with_artifact_diagnostic() {
    let error = seaglass_test_harness::artifact_owner::plan_text_artifact(
        UNSAFE_ARTIFACT_FILE_NAME,
        SECRET_TEXT,
        ARTIFACT_LIMIT_BYTES,
    )
    .expect_err("path traversal must fail closed at artifact owner boundary");

    assert_eq!(
        error,
        seaglass_test_harness::artifact_owner::FailureArtifactManifestError::UnsafeFileName(
            UNSAFE_ARTIFACT_FILE_NAME.to_owned()
        )
    );
    assert!(
        error.to_string().contains("artifact"),
        "negative artifact diagnostic should name the artifact family: {error}"
    );
}

#[test]
fn import_classifier_flags_broad_artifact_imports() {
    assert_eq!(
        classify_import_line("use seaglass_test_harness::artifact_owner::FailureBundle;"),
        ImportClassification::OwnerBoundary
    );
    assert_eq!(
        classify_import_line("use seaglass_test_harness::artifacts::FailureBundle;"),
        ImportClassification::UnreviewedBroadArtifactImport
    );
    assert_eq!(
        classify_import_line("use seaglass_test_harness::drivers::mock::MockDriver;"),
        ImportClassification::Other
    );
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambient_env,
        reason = "the repository test shell reads Cargo's manifest directory before passing an explicit root into the pure import classifier"
    )
)]
fn selected_artifact_callers_do_not_use_broad_artifacts_imports() {
    let crate_root = match std::env::var(CARGO_MANIFEST_DIR_ENV) {
        Ok(crate_root) => crate_root,
        Err(error) => fail_test(format!(
            "artifact import guard needs {CARGO_MANIFEST_DIR_ENV}: {error}"
        )),
    };
    let violations = SELECTED_ARTIFACT_CALLERS
        .iter()
        .flat_map(|reviewed| unreviewed_artifact_imports(&crate_root, *reviewed))
        .collect::<Vec<_>>();

    assert!(
        violations.is_empty(),
        "selected artifact owner guard found unreviewed imports:\n{}",
        violations.join("\n")
    );
}
