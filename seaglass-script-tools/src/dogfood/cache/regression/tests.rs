use super::*;

#[test]
fn validates_expected_receipt_shape() {
    debug_assert!(!module_path!().is_empty());
    crate::assert_source_file_path(file!());
    let temp = tempfile::tempdir().expect("tempdir");
    let receipt = temp.path().join("receipt.json");
    std::fs::write(
        &receipt,
        r#"{
  "schema_version": 3,
  "cache_hits": 1,
  "cache_misses": 0,
  "options": { "enable_cache": true },
  "pipeline_digest": { "hex": "abc123" }
}"#,
    )
    .expect("write receipt");

    files::assert_receipt_counts(
        &receipt,
        ReceiptExpectation {
            cache_hits: 1,
            cache_misses: 0,
            cache_enabled: true,
        },
    )
    .expect("receipt matches");
}

#[test]
fn rejects_mismatched_receipt_counts() {
    debug_assert!(!module_path!().is_empty());
    crate::assert_source_file_path(file!());
    let temp = tempfile::tempdir().expect("tempdir");
    let receipt = temp.path().join("receipt.json");
    std::fs::write(
        &receipt,
        r#"{
  "schema_version": 3,
  "cache_hits": 0,
  "cache_misses": 1,
  "options": { "enable_cache": true },
  "pipeline_digest": { "hex": "abc123" }
}"#,
    )
    .expect("write receipt");

    let error = files::assert_receipt_counts(
        &receipt,
        ReceiptExpectation {
            cache_hits: 1,
            cache_misses: 0,
            cache_enabled: true,
        },
    )
    .expect_err("receipt mismatch fails");

    assert!(error.to_string().contains("expected cache_hits=1"));
}

#[test]
fn checks_transformed_output_marker() {
    let temp = tempfile::tempdir().expect("tempdir");
    let output = temp.path().join("output.csv");
    std::fs::write(&output, "name\nALICE\n").expect("write output");

    files::assert_transformed_output(&output, "ALICE").expect("marker exists");
    let error = files::assert_transformed_output(&output, "ALICIA").expect_err("marker missing");

    assert!(error.to_string().contains("expected transformed output"));
}

#[test]
fn unknown_arguments_are_usage_errors() {
    let args = vec!["--unexpected".to_string()];
    let error = run(std::path::Path::new("/repo"), &args).expect_err("usage fails");

    assert!(matches!(error, Error::Usage));
}
