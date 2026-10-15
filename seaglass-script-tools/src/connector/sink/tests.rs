use super::*;

const TEST_DISPLAY_NAME: &str = "Local file";
const TEST_DOC: &str = "docs/plugin-system-status.md";
const TEST_TARGET_KIND: &str = "local_file";
const TEST_TARGET_ENVELOPE: &str = "host-approved relative output path";
const TEST_AUTHORITY_REF: &str = "path_ref_hash";
const TEST_FORMAT: &str = "csv";
const TEST_WRITE_MODE: &str = "create";
const TEST_IDEMPOTENCY_FIELD: &str = "idempotency_key_hash_optional";
const TEST_RECEIPT_FIELD: &str = "path_ref_hash";
const TEST_POSITIVE_CASE: &str = "bounded sink fixture passes";
const TEST_NEGATIVE_CASE: &str = "path escape fails closed";
const TEST_UNSUPPORTED_BOUNDARY: &str = "network access";
const TEST_LIVE_OPT_IN: &str = "SEAGLASS_TEST_LIVE_SMOKE=1";

#[test]
fn accepts_complete_connector_sink_contract_fixture() {
    let manifest = complete_manifest();

    validate(&manifest).expect("complete connector sink manifest should pass");
}

#[test]
fn rejects_missing_positive_cases() {
    let mut manifest = complete_manifest();
    manifest.contracts[0].positive_cases.clear();

    let error = validate(&manifest).expect_err("positive cases are required");

    assert!(error.contains("positive_cases"));
}

#[test]
fn rejects_missing_negative_cases() {
    let mut manifest = complete_manifest();
    manifest.contracts[0].negative_cases.clear();

    let error = validate(&manifest).expect_err("negative cases are required");

    assert!(error.contains("negative_cases"));
}

#[test]
fn rejects_missing_evidence_family() {
    let mut manifest = complete_manifest();
    manifest.contracts[0]
        .evidence_families
        .retain(|family| family != "observability");

    let error = validate(&manifest).expect_err("complete evidence family list is required");

    assert!(error.contains("observability"));
}

#[test]
fn rejects_stale_empty_unsupported_boundaries() {
    let mut manifest = complete_manifest();
    manifest.contracts[0].unsupported_boundaries.clear();

    let error = validate(&manifest).expect_err("unsupported boundaries are required");

    assert!(error.contains("unsupported_boundaries"));
}

#[test]
fn rejects_overbroad_default_live_support() {
    let mut manifest = complete_manifest();
    manifest.contracts[0].default_live_network = true;

    let error = validate(&manifest).expect_err("default live network must remain off");

    assert!(error.contains("default live network"));
}

#[test]
fn rejects_reused_readiness_label() {
    let mut manifest = complete_manifest();
    manifest.contracts[1].readiness_matrix_label =
        manifest.contracts[0].readiness_matrix_label.clone();

    let error = validate(&manifest).expect_err("readiness labels must have one connector owner");

    assert!(error.contains("reuses readiness_matrix_label"));
}

#[test]
fn rejects_raw_authority_material() {
    let mut manifest = complete_manifest();
    manifest.contracts[0]
        .authority
        .refs
        .push("postgres://raw-secret".to_string());

    let error = validate(&manifest).expect_err("raw authority material is rejected");

    assert!(error.contains("forbidden raw authority marker"));
}

#[test]
fn rejects_bad_live_opt_in_shape() {
    let mut manifest = complete_manifest();
    manifest.contracts[0].live_opt_in_env = Some("LIVE=1".to_string());

    let error = validate(&manifest).expect_err("live opt-in must be explicit");

    assert!(error.contains("SEAGLASS_*LIVE_SMOKE"));
}

fn complete_manifest() -> ConnectorSinkContractManifest {
    ConnectorSinkContractManifest {
        schema_version: SCHEMA_VERSION.to_string(),
        default_live_behavior: DEFAULT_LIVE_BEHAVIOR.to_string(),
        evidence_families: required_families(),
        contracts: REQUIRED_CONNECTOR_IDS
            .iter()
            .map(|connector_id| contract(connector_id))
            .collect(),
    }
}

fn contract(connector_id: &str) -> ConnectorSinkContract {
    ConnectorSinkContract {
        connector_id: connector_id.to_string(),
        display_name: TEST_DISPLAY_NAME.to_string(),
        docs: vec![TEST_DOC.to_string()],
        readiness_matrix_label: connector_id.to_string(),
        support_bundle_required: false,
        production_supported: false,
        endpoint_mode: ENDPOINT_MODE_SINK.to_string(),
        authority: AuthorityContract {
            required: true,
            refs: vec![TEST_AUTHORITY_REF.to_string()],
        },
        target: TargetContract {
            kind: TEST_TARGET_KIND.to_string(),
            envelope: TEST_TARGET_ENVELOPE.to_string(),
        },
        formats: vec![TEST_FORMAT.to_string()],
        write_modes: vec![TEST_WRITE_MODE.to_string()],
        idempotency: IdempotencyContract {
            required: false,
            receipt_field: TEST_IDEMPOTENCY_FIELD.to_string(),
        },
        retry_timeout: RetryTimeoutContract {
            retry_supported: false,
            timeout_required: false,
        },
        transaction: TransactionContract {
            supported: false,
            rollback_supported: false,
        },
        receipt_redaction: vec![TEST_RECEIPT_FIELD.to_string()],
        evidence_families: required_families(),
        positive_cases: vec![TEST_POSITIVE_CASE.to_string()],
        negative_cases: vec![TEST_NEGATIVE_CASE.to_string()],
        unsupported_boundaries: vec![TEST_UNSUPPORTED_BOUNDARY.to_string()],
        default_live_network: false,
        live_opt_in_env: Some(TEST_LIVE_OPT_IN.to_string()),
    }
}

fn required_families() -> Vec<String> {
    REQUIRED_EVIDENCE_FAMILIES
        .iter()
        .map(|family| family.to_string())
        .collect()
}
