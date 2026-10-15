#[test]
fn dogfood_ui_persistence_migration_contract_covers_required_rows() {
    let contract = seaglass_runtime_fixtures::dogfood_ui_persistence_migration_contract();
    let required_ids = [
        "reload-restores-nodes",
        "reload-restores-edges",
        "reload-restores-transforms",
        "reload-restores-output-state",
        "stale-payload-migrates",
        "malformed-payload-fails-closed",
    ];

    assert_eq!(
        contract.rows.len(),
        required_ids.len(),
        "persistence rail must cover nodes, edges, transforms, output state, stale migration, and malformed fail-closed payloads"
    );
    for required_id in required_ids {
        let row = contract
            .rows
            .iter()
            .find(|row| row.id == required_id)
            .unwrap_or_else(|| common::fail_test(format!("missing persistence migration row {required_id}")));
        assert!(
            !row.payload.trim().is_empty(),
            "persistence row {required_id} must name a saved payload shape"
        );
        assert!(
            !row.restored_state.is_empty(),
            "persistence row {required_id} must assert restored UI-visible state"
        );
        assert!(
            !row.expected_result.trim().is_empty(),
            "persistence row {required_id} must define an expected result"
        );
        assert!(
            row.preserves_pipeline,
            "persistence row {required_id} must preserve or restore pipeline state deterministically"
        );
    }
}

#[test]
fn dogfood_ui_persistence_migration_contract_preserves_boundaries() {
    let contract = seaglass_runtime_fixtures::dogfood_ui_persistence_migration_contract();
    assert!(
        contract
            .rows
            .iter()
            .any(|row| row.expected_result.contains("migrates")),
        "persistence rail must include a stale payload migration row"
    );
    assert!(
        contract
            .rows
            .iter()
            .any(|row| row.expected_result.contains("rejected before mutation")),
        "persistence rail must include malformed payload fail-closed coverage"
    );
    assert!(
        contract
            .unsupported_surfaces
            .iter()
            .any(|surface| surface.contains("cross-browser storage quota")),
        "bounded persistence rail must not imply quota guarantees"
    );
    assert!(
        contract
            .unsupported_surfaces
            .iter()
            .any(|surface| surface.contains("cloud sync")),
        "bounded persistence rail must not imply cloud sync or multi-device persistence"
    );
    assert!(
        contract
            .unsupported_surfaces
            .iter()
            .any(|surface| surface.contains("public-production")),
        "bounded persistence rail must not imply public-production migration readiness"
    );
}


#[test]
fn dogfood_ui_negative_fail_closed_contract_covers_required_cases() {
    let contract = seaglass_runtime_fixtures::dogfood_ui_negative_fail_closed_contract();
    let required_ids = [
        "unsupported-import",
        "malformed-pipeline",
        "invalid-transform",
        "validation-prerequisite",
        "empty-run",
        "receipt-redaction",
    ];

    assert_eq!(
        contract.cases.len(),
        required_ids.len(),
        "negative contract must cover unsupported import, malformed pipeline, invalid transform, validation prerequisite, empty run, and receipt redaction"
    );
    for required_id in required_ids {
        let case = contract
            .cases
            .iter()
            .find(|case| case.id == required_id)
            .unwrap_or_else(|| common::fail_test(format!("missing negative UI case {required_id}")));
        assert!(
            !case.action.trim().is_empty(),
            "negative UI case {required_id} must name the rejected action"
        );
        assert!(
            !case.visible_error.trim().is_empty(),
            "negative UI case {required_id} must define deterministic visible error text"
        );
        assert!(
            case.preserves_pipeline,
            "negative UI case {required_id} must fail closed before mutating the pipeline"
        );
        assert!(
            case.redacted_receipt_marker
                .starts_with("receipt.redacted."),
            "negative UI case {required_id} must bind to a redacted receipt marker"
        );
        assert!(
            !case.unsupported_claim.trim().is_empty(),
            "negative UI case {required_id} must name the unsupported or unsafe claim"
        );
    }
}

#[test]
fn dogfood_ui_negative_receipts_exclude_secret_markers() {
    let contract = seaglass_runtime_fixtures::dogfood_ui_negative_fail_closed_contract();
    let receipt_text = contract
        .cases
        .iter()
        .map(|case| {
            format!(
                "{}\n{}\n{}",
                case.id, case.visible_error, case.redacted_receipt_marker
            )
        })
        .collect::<Vec<_>>()
        .join("\n");

    assert!(
        receipt_text.contains("receipt.redacted.secret-marker"),
        "receipt-redaction case must leave a stable redacted marker"
    );
    for secret_marker in &contract.redacted_secret_markers {
        assert!(
            !receipt_text.contains(secret_marker),
            "negative UI receipts must not expose secret marker {secret_marker}"
        );
    }
}
