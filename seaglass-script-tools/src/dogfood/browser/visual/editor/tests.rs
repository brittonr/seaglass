use super::*;
fn fixture_for(path: &str) -> String {
    required_tests()
        .iter()
        .filter(|test| test.path == path)
        .fold(String::new(), |mut output, test| {
            writeln!(&mut output, "fn {}() {{}}", test.name).expect("write fixture test");
            output
        })
}

#[test]
fn reports_success_contract() {
    assert_eq!(
        success_message(),
        "dogfood browser visual-editor passed: interaction_pipeline visual_regression"
    );
}

#[test]
fn preserves_required_test_contract() {
    let tests = required_tests();
    assert_eq!(tests.len(), 13);
    assert!(tests
        .iter()
        .any(|test| test.name == "interaction_pipeline_add_node"));
    assert!(tests
        .iter()
        .any(|test| test.name == "visual_transformation_controls_region"));
}

#[test]
fn preserves_nextest_plan() {
    assert_eq!(
        nextest_invocations(),
        [
            NextestInvocation {
                package: "seaglass-test-harness",
                expression: "test(interaction_pipeline_)",
            },
            NextestInvocation {
                package: "seaglass-test-harness",
                expression: "test(visual_)",
            },
        ]
    );
}

#[test]
fn validates_required_from_files() {
    let temp = tempfile::tempdir().expect("tempdir");
    let interaction_path = temp.path().join(INTERACTION_TESTS_PATH);
    let visual_path = temp.path().join(VISUAL_TESTS_PATH);
    std::fs::create_dir_all(interaction_path.parent().expect("parent")).expect("mkdir");
    std::fs::write(&interaction_path, fixture_for(INTERACTION_TESTS_PATH))
        .expect("write interaction tests");
    std::fs::write(&visual_path, fixture_for(VISUAL_TESTS_PATH)).expect("write visual tests");

    required::validate(temp.path()).expect("required tests validate");
}

#[test]
fn rejects_missing_required_test() {
    let temp = tempfile::tempdir().expect("tempdir");
    let interaction_path = temp.path().join(INTERACTION_TESTS_PATH);
    let visual_path = temp.path().join(VISUAL_TESTS_PATH);
    std::fs::create_dir_all(interaction_path.parent().expect("parent")).expect("mkdir");
    std::fs::write(&interaction_path, "fn interaction_pipeline_add_node() {}\n")
        .expect("write interaction tests");
    std::fs::write(&visual_path, "fn visual_pipeline_editor() {}\n").expect("write visual tests");

    let error = required::validate(temp.path()).expect_err("missing tests fail");
    assert!(error
        .to_string()
        .contains("missing required browser visual-editor test"));
}

#[test]
fn uses_repo_local_default_target_dir() {
    let temp = tempfile::tempdir().expect("tempdir");
    let target_dir = process::cargo_target_dir_from(temp.path(), None);

    assert_eq!(
        target_dir,
        temp.path().join("target/dogfood-browser-visual-editor")
    );
}

#[test]
fn honors_configured_target_dir() {
    let temp = tempfile::tempdir().expect("tempdir");
    let configured = std::ffi::OsString::from(temp.path().join("custom-target"));
    let target_dir = process::cargo_target_dir_from(temp.path(), Some(configured));

    assert_eq!(target_dir, temp.path().join("custom-target"));
}

fn write_boundary_fixture(root: &std::path::Path, receipt: &str) {
    let interaction_path = root.join(INTERACTION_TESTS_PATH);
    let visual_path = root.join(VISUAL_TESTS_PATH);
    let receipt_path = root.join(CURRENT_PROFILE_RECEIPT);
    std::fs::create_dir_all(interaction_path.parent().expect("parent")).expect("mkdir");
    std::fs::create_dir_all(receipt_path.parent().expect("parent")).expect("mkdir evidence");
    std::fs::write(&interaction_path, fixture_for(INTERACTION_TESTS_PATH))
        .expect("write interaction tests");
    std::fs::write(&visual_path, fixture_for(VISUAL_TESTS_PATH)).expect("write visual tests");
    std::fs::write(&receipt_path, receipt).expect("write receipt");
}

#[test]
fn boundary_self_test_validates_current_receipt() {
    let temp = tempfile::tempdir().expect("tempdir");
    write_boundary_fixture(temp.path(), &format!("{SUCCESS_MESSAGE}\nEXIT: 0\n"));

    let check_result =
        run(temp.path(), &["--self-test-boundaries".to_owned()]).expect("boundary self-test");

    assert_eq!(check_result.required_tests, required_tests().len());
    assert_eq!(check_result.nextest_invocations, 0);
}

#[test]
fn boundary_self_test_rejects_receipt_without_success_marker() {
    debug_assert!(!module_path!().is_empty());
    crate::assert_source_file_path(file!());
    let temp = tempfile::tempdir().expect("tempdir");
    write_boundary_fixture(temp.path(), "EXIT: 1\n");

    let error = run(temp.path(), &["--self-test-boundaries".to_owned()])
        .expect_err("receipt without success marker fails");

    assert!(matches!(error, Error::MissingReceiptMarker { .. }));
}

#[test]
fn propagates_child_status_when_available() {
    let error = Error::NextestFailed {
        source: crate::command::Error::Failed {
            program: "cargo".to_string(),
            status: Some(101),
            stdout: String::new(),
            stderr: String::new(),
        },
    };

    assert_eq!(
        exit_code_for_error(&error),
        std::process::ExitCode::from(101)
    );
}
