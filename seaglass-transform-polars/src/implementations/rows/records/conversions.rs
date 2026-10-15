pub fn valuemap_to_mapping_rule(
    column: String,
    mappings_json: &str,
    description: Option<String>,
) -> Result<MappingRule, MappingIoError> {
    let mappings: std::collections::HashMap<String, String> =
        serde_json::from_str(mappings_json)
            .map_err(|e| MappingIoError::Serialization(e.to_string()))?;

    Ok(MappingRule {
        name: format!("{column}_value_map"),
        description,
        column,
        mapping_type: "ValueMap".to_string(),
        mapping: MappingData::Simple(mappings),
        tags: vec![],
        examples: vec![],
    })
}

/// Functional core: Convert a ValueMapExpr transformation to a MappingRule
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::ambiguous_params, reason = "parameter roles are fixed by the compatibility contract and focused negative tests cover invalid role values"))]
pub fn valuemap_expr_to_mapping_rule(
    column: String,
    expression: String,
    description: Option<String>,
) -> Result<MappingRule, MappingIoError> {
    Ok(MappingRule {
        name: format!("{column}_expression_map"),
        description,
        column,
        mapping_type: "ValueMapExpr".to_string(),
        mapping: MappingData::Expression(expression),
        tags: vec![],
        examples: vec![],
    })
}

/// Functional core: Convert a MappingRule back to transformation parameters
pub fn mapping_rule_to_params(
    rule: &MappingRule,
) -> Result<std::collections::HashMap<String, String>, MappingIoError> {
    debug_assert!(!rule.name.trim().is_empty());
    debug_assert!(!rule.mapping_type.trim().is_empty());
    let mut params = std::collections::HashMap::new();

    match (rule.mapping_type.as_str(), &rule.mapping) {
        ("ValueMap", MappingData::Simple(mappings)) => {
            let json = serde_json::to_string(mappings)
                .map_err(|e| MappingIoError::Serialization(e.to_string()))?;
            params.insert("mappings".to_string(), json);
        }
        ("ValueMapExpr", MappingData::Expression(expr)) => {
            params.insert("expression".to_string(), expr.clone());
        }
        ("ValueMap", MappingData::Expression(_) | MappingData::Complex { .. })
        | ("ValueMapExpr", MappingData::Simple(_) | MappingData::Complex { .. })
        | (_, _) => {
            return Err(MappingIoError::InvalidFormat {
                expected: "ValueMap or ValueMapExpr".to_string(),
                actual: rule.mapping_type.clone(),
            });
        }
    }

    Ok(params)
}

pub mod collection_export_owner {
    pub use super::{
        build_transformations_from_mappings, format_import_result,
        generate_mapping_collection_nickel, generate_mapping_collection_nickel_at,
        transformation_to_mapping_rule,
    };
}
