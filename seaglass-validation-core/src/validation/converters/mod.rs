//! Conversion utilities for validation types
//!
//! Functional core: pure type conversions between validation domains.

mod helpers;

/// Options for converting crate::validation::column_validation::ValidationIssue to crate::criteria::AdvancedValidationRule
#[derive(Debug, Clone, Default)]
pub struct IssueToRuleOptions {
    /// Optional author name for generated rules
    pub author: Option<String>,
    /// Optional tags to add to all generated rules
    pub additional_tags: Vec<String>,
    /// Whether to enable generated rules by default
    pub enabled_by_default: bool,
    /// Execution context for generated rules
    pub execution_context: Option<crate::definitions::ExecutionContext>,
}

impl IssueToRuleOptions {
    /// Create new options with defaults
    pub fn new() -> Self {
        Self {
            author: Some("system".to_string()),
            additional_tags: vec![
                "auto-generated".to_string(),
                "column-validation".to_string(),
            ],
            enabled_by_default: true,
            execution_context: Some(crate::definitions::ExecutionContext::PostNode),
        }
    }

    /// Set the author
    pub fn with_author(mut self, author: impl Into<String>) -> Self {
        self.author = Some(author.into());
        self
    }

    /// Add additional tags
    pub fn with_tags(mut self, tags: Vec<String>) -> Self {
        self.additional_tags.extend(tags);
        self
    }

    /// Set whether rules are enabled by default
    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled_by_default = enabled;
        self
    }

    /// Set execution context
    pub fn with_execution_context(mut self, context: crate::definitions::ExecutionContext) -> Self {
        self.execution_context = Some(context);
        self
    }
}

/// Convert a crate::validation::column_validation::ValidationIssue to an crate::criteria::AdvancedValidationRule with an explicit timestamp.
///
/// Functional core: pure conversion with caller-provided time.
pub fn issue_to_rule_at(
    issue: &crate::validation::column_validation::ValidationIssue,
    options: &IssueToRuleOptions,
    now: chrono::DateTime<chrono::Utc>,
) -> crate::criteria::AdvancedValidationRule {
    issue_to_rule_with_index(issue, 0, options, now)
}

/// Convert a crate::validation::column_validation::ValidationIssue to an crate::criteria::AdvancedValidationRule with index for unique ID
///
/// Functional core: pure function that accepts `now` instead of reading the clock.
pub fn issue_to_rule_with_index(
    issue: &crate::validation::column_validation::ValidationIssue,
    index: u32,
    options: &IssueToRuleOptions,
    now: chrono::DateTime<chrono::Utc>,
) -> crate::criteria::AdvancedValidationRule {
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
    if let Some(node_id) = &issue.node_id {
        debug_assert!(
            !node_id.trim().is_empty(),
            "issue node ID must not be empty"
        );
    }
    if let Some(author) = &options.author {
        debug_assert!(!author.trim().is_empty(), "rule author must not be empty");
    }
    debug_assert!(
        options
            .additional_tags
            .iter()
            .all(|tag| !tag.trim().is_empty()),
        "additional tags must not be empty"
    );

    // Generate a unique rule ID
    let rule_id = helpers::generate_rule_id(issue, index, now);

    // Generate a human-readable name
    let name = helpers::generate_rule_name(issue, index);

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
    let rule_type = helpers::determine_rule_type(issue);

    // Build the custom expression from the issue message
    let custom_expression = Some(helpers::build_expression_from_issue(issue));

    // Build data quality rule if applicable
    let data_quality_rule = helpers::build_data_quality_rule(issue);

    crate::criteria::AdvancedValidationRule {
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
            .unwrap_or(crate::definitions::ExecutionContext::PostNode),
    }
}

/// Generate a unique rule ID from an issue
///
/// Functional core: pure function that accepts `now` instead of reading the clock.
/// Convert a validation result to rules with an explicit timestamp.
pub fn result_to_rules_at(
    result: &crate::validation::column_validation::ValidationResult,
    options: &IssueToRuleOptions,
    now: chrono::DateTime<chrono::Utc>,
) -> Vec<crate::criteria::AdvancedValidationRule> {
    result
        .issues
        .iter()
        .enumerate()
        .map(|(idx, issue)| issue_to_rule_with_index(issue, idx as u32, options, now))
        .collect()
}

/// Trait for converting validation types to advanced rules
pub trait ToAdvancedRule {
    /// Functional core: convert to an crate::criteria::AdvancedValidationRule with explicit timestamp. Pure -- no clock access.
    fn to_advanced_rule_at(
        &self,
        options: &IssueToRuleOptions,
        now: chrono::DateTime<chrono::Utc>,
    ) -> crate::criteria::AdvancedValidationRule;
}

impl ToAdvancedRule for crate::validation::column_validation::ValidationIssue {
    /// Functional core: pure conversion with explicit timestamp.
    fn to_advanced_rule_at(
        &self,
        options: &IssueToRuleOptions,
        now: chrono::DateTime<chrono::Utc>,
    ) -> crate::criteria::AdvancedValidationRule {
        issue_to_rule_with_index(self, 0, options, now)
    }
}

/// Trait for converting collections of validation types to rules
pub trait ToAdvancedRules {
    /// Functional core: convert to AdvancedValidationRules with explicit timestamp. Pure -- no clock access.
    fn to_advanced_rules_at(
        &self,
        options: &IssueToRuleOptions,
        now: chrono::DateTime<chrono::Utc>,
    ) -> Vec<crate::criteria::AdvancedValidationRule>;
}

impl ToAdvancedRules for crate::validation::column_validation::ValidationResult {
    /// Functional core: pure conversion with explicit timestamp.
    fn to_advanced_rules_at(
        &self,
        options: &IssueToRuleOptions,
        now: chrono::DateTime<chrono::Utc>,
    ) -> Vec<crate::criteria::AdvancedValidationRule> {
        self.issues
            .iter()
            .enumerate()
            .map(|(idx, issue)| issue_to_rule_with_index(issue, idx as u32, options, now))
            .collect()
    }
}

impl ToAdvancedRules for Vec<crate::validation::column_validation::ValidationIssue> {
    /// Functional core: pure conversion with explicit timestamp.
    fn to_advanced_rules_at(
        &self,
        options: &IssueToRuleOptions,
        now: chrono::DateTime<chrono::Utc>,
    ) -> Vec<crate::criteria::AdvancedValidationRule> {
        self.iter()
            .enumerate()
            .map(|(idx, issue)| issue_to_rule_with_index(issue, idx as u32, options, now))
            .collect()
    }
}
