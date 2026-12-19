#[test]
fn diff_csv_bytes_detects_keyed_drift_redacts_by_default_and_seals_receipt() {
    let left = b"id,name,amount,legacy\n1,Alice,100,x\n2,Bob,200,y\n3,Carol,300,z\n";
    let right = b"id,name,amount,region\n1,Alice,100,us\n2,Bob,250,eu\n4,Dan,400,ap\n";
    let options = super::TableDiffOptions {
        key_columns: vec!["id".to_string()],
        max_sample_changes: 16,
        redact_values: true,
    };

    let report = super::diff_csv_bytes(left, right, &options).expect("diff csv bytes");
    assert_eq!(report.schema_version, super::TABLE_DIFF_SCHEMA_VERSION);
    assert!(report.has_drift());
    assert_eq!(report.added_columns, vec!["region".to_string()]);
    assert_eq!(report.removed_columns, vec!["legacy".to_string()]);
    assert_eq!(report.left_rows, 3);
    assert_eq!(report.right_rows, 3);
    assert_eq!(report.unchanged_rows, 1);
    assert_eq!(report.modified_rows, 1);
    assert_eq!(report.removed_rows, 1);
    assert_eq!(report.added_rows, 1);
    assert_eq!(report.column_mutation_counts.get("amount"), Some(&3));
    assert_ne!(report.sample_changes.len(), 0);
    for sample in &report.sample_changes {
        assert_eq!(sample.row_key_hash.len(), 64);
        assert!(sample.left_preview.is_none());
        assert!(sample.right_preview.is_none());
    }

    let json = report.to_canonical_json();
    assert!(!json.contains("Alice"));
    assert!(!json.contains("Carol"));
    assert!(!json.contains("250"));
    let parsed: serde_json::Value = serde_json::from_str(&json).expect("valid canonical json");
    assert_eq!(
        parsed["schema_version"],
        serde_json::json!(super::TABLE_DIFF_SCHEMA_VERSION)
    );
    assert_eq!(
        parsed["receipt_digest_b3"],
        serde_json::json!(report.receipt_digest_b3)
    );

    let repeat = super::diff_csv_bytes(left, right, &options).expect("repeat diff");
    assert_eq!(report.receipt_digest_b3, repeat.receipt_digest_b3);
}

#[test]
fn diff_json_rows_emits_type_changes_and_optional_previews() {
    let left = br#"[{"id":1,"score":10},{"id":2,"score":20}]"#;
    let right = br#"[{"id":1,"score":"ten"},{"id":2,"score":"20"}]"#;
    let options = super::TableDiffOptions {
        key_columns: vec!["id".to_string()],
        max_sample_changes: 4,
        redact_values: false,
    };

    let report = super::diff_json_rows(left, right, &options).expect("diff json rows");
    assert_eq!(report.type_changes.len(), 1);
    assert_eq!(report.type_changes[0].column, "score");
    assert_eq!(report.type_changes[0].left_type, "integer");
    assert_eq!(report.type_changes[0].right_type, "text");
    assert_eq!(report.modified_rows, 2);
    assert_eq!(report.sample_changes[0].left_preview.as_deref(), Some("10"));
    assert_eq!(
        report.sample_changes[0].right_preview.as_deref(),
        Some("ten")
    );
}

#[test]
fn diff_keyless_pairs_reordered_identical_rows_without_spurious_edits() {
    let left = b"id,val\n1,a\n2,b\n3,c\n";
    let right = b"id,val\n3,c\n1,a\n2,b\n";
    let options = super::TableDiffOptions::default();

    let report = super::diff_csv_bytes(left, right, &options).expect("keyless diff");
    assert!(!report.has_drift());
    assert_eq!(report.unchanged_rows, 3);
    assert_eq!(report.modified_rows, 0);
    assert_eq!(report.added_rows, 0);
    assert_eq!(report.removed_rows, 0);
}

#[test]
fn diff_rejects_missing_key_column_fail_closed() {
    let left = b"id,val\n1,a\n";
    let right = b"id,val\n1,a\n";
    let options = super::TableDiffOptions {
        key_columns: vec!["nonexistent".to_string()],
        ..super::TableDiffOptions::default()
    };

    let err = super::diff_csv_bytes(left, right, &options).expect_err("missing key must fail");
    assert_eq!(
        err,
        super::TableDiffError::MissingKeyColumn {
            side: "left",
            column: "nonexistent".to_string(),
        }
    );
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn diff_tabular_files_handles_parquet_and_arrow_ipc_files() {
    use polars::prelude::{IpcWriter, ParquetCompression, ParquetWriter, SerWriter};

    let dir = tempfile::tempdir().expect("tempdir");
    let left_pq = dir.path().join("left.parquet");
    let right_pq = dir.path().join("right.parquet");
    let left_ipc = dir.path().join("left.ipc");
    let right_ipc = dir.path().join("right.ipc");

    let left_tbl = crate::RuntimeTable::new(vec![
        crate::RuntimeColumn::new("id", vec![1_i64.into(), 2_i64.into()]).expect("col"),
        crate::RuntimeColumn::new("status", vec!["ok".into(), "ok".into()]).expect("col"),
    ])
    .expect("left table");
    let right_tbl = crate::RuntimeTable::new(vec![
        crate::RuntimeColumn::new("id", vec![1_i64.into(), 2_i64.into()]).expect("col"),
        crate::RuntimeColumn::new("status", vec!["ok".into(), "changed".into()]).expect("col"),
    ])
    .expect("right table");

    let mut left_df =
        crate::adapters::polars::runtime_table_to_data_frame(left_tbl).expect("left df");
    let mut right_df =
        crate::adapters::polars::runtime_table_to_data_frame(right_tbl).expect("right df");

    ParquetWriter::new(std::fs::File::create(&left_pq).expect("create left pq"))
        .with_compression(ParquetCompression::Uncompressed)
        .finish(&mut left_df)
        .expect("write left pq");
    ParquetWriter::new(std::fs::File::create(&right_pq).expect("create right pq"))
        .with_compression(ParquetCompression::Uncompressed)
        .finish(&mut right_df)
        .expect("write right pq");
    IpcWriter::new(std::fs::File::create(&left_ipc).expect("create left ipc"))
        .finish(&mut left_df)
        .expect("write left ipc");
    IpcWriter::new(std::fs::File::create(&right_ipc).expect("create right ipc"))
        .finish(&mut right_df)
        .expect("write right ipc");

    let opts = super::TableDiffOptions {
        key_columns: vec!["id".to_string()],
        ..super::TableDiffOptions::default()
    };
    let pq_report = super::diff_tabular_files(&left_pq, &right_pq, &opts).expect("diff parquet");
    let ipc_report = super::diff_tabular_files(&left_ipc, &right_ipc, &opts).expect("diff ipc");
    assert_eq!(pq_report.modified_rows, 1);
    assert_eq!(pq_report.unchanged_rows, 1);
    assert_eq!(pq_report.receipt_digest_b3, ipc_report.receipt_digest_b3);
}
