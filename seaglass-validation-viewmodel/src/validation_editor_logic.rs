//! Pure functions for validation rule list manipulation.
//!
//! Functional core: no I/O, no side effects, easy to test.

use crate::numeric_casts::usize_to_u64;
use crate::validation_editor_models::{ValidationRule, ValidationRuleDef};
use seaglass_ui_model::Severity;
use seaglass_validation_core::advanced::{
    AdvancedValidationRule, ExecutionContext, RuleCategory as AdvancedRuleCategory,
};

/// Remove a rule by ID from the rules list.
/// Returns the updated list and whether the rule was found.
/// Pure function: no I/O, no side effects.
pub fn remove_rule_by_id(rules: &[ValidationRule], rule_id: &str) -> (Vec<ValidationRule>, bool) {
    let mut result = rules.to_vec();
    if let Some(pos) = result.iter().position(|r| r.id == rule_id) {
        result.remove(pos);
        (result, true)
    } else {
        (result, false)
    }
}

/// Insert or update a rule in the rules list.
/// If a rule with the same ID exists, it is replaced; otherwise the rule is appended.
/// Pure function: no I/O, no side effects.
pub fn upsert_rule(rules: &[ValidationRule], rule: ValidationRule) -> Vec<ValidationRule> {
    let mut result = rules.to_vec();
    if let Some(pos) = result.iter().position(|r| r.id == rule.id) {
        result[pos] = rule;
    } else {
        result.push(rule);
    }
    result
}

/// Merge imported rules into existing rules.
/// New rules are appended to the existing list.
/// Pure function: no I/O, no side effects.
pub fn merge_imported_rules(
    existing: &[ValidationRule],
    new_rules: Vec<ValidationRule>,
) -> Vec<ValidationRule> {
    let mut result = existing.to_vec();
    result.extend(new_rules);
    result
}

/// Generate a default error message for a validation rule type.
pub fn generate_default_message(column: &str, rule_type: &ValidationRuleDef) -> String {
    match rule_type {
        ValidationRuleDef::Range { min, max } => match (min, max) {
            (Some(min), Some(max)) => format!("{column} must be between {min} and {max}"),
            (Some(min), None) => format!("{column} must be at least {min}"),
            (None, Some(max)) => format!("{column} must be at most {max}"),
            (None, None) => format!("{column} must have a value"),
        },
        ValidationRuleDef::Pattern { .. } => {
            format!("{column} does not match the required pattern")
        }
        ValidationRuleDef::Required => format!("{column} is required"),
        ValidationRuleDef::Unique => format!("{column} must be unique"),
        ValidationRuleDef::Custom { .. } => format!("{column} validation failed"),
    }
}

/// Parse form string values into a ValidationRuleDef.
///
/// `rule_type_str` is one of: "range", "pattern", "required", "unique", "custom".
pub fn parse_rule_type_from_form(
    rule_type_str: &str,
    min_value: &str,
    max_value: &str,
    pattern: &str,
    custom_expression: &str,
) -> ValidationRuleDef {
    match rule_type_str {
        "range" => {
            let min = min_value.parse::<f64>().ok();
            let max = max_value.parse::<f64>().ok();
            ValidationRuleDef::Range { min, max }
        }
        "pattern" => ValidationRuleDef::Pattern {
            regex: pattern.to_string(),
        },
        "required" => ValidationRuleDef::Required,
        "unique" => ValidationRuleDef::Unique,
        "custom" => ValidationRuleDef::Custom {
            expression: custom_expression.to_string(),
        },
        _ => ValidationRuleDef::Required,
    }
}

