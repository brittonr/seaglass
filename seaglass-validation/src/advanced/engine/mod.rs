//! Functional core: validation rule execution engine.

const EXECUTION_DURATION_UNKNOWN_MS: u64 = 0;
const RULE_SUGGESTIONS_PER_COLUMN: usize = 2;

/// Main validation engine that orchestrates rule execution
pub struct AdvancedValidationEngine {
    rules: std::collections::HashMap<String, super::rules::AdvancedValidationRule>,
}

impl Default for AdvancedValidationEngine {
    fn default() -> Self {
        Self::new()
    }
}

include!("management.rs");
include!("execute.rs");
include!("suggestions.rs");
