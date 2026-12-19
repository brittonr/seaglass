use super::{ValidationRuleExport, ValidationRuleExportError};
use seaglass_preserves::{
    decode_json_preserves, encode_json_preserves, CanonicalPreservesArtifact, PreservesLimits,
    PreservesProfile, PreservesSyntax,
};
#[cfg(test)]
use seaglass_preserves::encode_preserves;
use seaglass_validation_core::advanced::validate_advanced_rule;
use std::collections::BTreeSet;

pub const VALIDATION_RULE_EXPORT_VERSION: &str = "1.0.0";
pub const VALIDATION_RULE_PRESERVES_VERSION: &str = "seaglass.validation-rule-preserves.v1";
pub const VALIDATION_RULE_PRESERVES_KIND: &str = "validation-rule-collection";
pub const VALIDATION_RULE_PRESERVES_SCHEMA: &str =
    include_str!("../../../schemas/preserves/validation-rules.prs");

const REQUIRED_SCHEMA_TOKENS: &[&str] = &[
    "ValidationRuleExport",
    "ExportMetadata",
    "AdvancedValidationRule",
    "RuleCategory",
    "Severity",
    "ValidationExpression",
    "DataQualityRule",
    "CrossPipelineRule",
    "ExecutionContext",
];

/// Encode one already-constructed and validated rule collection as Preserves.
pub fn encode_validation_rule_export_preserves(
    rules: &ValidationRuleExport,
    limits: PreservesLimits,
) -> Result<CanonicalPreservesArtifact, ValidationRuleExportError> {
    validate_validation_rule_export(rules)?;
    let projection = serde_json::to_value(rules)
        .map_err(|error| ValidationRuleExportError::Serialization(error.to_string()))?;
    encode_json_preserves(&projection, validation_rule_profile(), limits)
        .map_err(|error| ValidationRuleExportError::Preserves(error.to_string()))
}

/// Decode Preserves rule interchange and run the existing Rust rule validator.
pub fn decode_validation_rule_export_preserves(
    input: &[u8],
    syntax: PreservesSyntax,
    limits: PreservesLimits,
) -> Result<ValidationRuleExport, ValidationRuleExportError> {
    let projection: serde_json::Value =
        decode_json_preserves(input, syntax, validation_rule_profile(), limits)
            .map_err(|error| ValidationRuleExportError::Preserves(error.to_string()))?;
    let rules = serde_json::from_value(projection)
        .map_err(|error| ValidationRuleExportError::Deserialization(error.to_string()))?;
    validate_validation_rule_export(&rules)?;
    Ok(rules)
}

/// Validate collection identity and delegate each rule to the Rust domain validator.
pub fn validate_validation_rule_export(
    export: &ValidationRuleExport,
) -> Result<(), ValidationRuleExportError> {
    if export.metadata.version != VALIDATION_RULE_EXPORT_VERSION {
        return Err(ValidationRuleExportError::VersionCompatibility(format!(
            "Export version {} not compatible with current version {}",
            export.metadata.version, VALIDATION_RULE_EXPORT_VERSION
        )));
    }
    if export.metadata.rule_count != export.rules.len() {
        return Err(ValidationRuleExportError::Validation(format!(
            "metadata rule_count {} does not match {} rules",
            export.metadata.rule_count,
            export.rules.len()
        )));
    }

    let mut ids = BTreeSet::new();
    let mut names = BTreeSet::new();
    for rule in &export.rules {
        validate_advanced_rule(rule)
            .map_err(|error| ValidationRuleExportError::Validation(error.to_string()))?;
        if !ids.insert(rule.id.as_str()) {
            return Err(ValidationRuleExportError::Validation(format!(
                "duplicate validation rule id {:?}",
                rule.id
            )));
        }
        if !names.insert(rule.name.as_str()) {
            return Err(ValidationRuleExportError::Validation(format!(
                "duplicate validation rule name {:?}",
                rule.name
            )));
        }
    }

    validate_rule_collections(export, &ids)?;
    validate_rule_dependencies(export, &ids)
}

pub fn validate_validation_rule_schema(schema: &str) -> Result<(), ValidationRuleExportError> {
    for token in REQUIRED_SCHEMA_TOKENS {
        if !schema.contains(token) {
            return Err(ValidationRuleExportError::Validation(format!(
                "validation-rule schema is missing Rust-owned token {token:?}"
            )));
        }
    }
    Ok(())
}

