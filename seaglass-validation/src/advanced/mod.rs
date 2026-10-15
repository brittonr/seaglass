//! Analytical validation — statistical analysis, expression evaluation, and cross-pipeline checks.
//!
//! Provides advanced rule types (data quality rules, cross-pipeline rules) and an evaluation
//! engine that performs statistical analysis (mean, stddev, outlier detection) and expression-based
//! validation. Consumed by `services::validation` for templates and exports.
//!
//! Functional core: advanced validation rules, types, and evaluation logic.

pub mod bridge;
pub mod compare;
pub mod eval;
#[path = "engine/mod.rs"]
pub mod motor;
pub mod results;
pub mod rules;
pub mod stats;
pub mod types;

pub mod cross_pipeline {
    pub use super::compare::*;
}

pub mod engine {
    pub use super::motor::*;
}

pub mod expression_bridge {
    pub use super::bridge::*;
}

pub mod expression_evaluator {
    pub use super::eval::*;
}

pub mod statistical {
    pub use super::stats::*;
}

pub mod validation_types {
    pub use super::types::*;
}

// Re-export commonly used types
pub use cross_pipeline::{CrossPipelineValidationType, CrossPipelineValidator};
pub use expression_evaluator::ExpressionEvaluator;
pub use motor::AdvancedValidationEngine;
pub use results::{
    CrossPipelineComparisonResult, DataQualityViolation, ValidationRuleDetails,
    ValidationRuleResult,
};
pub use rules::{AdvancedValidationRule, CrossPipelineRule, DataQualityRule};
pub use seaglass_ui_model::Severity;
pub use statistical::{StatisticalAnalyzer, StatisticalBounds, StatisticalMetrics};
pub use validation_types::{
    AdvancedValidationError, ExecutionContext, RuleCategory, ValidationExpression, ValidationValue,
};
