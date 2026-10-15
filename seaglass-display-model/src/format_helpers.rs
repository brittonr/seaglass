//! Pure formatting helper functions for UI display
//!
//! Functional core: Pure formatting logic extracted from UI components.
//! No framework dependencies — testable business logic.

use seaglass_constants::ui_constants;
use seaglass_validation_viewmodel::validation_editor_models::ValidationRuleDef;
use std::collections::{BTreeMap, HashMap};

/// Format timestamp for display in HH:MM:SS format
pub fn format_timestamp(timestamp: &chrono::DateTime<chrono::Utc>) -> String {
    timestamp.format("%H:%M:%S").to_string()
}

/// Format bytes into human-readable string (B, KB, MB)
pub fn format_bytes(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{} B", bytes)
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

/// Format a parameter name into a human-readable label.
/// Converts "snake_case" to "Title Case".
pub fn format_label(name: &str) -> String {
    name.split('_')
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                None => String::new(),
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Format parameters as a readable string for display.
pub fn format_params(params: &HashMap<String, String>) -> String {
    let mut entries: Vec<_> = params.iter().collect();
    entries.sort_unstable_by_key(|(left, _)| *left);
    entries
        .into_iter()
        .map(|(k, v)| format!("{k}: {v}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Format a condition string from column and rule type
pub fn format_condition(column: &str, rule_type: &ValidationRuleDef) -> String {
    match rule_type {
        ValidationRuleDef::Range { min, max } => match (min, max) {
            (Some(min), Some(max)) => format!("{column} >= {min} AND {column} <= {max}"),
            (Some(min), None) => format!("{column} >= {min}"),
            (None, Some(max)) => format!("{column} <= {max}"),
            (None, None) => format!("{column} IS NOT NULL"),
        },
        ValidationRuleDef::Pattern { regex } => {
            format!("{column} MATCHES '{regex}'")
        }
        ValidationRuleDef::Required => {
            format!("{column} IS NOT NULL")
        }
        ValidationRuleDef::Unique => {
            format!("COUNT(DISTINCT {column}) = COUNT({column})")
        }
        ValidationRuleDef::Custom { expression } => expression.clone(),
    }
}

/// Format group-by values for compact display
pub fn format_group_values(values: &HashMap<String, String>) -> String {
    if values.is_empty() {
        return "All Rows".to_string();
    }

    // Show only first 2 values for compact display
    let mut entries: Vec<_> = values.iter().collect();
    entries.sort_unstable_by_key(|(left, _)| *left);

    let parts: Vec<_> = entries
        .into_iter()
        .take(ui_constants::MAX_GROUP_VALUES_COMPACT)
        .map(|(k, v)| format!("{k}={v}"))
        .collect();

    if values.len() > ui_constants::MAX_GROUP_VALUES_COMPACT {
        format!(
            "{} (+{})",
            parts.join(", "),
            values
                .len()
                .saturating_sub(ui_constants::MAX_GROUP_VALUES_COMPACT)
        )
    } else {
        parts.join(", ")
    }
}

/// Serialize a column mapping to a pretty-printed JSON object string.
///
/// Filters out entries where the key or value is empty.
/// Returns `"{}"` for empty input.
pub fn serialize_column_mapping(mappings: &[(String, String)]) -> String {
    let mut entries: Vec<_> = mappings
        .iter()
        .filter(|(from, to)| !from.is_empty() && !to.is_empty())
        .collect();
    entries.sort_unstable_by_key(|(from, _)| from.as_str());

    let json_obj: serde_json::Map<String, serde_json::Value> = entries
        .into_iter()
        .map(|(from, to)| (from.clone(), serde_json::Value::String(to.clone())))
        .collect();

    serde_json::to_string_pretty(&json_obj).unwrap_or_else(|_| "{}".to_string())
}

/// Parse a JSON object string into column mappings.
///
/// Returns `None` for empty/invalid input. Values that aren't strings
/// are converted to empty strings.
pub fn parse_column_mapping(json: &str) -> Option<Vec<(String, String)>> {
    if json.is_empty() {
        return None;
    }

    serde_json::from_str::<BTreeMap<String, serde_json::Value>>(json)
        .ok()
        .map(|map| {
            map.into_iter()
                .map(|(k, v)| (k, v.as_str().unwrap_or("").to_string()))
                .collect()
        })
}

/// Explicit owner exports for pure formatting decisions.
///
/// The parent `format_helpers` module remains the compatibility surface. New
/// internal callers that need to name formatting as its own display feature can
/// import through this owner module.
pub mod formatting_owner {
    pub use super::{
        format_bytes, format_condition, format_group_values, format_label, format_params,
        format_timestamp, parse_column_mapping, serialize_column_mapping,
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn format_bytes_small() {
        assert_eq!(format_bytes(500), "500 B");
    }

    #[test]
    fn format_bytes_kilobytes() {
        assert_eq!(format_bytes(2048), "2.0 KB");
    }

    #[test]
    fn format_bytes_megabytes() {
        assert_eq!(format_bytes(5 * 1024 * 1024), "5.0 MB");
    }

    #[test]
    fn format_bytes_zero() {
        assert_eq!(format_bytes(0), "0 B");
    }

    #[test]
    fn format_label_snake_case() {
        assert_eq!(format_label("hello_world"), "Hello World");
    }

    #[test]
    fn format_label_single_word() {
        assert_eq!(format_label("name"), "Name");
    }

    #[test]
    fn format_label_empty() {
        assert_eq!(format_label(""), "");
    }

    #[test]
    fn format_label_multi_underscore() {
        assert_eq!(format_label("my_big_field_name"), "My Big Field Name");
    }

    #[test]
    fn format_params_empty() {
        let params = HashMap::new();
        assert_eq!(format_params(&params), "");
    }

    #[test]
    fn format_params_single() {
        let mut params = HashMap::new();
        params.insert("key".to_string(), "value".to_string());
        assert_eq!(format_params(&params), "key: value");
    }

    #[test]
    fn format_condition_range_both() {
        let rule = ValidationRuleDef::Range {
            min: Some(0.0),
            max: Some(100.0),
        };
        assert_eq!(format_condition("age", &rule), "age >= 0 AND age <= 100");
    }

    #[test]
    fn format_condition_range_min_only() {
        let rule = ValidationRuleDef::Range {
            min: Some(18.0),
            max: None,
        };
        assert_eq!(format_condition("age", &rule), "age >= 18");
    }

    #[test]
    fn format_condition_range_max_only() {
        let rule = ValidationRuleDef::Range {
            min: None,
            max: Some(65.0),
        };
        assert_eq!(format_condition("age", &rule), "age <= 65");
    }

    #[test]
    fn format_condition_required() {
        assert_eq!(
            format_condition("name", &ValidationRuleDef::Required),
            "name IS NOT NULL"
        );
    }

    #[test]
    fn format_condition_unique() {
        assert_eq!(
            format_condition("id", &ValidationRuleDef::Unique),
            "COUNT(DISTINCT id) = COUNT(id)"
        );
    }

    #[test]
    fn format_condition_pattern() {
        let rule = ValidationRuleDef::Pattern {
            regex: "^[A-Z]".to_string(),
        };
        assert_eq!(format_condition("code", &rule), "code MATCHES '^[A-Z]'");
    }

    #[test]
    fn format_condition_custom() {
        let rule = ValidationRuleDef::Custom {
            expression: "x > y + 1".to_string(),
        };
        assert_eq!(format_condition("_", &rule), "x > y + 1");
    }

    #[test]
    fn serialize_column_mapping_roundtrip() {
        let mappings = vec![
            ("old_name".to_string(), "new_name".to_string()),
            ("col_a".to_string(), "col_b".to_string()),
        ];
        let json = serialize_column_mapping(&mappings);
        let parsed = parse_column_mapping(&json).unwrap();
        assert_eq!(parsed.len(), 2);
        assert!(parsed.contains(&("old_name".to_string(), "new_name".to_string())));
    }

    #[test]
    fn serialize_column_mapping_sorts_keys_alphabetically() {
        let mappings = vec![
            ("zeta".to_string(), "last".to_string()),
            ("".to_string(), "ignored".to_string()),
            ("middle".to_string(), "mid".to_string()),
            ("empty_target".to_string(), "".to_string()),
            ("alpha".to_string(), "first".to_string()),
        ];

        let json = serialize_column_mapping(&mappings);

        assert_eq!(
            json,
            "{\n  \"alpha\": \"first\",\n  \"middle\": \"mid\",\n  \"zeta\": \"last\"\n}"
        );
    }

    #[test]
    fn serialize_column_mapping_filters_empty() {
        let mappings = vec![
            ("".to_string(), "value".to_string()),
            ("key".to_string(), "".to_string()),
            ("a".to_string(), "b".to_string()),
        ];
        let json = serialize_column_mapping(&mappings);
        let parsed = parse_column_mapping(&json).unwrap();
        assert_eq!(parsed.len(), 1);
    }

    #[test]
    fn parse_column_mapping_empty_string() {
        assert!(parse_column_mapping("").is_none());
    }

    #[test]
    fn parse_column_mapping_invalid_json() {
        assert!(parse_column_mapping("not json").is_none());
    }

    #[test]
    fn parse_column_mapping_sorts_keys_alphabetically() {
        let parsed =
            parse_column_mapping(r#"{"zeta":"last","alpha":"first","middle":"mid"}"#).unwrap();

        assert_eq!(
            parsed,
            vec![
                ("alpha".to_string(), "first".to_string()),
                ("middle".to_string(), "mid".to_string()),
                ("zeta".to_string(), "last".to_string()),
            ]
        );
    }

    #[test]
    fn format_group_values_empty() {
        let values = HashMap::new();
        assert_eq!(format_group_values(&values), "All Rows");
    }

    #[test]
    fn format_group_values_single() {
        let mut values = HashMap::new();
        values.insert("dept".to_string(), "Sales".to_string());
        let result = format_group_values(&values);
        assert!(result.contains("dept=Sales"));
    }

    #[test]
    fn formatting_owner_preserves_label_and_mapping_compatibility() {
        let mappings = vec![
            ("old_name".to_string(), "new_name".to_string()),
            ("alpha".to_string(), "first".to_string()),
        ];
        let compatibility_json = serialize_column_mapping(&mappings);
        let owner_json = formatting_owner::serialize_column_mapping(&mappings);

        assert_eq!(formatting_owner::format_label("hello_world"), "Hello World");
        assert_eq!(owner_json, compatibility_json);
        assert_eq!(
            formatting_owner::parse_column_mapping(&owner_json).unwrap(),
            parse_column_mapping(&compatibility_json).unwrap()
        );
    }

    #[test]
    fn formatting_owner_rejects_empty_and_malformed_mapping_facts() {
        assert!(formatting_owner::parse_column_mapping("").is_none());
        assert!(formatting_owner::parse_column_mapping("not json").is_none());
    }
}
