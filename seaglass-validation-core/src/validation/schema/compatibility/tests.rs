//! Compatibility policy tests.

use super::*;

const SCHEMA_FINGERPRINT: &str = "schema-fingerprint";
const CUSTOMER_ID_COLUMN: &str = "customer_id";
const AMOUNT_COLUMN: &str = "amount";
const STATUS_COLUMN: &str = "status";
const MISSING_COLUMN: &str = "missing";
const UTF8_TYPE: &str = "utf8";
const INT64_TYPE: &str = "int64";
const FLOAT64_TYPE: &str = "float64";
const UNKNOWN_REASON: &str = "schema index unavailable";
const REQUIRED_REASON_COUNT: usize = 1;

fn column((name, data_type): (&str, &str)) -> DiscoveryColumn {
    DiscoveryColumn {
        name: name.to_string(),
        data_type: data_type.to_string(),
        nullable: false,
    }
}

fn source_schema() -> DiscoveryTableSchema {
    DiscoveryTableSchema {
        schema_fingerprint: Some(SCHEMA_FINGERPRINT.to_string()),
        columns: vec![
            column((CUSTOMER_ID_COLUMN, UTF8_TYPE)),
            column((AMOUNT_COLUMN, FLOAT64_TYPE)),
            column((STATUS_COLUMN, UTF8_TYPE)),
        ],
    }
}

fn request_for(requirement: ConnectionSchemaRequirement) -> ConnectionSchemaCompatibilityRequest {
    ConnectionSchemaCompatibilityRequest::new(
        TableSchemaFact::current(source_schema()),
        TargetSchemaRequirement::known(requirement),
    )
}

fn assert_has_reason(decision: &SchemaCompatibilityDecision, code: SchemaCompatibilityReasonCode) {
    assert!(
        decision.reasons.iter().any(|reason| reason.code == code),
        "expected reason {code:?}, got {:?}",
        decision.reasons
    );
}

#[test]
fn compatible_required_columns_are_proven_from_current_facts() {
    let request = request_for(ConnectionSchemaRequirement::new(
        vec![
            column((CUSTOMER_ID_COLUMN, UTF8_TYPE)),
            column((AMOUNT_COLUMN, FLOAT64_TYPE)),
        ],
        Vec::new(),
    ));

    let decision = evaluate_connection_schema_compatibility(&request);

    assert_eq!(decision.status, SchemaCompatibilityStatus::Compatible);
    assert!(decision.is_proven_compatible());
    assert_has_reason(&decision, SchemaCompatibilityReasonCode::ProvenCompatible);
}

#[test]
fn compatible_join_key_is_proven_from_current_facts() {
    let request = request_for(ConnectionSchemaRequirement::new(
        Vec::new(),
        vec![column((CUSTOMER_ID_COLUMN, UTF8_TYPE))],
    ));

    let decision = evaluate_connection_schema_compatibility(&request);

    assert_eq!(decision.status, SchemaCompatibilityStatus::Compatible);
    assert!(decision.is_proven_compatible());
}

#[test]
fn missing_required_column_is_incompatible() {
    let request = request_for(ConnectionSchemaRequirement::new(
        vec![column((MISSING_COLUMN, UTF8_TYPE))],
        Vec::new(),
    ));

    let decision = evaluate_connection_schema_compatibility(&request);

    assert_eq!(decision.status, SchemaCompatibilityStatus::Incompatible);
    assert!(!decision.is_proven_compatible());
    assert_has_reason(
        &decision,
        SchemaCompatibilityReasonCode::MissingRequiredColumn,
    );
}

#[test]
fn type_mismatch_is_incompatible() {
    let request = request_for(ConnectionSchemaRequirement::new(
        vec![column((AMOUNT_COLUMN, INT64_TYPE))],
        Vec::new(),
    ));

    let decision = evaluate_connection_schema_compatibility(&request);

    assert_eq!(decision.status, SchemaCompatibilityStatus::Incompatible);
    assert_has_reason(
        &decision,
        SchemaCompatibilityReasonCode::RequiredColumnTypeMismatch,
    );
}

#[test]
fn missing_join_key_is_incompatible() {
    let request = request_for(ConnectionSchemaRequirement::new(
        Vec::new(),
        vec![column((MISSING_COLUMN, UTF8_TYPE))],
    ));

    let decision = evaluate_connection_schema_compatibility(&request);

    assert_eq!(decision.status, SchemaCompatibilityStatus::Incompatible);
    assert_has_reason(&decision, SchemaCompatibilityReasonCode::MissingJoinKey);
}

#[test]
fn join_key_type_mismatch_is_incompatible() {
    let request = request_for(ConnectionSchemaRequirement::new(
        Vec::new(),
        vec![column((CUSTOMER_ID_COLUMN, INT64_TYPE))],
    ));

    let decision = evaluate_connection_schema_compatibility(&request);

    assert_eq!(decision.status, SchemaCompatibilityStatus::Incompatible);
    assert_has_reason(
        &decision,
        SchemaCompatibilityReasonCode::JoinKeyTypeMismatch,
    );
}

