use super::*;

fn repo_root() -> &'static std::path::Path {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("repo root")
}

#[test]
fn validates_complete_configured_evidence() {
    let temp = tempfile::tempdir().expect("tempdir");
    selftest::write_valid_evidence(repo_root(), temp.path()).expect("write evidence");

    let outcome = check(repo_root(), temp.path()).expect("check evidence");

    assert_eq!(
        outcome,
        Outcome::Checked {
            target_names: vec!["desktop-omp-1280x800".to_owned()],
        }
    );
    assert_eq!(
        success_line(&outcome).as_deref(),
        Some(
            "dogfood browser matrix passed: 1 configured target(s): desktop-omp-1280x800"
        )
    );
}

#[test]
fn rejects_unconfigured_target() {
    let temp = tempfile::tempdir().expect("tempdir");
    selftest::write_unsupported_target_evidence(temp.path()).expect("write evidence");

    let error = check(repo_root(), temp.path()).expect_err("unsupported target");

    assert!(matches!(error, Error::UnsupportedTarget { .. }));
}

#[test]
fn rejects_wrong_browser_for_configured_target() {
    let temp = tempfile::tempdir().expect("tempdir");
    selftest::write_valid_evidence(repo_root(), temp.path()).expect("write evidence");
    let mut summary: Summary = io::read_json(&temp.path().join(SUMMARY_FILE)).expect("summary");
    summary.targets[0].browser = "unlisted-browser".to_owned();
    selftest::write_summary(temp.path(), &summary).expect("rewrite summary");

    let error = check(repo_root(), temp.path()).expect_err("browser mismatch");
    assert!(matches!(error, Error::TargetFieldMismatch { field: "browser", .. }));
}

#[test]
fn rejects_placeholder_dom() {
    let temp = tempfile::tempdir().expect("tempdir");
    selftest::write_valid_evidence(repo_root(), temp.path()).expect("write evidence");
    std::fs::write(
        temp.path().join("artifacts/desktop_omp_1280x800-dom.html"),
        "Err 404",
    )
    .expect("write placeholder");

    let error = check(repo_root(), temp.path()).expect_err("placeholder DOM");

    assert!(matches!(error, Error::PlaceholderDom { .. }));
}

#[test]
fn rejects_missing_artifact() {
    let temp = tempfile::tempdir().expect("tempdir");
    selftest::write_valid_evidence(repo_root(), temp.path()).expect("write evidence");
    std::fs::remove_file(
        temp.path()
            .join("artifacts/desktop_omp_1280x800-screenshot.txt"),
    )
    .expect("remove artifact");

    let error = check(repo_root(), temp.path()).expect_err("missing artifact");

    assert!(matches!(error, Error::MissingArtifact { .. }));
}

#[test]
fn self_preserve_exit_contracts() {
    assert_eq!(
        exit_code_for_error(&Error::Usage),
        std::process::ExitCode::from(64)
    );
    assert_eq!(
        exit_code_for_error(&Error::MissingEvidenceDir),
        std::process::ExitCode::from(127)
    );
    assert_eq!(
        selftest::run_fail_closed_self_test(repo_root()).expect("fail-closed self-test"),
        Outcome::FailClosedSelfTestPassed
    );
    assert_eq!(
        selftest::run_unsupported_target_self_test(repo_root())
            .expect("unsupported target self-test"),
        Outcome::UnsupportedTargetSelfTestPassed
    );
}
