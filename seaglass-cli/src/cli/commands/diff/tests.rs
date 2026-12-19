use super::{format_text_report, run_diff, Options};

#[test]
fn diff_detects_mutations_redacts_by_default_and_writes_sealed_receipt() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let left = tmp.path().join("left.csv");
    let right = tmp.path().join("right.csv");
    let receipt = tmp.path().join("diff.receipt.json");
    std::fs::write(&left, "id,name,score\n1,Alice,90\n2,Bob,80\n").expect("write left");
    std::fs::write(&right, "id,name,score\n1,Alice,95\n3,Carol,70\n").expect("write right");

    let report = run_diff(&Options {
        left_path: left.clone(),
        right_path: right.clone(),
        key_columns: vec!["id".to_string()],
        is_json: false,
        receipt_path: Some(receipt.clone()),
        show_values: false,
        fail_on_diff: true,
    })
    .expect("diff should succeed");

    assert!(report.has_drift());
    assert_eq!(report.schema_version, "seaglass.table-diff.v1");
    assert!(report.redact_values);
    assert_eq!(report.added_rows, 1);
    assert_eq!(report.removed_rows, 1);
    assert_eq!(report.modified_rows, 1);
    assert_eq!(report.column_mutation_counts.get("score"), Some(&3));
    assert!(report
        .sample_changes
        .iter()
        .all(|c| c.left_preview.is_none() && c.right_preview.is_none()));

    let text = format_text_report(&report);
    assert!(text.contains("DRIFT DETECTED"));
    assert!(text.contains("<redacted>"));
    assert!(!text.contains("95"));

    let receipt_text = std::fs::read_to_string(&receipt).expect("read receipt");
    assert!(receipt_text.contains(&report.receipt_digest_b3));
    assert!(receipt_text.contains("seaglass.table-diff.v1"));

    let unredacted = run_diff(&Options {
        left_path: left,
        right_path: right,
        key_columns: vec!["id".to_string()],
        is_json: true,
        receipt_path: None,
        show_values: true,
        fail_on_diff: false,
    })
    .expect("unredacted diff should succeed");
    assert!(!unredacted.redact_values);
    let shown_text = format_text_report(&unredacted);
    assert!(shown_text.contains("90"));
    assert!(shown_text.contains("95"));
}

#[test]
fn diff_reports_no_drift_on_identical_tables_and_maps_exit_code_2() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let left = tmp.path().join("a.csv");
    let right = tmp.path().join("b.csv");
    std::fs::write(&left, "id,city\n1,Austin\n2,Denver\n").expect("write left");
    std::fs::write(&right, "id,city\n1,Austin\n2,Denver\n").expect("write right");

    let report = run_diff(&Options {
        left_path: left,
        right_path: right,
        key_columns: vec!["id".to_string()],
        is_json: false,
        receipt_path: None,
        show_values: false,
        fail_on_diff: true,
    })
    .expect("identical diff should succeed");
    assert!(!report.has_drift());
    assert!(format_text_report(&report).contains("NO DRIFT"));

    let err = crate::cli::errors::Error::DiffDriftDetected {
        summary: "drift".to_string(),
    };
    assert_eq!(crate::cli::errors::handling::determine_exit_code(&err), 2);
}
