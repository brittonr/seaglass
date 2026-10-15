//! Conversion utilities for validation types
//!
//! Functional core: pure type conversions between validation domains.

/// Options for converting super::column_validation::ValidationIssue to crate::advanced::AdvancedValidationRule
#[derive(Debug, Clone, Default)]
pub struct IssueToRuleOptions {
    /// Optional author name for generated rules
    pub author: Option<String>,
    /// Optional tags to add to all generated rules
    pub additional_tags: Vec<String>,
    /// Whether to enable generated rules by default
    pub enabled_by_default: bool,
    /// Execution context for generated rules
    pub execution_context: Option<crate::advanced::ExecutionContext>,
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
            execution_context: Some(crate::advanced::ExecutionContext::PostNode),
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
    pub fn with_execution_context(mut self, context: crate::advanced::ExecutionContext) -> Self {
        self.execution_context = Some(context);
        self
    }
}

include!("converters/issue.rs");
include!("converters/helpers.rs");
include!("converters/results.rs");
