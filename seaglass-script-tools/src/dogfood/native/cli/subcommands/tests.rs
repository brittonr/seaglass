use super::*;

#[test]
fn validates_json_pipeline_shape_and_marker() {
    let temp = tempfile::tempdir().expect("tempdir");
    let path = temp.path().join("pipeline.json");
    std::fs::write(&path, r#"{"pipeline":{"nodes":[]}}"#).expect("write json");

    process::assert_json_pipeline(&path).expect("pipeline json matches");
}

#[test]
fn rejects_json_without_pipeline_marker() {
    let temp = tempfile::tempdir().expect("tempdir");
    let path = temp.path().join("not-pipeline.json");
    std::fs::write(&path, r#"{"nodes":[]}"#).expect("write json");

    let error = process::assert_json_pipeline(&path).expect_err("missing pipeline fails");

    assert!(error.to_string().contains("pipeline marker"));
}

#[test]
fn rejects_non_object_json_pipeline_output() {
    let temp = tempfile::tempdir().expect("tempdir");
    let path = temp.path().join("pipeline-list.json");
    std::fs::write(&path, r#"[{"pipeline":true}]"#).expect("write json");

    let error = process::assert_json_pipeline(&path).expect_err("non-object fails");

    assert!(error.to_string().contains("pipeline marker"));
}

#[test]
fn checks_output_text_across_stdout_and_stderr() {
    let output = Output {
        status: Some(0),
        stdout: String::new(),
        stderr: "[OK] Converted".to_string(),
    };

    process::assert_output_contains("convert", &output, "[OK] Converted")
        .expect("stderr marker found");
}

#[test]
fn rejects_missing_output_text() {
    let output = Output {
        status: Some(0),
        stdout: "nothing".to_string(),
        stderr: String::new(),
    };

    let error = process::assert_output_contains("list", &output, "Available Transformations")
        .expect_err("missing marker fails");

    assert!(error.to_string().contains("Available Transformations"));
}

#[test]
fn reports_success_contract() {
    assert_eq!(
        success_message(),
        "dogfood native CLI subcommands passed: new validate list/list-alias/ls-alias contracts convert-stdio"
    );
}
