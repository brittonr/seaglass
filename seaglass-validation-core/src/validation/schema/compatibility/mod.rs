//! Pure node-connection schema compatibility decisions.
//!
//! This module owns deterministic compatibility facts and preflight policy.
//! Callers provide already-discovered schema metadata; this core never reads
//! files, dataframes, registries, clocks, environment, or UI state.

mod contract;
mod facts;
#[path = "discovery.rs"]
mod metadata;
mod policy;
#[cfg(test)]
mod tests;

pub use contract::*;
pub use metadata::*;

const FACT_RESOLUTION_REASON_LIMIT: usize = 2;

/// Evaluate a candidate connection against available schema facts.
pub fn evaluate_connection_schema_compatibility(
    request: &ConnectionSchemaCompatibilityRequest,
) -> SchemaCompatibilityDecision {
    let mut reasons = facts::ReasonCollection::new();
    debug_assert_eq!(
        reasons.len(),
        0,
        "compatibility evaluation starts without reasons"
    );
    let source_schema = facts::source_schema_from_fact(&request.source_schema, &mut reasons);
    let target_requirement =
        facts::target_requirement_from_fact(&request.target_requirement, &mut reasons);
    debug_assert!(
        reasons.len() <= FACT_RESOLUTION_REASON_LIMIT,
        "fact resolution emits at most one source and one target reason"
    );

    let Some(source_schema) = source_schema else {
        return SchemaCompatibilityDecision::from_reasons(reasons.into_inner());
    };
    let Some(target_requirement) = target_requirement else {
        return SchemaCompatibilityDecision::from_reasons(reasons.into_inner());
    };

    if target_requirement.is_empty() {
        reasons.push(SchemaCompatibilityReason::new(
            SchemaCompatibilityReasonCode::ProvenCompatible,
        ));
        return SchemaCompatibilityDecision::from_reasons(reasons.into_inner());
    }

    facts::compare_columns(
        source_schema,
        &target_requirement.required_columns,
        SchemaCompatibilityReasonCode::MissingRequiredColumn,
        SchemaCompatibilityReasonCode::RequiredColumnTypeMismatch,
        &mut reasons,
    );
    facts::compare_columns(
        source_schema,
        &target_requirement.join_keys,
        SchemaCompatibilityReasonCode::MissingJoinKey,
        SchemaCompatibilityReasonCode::JoinKeyTypeMismatch,
        &mut reasons,
    );

    SchemaCompatibilityDecision::from_reasons(reasons.into_inner())
}

/// Apply mutation/execution policy to a compatibility decision.
pub fn preflight_schema_compatibility(
    decision: &SchemaCompatibilityDecision,
    policy: SchemaCompatibilityPolicy,
) -> SchemaCompatibilityPreflight {
    let disposition = policy::disposition_for_status(decision.status, policy);
    let is_mutation_allowed = disposition != SchemaCompatibilityDisposition::Block;
    let is_diagnostic_required = disposition != SchemaCompatibilityDisposition::Allow
        || decision.status != SchemaCompatibilityStatus::Compatible;
    let message = policy::preflight_message(decision, is_mutation_allowed);

    SchemaCompatibilityPreflight {
        allows_mutation: is_mutation_allowed,
        requires_diagnostic: is_diagnostic_required,
        decision: decision.clone(),
        message,
    }
}

/// Human-readable stable label for a reason code.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "new reason codes must fail compilation until their stable diagnostic label is defined"
    )
)]
pub const fn schema_compatibility_reason_label(
    code: SchemaCompatibilityReasonCode,
) -> &'static str {
    match code {
        SchemaCompatibilityReasonCode::ProvenCompatible => metadata::COMPATIBLE_MESSAGE,
        SchemaCompatibilityReasonCode::AnyTableAccepted => metadata::ANY_TABLE_MESSAGE,
        SchemaCompatibilityReasonCode::SourceSchemaUnknown => metadata::SOURCE_UNKNOWN_MESSAGE,
        SchemaCompatibilityReasonCode::SourceSchemaStale => metadata::SOURCE_STALE_MESSAGE,
        SchemaCompatibilityReasonCode::TargetRequirementsUnknown => {
            metadata::TARGET_UNKNOWN_MESSAGE
        }
        SchemaCompatibilityReasonCode::MalformedSourceSchema => metadata::MALFORMED_SOURCE_MESSAGE,
        SchemaCompatibilityReasonCode::MalformedTargetSchema => metadata::MALFORMED_TARGET_MESSAGE,
        SchemaCompatibilityReasonCode::MalformedJoinKey => metadata::MALFORMED_JOIN_KEY_MESSAGE,
        SchemaCompatibilityReasonCode::MissingRequiredColumn => {
            metadata::MISSING_REQUIRED_COLUMN_MESSAGE
        }
        SchemaCompatibilityReasonCode::RequiredColumnTypeMismatch => {
            metadata::REQUIRED_TYPE_MISMATCH_MESSAGE
        }
        SchemaCompatibilityReasonCode::MissingJoinKey => metadata::MISSING_JOIN_KEY_MESSAGE,
        SchemaCompatibilityReasonCode::JoinKeyTypeMismatch => {
            metadata::JOIN_KEY_TYPE_MISMATCH_MESSAGE
        }
    }
}
