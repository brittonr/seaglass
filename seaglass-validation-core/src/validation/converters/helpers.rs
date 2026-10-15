//! Rule conversion helpers.

pub(super) fn generate_rule_id(
    issue: &crate::validation::column_validation::ValidationIssue,
    index: u32,
    created_at: chrono::DateTime<chrono::Utc>,
) -> String {
    let base = if let Some(col) = &issue.column {
        format!("col-validation-{col}")
    } else if let Some(node) = &issue.node_id {
        format!("node-validation-{node}")
    } else {
        "validation".to_string()
    };

    format!(
        "{}-{}-{}",
        base,
        index,
        crate::time::unix_timestamp_millis(&created_at)
    )
}

/// Generate a human-readable name from an issue
pub(super) fn generate_rule_name(
    issue: &crate::validation::column_validation::ValidationIssue,
    index: u32,
) -> String {
    debug_assert!(
        !issue.message.is_empty(),
        "validation issue must have a message"
    );
    let severity_prefix = match issue.severity {
        seaglass_kernel::validation::Severity::Critical => "Critical",
        seaglass_kernel::validation::Severity::Error => "Error",
        seaglass_kernel::validation::Severity::Warning => "Warning",
        seaglass_kernel::validation::Severity::Info => "Info",
    };

    if let Some(col) = &issue.column {
        format!("{severity_prefix}: {col} Validation")
    } else if !issue.affected_columns.is_empty() {
        format!(
            "{}: {} Column(s) Validation",
            severity_prefix,
            issue.affected_columns.len()
        )
    } else {
        format!(
            "{}: Validation Rule {}",
            severity_prefix,
            index.saturating_add(1)
        )
    }
}

/// Determine the appropriate rule type based on issue characteristics
pub(super) fn determine_rule_type(
    issue: &crate::validation::column_validation::ValidationIssue,
) -> crate::definitions::RuleCategory {
    debug_assert!(
        !issue.message.trim().is_empty(),
        "issue message must not be empty"
    );
    debug_assert!(
        issue
            .affected_columns
            .iter()
            .all(|column| !column.trim().is_empty()),
        "affected column names must not be empty"
    );

    let message_lower = issue.message.to_lowercase();

    let has_null_keyword = message_lower.contains("null");
    let has_empty_keyword = message_lower.contains("empty");
    let has_missing_keyword = message_lower.contains("missing");
    let has_completeness_keyword = message_lower.contains("completeness");
    let is_data_quality_issue = [
        has_null_keyword,
        has_empty_keyword,
        has_missing_keyword,
        has_completeness_keyword,
    ]
    .into_iter()
    .any(|has_keyword| has_keyword);
    if is_data_quality_issue {
        return crate::definitions::RuleCategory::DataQuality;
    }

    let has_type_keyword = message_lower.contains("type");
    let has_schema_keyword = message_lower.contains("schema");
    let has_column_keyword = message_lower.contains("column");
    let has_format_keyword = message_lower.contains("format");
    let is_schema_issue = [
        has_type_keyword,
        has_schema_keyword,
        has_column_keyword,
        has_format_keyword,
    ]
    .into_iter()
    .any(|has_keyword| has_keyword);
    if is_schema_issue {
        return crate::definitions::RuleCategory::Schema;
    }

    let has_required_keyword = message_lower.contains("required");
    let has_invalid_keyword = message_lower.contains("invalid");
    let has_constraint_keyword = message_lower.contains("constraint");
    let has_violation_keyword = message_lower.contains("violation");
    let is_business_logic_issue = [
        has_required_keyword,
        has_invalid_keyword,
        has_constraint_keyword,
        has_violation_keyword,
    ]
    .into_iter()
    .any(|has_keyword| has_keyword);
    if is_business_logic_issue {
        return crate::definitions::RuleCategory::BusinessLogic;
    }

    // Default to custom
    crate::definitions::RuleCategory::Custom
}

/// Build a crate::definitions::ValidationExpression from an issue message
pub(super) fn build_expression_from_issue(
    issue: &crate::validation::column_validation::ValidationIssue,
) -> crate::definitions::ValidationExpression {
    // Create a simple expression that represents the validation condition
    // This is a simplified representation - the actual validation logic
    // would need to be parsed from the message or inferred

    if let Some(col) = &issue.column {
        // Create a column reference with a description
        crate::definitions::ValidationExpression::BinaryOp {
            left: Box::new(crate::definitions::ValidationExpression::Column(
                col.clone(),
            )),
            operator: "CHECK".to_string(),
            right: Box::new(crate::definitions::ValidationExpression::Literal(
                crate::definitions::ValidationValue::String(issue.message.clone()),
            )),
        }
    } else if !issue.affected_columns.is_empty() {
        // Create a function call representing validation of multiple columns
        crate::definitions::ValidationExpression::Function {
            name: "validate_columns".to_string(),
            args: issue
                .affected_columns
                .iter()
                .map(|c| crate::definitions::ValidationExpression::Column(c.clone()))
                .collect(),
        }
    } else {
        // Create a literal expression with the message
        crate::definitions::ValidationExpression::Literal(
            crate::definitions::ValidationValue::String(issue.message.clone()),
        )
    }
}

/// Build a crate::criteria::DataQualityRule if the issue relates to data quality
pub(super) fn build_data_quality_rule(
    issue: &crate::validation::column_validation::ValidationIssue,
) -> Option<crate::criteria::DataQualityRule> {
    debug_assert!(
        !issue.message.trim().is_empty(),
        "issue message must not be empty"
    );
    debug_assert!(
        issue
            .affected_columns
            .iter()
            .all(|column| !column.trim().is_empty()),
        "affected column names must not be empty"
    );
    if let Some(column) = &issue.column {
        debug_assert!(!column.trim().is_empty(), "issue column must not be empty");
    }

    // Only create data quality rule if we have a specific column
    let column = issue.column.clone()?;

    let message_lower = issue.message.to_lowercase();

    // Check for specific data quality patterns and create appropriate rules
    let mut rule = crate::criteria::DataQualityRule {
        column,
        min_completeness: None,
        max_null_rate: None,
        min_unique_rate: None,
        max_outlier_rate: None,
        value_range: None,
        allowed_values: None,
        pattern: None,
        statistical_bounds: None,
    };

    // Infer constraints from the message
    let has_null_keyword = message_lower.contains("null");
    let has_missing_keyword = message_lower.contains("missing");
    let should_reject_nulls = has_null_keyword || has_missing_keyword;
    if should_reject_nulls {
        rule.max_null_rate = Some(0.0); // No nulls allowed
    }

    let has_empty_keyword = message_lower.contains("empty");
    if has_empty_keyword {
        rule.min_completeness = Some(1.0); // 100% completeness required
    }

    // Only return the rule if we set at least one constraint
    let has_null_rate_constraint = rule.max_null_rate.is_some();
    let has_completeness_constraint = rule.min_completeness.is_some();
    let has_unique_rate_constraint = rule.min_unique_rate.is_some();
    let has_data_quality_constraint = [
        has_null_rate_constraint,
        has_completeness_constraint,
        has_unique_rate_constraint,
    ]
    .into_iter()
    .any(|has_constraint| has_constraint);
    if has_data_quality_constraint {
        Some(rule)
    } else {
        None
    }
}