fn validate_rule_collections(
    export: &ValidationRuleExport,
    ids: &BTreeSet<&str>,
) -> Result<(), ValidationRuleExportError> {
    for (collection, rule_ids) in &export.collections {
        if collection.trim().is_empty() {
            return Err(ValidationRuleExportError::Validation(
                "validation rule collection name must not be empty".to_string(),
            ));
        }
        let mut members = BTreeSet::new();
        for rule_id in rule_ids {
            if !ids.contains(rule_id.as_str()) {
                return Err(ValidationRuleExportError::Validation(format!(
                    "collection {collection:?} references unknown rule id {rule_id:?}"
                )));
            }
            if !members.insert(rule_id.as_str()) {
                return Err(ValidationRuleExportError::Validation(format!(
                    "collection {collection:?} repeats rule id {rule_id:?}"
                )));
            }
        }
    }
    Ok(())
}

fn validate_rule_dependencies(
    export: &ValidationRuleExport,
    ids: &BTreeSet<&str>,
) -> Result<(), ValidationRuleExportError> {
    for (rule_id, dependencies) in &export.dependencies {
        if !ids.contains(rule_id.as_str()) {
            return Err(ValidationRuleExportError::Validation(format!(
                "dependencies reference unknown rule id {rule_id:?}"
            )));
        }
        for dependency in dependencies {
            if !ids.contains(dependency.as_str()) {
                return Err(ValidationRuleExportError::Validation(format!(
                    "rule {rule_id:?} references unknown dependency {dependency:?}"
                )));
            }
        }
    }
    Ok(())
}

