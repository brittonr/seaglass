//! Status, disposition, and diagnostics.

pub(super) fn find_column<'a>(
    schema: &'a super::DiscoveryTableSchema,
    name: &str,
) -> Option<&'a super::DiscoveryColumn> {
    schema.columns.iter().find(|column| column.name == name)
}

pub(super) fn has_malformed_schema(schema: &super::DiscoveryTableSchema) -> bool {
    schema.columns.is_empty() || has_malformed_columns(&schema.columns)
}

pub(super) fn has_malformed_columns(columns: &[super::DiscoveryColumn]) -> bool {
    let mut seen_columns = std::collections::BTreeSet::new();
    for column in columns {
        if column.name.is_empty() || column.data_type.is_empty() {
            return true;
        }
        if !seen_columns.insert(column.name.as_str()) {
            return true;
        }
    }
    false
}

pub(super) fn status_for_reasons(
    reasons: &[super::SchemaCompatibilityReason],
) -> super::SchemaCompatibilityStatus {
    reasons.iter().fold(
        super::SchemaCompatibilityStatus::Compatible,
        |status, reason| merge_status(status, reason_status(reason.code)),
    )
}

const fn merge_status(
    current: super::SchemaCompatibilityStatus,
    candidate: super::SchemaCompatibilityStatus,
) -> super::SchemaCompatibilityStatus {
    match (current, candidate) {
        (super::SchemaCompatibilityStatus::Incompatible, _)
        | (_, super::SchemaCompatibilityStatus::Incompatible) => {
            super::SchemaCompatibilityStatus::Incompatible
        }
        (super::SchemaCompatibilityStatus::Unknown, _)
        | (_, super::SchemaCompatibilityStatus::Unknown) => {
            super::SchemaCompatibilityStatus::Unknown
        }
        (super::SchemaCompatibilityStatus::Warning, _)
        | (_, super::SchemaCompatibilityStatus::Warning) => {
            super::SchemaCompatibilityStatus::Warning
        }
        (
            super::SchemaCompatibilityStatus::Compatible,
            super::SchemaCompatibilityStatus::Compatible,
        ) => super::SchemaCompatibilityStatus::Compatible,
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "new reason codes must fail compilation until their compatibility status is defined"
    )
)]
const fn reason_status(
    code: super::SchemaCompatibilityReasonCode,
) -> super::SchemaCompatibilityStatus {
    match code {
        super::SchemaCompatibilityReasonCode::MissingRequiredColumn
        | super::SchemaCompatibilityReasonCode::RequiredColumnTypeMismatch
        | super::SchemaCompatibilityReasonCode::MissingJoinKey
        | super::SchemaCompatibilityReasonCode::JoinKeyTypeMismatch => {
            super::SchemaCompatibilityStatus::Incompatible
        }
        super::SchemaCompatibilityReasonCode::SourceSchemaUnknown
        | super::SchemaCompatibilityReasonCode::TargetRequirementsUnknown
        | super::SchemaCompatibilityReasonCode::MalformedSourceSchema
        | super::SchemaCompatibilityReasonCode::MalformedTargetSchema
        | super::SchemaCompatibilityReasonCode::MalformedJoinKey => {
            super::SchemaCompatibilityStatus::Unknown
        }
        super::SchemaCompatibilityReasonCode::SourceSchemaStale => {
            super::SchemaCompatibilityStatus::Warning
        }
        super::SchemaCompatibilityReasonCode::ProvenCompatible
        | super::SchemaCompatibilityReasonCode::AnyTableAccepted => {
            super::SchemaCompatibilityStatus::Compatible
        }
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "new compatibility statuses must fail compilation until policy disposition semantics are defined"
    )
)]
pub(super) const fn disposition_for_status(
    status: super::SchemaCompatibilityStatus,
    policy: super::SchemaCompatibilityPolicy,
) -> super::SchemaCompatibilityDisposition {
    match status {
        super::SchemaCompatibilityStatus::Compatible => {
            super::SchemaCompatibilityDisposition::Allow
        }
        super::SchemaCompatibilityStatus::Warning => policy.warning,
        super::SchemaCompatibilityStatus::Unknown => policy.unknown,
        super::SchemaCompatibilityStatus::Incompatible => policy.incompatible,
    }
}

pub(super) fn preflight_message(
    decision: &super::SchemaCompatibilityDecision,
    allows_mutation: bool,
) -> String {
    let prefix = if allows_mutation {
        super::metadata::DIAGNOSTIC_PREFIX
    } else {
        super::metadata::BLOCKED_PREFIX
    };
    format!("{prefix}: {}", format_reasons(&decision.reasons))
}

fn format_reasons(reasons: &[super::SchemaCompatibilityReason]) -> String {
    reasons
        .iter()
        .map(format_reason)
        .collect::<Vec<_>>()
        .join("; ")
}

fn format_reason(reason: &super::SchemaCompatibilityReason) -> String {
    let label = super::schema_compatibility_reason_label(reason.code);
    match (&reason.column, &reason.expected_type, &reason.actual_type) {
        (Some(column), Some(expected_type), Some(actual_type)) => {
            format!("{label}: {column} expected {expected_type} but found {actual_type}")
        }
        (Some(column), _, _) => format!("{label}: {column}"),
        (None, _, _) => label.to_string(),
    }
}
