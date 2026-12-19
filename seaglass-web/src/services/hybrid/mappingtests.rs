//! Unit tests for viewmodel diff and Datalog contract Studio mappers.

#[test]
fn viewmodel_diff_and_datalog_contract_projections_map_into_studio_state() {
    let vm_diff = seaglass_viewmodel::preview::StudioTableDiffSummary {
        schema_version: "seaglass.table-diff.v1".to_string(),
        has_drift: true,
        redact_values: true,
        key_columns: vec!["id".to_string()],
        added_columns: vec!["region".to_string()],
        removed_columns: Vec::new(),
        type_changes: Vec::new(),
        left_rows: 5,
        right_rows: 6,
        added_rows: 1,
        removed_rows: 0,
        modified_rows: 1,
        unchanged_rows: 4,
        column_mutation_counts: std::collections::BTreeMap::from([("amount".to_string(), 1)]),
        sample_changes: Vec::new(),
        receipt_digest_b3: "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee"
            .to_string(),
    };
    let studio_diff = super::mapping::map_viewmodel_table_diff_to_studio(&vm_diff);
    assert!(studio_diff.has_drift());
    assert_eq!(studio_diff.added_rows, 1);
    assert_eq!(studio_diff.receipt_prefix(), Some("eeeeeeeeeeee"));

    let vm_contracts = seaglass_viewmodel::preview::StudioLineageContractReport {
        schema_version: "seaglass.datalog-contracts.v1".to_string(),
        passed: false,
        evaluated_rule_count: 3,
        violation_count: 1,
        lineage_edges: vec![seaglass_viewmodel::preview::StudioLineageStep {
            stage_id: "stage_1".to_string(),
            source_column: "raw_amt".to_string(),
            target_column: "net_amt".to_string(),
            operation: "scale".to_string(),
            rule_id: Some("R1".to_string()),
        }],
        pinned_diagnostics: vec![seaglass_viewmodel::preview::StudioCellDiagnostic {
            provider: "datalog-contracts".to_string(),
            operation: "foreign_key".to_string(),
            phase: seaglass_viewmodel::preview::StudioDiagnosticPhase::Transform,
            severity: "error".to_string(),
            code: "foreign_key".to_string(),
            message: "Missing parent key".to_string(),
            path: Some("orders".to_string()),
            row_index: Some(2),
            column: Some("customer_id".to_string()),
            rule_id: Some("fk_customer".to_string()),
            fix_hint: None,
        }],
        receipt_digest_b3: "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff"
            .to_string(),
    };
    let studio_contracts = super::mapping::map_viewmodel_lineage_contracts_to_studio(&vm_contracts);
    assert_eq!(studio_contracts.contracts_evaluated, 3);
    assert_eq!(studio_contracts.contracts_passed, 2);
    assert_eq!(studio_contracts.contracts_failed, 1);
    assert_eq!(studio_contracts.provenance_edges.len(), 1);
    assert_eq!(studio_contracts.violations.len(), 1);
    assert_eq!(studio_contracts.receipt_prefix(), Some("ffffffffffff"));
}