const fn validation_rule_profile() -> PreservesProfile<'static> {
    PreservesProfile {
        schema_version: VALIDATION_RULE_PRESERVES_VERSION,
        kind: VALIDATION_RULE_PRESERVES_KIND,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rule_export::ExportMetadata;
    use chrono::{TimeZone, Utc};
    use seaglass_validation_core::advanced::{
        AdvancedValidationRule, ExecutionContext, RuleCategory, Severity, ValidationExpression,
        ValidationValue,
    };
    use std::collections::BTreeMap;

    const FIXED_YEAR: i32 = 2026;
    const FIXED_MONTH: u32 = 7;
    const FIXED_DAY: u32 = 19;
    const FIXED_HOUR: u32 = 12;
    const FIXED_MINUTE: u32 = 30;
    const FIXED_SECOND: u32 = 0;
    const OVERSIZED_INPUT_BYTES: usize = 64;
    const SMALL_INPUT_LIMIT: usize = 8;

    fn rule(id: &str, name: &str) -> AdvancedValidationRule {
        let timestamp = Utc
            .with_ymd_and_hms(
                FIXED_YEAR,
                FIXED_MONTH,
                FIXED_DAY,
                FIXED_HOUR,
                FIXED_MINUTE,
                FIXED_SECOND,
            )
            .single()
            .expect("fixed timestamp should be valid");
        AdvancedValidationRule {
            id: id.to_string(),
            name: name.to_string(),
            description: "positive fixture".to_string(),
            rule_type: RuleCategory::Custom,
            severity: Severity::Error,
            enabled: true,
            created_at: timestamp,
            updated_at: timestamp,
            author: Some("fixture".to_string()),
            tags: vec!["portable".to_string()],
            custom_expression: Some(ValidationExpression::Literal(ValidationValue::Boolean(
                true,
            ))),
            data_quality_rule: None,
            cross_pipeline_rule: None,
            applies_to_nodes: Vec::new(),
            applies_to_columns: Vec::new(),
            execution_context: ExecutionContext::PostExecution,
        }
    }

    fn export() -> ValidationRuleExport {
        let rules = vec![rule("rule-a", "Rule A")];
        ValidationRuleExport {
            metadata: ExportMetadata {
                version: VALIDATION_RULE_EXPORT_VERSION.to_string(),
                created_at: rules[0].created_at,
                seaglass_version: "fixture".to_string(),
                description: Some("fixed collection".to_string()),
                tags: vec!["portable".to_string()],
                source: Some("tests".to_string()),
                author: Some("fixture".to_string()),
                rule_count: rules.len(),
                rule_types: BTreeMap::from([("Custom".to_string(), rules.len())]),
                checksum: None,
            },
            rules,
            collections: BTreeMap::from([("primary".to_string(), vec!["rule-a".to_string()])]),
            dependencies: BTreeMap::new(),
        }
    }

    #[test]
    fn rule_collection_roundtrips_as_text_packed_and_existing_json() {
        let expected = export();
        let artifact =
            encode_validation_rule_export_preserves(&expected, PreservesLimits::default())
                .expect("valid collection should encode");
        let text = decode_validation_rule_export_preserves(
            artifact.text_projection.as_bytes(),
            PreservesSyntax::Text,
            PreservesLimits::default(),
        )
        .expect("text collection should decode");
        let packed = decode_validation_rule_export_preserves(
            &artifact.packed_bytes,
            PreservesSyntax::Packed,
            PreservesLimits::default(),
        )
        .expect("packed collection should decode");
        let json = serde_json::to_vec(&expected).expect("existing JSON should serialize");
        let from_json: ValidationRuleExport =
            serde_json::from_slice(&json).expect("existing JSON should deserialize");

        assert_eq!(
            serde_json::to_value(text).unwrap(),
            serde_json::to_value(&expected).unwrap()
        );
        assert_eq!(
            serde_json::to_value(packed).unwrap(),
            serde_json::to_value(&expected).unwrap()
        );
        assert_eq!(
            serde_json::to_value(from_json).unwrap(),
            serde_json::to_value(expected).unwrap()
        );
    }

    #[test]
    fn duplicate_ids_names_invalid_rules_and_versions_fail_closed() {
        let mut duplicate_id = export();
        duplicate_id.rules.push(rule("rule-a", "Rule B"));
        duplicate_id.metadata.rule_count = duplicate_id.rules.len();
        let mut duplicate_name = export();
        duplicate_name.rules.push(rule("rule-b", "Rule A"));
        duplicate_name.metadata.rule_count = duplicate_name.rules.len();
        let mut invalid_rule = export();
        invalid_rule.rules[0].custom_expression = None;
        let mut bad_version = export();
        bad_version.metadata.version = "9.0.0".to_string();

        assert!(validate_validation_rule_export(&duplicate_id).is_err());
        assert!(validate_validation_rule_export(&duplicate_name).is_err());
        assert!(validate_validation_rule_export(&invalid_rule).is_err());
        assert!(validate_validation_rule_export(&bad_version).is_err());
    }

    #[test]
    fn malformed_missing_wrong_enum_and_oversized_payloads_fail_closed() {
        let malformed = decode_validation_rule_export_preserves(
            b"<not-rules>",
            PreservesSyntax::Text,
            PreservesLimits::default(),
        );
        let mut missing = serde_json::to_value(export()).expect("fixture should project");
        missing.as_object_mut().unwrap().remove("rules");
        let missing = encode_preserves(
            &missing,
            validation_rule_profile(),
            PreservesLimits::default(),
        )
        .unwrap();
        let missing = decode_validation_rule_export_preserves(
            &missing.packed_bytes,
            PreservesSyntax::Packed,
            PreservesLimits::default(),
        );
        let mut missing_timestamp = serde_json::to_value(export()).expect("fixture should project");
        missing_timestamp["rules"][0]
            .as_object_mut()
            .unwrap()
            .remove("created_at");
        let missing_timestamp = encode_preserves(
            &missing_timestamp,
            validation_rule_profile(),
            PreservesLimits::default(),
        )
        .unwrap();
        let missing_timestamp = decode_validation_rule_export_preserves(
            &missing_timestamp.packed_bytes,
            PreservesSyntax::Packed,
            PreservesLimits::default(),
        );
        let mut missing_id = export();
        missing_id.rules[0].id.clear();
        let missing_id =
            encode_validation_rule_export_preserves(&missing_id, PreservesLimits::default());
        let mut wrong_enum = serde_json::to_value(export()).expect("fixture should project");
        wrong_enum["rules"][0]["severity"] = serde_json::json!("AmbientAuthority");
        let wrong_enum = encode_preserves(
            &wrong_enum,
            validation_rule_profile(),
            PreservesLimits::default(),
        )
        .unwrap();
        let wrong_enum = decode_validation_rule_export_preserves(
            &wrong_enum.packed_bytes,
            PreservesSyntax::Packed,
            PreservesLimits::default(),
        );
        let oversized = vec![b'x'; OVERSIZED_INPUT_BYTES];
        let oversized = decode_validation_rule_export_preserves(
            &oversized,
            PreservesSyntax::Packed,
            PreservesLimits {
                max_input_bytes: SMALL_INPUT_LIMIT,
                ..PreservesLimits::default()
            },
        );

        assert!(malformed.is_err());
        assert!(missing.is_err());
        assert!(missing_timestamp.is_err());
        assert!(missing_id.is_err());
        assert!(wrong_enum.is_err());
        assert!(oversized.is_err());
    }

    #[test]
    fn schema_conformance_check_has_positive_and_negative_fixtures() {
        validate_validation_rule_schema(VALIDATION_RULE_PRESERVES_SCHEMA)
            .expect("checked-in schema should cover selected types");
        let stale = VALIDATION_RULE_PRESERVES_SCHEMA.replace("RuleCategory", "StaleCategory");

        assert!(validate_validation_rule_schema(&stale).is_err());
    }

    #[test]
    fn collection_and_dependency_references_fail_closed() {
        let mut unknown_collection_member = export();
        unknown_collection_member
            .collections
            .insert("broken".to_string(), vec!["missing-rule".to_string()]);
        let mut unknown_dependency = export();
        unknown_dependency
            .dependencies
            .insert("rule-a".to_string(), vec!["missing-rule".to_string()]);

        assert!(validate_validation_rule_export(&unknown_collection_member).is_err());
        assert!(validate_validation_rule_export(&unknown_dependency).is_err());
    }
}
