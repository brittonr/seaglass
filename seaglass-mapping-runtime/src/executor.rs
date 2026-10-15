//! Mapping executor compatibility shell for applying mapping documents to DataFrames.
//!
//! Semantic mapping decisions are planned as backend-neutral facts before this
//! shell delegates DataFrame work to the explicit Polars backend adapter.

use crate::execution_plan::{MappingExecutionPlan, MappingExecutionPlanner};
use crate::polars_backend::PolarsMappingBackend;
use crate::transform_generator::TransformGeneratorError;
use polars::prelude::*;
use seaglass_types::mapping_schema::MappingDocument;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum MappingExecutorError {
    #[error("Polars error: {0}")]
    PolarsError(#[from] PolarsError),

    #[error("Transform generation error: {0}")]
    TransformError(#[from] TransformGeneratorError),

    #[error("Validation error: {0}")]
    ValidationError(String),

    #[error("Missing source field: {0}")]
    MissingSourceField(String),

    #[error("Type mismatch: expected {expected}, got {actual}")]
    TypeMismatch { expected: String, actual: String },

    #[error("Execution error: {0}")]
    ExecutionError(String),
}

pub struct MappingExecutor {
    document: MappingDocument,
}

impl MappingExecutor {
    pub fn new(document: MappingDocument) -> Self {
        Self { document }
    }

    /// Execute the mapping on a LazyFrame using Seaglass's transformation system.
    pub fn execute_lazy(&self, dataframe: LazyFrame) -> Result<LazyFrame, MappingExecutorError> {
        debug_assert!(
            !self.document.mappings.is_empty(),
            "mapping document should contain at least one mapping"
        );
        debug_assert!(
            !self.document.metadata.name.is_empty(),
            "mapping document should have a non-empty name"
        );

        let plan = self.execution_plan()?;
        PolarsMappingBackend::execute_lazy(dataframe, &plan)
    }

    /// Execute the mapping on a DataFrame (eager evaluation).
    pub fn execute(&self, dataframe: DataFrame) -> Result<DataFrame, MappingExecutorError> {
        debug_assert!(
            dataframe.height() > 0,
            "input dataframe should contain at least one row"
        );
        debug_assert!(
            dataframe.width() > 0,
            "input dataframe should contain at least one column"
        );

        let plan = self.execution_plan()?;
        let result = PolarsMappingBackend::execute(dataframe, &plan)?;

        debug_assert!(
            result.width() > 0,
            "result dataframe should contain at least one column"
        );
        Ok(result)
    }

    fn execution_plan(&self) -> Result<MappingExecutionPlan, MappingExecutorError> {
        let plan = MappingExecutionPlanner::plan_document(&self.document)
            .map_err(TransformGeneratorError::from)?;
        Ok(plan)
    }

    /// Get a summary of the mapping.
    pub fn summary(&self) -> MappingSummary {
        let source_fields: Vec<String> = self
            .document
            .mappings
            .iter()
            .flat_map(|m| m.source_field.to_vec())
            .collect();

        let target_fields: Vec<String> = self
            .document
            .mappings
            .iter()
            .map(|m| m.target_field.clone())
            .collect();

        let transform_types: Vec<String> = self
            .document
            .mappings
            .iter()
            .map(|m| m.transformation_type.clone())
            .collect();

        MappingSummary {
            name: self.document.metadata.name.clone(),
            source_format: format!("{:?}", self.document.source.format),
            target_format: format!("{:?}", self.document.target.format),
            num_mappings: self.document.mappings.len(),
            source_fields,
            target_fields,
            transform_types,
        }
    }
}

#[derive(Debug, Clone)]
pub struct MappingSummary {
    pub name: String,
    pub source_format: String,
    pub target_format: String,
    pub num_mappings: usize,
    pub source_fields: Vec<String>,
    pub target_fields: Vec<String>,
    pub transform_types: Vec<String>,
}

impl std::fmt::Display for MappingSummary {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Mapping: {}\n  Source: {} ({} fields)\n  Target: {} ({} fields)\n  Transforms: {} mappings",
            self.name,
            self.source_format,
            self.source_fields.len(),
            self.target_format,
            self.target_fields.len(),
            self.num_mappings
        )
    }
}
