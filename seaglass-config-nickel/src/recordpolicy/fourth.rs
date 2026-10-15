#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "aggregate test oracle checks the complete validation result"))]
    fn valid_mapping_has_no_semantic_violations() {
        let value = serde_json::json!({
            "mappings": [
                {
                    "source_field": "FullName",
                    "target_field": "first_name",
                    "transformation_type": "Split",
                    "params": { "delimiter": " ", "index": "0" }
                },
                {
                    "source_field": "Email",
                    "target_field": "email",
                    "transformation_type": "LowerCase"
                }
            ],
            "validation": {
                "validation_rules": [
                    { "field": "email", "rule": "regex", "pattern": ".*@.*" }
                ]
            }
        });

        let validation = validate_mapping_contract_value(&value);

        assert_eq!(validation.violations, Vec::new());
    }

    #[test]
    fn invalid_mapping_reports_semantic_violations() {
        let value = serde_json::json!({
            "mappings": [
                {
                    "source_field": "Name",
                    "target_field": "target",
                    "transformation_type": "Split",
                    "params": { "delimiter": " " },
                    "where_clause": "   "
                },
                {
                    "source_field": "Other",
                    "target_field": "target",
                    "transformation_type": "RenameColumn",
                    "params": { "delimiter": " " }
                }
            ],
            "validation": {
                "validation_rules": [
                    { "field": "missing", "rule": "regex" }
                ]
            }
        });

        let validation = validate_mapping_contract_value(&value);
        let message = format_mapping_contract_violations(&validation.violations);

        assert!(message.contains("missing required param"));
        assert!(message.contains("duplicates target field"));
        assert!(message.contains("non-empty where clause"));
        assert!(message.contains("unexpected param"));
        assert!(message.contains("absent target field"));
        assert!(message.contains("missing regex pattern"));
    }
}
