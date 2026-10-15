//! Re-exports of validation service types for component consumption.
//!
//! Components import owner split-crate types and viewmodel ports from here.

// Column validation types
pub use seaglass_ui_model::Severity;
pub use seaglass_validation_core::validation::{ValidationIssue, ValidationResult};

// Templates
pub use seaglass_validation_core::validation::ValidationTemplate;

// Validation report export
pub use seaglass_validation_io::validation_export::{
    ExportFormat as ValidationExportFormat, ValidationExportService,
};

// Advanced validation
pub use seaglass_validation_core::advanced::{
    AdvancedValidationRule, CrossPipelineValidationType, ExecutionContext, RuleCategory,
};

// Rule export/import types
pub use seaglass_validation_io::rule_export::{
    ExportFormat as RuleExportFormat, ExportOptions, ExportPreview, ImportOptions, ImportResult,
    ImportService as ValidationRuleImportService, MergeStrategy, ValidationRuleExportService,
};

// Rule collection and bulk operation viewmodel ports/state
pub use crate::validation_collection_ports::{
    build_create_request, create_collection_and_refresh, refresh_collection_state,
    BulkOperationState, CollectionSnapshot, CreateCollectionFacts, CreateRequest,
    CreateRequestBuildError, DialogState, LibraryStats, RuleCollection, RuleCollectionPort,
    RuleCollectionPortError,
};
