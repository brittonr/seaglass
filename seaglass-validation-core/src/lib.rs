#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Importable validation core for Seaglass.
//!
//! This crate owns validation semantics: advanced rules, execution, result
//! conversion, reports, templates, and deterministic time formatting helpers.
//! Document storage, Nickel import/export, browser downloads, and UI dialog state
//! live outside this crate.

#[path = "validation/schema/compatibility/mod.rs"]
mod admission;
#[path = "advanced/statistical.rs"]
mod analysisfacts;
#[path = "validation/rules.rs"]
mod catalog;
#[path = "advanced/rules.rs"]
mod criteria;
#[path = "advanced/model.rs"]
mod definitions;
#[path = "validation/facade.rs"]
mod facade;
#[path = "validation/column_validation/mod.rs"]
mod inspection;
#[path = "advanced/engine/mod.rs"]
mod orchestration;
#[path = "validation/templates/mod.rs"]
mod presets;
#[path = "validation/reports.rs"]
mod publication;
#[path = "validation/execution.rs"]
mod runner;
#[path = "validation/backend.rs"]
mod tabularfacts;
#[path = "advanced/expression/bridge/mod.rs"]
mod translation;

pub mod advanced;
pub mod time;
pub mod validation;

/// Advanced expression and rule-engine owner module.
pub mod expression_core {
    pub use crate::advanced::*;
}

/// Column validation owner module.
pub mod column_core {
    pub use crate::validation::column_validation::*;
}

/// Tabular backend owner module.
pub mod tabular {
    pub use crate::validation::backend::ValidationColumnProfile;
    pub use crate::validation::{ValidationAggregate, ValidationTable};
}

/// Converter and report owner module.
pub mod report_conversion {
    pub use crate::validation::{
        issue_to_rule_at, issue_to_rule_with_index, result_to_rules_at, IssueToRuleOptions,
        ToAdvancedRule, ToAdvancedRules, ValidationReport, ValidationReportService,
    };
}

/// Rule and template owner module.
pub mod rule_templates {
    pub use crate::validation::{
        ValidationRuleService, ValidationTemplate, ValidationTemplateService,
    };
}

#[cfg(test)]
mod owner_module_tests {
    #[test]
    fn column_owner_module_preserves_success_result() {
        let owner_result = super::column_core::ValidationResult::success();
        let compatibility_result = super::validation::ValidationResult::success();

        assert_eq!(owner_result, compatibility_result);
        assert!(owner_result.is_valid());
    }

    #[test]
    fn column_records_error_result() {
        let result = super::column_core::ValidationResult::error("invalid column".to_string());

        assert!(!result.is_valid());
        assert!(result.has_errors());
    }
}
