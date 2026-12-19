//! Runtime validation — structural checks and data validation during pipeline execution.
//!
//! This module validates pipeline configuration (node structure, cycles, I/O config)
//! and executes validation rules against DataFrames during pipeline runs. It produces
//! `ValidationReport` results consumed by the executor and UI.
//!
//! **Layer relationship**: This is the execution layer. The management layer
//! (`seaglass-core/src/services/validation/`) handles CRUD, templates, and exports.
//! The analytical layer (`seaglass-core/src/services/advanced_validation/`) provides
//! statistical analysis and cross-pipeline checks.

pub mod condition;
pub mod error;
pub mod io;
pub mod node;
pub mod pipeline;
pub mod report;

// Re-export types for backward compatibility
pub use error::ValidationErrorRecord;
pub use io::{
    evaluate_nickel_descriptor_to_json_bytes, load_and_validate, load_and_validate_with_paths,
    test_pipeline_schema_at, verify_input_files_exist,
};
pub use report::{LogEntry, LogLevel, ValidationReport, ValidationReportDataFrame};