#[test]
fn unknown_source_schema_is_not_success() {
    let request = ConnectionSchemaCompatibilityRequest::new(
        TableSchemaFact::unknown(UNKNOWN_REASON),
        TargetSchemaRequirement::known(ConnectionSchemaRequirement::new(
            vec![column((AMOUNT_COLUMN, FLOAT64_TYPE))],
            Vec::new(),
        )),
    );

    let decision = evaluate_connection_schema_compatibility(&request);

    assert_eq!(decision.status, SchemaCompatibilityStatus::Unknown);
    assert!(!decision.is_proven_compatible());
    assert_has_reason(
        &decision,
        SchemaCompatibilityReasonCode::SourceSchemaUnknown,
    );
}

#[test]
fn stale_source_schema_warns_instead_of_claiming_success() {
    let request = ConnectionSchemaCompatibilityRequest::new(
        TableSchemaFact::stale(source_schema()),
        TargetSchemaRequirement::known(ConnectionSchemaRequirement::new(
            vec![column((AMOUNT_COLUMN, FLOAT64_TYPE))],
            Vec::new(),
        )),
    );

    let decision = evaluate_connection_schema_compatibility(&request);

    assert_eq!(decision.status, SchemaCompatibilityStatus::Warning);
    assert!(!decision.is_proven_compatible());
    assert_has_reason(&decision, SchemaCompatibilityReasonCode::SourceSchemaStale);
}

#[test]
fn unknown_target_requirements_are_not_success() {
    let request = ConnectionSchemaCompatibilityRequest::new(
        TableSchemaFact::current(source_schema()),
        TargetSchemaRequirement::unknown(UNKNOWN_REASON),
    );

    let decision = evaluate_connection_schema_compatibility(&request);

    assert_eq!(decision.status, SchemaCompatibilityStatus::Unknown);
    assert_has_reason(
        &decision,
        SchemaCompatibilityReasonCode::TargetRequirementsUnknown,
    );
}

#[test]
fn malformed_source_schema_fails_closed_as_unknown() {
    let request = ConnectionSchemaCompatibilityRequest::new(
        TableSchemaFact::current(DiscoveryTableSchema {
            schema_fingerprint: None,
            columns: Vec::new(),
        }),
        TargetSchemaRequirement::AnyTable,
    );

    let decision = evaluate_connection_schema_compatibility(&request);

    assert_eq!(decision.status, SchemaCompatibilityStatus::Unknown);
    assert_has_reason(
        &decision,
        SchemaCompatibilityReasonCode::MalformedSourceSchema,
    );
}

#[test]
fn block_incompatible_policy_rejects_only_proven_incompatibility() {
    let incompatible = evaluate_connection_schema_compatibility(&request_for(
        ConnectionSchemaRequirement::new(vec![column((MISSING_COLUMN, UTF8_TYPE))], Vec::new()),
    ));
    let blocked = preflight_schema_compatibility(
        &incompatible,
        SchemaCompatibilityPolicy::block_incompatible(),
    );

    assert!(!blocked.allows_mutation);
    assert!(blocked.requires_diagnostic);
    assert!(blocked.message.contains(super::metadata::BLOCKED_PREFIX));

    let unknown = SchemaCompatibilityDecision::from_reasons(vec![SchemaCompatibilityReason::new(
        SchemaCompatibilityReasonCode::SourceSchemaUnknown,
    )]);
    let advisory =
        preflight_schema_compatibility(&unknown, SchemaCompatibilityPolicy::block_incompatible());

    assert!(advisory.allows_mutation);
    assert!(advisory.requires_diagnostic);
    assert_eq!(unknown.reasons.len(), REQUIRED_REASON_COUNT);
}

#[test]
fn strict_policy_blocks_unknown_and_warning_decisions() {
    let warning =
        evaluate_connection_schema_compatibility(&ConnectionSchemaCompatibilityRequest::new(
            TableSchemaFact::stale(source_schema()),
            TargetSchemaRequirement::AnyTable,
        ));
    let unknown =
        evaluate_connection_schema_compatibility(&ConnectionSchemaCompatibilityRequest::new(
            TableSchemaFact::unknown(UNKNOWN_REASON),
            TargetSchemaRequirement::AnyTable,
        ));

    let warning_preflight =
        preflight_schema_compatibility(&warning, SchemaCompatibilityPolicy::strict());
    let unknown_preflight =
        preflight_schema_compatibility(&unknown, SchemaCompatibilityPolicy::strict());

    assert!(!warning_preflight.allows_mutation);
    assert!(!unknown_preflight.allows_mutation);
}
