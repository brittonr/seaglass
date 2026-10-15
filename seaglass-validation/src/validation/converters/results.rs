/// Convert a super::column_validation::ValidationResult to a vector of AdvancedValidationRules with an explicit timestamp.
///
/// Functional core: pure conversion with caller-provided time.
pub fn result_to_rules_at(
    result: &super::column_validation::ValidationResult,
    options: &IssueToRuleOptions,
    now: chrono::DateTime<chrono::Utc>,
) -> Vec<crate::advanced::AdvancedValidationRule> {
    debug_assert!(
        result.issues.iter().all(|issue| !issue.message.is_empty()),
        "Validation issue messages cannot be empty"
    );
    debug_assert!(
        options.additional_tags.iter().all(|tag| !tag.is_empty()),
        "Additional tags cannot be empty"
    );

    result
        .issues
        .iter()
        .enumerate()
        .map(|(idx, issue)| issue_to_rule_with_index(issue, idx as u32, options, now))
        .collect()
}

/// Trait for converting validation types to advanced rules
pub trait ToAdvancedRule {
    /// Functional core: convert to an crate::advanced::AdvancedValidationRule with explicit timestamp. Pure -- no clock access.
    fn to_advanced_rule_at(
        &self,
        options: &IssueToRuleOptions,
        now: chrono::DateTime<chrono::Utc>,
    ) -> crate::advanced::AdvancedValidationRule;
}

impl ToAdvancedRule for super::column_validation::ValidationIssue {
    /// Functional core: pure conversion with explicit timestamp.
    fn to_advanced_rule_at(
        &self,
        options: &IssueToRuleOptions,
        now: chrono::DateTime<chrono::Utc>,
    ) -> crate::advanced::AdvancedValidationRule {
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
    ) -> Vec<crate::advanced::AdvancedValidationRule>;
}

impl ToAdvancedRules for super::column_validation::ValidationResult {
    /// Functional core: pure conversion with explicit timestamp.
    fn to_advanced_rules_at(
        &self,
        options: &IssueToRuleOptions,
        now: chrono::DateTime<chrono::Utc>,
    ) -> Vec<crate::advanced::AdvancedValidationRule> {
        self.issues
            .iter()
            .enumerate()
            .map(|(idx, issue)| issue_to_rule_with_index(issue, idx as u32, options, now))
            .collect()
    }
}

impl ToAdvancedRules for Vec<super::column_validation::ValidationIssue> {
    /// Functional core: pure conversion with explicit timestamp.
    fn to_advanced_rules_at(
        &self,
        options: &IssueToRuleOptions,
        now: chrono::DateTime<chrono::Utc>,
    ) -> Vec<crate::advanced::AdvancedValidationRule> {
        self.iter()
            .enumerate()
            .map(|(idx, issue)| issue_to_rule_with_index(issue, idx as u32, options, now))
            .collect()
    }
}
