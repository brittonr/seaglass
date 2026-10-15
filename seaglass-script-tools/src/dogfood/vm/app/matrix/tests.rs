const EXPECTED_TARGET_COUNT: usize = 1;

fn repo_root() -> &'static std::path::Path {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("repo root")
}

#[test]
fn validates_complete_evidence_bundle() {
    let temp = tempfile::tempdir().expect("tempdir");
    super::io::write_valid_evidence(temp.path()).expect("write evidence");

    let outcome = super::check_evidence(temp.path()).expect("valid evidence");

    assert_eq!(
        outcome,
        super::Outcome::Checked {
            target_count: EXPECTED_TARGET_COUNT
        }
    );
}

#[test]
fn rejects_missing_artifact() {
    let temp = tempfile::tempdir().expect("tempdir");
    super::io::write_valid_evidence(temp.path()).expect("write evidence");
    std::fs::remove_file(temp.path().join(super::model::REQUIRED_ARTIFACTS[0])).expect("remove artifact");

    let error = super::check_evidence(temp.path()).expect_err("missing artifact");

    assert!(error.to_string().contains("artifact missing or empty"));
}

#[test]
fn rejects_empty_app_root_artifact() {
    let temp = tempfile::tempdir().expect("tempdir");
    super::io::write_valid_evidence(temp.path()).expect("write evidence");
    std::fs::write(temp.path().join(super::model::REQUIRED_ARTIFACTS[2]), "").expect("empty app root");

    let error = super::check_evidence(temp.path()).expect_err("empty app root");
    assert!(error.to_string().contains("artifacts/app-root.html"));
}

#[test]
fn rejects_failed_boot() {
    let temp = tempfile::tempdir().expect("tempdir");
    super::io::write_valid_evidence(temp.path()).expect("write evidence");
    let mut summary = super::io::valid_summary_fixture();
    summary.targets[0].vm_booted = false;
    write_summary(temp.path(), &summary);

    let error = super::check_evidence(temp.path()).expect_err("failed vm boot");

    assert!(error.to_string().contains("missing true vm_booted"));
}

#[test]
fn rejects_missing_required_artifact_listing() {
    let temp = tempfile::tempdir().expect("tempdir");
    super::io::write_valid_evidence(temp.path()).expect("write evidence");
    let mut summary = super::io::valid_summary_fixture();
    summary.targets[0].artifacts.pop();
    write_summary(temp.path(), &summary);

    let error = super::check_evidence(temp.path()).expect_err("missing app root artifact");
    assert!(error.to_string().contains("artifacts/app-root.html"));
}

#[test]
fn rejects_failed_app_readiness() {
    let temp = tempfile::tempdir().expect("tempdir");
    super::io::write_valid_evidence(temp.path()).expect("write evidence");
    let mut summary = super::io::valid_summary_fixture();
    summary.targets[0].app_ready = false;
    write_summary(temp.path(), &summary);

    let error = super::check_evidence(temp.path()).expect_err("failed app readiness");
    assert!(error.to_string().contains("missing true app_ready"));
}


#[test]
fn rejects_unexpected_vm_target() {
    let temp = tempfile::tempdir().expect("tempdir");
    super::io::write_valid_evidence(temp.path()).expect("write evidence");
    let mut summary = super::io::valid_summary_fixture();
    summary.targets[0].name = "unexpected-vm-target".to_owned();
    write_summary(temp.path(), &summary);

    let error = super::check_evidence(temp.path()).expect_err("unexpected VM target");
    assert!(error.to_string().contains("nixos-app-http-smoke"));
}

#[test]
fn self_preserve_exit_contracts() {
    let self_test = super::run(repo_root(), &["--self-test".to_owned()]).expect("self test passes");
    assert_eq!(
        self_test,
        super::Outcome::Checked {
            target_count: EXPECTED_TARGET_COUNT
        }
    );

    let fail_closed = super::run(repo_root(), &["--self-test-fail-closed".to_owned()])
        .expect("fail-closed self test passes");
    assert_eq!(fail_closed, super::Outcome::FailClosedSelfTestPassed);
    assert_eq!(
        super::exit_code_for_error(&super::Error::MissingEvidenceDir),
        std::process::ExitCode::from(super::model::MISSING_EVIDENCE_EXIT_CODE)
    );
    assert_eq!(
        super::exit_code_for_error(&super::Error::Usage),
        std::process::ExitCode::from(super::model::USAGE_EXIT_CODE)
    );
}

fn write_summary(evidence_dir: &std::path::Path, summary: &super::model::Summary) {
    super::io::write_file(
        evidence_dir.join(super::model::SUMMARY_FILE).as_path(),
        &super::io::summary_json(summary).expect("serialize"),
    )
    .expect("summary");
}
