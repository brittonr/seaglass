//! Analytical validation — statistical analysis, expression evaluation, and cross-pipeline checks.
//!
//! Provides advanced rule types (data quality rules, cross-pipeline rules) and an evaluation
//! engine that performs statistical analysis (mean, stddev, outlier detection) and expression-based
//! validation. Consumed by `services::validation` for templates and exports.
//!
//! Functional core: advanced validation rules, types, and evaluation logic.

mod matching;
pub mod comparison {
    pub use super::matching::*;
}
pub mod engine {
    pub use crate::orchestration::*;
}
pub mod expression_bridge {
    pub use crate::translation::*;
}
pub mod formula;
pub mod model {
    pub use crate::definitions::*;
}
pub mod results;
pub mod rules {
    pub use crate::criteria::*;
}
pub mod statistical {
    pub use crate::analysisfacts::*;
}

pub mod cross_pipeline {
    pub use super::comparison::*;
}

pub mod expression_evaluator {
    pub use super::formula::*;
}

pub mod validation_types {
    pub use super::model::*;
}

// Re-export commonly used types
pub use crate::analysisfacts::{StatisticalBounds, StatisticalMetrics};
pub use crate::criteria::{
    validate_advanced_rule, AdvancedValidationRule, CrossPipelineRule, DataQualityRule,
};
pub use crate::definitions::{
    AdvancedValidationError, ExecutionContext, RuleCategory, ValidationExpression, ValidationValue,
};
pub use crate::orchestration::AdvancedValidationEngine;
pub use formula::ExpressionEvaluator;
pub use matching::{
    evaluate_cross_pipeline_facts, CrossPipelineComparisonFacts, CrossPipelineValidationType,
};
pub use results::{
    CrossPipelineComparisonResult, DataQualityViolation, ValidationRuleDetails,
    ValidationRuleResult,
};
pub use seaglass_kernel::validation::Severity;
