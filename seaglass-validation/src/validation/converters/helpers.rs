fn message_matches_data_quality_rule(message_lower: &str) -> bool {
    if message_lower.contains("null") {
        return true;
    }
    if message_lower.contains("empty") {
        return true;
    }
    if message_lower.contains("missing") {
        return true;
    }
    if message_lower.contains("completeness") {
        return true;
    }
    false
}

fn message_matches_schema_rule(message_lower: &str) -> bool {
    if message_lower.contains("type") {
        return true;
    }
    if message_lower.contains("schema") {
        return true;
    }
    if message_lower.contains("column") {
        return true;
    }
    if message_lower.contains("format") {
        return true;
    }
    false
}

fn message_matches_business_rule(message_lower: &str) -> bool {
    if message_lower.contains("required") {
        return true;
    }
    if message_lower.contains("invalid") {
        return true;
    }
    if message_lower.contains("constraint") {
        return true;
    }
    if message_lower.contains("violation") {
        return true;
    }
    false
}

/// Build a crate::advanced::ValidationExpression from an issue message
fn build_expression_from_issue(
    issue: &super::column_validation::ValidationIssue,
) -> crate::advanced::ValidationExpression {
    debug_assert!(!issue.message.is_empty(), "Issue message cannot be empty");
    debug_assert!(
        issue
            .affected_columns
            .iter()
            .all(|column| !column.is_empty()),
        "Affected columns cannot be empty"
    );

    // Create a simple expression that represents the validation condition
    // This is a simplified representation - the actual validation logic
    // would need to be parsed from the message or inferred

    if let Some(col) = &issue.column {
        // Create a column reference with a description
        crate::advanced::ValidationExpression::BinaryOp {
            left: Box::new(crate::advanced::ValidationExpression::Column(col.clone())),
            operator: "CHECK".to_string(),
            right: Box::new(crate::advanced::ValidationExpression::Literal(
                crate::advanced::ValidationValue::String(issue.message.clone()),
            )),
        }
    } else if !issue.affected_columns.is_empty() {
        // Create a function call representing validation of multiple columns
        crate::advanced::ValidationExpression::Function {
            name: "validate_columns".to_string(),
            args: issue
                .affected_columns
                .iter()
                .map(|c| crate::advanced::ValidationExpression::Column(c.clone()))
                .collect(),
        }
    } else {
        // Create a literal expression with the message
        crate::advanced::ValidationExpression::Literal(crate::advanced::ValidationValue::String(
            issue.message.clone(),
        ))
    }
}

/// Build a crate::advanced::DataQualityRule if the issue relates to data quality
fn build_data_quality_rule(
    issue: &super::column_validation::ValidationIssue,
) -> Option<crate::advanced::DataQualityRule> {
    debug_assert!(!issue.message.is_empty(), "Issue message cannot be empty");
    debug_assert!(
        issue
            .affected_columns
            .iter()
            .all(|column| !column.is_empty()),
        "Affected columns cannot be empty"
    );

    // Only create data quality rule if we have a specific column
    let column = issue.column.clone()?;

    let message_lower = issue.message.to_lowercase();

    // Check for specific data quality patterns and create appropriate rules
    let mut rule = crate::advanced::DataQualityRule {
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
    if message_lower.contains("null") {
        rule.max_null_rate = Some(0.0); // No nulls allowed
    } else if message_lower.contains("missing") {
        rule.max_null_rate = Some(0.0); // No nulls allowed
    }

    if message_lower.contains("empty") {
        rule.min_completeness = Some(1.0); // 100% completeness required
    }

    // Only return the rule if we set at least one constraint
    if rule.max_null_rate.is_some() {
        return Some(rule);
    }
    if rule.min_completeness.is_some() {
        return Some(rule);
    }
    if rule.min_unique_rate.is_some() {
        return Some(rule);
    }
    None
}