/// Count unsaved changes between current and last-applied rule sets.
/// Counts additions, deletions, and modifications.
/// Pure function: no I/O, no side effects.
pub fn count_unsaved_changes(
    current_rules: &[ValidationRule],
    last_applied_rules: &[ValidationRule],
) -> u64 {
    use std::collections::HashSet;

    let current_ids: HashSet<_> = current_rules.iter().map(|r| &r.id).collect();
    let last_ids: HashSet<_> = last_applied_rules.iter().map(|r| &r.id).collect();

    let added = current_ids.difference(&last_ids).count();
    let deleted = last_ids.difference(&current_ids).count();
    let modified = current_rules
        .iter()
        .filter(|current| {
            last_applied_rules
                .iter()
                .find(|last| last.id == current.id)
                .is_some_and(|last| last != *current)
        })
        .count();

    usize_to_u64(
        added + deleted + modified,
        "unsaved validation change count",
    )
}

/// Build a validation rules export structure.
/// Pure function: constructs the export data from parts.
pub fn build_rules_export(
    rules: Vec<ValidationRule>,
    exported_at: String,
    node_name: Option<String>,
) -> crate::validation_editor_models::ValidationRulesExport {
    crate::validation_editor_models::ValidationRulesExport {
        version: "1.0".to_string(),
        exported_at,
        node_name,
        rules,
    }
}

/// Format an export filename from node name and timestamp.
/// Pure function: no I/O, no side effects.
pub fn format_export_filename(node_name: &str, timestamp: &str) -> String {
    format!("validation_rules_{node_name}_{timestamp}.json")
}

// =========================================================================
// Advanced validation rule functions (extracted from editor service)
// =========================================================================

/// Template for creating new validation rules
#[derive(Debug, Clone)]
pub struct RuleTemplate {
    pub name: String,
    pub description: String,
    pub rule_type: AdvancedRuleCategory,
    pub default_expression: String,
}

/// Changes to apply when cloning or modifying a rule
#[derive(Debug, Default)]
pub struct RuleChanges {
    pub name: Option<String>,
    pub description: Option<String>,
    pub expression: Option<String>,
    pub severity: Option<Severity>,
}

/// Functional core: build a rule from template with explicit ID and timestamps.
pub fn build_rule_from_template(
    rule_id: String,
    rule_type: AdvancedRuleCategory,
    name: String,
    description: String,
    created_at: chrono::DateTime<chrono::Utc>,
) -> AdvancedValidationRule {
    AdvancedValidationRule {
        id: rule_id,
        name,
        description,
        rule_type,
        severity: Severity::Error,
        enabled: true,
        created_at,
        updated_at: created_at,
        author: None,
        tags: vec![],
        custom_expression: None,
        data_quality_rule: None,
        cross_pipeline_rule: None,
        applies_to_nodes: vec![],
        applies_to_columns: vec![],
        execution_context: ExecutionContext::PostExecution,
    }
}

/// Validate a rule configuration
/// Pure function: returns error as String for portability
pub fn validate_rule(rule: &AdvancedValidationRule) -> Result<(), String> {
    if rule.name.is_empty() {
        return Err("Rule name cannot be empty".to_string());
    }

    if rule.custom_expression.is_none()
        && rule.data_quality_rule.is_none()
        && rule.cross_pipeline_rule.is_none()
    {
        return Err("Rule must have at least one validation configuration".to_string());
    }

    // Add more validation logic as needed
    Ok(())
}

/// Get available rule templates
/// Pure function: returns static data
pub fn get_rule_templates() -> Vec<RuleTemplate> {
    vec![
        RuleTemplate {
            name: "Data Quality Check".to_string(),
            description: "Check for null values, duplicates, and data consistency".to_string(),
            rule_type: AdvancedRuleCategory::DataQuality,
            default_expression: "column IS NOT NULL".to_string(),
        },
        RuleTemplate {
            name: "Business Rule".to_string(),
            description: "Validate business logic and constraints".to_string(),
            rule_type: AdvancedRuleCategory::BusinessLogic,
            default_expression: "amount > 0".to_string(),
        },
        RuleTemplate {
            name: "Schema Validation".to_string(),
            description: "Validate data types and schema constraints".to_string(),
            rule_type: AdvancedRuleCategory::Schema,
            default_expression: "typeof(column) = 'integer'".to_string(),
        },
    ]
}

