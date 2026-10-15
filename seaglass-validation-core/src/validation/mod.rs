//! Core validation management — rules, templates, execution, reports, and converters.
//!
//! Import/export, document persistence, and browser download shells live in adapter crates.

pub mod backend {
    pub use crate::tabularfacts::{ValidationAggregate, ValidationColumnProfile, ValidationTable};
}
pub mod column_validation {
    pub use crate::inspection::*;
}
pub mod converters;
pub mod execution {
    pub use crate::runner::*;
}
pub mod reports {
    pub use crate::publication::*;
}
pub mod rules {
    pub use crate::catalog::*;
}
pub mod schema_compatibility {
    pub use crate::admission::*;
}
pub mod templates {
    pub use crate::presets::*;
}

// Re-export main services
pub use backend::{ValidationAggregate, ValidationTable};
pub use column_validation::{
    ColumnDependency, ColumnReferenceType, ColumnValidationService, NodeColumnFacts,
    PipelineColumnFacts, TransformationColumnFacts, ValidationColumnFacts, ValidationIssue,
    ValidationResult,
};
pub use converters::{
    issue_to_rule_at, issue_to_rule_with_index, result_to_rules_at, IssueToRuleOptions,
    ToAdvancedRule, ToAdvancedRules,
};
pub use execution::ValidationExecutionService;
pub use reports::ValidationReportService;
pub use rules::ValidationRuleService;
pub use schema_compatibility::{
    evaluate_connection_schema_compatibility, preflight_schema_compatibility,
    schema_compatibility_reason_label, ConnectionSchemaCompatibilityRequest,
    ConnectionSchemaRequirement, DiscoveryColumn, DiscoveryTableSchema,
    SchemaCompatibilityDecision, SchemaCompatibilityDisposition, SchemaCompatibilityPolicy,
    SchemaCompatibilityPreflight, SchemaCompatibilityReason, SchemaCompatibilityReasonCode,
    SchemaCompatibilityStatus, TableSchemaFact, TargetSchemaRequirement,
};
pub use seaglass_kernel::validation::Severity;
pub use templates::{ValidationTemplate, ValidationTemplateService};

/// Explicit owner seam for backend-neutral table validation contracts.
pub mod table_port_owner {
    pub use super::backend::ValidationColumnProfile;
    pub use super::{ValidationAggregate, ValidationTable};
}

pub use crate::advanced::{AdvancedValidationRule, RuleCategory, ValidationRuleResult};
pub use crate::facade::*;
