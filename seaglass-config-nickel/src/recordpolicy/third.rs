const fn value_type_name(value: &serde_json::Value) -> &'static str {
    match value {
        serde_json::Value::Null => "null",
        serde_json::Value::Bool(_) => "bool",
        serde_json::Value::Number(_) => "number",
        serde_json::Value::String(_) => "string",
        serde_json::Value::Array(_) => "array",
        serde_json::Value::Object(_) => "record",
    }
}

fn format_mapping_contract_violation(violation: &MappingContractViolation) -> String {
    match &violation.kind {
        MappingContractViolationKind::BlankSourceField(source) => format!(
            "mapping[{}].{} has blank source field {:?}",
            violation.position, violation.field, source
        ),
        MappingContractViolationKind::BlankWhereClause => format!(
            "mapping[{}].{} must be a non-empty where clause",
            violation.position, violation.field
        ),
        MappingContractViolationKind::DuplicateTargetField {
            target_field,
            first_position,
        } => format!(
            "mapping[{}].{} duplicates target field {:?} first declared at mapping[{}]",
            violation.position, violation.field, target_field, first_position
        ),
        MappingContractViolationKind::MissingTransformationParam {
            transformation_type,
            param,
        } => format!(
            "mapping[{}].{} missing required param {:?} for transformation {:?}",
            violation.position, violation.field, param, transformation_type
        ),
        MappingContractViolationKind::UnexpectedTransformationParam {
            transformation_type,
            param,
        } => format!(
            "mapping[{}].{} has unexpected param {:?} for transformation {:?}",
            violation.position, violation.field, param, transformation_type
        ),
        MappingContractViolationKind::UnsupportedOutputMode(output_mode) => format!(
            "mapping[{}].{} has unsupported output mode {:?}",
            violation.position, violation.field, output_mode
        ),
        MappingContractViolationKind::ValidationRuleMissingField(field) => format!(
            "validation_rule[{}].{} references absent target field {:?}",
            violation.position, violation.field, field
        ),
        MappingContractViolationKind::RegexRuleMissingPattern(field) => format!(
            "validation_rule[{}].{} missing regex pattern for field {:?}",
            violation.position, violation.field, field
        ),
    }
}