/// Clone a rule with modifications
/// Pure function: no validation call; let caller validate separately
pub fn clone_rule_with_changes(
    original: &AdvancedValidationRule,
    changes: RuleChanges,
) -> AdvancedValidationRule {
    let mut cloned = original.clone();

    if let Some(name) = changes.name {
        cloned.name = name;
    }
    if let Some(description) = changes.description {
        cloned.description = description;
    }
    if let Some(_expression) = changes.expression {
        // Would need to parse and set custom_expression
        // cloned.custom_expression = Some(parsed_expression);
    }
    if let Some(severity) = changes.severity {
        cloned.severity = severity;
    }

    cloned
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_rule(id: &str, label: &str) -> ValidationRule {
        ValidationRule {
            id: id.to_string(),
            column: "col".to_string(),
            condition: label.to_string(),
            error_message: "msg".to_string(),
            rule_type: ValidationRuleDef::Required,
        }
    }

    #[test]
    fn remove_rule_found() {
        let rules = vec![make_rule("a", "Rule A"), make_rule("b", "Rule B")];
        let (result, found) = remove_rule_by_id(&rules, "a");
        assert!(found);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].id, "b");
    }

    #[test]
    fn remove_rule_not_found() {
        let rules = vec![make_rule("a", "Rule A")];
        let (result, found) = remove_rule_by_id(&rules, "z");
        assert!(!found);
        assert_eq!(result.len(), 1);
    }

    #[test]
    fn upsert_rule_insert() {
        let rules = vec![make_rule("a", "Rule A")];
        let new_rule = make_rule("b", "Rule B");
        let result = upsert_rule(&rules, new_rule);
        assert_eq!(result.len(), 2);
    }

    #[test]
    fn upsert_rule_update() {
        let rules = vec![make_rule("a", "Old Name")];
        let updated = make_rule("a", "New Name");
        let result = upsert_rule(&rules, updated);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].condition, "New Name");
    }

    #[test]
    fn merge_imported_rules_appends() {
        let existing = vec![make_rule("a", "A")];
        let new_rules = vec![make_rule("b", "B"), make_rule("c", "C")];
        let result = merge_imported_rules(&existing, new_rules);
        assert_eq!(result.len(), 3);
    }

    #[test]
    fn default_message_range_both() {
        let rule_type = ValidationRuleDef::Range {
            min: Some(0.0),
            max: Some(100.0),
        };
        let msg = generate_default_message("age", &rule_type);
        assert!(msg.contains("between"));
    }

    #[test]
    fn default_message_required() {
        let msg = generate_default_message("name", &ValidationRuleDef::Required);
        assert!(msg.contains("required"));
    }

    #[test]
    fn default_message_unique() {
        let msg = generate_default_message("id", &ValidationRuleDef::Unique);
        assert!(msg.contains("unique"));
    }

    #[test]
    fn parse_rule_type_range() {
        let rule = parse_rule_type_from_form("range", "10", "20", "", "");
        match rule {
            ValidationRuleDef::Range { min, max } => {
                assert_eq!(min, Some(10.0));
                assert_eq!(max, Some(20.0));
            }
            _ => panic!("expected Range"),
        }
    }

    #[test]
    fn parse_rule_type_range_invalid_numbers() {
        let rule = parse_rule_type_from_form("range", "abc", "xyz", "", "");
        match rule {
            ValidationRuleDef::Range { min, max } => {
                assert!(min.is_none());
                assert!(max.is_none());
            }
            _ => panic!("expected Range"),
        }
    }

    #[test]
    fn parse_rule_type_pattern() {
        let rule = parse_rule_type_from_form("pattern", "", "", "^[A-Z]", "");
        match rule {
            ValidationRuleDef::Pattern { regex } => assert_eq!(regex, "^[A-Z]"),
            _ => panic!("expected Pattern"),
        }
    }

    #[test]
    fn parse_rule_type_unknown_defaults_to_required() {
        let rule = parse_rule_type_from_form("nonsense", "", "", "", "");
        assert!(matches!(rule, ValidationRuleDef::Required));
    }

    #[test]
    fn count_unsaved_no_changes() {
        let rules = vec![make_rule("a", "A")];
        assert_eq!(count_unsaved_changes(&rules, &rules), 0);
    }

    #[test]
    fn count_unsaved_addition() {
        let old = vec![make_rule("a", "A")];
        let new = vec![make_rule("a", "A"), make_rule("b", "B")];
        assert_eq!(count_unsaved_changes(&new, &old), 1);
    }

    #[test]
    fn count_unsaved_deletion() {
        let old = vec![make_rule("a", "A"), make_rule("b", "B")];
        let new = vec![make_rule("a", "A")];
        assert_eq!(count_unsaved_changes(&new, &old), 1);
    }

    #[test]
    fn count_unsaved_modification() {
        let old = vec![make_rule("a", "Old Name")];
        let new = vec![make_rule("a", "New Name")];
        assert_eq!(count_unsaved_changes(&new, &old), 1);
    }

    #[test]
    fn format_export_filename_format() {
        let name = format_export_filename("my_node", "2024-01-01");
        assert_eq!(name, "validation_rules_my_node_2024-01-01.json");
    }

    #[test]
    fn build_rules_export_structure() {
        let export = build_rules_export(
            vec![make_rule("a", "A")],
            "2024-01-01T00:00:00Z".to_string(),
            Some("node1".to_string()),
        );
        assert_eq!(export.version, "1.0");
        assert_eq!(export.rules.len(), 1);
        assert_eq!(export.node_name, Some("node1".to_string()));
    }

    fn fixed_timestamp() -> chrono::DateTime<chrono::Utc> {
        chrono::DateTime::parse_from_rfc3339("2026-04-10T00:00:00Z")
            .unwrap()
            .with_timezone(&chrono::Utc)
    }

    #[test]
    fn get_rule_templates_not_empty() {
        let templates = get_rule_templates();
        assert!(templates.len() >= 3);
    }

    #[test]
    fn validate_rule_empty_name() {
        let rule = build_rule_from_template(
            "id".to_string(),
            AdvancedRuleCategory::DataQuality,
            "".to_string(),
            "desc".to_string(),
            fixed_timestamp(),
        );
        assert!(validate_rule(&rule).is_err());
    }

    #[test]
    fn validate_rule_no_config() {
        let rule = build_rule_from_template(
            "id".to_string(),
            AdvancedRuleCategory::DataQuality,
            "test".to_string(),
            "desc".to_string(),
            fixed_timestamp(),
        );
        assert!(validate_rule(&rule).is_err());
    }

    #[test]
    fn clone_rule_with_name_change() {
        let rule = build_rule_from_template(
            "id".to_string(),
            AdvancedRuleCategory::DataQuality,
            "original".to_string(),
            "desc".to_string(),
            fixed_timestamp(),
        );
        let cloned = clone_rule_with_changes(
            &rule,
            RuleChanges {
                name: Some("modified".to_string()),
                ..Default::default()
            },
        );
        assert_eq!(cloned.name, "modified");
        assert_eq!(cloned.description, "desc");
    }

    #[test]
    fn clone_rule_with_severity_change() {
        let rule = build_rule_from_template(
            "id".to_string(),
            AdvancedRuleCategory::Schema,
            "test".to_string(),
            "desc".to_string(),
            fixed_timestamp(),
        );
        let cloned = clone_rule_with_changes(
            &rule,
            RuleChanges {
                severity: Some(Severity::Warning),
                ..Default::default()
            },
        );
        assert_eq!(cloned.severity, Severity::Warning);
    }
}
