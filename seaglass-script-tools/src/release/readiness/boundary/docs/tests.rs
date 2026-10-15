use super::*;

#[test]
fn renderer_outputs_release_scope_from_valid_source() {
    let source = valid_source();

    let rendered = render::scope(&source).expect("rendered doc");

    assert!(rendered.contains("# Release connector support scope"));
    assert!(rendered.contains("S3-compatible object store"));
    assert!(rendered.contains(UNSUPPORTED_FAIL_CLOSED));
    assert!(rendered.contains("## Operator summary handoff"));
    assert!(rendered.contains("check-connector-readiness-summary.sh --summary"));
    assert!(rendered.contains("scripts/check-release-readiness-boundary-docs.sh"));
}

#[test]
fn source_validation_accepts_valid_source() {
    let source = valid_source();

    rules::source(&source).expect("valid source");
}

#[test]
fn source_validation_rejects_public_production_overclaim() {
    let mut source = valid_source();
    source.public_production_boundary.status = "ready".to_string();

    let error = rules::source(&source).expect_err("overclaim rejected");

    assert!(error
        .to_string()
        .contains("public_production_boundary.status"));
}

#[test]
fn source_validation_rejects_missing_unsupported_adjacent_capabilities() {
    let mut source = valid_source();
    source.connectors[0].unsupported_adjacent_capabilities = String::new();

    let error = rules::source(&source).expect_err("missing unsupported list rejected");

    assert!(error
        .to_string()
        .contains("unsupported_adjacent_capabilities"));
}

#[test]
fn source_validation_rejects_missing_non_substitution_input() {
    let mut source = valid_source();
    source
        .public_production_boundary
        .non_substitution_inputs
        .clear();

    let error = rules::source(&source).expect_err("missing non-substitution rejected");

    assert!(error.to_string().contains("non_substitution_inputs"));
}

#[test]
fn source_validation_rejects_missing_operator_summary_handoff() {
    let mut source = valid_source();
    source.operator_summary_handoff = "missing marker".to_string();

    let error = rules::source(&source).expect_err("missing operator handoff rejected");

    assert!(error.to_string().contains("operator_summary_handoff"));
}

#[test]
fn source_validation_rejects_forbidden_raw_marker() {
    let mut source = valid_source();
    source.connectors[0].supported_slice = "password=raw".to_string();

    let error = rules::source(&source).expect_err("raw marker rejected");

    assert!(error.to_string().contains("forbidden marker"));
}

fn valid_source() -> Source {
    Source {
            intro: "This release-facing scope summarizes current connector support after reviewed support-label transitions.".to_string(),
            support_status: BOUNDED_SUPPORT_STATUS.to_string(),
            connector_state_boundary: ConnectorState {
                eligibility_state: "checker evidence eligibility".to_string(),
                support_state: "reviewed connector support-label transition".to_string(),
                public_production_state: "public-production readiness".to_string(),
            },
            connectors: vec![
                connector("s3-object-store", "S3-compatible object store", "S3"),
                connector("http-webhook", "HTTP/webhook", "HTTP/webhook"),
                connector("postgres-database", "Postgres database", "Postgres"),
            ],
            operator_summary_handoff: "`scripts/check-connector-readiness-summary.sh --summary` keeps default-off live-smoke and public-production fail-closed states separate.".to_string(),
            public_production_boundary: PublicProduction {
                status: UNSUPPORTED_FAIL_CLOSED.to_string(),
                required_by_default: false,
                gate: GATE_NULL_MARKER.to_string(),
                required_completion_rule: "until every public-production evidence family is complete for the same target revision and a separate reviewed promotion change updates that profile".to_string(),
                evidence_replacements: vec!["support/SLA policy evidence".to_string()],
                non_substitution_inputs: REQUIRED_NON_SUBSTITUTION_INPUTS
                    .iter()
                    .map(|input| (*input).to_string())
                    .collect(),
            },
            redaction_policy: crate::readiness_boundary_contracts::SharedRedactionPolicy {
                repo_owned_evidence:
                    "redacted IDs, hashes, labels, placeholders, summaries, and checker receipts only"
                        .to_string(),
                forbidden_repo_material: vec!["raw secrets".to_string(), "credentials".to_string()],
            },
            verification_rails: vec![
                "scripts/check-release-readiness-boundary-docs.sh".to_string(),
                "cairn validate --root .".to_string(),
            ],
            redaction_boundary: "No live credentials are used.".to_string(),
        }
}

fn connector(
    id: &str,
    name: impl AsRef<str>,
    unsupported_label: impl AsRef<str>,
) -> ConnectorSupportSlice {
    ConnectorSupportSlice {
        id: id.to_string(),
        name: name.as_ref().to_string(),
        supported_slice: "bounded supported slice".to_string(),
        evidence_boundary: "checker-accepted evidence".to_string(),
        default_live_access: "Off by default".to_string(),
        unsupported_label: unsupported_label.as_ref().to_string(),
        unsupported_adjacent_capabilities: "unsupported adjacent capabilities".to_string(),
    }
}
