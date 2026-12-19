//! Unit tests for Studio hybrid offload, table diff, Datalog contracts, and `.ncl` patch state.

const BYTES_PER_MIB: u64 = 1_048_576;

#[test]
fn hybrid_offload_and_diff_state_expose_expected_badges_and_drift() {
    let mut state = super::state::StudioWorkbenchState::default();
    assert!(!state.has_table_diff_drift());
    assert!(!state.has_unapplied_nickel_patch());

    state.set_hybrid_offload(super::workbenchmodel::HybridOffloadStatusDto {
        execution_mode: super::workbenchmodel::OffloadExecutionMode::DaemonOffload,
        policy_mode: "auto".to_string(),
        payload_bytes: 96_u64.saturating_mul(BYTES_PER_MIB),
        threshold_bytes: 64_u64.saturating_mul(BYTES_PER_MIB),
        is_daemon_reachable: true,
        is_out_of_core_active: true,
        chunks_processed: Some(12),
        rows_out: Some(120_000),
        receipt_digest_b3: Some(
            "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".to_string(),
        ),
        reason: "Payload exceeds 64 MiB auto threshold; routing to local daemon.".to_string(),
    });
    let offload = state.hybrid_offload.as_ref().expect("offload status set");
    assert_eq!(offload.execution_mode.badge_label(), "DAEMON OFFLOAD");
    assert_eq!(offload.receipt_prefix(), Some("0123456789ab"));

    state.set_table_diff(super::workbenchmodel::TableDiffSummaryDto {
        schema_version: "seaglass.table-diff.v1".to_string(),
        left_rows: 100,
        right_rows: 102,
        added_rows: 3,
        removed_rows: 1,
        modified_rows: 2,
        unchanged_rows: 97,
        added_columns: vec!["audit_tag".to_string()],
        removed_columns: Vec::new(),
        type_changes: vec![super::workbenchmodel::TableDiffTypeChangeDto {
            column: "amount".to_string(),
            left_type: "int64".to_string(),
            right_type: "float64".to_string(),
        }],
        column_mutation_counts: std::collections::BTreeMap::from([("amount".to_string(), 2)]),
        are_values_redacted: true,
        receipt_digest_b3: Some(
            "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210".to_string(),
        ),
    });
    assert!(state.has_table_diff_drift());
    let diff = state.table_diff.as_ref().expect("diff summary set");
    assert_eq!(diff.schema_drift_count(), 2);
    assert_eq!(diff.receipt_prefix(), Some("fedcba987654"));
}

#[test]
fn datalog_contracts_and_nickel_patch_preview_roundtrip_in_state() {
    let mut state = super::state::StudioWorkbenchState::default();
    state.set_datalog_contracts(super::workbenchmodel::DatalogContractSummaryDto {
        contracts_evaluated: 4,
        contracts_passed: 3,
        contracts_failed: 1,
        provenance_edges: vec![super::model::StudioProvenanceEdgeDto {
            source_column: "gross_pay".to_string(),
            target_column: "net_pay".to_string(),
            derivation_op: "deduct_tax".to_string(),
            rule_id: Some("DL_TAX_01".to_string()),
        }],
        violations: vec![super::workbenchmodel::DatalogContractViolationDto {
            rule_id: "DL_FK_02".to_string(),
            target: "dept_id".to_string(),
            severity: "error".to_string(),
            message: "Orphan department key detected".to_string(),
        }],
        receipt_digest_b3: Some("abcdef0123456789".to_string()),
    });
    assert_eq!(state.failed_contract_count(), 1);

    let patch = super::workbenchmodel::NickelPatchPreviewDto {
        direction: "visual_to_nickel".to_string(),
        hunks: vec![super::workbenchmodel::NickelPatchHunkDto {
            line_start: 4,
            line_end: 4,
            before_lines: vec!["  name = \"Draft\",".to_string()],
            after_lines: vec!["  name = \"Verified\",".to_string()],
            digest_b3: "11223344556677889900".to_string(),
        }],
        added_line_count: 1,
        removed_line_count: 1,
        source_digest_b3: Some("aabbccddeeff00112233".to_string()),
        has_unapplied_changes: true,
    };
    assert_eq!(patch.total_changed_lines(), 2);
    assert_eq!(patch.source_digest_prefix(), Some("aabbccddeeff"));
    assert_eq!(patch.hunks[0].digest_prefix(), Some("112233445566"));

    state.set_nickel_patch_preview(Some(patch));
    assert!(state.has_unapplied_nickel_patch());

    state.set_nickel_patch_preview(None);
    assert!(!state.has_unapplied_nickel_patch());
}
