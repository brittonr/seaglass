/// Convert a super::column_validation::ValidationIssue to an crate::advanced::AdvancedValidationRule with an explicit timestamp.
///
/// Functional core: pure conversion with caller-provided time.
pub fn issue_to_rule_at(
    issue: &super::column_validation::ValidationIssue,
    options: &IssueToRuleOptions,
    now: chrono::DateTime<chrono::Utc>,
) -> crate::advanced::AdvancedValidationRule {
    issue_to_rule_with_index(issue, 0, options, now)
}

/// Convert a super::column_validation::ValidationIssue to an crate::advanced::AdvancedValidationRule with index for unique ID
///
/// Functional core: pure function that accepts `now` instead of reading the clock.
pub fn issue_to_rule_with_index(
    issue: &super::column_validation::ValidationIssue,
    index: u32,
    options: &IssueToRuleOptions,
    now: chrono::DateTime<chrono::Utc>,
) -> crate::advanced::AdvancedValidationRule {
    debug_assert!(!issue.message.is_empty(), "Issue message cannot be empty");
    debug_assert!(
        options.additional_tags.iter().all(|tag| !tag.is_empty()),
        "Additional tags cannot be empty"
    );
    if let Some(author) = &options.author {
        debug_assert!(!author.is_empty(), "Author cannot be empty when present");
    }

    // Generate a unique rule ID
    let rule_id = generate_rule_id(issue, index, now);

    // Generate a human-readable name
    let name = generate_rule_name(issue, index);

    // Build tags from the issue context
    let mut tags = options.additional_tags.clone();
    tags.push(format!("severity:{:?}", issue.severity).to_lowercase());
    if let Some(col) = &issue.column {
        tags.push(format!("column:{col}"));
    }
    if let Some(node) = &issue.node_id {
        tags.push(format!("node:{node}"));
    }

    // Determine rule type based on issue characteristics
    let rule_type = determine_rule_type(issue);

    // Build the custom expression from the issue message
    let custom_expression = Some(build_expression_from_issue(issue));

    // Build data quality rule if applicable
    let data_quality_rule = build_data_quality_rule(issue);

    crate::advanced::AdvancedValidationRule {
        id: rule_id,
        name,
        description: issue.message.clone(),
        rule_type,
        severity: issue.severity,
        enabled: options.enabled_by_default,
        created_at: now,
        updated_at: now,
        author: options.author.clone(),
        tags,
        custom_expression,
        data_quality_rule,
        cross_pipeline_rule: None, // Not applicable for column validation
        applies_to_nodes: issue.node_id.iter().cloned().collect(),
        applies_to_columns: issue.affected_columns.clone(),
        execution_context: options
            .execution_context
            .clone()
            .unwrap_or(crate::advanced::ExecutionContext::PostNode),
    }
}

/// Generate a unique rule ID from an issue
///
/// Functional core: pure function that accepts `now` instead of reading the clock.
fn generate_rule_id(
    issue: &super::column_validation::ValidationIssue,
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
fn generate_rule_name(issue: &super::column_validation::ValidationIssue, index: u32) -> String {
    debug_assert!(!issue.message.is_empty(), "issue must have a message");
    debug_assert!(
        matches!(
            issue.severity,
            seaglass_ui_model::Severity::Critical
                | seaglass_ui_model::Severity::Error
                | seaglass_ui_model::Severity::Warning
                | seaglass_ui_model::Severity::Info
        ),
        "unknown severity variant"
    );

    let severity_prefix = match issue.severity {
        seaglass_ui_model::Severity::Critical => "Critical",
        seaglass_ui_model::Severity::Error => "Error",
        seaglass_ui_model::Severity::Warning => "Warning",
        seaglass_ui_model::Severity::Info => "Info",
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
fn determine_rule_type(
    issue: &super::column_validation::ValidationIssue,
) -> crate::advanced::RuleCategory {
    debug_assert!(!issue.message.is_empty(), "Issue message cannot be empty");
    debug_assert!(
        issue
            .affected_columns
            .iter()
            .all(|column| !column.is_empty()),
        "Affected columns cannot be empty"
    );

    let message_lower = issue.message.to_lowercase();

    // Check for data quality patterns
    if message_matches_data_quality_rule(&message_lower) {
        return crate::advanced::RuleCategory::DataQuality;
    }

    // Check for schema patterns
    if message_matches_schema_rule(&message_lower) {
        return crate::advanced::RuleCategory::Schema;
    }

    // Check for business logic patterns
    if message_matches_business_rule(&message_lower) {
        return crate::advanced::RuleCategory::BusinessLogic;
    }

    // Default to custom
    crate::advanced::RuleCategory::Custom
}
