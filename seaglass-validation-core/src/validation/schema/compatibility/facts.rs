//! Fact resolution and column comparison.

pub(super) struct ReasonCollection(Vec<super::SchemaCompatibilityReason>);

impl ReasonCollection {
    pub(super) fn new() -> Self {
        Self(Vec::new())
    }

    pub(super) fn len(&self) -> usize {
        self.0.len()
    }

    pub(super) fn push(&mut self, reason: super::SchemaCompatibilityReason) {
        self.0.push(reason);
    }

    pub(super) fn into_inner(self) -> Vec<super::SchemaCompatibilityReason> {
        self.0
    }
}

pub(super) fn source_schema_from_fact<'a>(
    fact: &'a super::TableSchemaFact,
    reasons: &mut ReasonCollection,
) -> Option<&'a super::DiscoveryTableSchema> {
    match fact {
        super::TableSchemaFact::Current(schema) => {
            if super::policy::has_malformed_schema(schema) {
                reasons.push(super::SchemaCompatibilityReason::new(
                    super::SchemaCompatibilityReasonCode::MalformedSourceSchema,
                ));
                None
            } else {
                Some(schema)
            }
        }
        super::TableSchemaFact::Stale(schema) => {
            if super::policy::has_malformed_schema(schema) {
                reasons.push(super::SchemaCompatibilityReason::new(
                    super::SchemaCompatibilityReasonCode::MalformedSourceSchema,
                ));
                None
            } else {
                reasons.push(super::SchemaCompatibilityReason::new(
                    super::SchemaCompatibilityReasonCode::SourceSchemaStale,
                ));
                Some(schema)
            }
        }
        super::TableSchemaFact::Unknown { .. } => {
            reasons.push(super::SchemaCompatibilityReason::new(
                super::SchemaCompatibilityReasonCode::SourceSchemaUnknown,
            ));
            None
        }
    }
}

pub(super) fn target_requirement_from_fact(
    fact: &super::TargetSchemaRequirement,
    reasons: &mut ReasonCollection,
) -> Option<super::ConnectionSchemaRequirement> {
    match fact {
        super::TargetSchemaRequirement::AnyTable => {
            reasons.push(super::SchemaCompatibilityReason::new(
                super::SchemaCompatibilityReasonCode::AnyTableAccepted,
            ));
            Some(super::ConnectionSchemaRequirement::default())
        }
        super::TargetSchemaRequirement::Known(requirement) => {
            if super::policy::has_malformed_columns(&requirement.required_columns) {
                reasons.push(super::SchemaCompatibilityReason::new(
                    super::SchemaCompatibilityReasonCode::MalformedTargetSchema,
                ));
                return None;
            }
            if super::policy::has_malformed_columns(&requirement.join_keys) {
                reasons.push(super::SchemaCompatibilityReason::new(
                    super::SchemaCompatibilityReasonCode::MalformedJoinKey,
                ));
                return None;
            }
            Some(requirement.clone())
        }
        super::TargetSchemaRequirement::Unknown { .. } => {
            reasons.push(super::SchemaCompatibilityReason::new(
                super::SchemaCompatibilityReasonCode::TargetRequirementsUnknown,
            ));
            None
        }
    }
}

pub(super) fn compare_columns(
    source_schema: &super::DiscoveryTableSchema,
    required_columns: &[super::DiscoveryColumn],
    missing_code: super::SchemaCompatibilityReasonCode,
    mismatch_code: super::SchemaCompatibilityReasonCode,
    reasons: &mut ReasonCollection,
) {
    for required_column in required_columns {
        let Some(source_column) = super::policy::find_column(source_schema, &required_column.name)
        else {
            reasons.push(super::SchemaCompatibilityReason::for_column(
                missing_code,
                &required_column.name,
            ));
            continue;
        };
        if source_column.data_type != required_column.data_type {
            reasons.push(super::SchemaCompatibilityReason::for_type_mismatch(
                super::metadata::TypeMismatchFacts {
                    code: mismatch_code,
                    column: &required_column.name,
                    expected_type: &required_column.data_type,
                    actual_type: &source_column.data_type,
                },
            ));
        }
    }
}
