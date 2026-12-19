#[test]
fn projects_semantic_table_diff_summary_with_schema_drift_and_redaction() {
    let left = b"id,amount,old_col\n1,10,a\n2,20,b\n3,30,c\n";
    let right = b"id,amount,new_col\n1,10,x\n2,25,y\n4,40,z\n";
    let options = seaglass_runtime::diff::TableDiffOptions {
        key_columns: vec!["id".to_string()],
        max_sample_changes: 10,
        redact_values: true,
    };
    let report = seaglass_runtime::diff::diff_csv_bytes(left, right, &options).expect("diff csv");
    let summary = super::sixth::project_table_diff_summary(&report);

    assert_eq!(
        summary.schema_version,
        seaglass_runtime::diff::TABLE_DIFF_SCHEMA_VERSION
    );
    assert!(summary.has_drift);
    assert!(summary.redact_values);
    assert_eq!(summary.added_columns, vec!["new_col".to_string()]);
    assert_eq!(summary.removed_columns, vec!["old_col".to_string()]);
    assert_eq!(summary.added_rows, 1);
    assert_eq!(summary.removed_rows, 1);
    assert_eq!(summary.modified_rows, 1);
    assert_eq!(summary.unchanged_rows, 1);
    assert_eq!(summary.receipt_digest_b3, report.receipt_digest_b3);
    for sample in &summary.sample_changes {
        assert!(sample.left_preview.is_none());
        assert!(sample.right_preview.is_none());
    }

    let serialized = serde_json::to_string(&summary).expect("serialize summary");
    let roundtrip: super::fifth::StudioTableDiffSummary =
        serde_json::from_str(&serialized).expect("deserialize summary");
    assert_eq!(roundtrip, summary);
}

#[test]
fn projects_unified_native_and_process_port_lineage_chain() {
    let mut graph = seaglass_runtime::lineage::LineageGraph::new();
    let native_rename = seaglass_runtime::TransformationSpec {
        type_name: "RenameColumn".to_string(),
        column: "raw_price".to_string(),
        params: Some(std::collections::BTreeMap::from([(
            "new_name".to_string(),
            "unit_price".to_string(),
        )])),
        enabled: true,
        ..seaglass_runtime::TransformationSpec::default()
    };
    graph.ingest_transformation_specs("native_clean", &[native_rename]);
    let port_edge = seaglass_registry_model::AbiProvenanceEdge::new(
        "unit_price",
        "settled_price",
        "currency_convert",
    )
    .with_rule_id("FX-USD");
    graph.ingest_abi_provenance_edges("port_fx", &[port_edge]);

    let trace = super::sixth::project_column_lineage_trace(&graph, "settled_price");
    assert_eq!(trace.len(), 2);
    assert!(trace
        .iter()
        .any(|step| step.stage_id == "native_clean" && step.source_column == "raw_price"));
    assert!(trace.iter().any(|step| {
        step.stage_id == "port_fx"
            && step.target_column == "settled_price"
            && step.rule_id.as_deref() == Some("FX-USD")
    }));
}

#[test]
fn projects_datalog_contract_violations_to_cell_pinned_diagnostics() {
    let parents = seaglass_runtime::RuntimeTable::new(vec![seaglass_runtime::RuntimeColumn::new(
        "dept_id",
        vec!["D1".into()],
    )
    .expect("col")])
    .expect("parents");
    let children = seaglass_runtime::RuntimeTable::new(vec![seaglass_runtime::RuntimeColumn::new(
        "dept_id",
        vec!["D1".into(), "D_MISSING_PII".into()],
    )
    .expect("col")])
    .expect("children");
    let mut tables = std::collections::BTreeMap::new();
    tables.insert("departments".to_string(), parents);
    tables.insert("employees".to_string(), children);

    let rules = vec![
        seaglass_runtime::lineage::ReferentialContractRule::ForeignKey {
            contract_id: "fk_emp_dept".to_string(),
            child_table: "employees".to_string(),
            child_column: "dept_id".to_string(),
            parent_table: "departments".to_string(),
            parent_column: "dept_id".to_string(),
        },
    ];
    let contracts = seaglass_runtime::lineage::evaluate_referential_contracts(&tables, &rules);
    let graph = seaglass_runtime::lineage::LineageGraph::new();
    let report = super::sixth::project_lineage_contract_report(&graph, &contracts);

    assert!(!report.passed);
    assert_eq!(report.violation_count, 1);
    assert_eq!(report.pinned_diagnostics.len(), 1);
    let pinned = report.diagnostics_for_cell(1, "dept_id");
    assert_eq!(pinned.len(), 1);
    assert_eq!(
        pinned[0].cell_pin(),
        Some(super::first::StudioCellPin {
            row_index: 1,
            column: "dept_id".to_string(),
        })
    );
    assert_eq!(pinned[0].rule_id.as_deref(), Some("fk_emp_dept"));
    assert!(!pinned[0].message.contains("D_MISSING_PII"));
}
