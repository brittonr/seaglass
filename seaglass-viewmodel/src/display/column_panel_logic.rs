//! Pure business logic for column management panel operations.
//!
//! Functional core: column operation validation, transformation creation,
//! and display helpers. No framework dependencies.

use std::collections::{HashMap, HashSet};

use seaglass_dataframe_model::shared_df::SharedDataFrame;
use seaglass_dataframe_model::table_operations::ColumnDataType;
use seaglass_display_model::column_management_logic::{
    create_bulk_operation, suggest_type_conversions, BulkColumnOperation,
};
use seaglass_types::pipeline::{Pipeline, Transformation};
use seaglass_validation_core::validation::{
    ColumnValidationService, NodeColumnFacts, PipelineColumnFacts, TransformationColumnFacts,
    ValidationColumnFacts, ValidationResult,
};

/// Column operation modes
#[derive(Clone, PartialEq, Default)]
pub enum ColumnOperationMode {
    #[default]
    None,
    Remove,
    Reorder,
    ConvertType(String),
}

/// Input for validating an operation
pub struct OperationValidationInput<'a> {
    pub selected_columns: &'a HashSet<String>,
    pub operation_mode: &'a ColumnOperationMode,
    pub available_columns: &'a [String],
    pub column_types: &'a HashMap<String, ColumnDataType>,
    pub data_frame: Option<&'a SharedDataFrame>,
    pub pipeline: &'a Pipeline,
}

/// Result of operation validation
pub struct OperationValidationResult {
    pub validation: ValidationResult,
    pub error: Option<String>,
    pub should_apply: bool,
}

/// Validate an operation before execution.
///
/// Returns validation results, any blocking error, and whether the operation
/// should proceed without a confirmation dialog.
pub fn validate_operation(input: OperationValidationInput<'_>) -> OperationValidationResult {
    debug_assert!(
        input
            .selected_columns
            .iter()
            .all(|column| !column.is_empty()),
        "selected columns must have non-empty names"
    );
    debug_assert!(
        input
            .available_columns
            .iter()
            .all(|column| !column.is_empty()),
        "available columns must have non-empty names"
    );

    if input.selected_columns.is_empty()
        && !matches!(input.operation_mode, ColumnOperationMode::Reorder)
    {
        return OperationValidationResult {
            validation: ValidationResult::new(),
            error: Some("Please select at least one column".to_string()),
            should_apply: false,
        };
    }

    let validation = match input.data_frame {
        Some(_) => run_validation(input.operation_mode, &input),
        None => ValidationResult::new(),
    };

    let should_apply = !validation.has_errors() && !validation.has_warnings();

    OperationValidationResult {
        validation,
        error: None,
        should_apply,
    }
}

fn run_validation(
    mode: &ColumnOperationMode,
    input: &OperationValidationInput<'_>,
) -> ValidationResult {
    let pipeline_facts = pipeline_column_facts(input.pipeline);
    match mode {
        ColumnOperationMode::Remove => {
            let columns_vec: Vec<String> = input.selected_columns.iter().cloned().collect();
            ColumnValidationService::validate_column_removal_detailed(&columns_vec, &pipeline_facts)
        }
        ColumnOperationMode::Reorder => {
            let columns_vec = input.available_columns.to_vec();
            ColumnValidationService::validate_column_reorder_detailed(
                &columns_vec,
                &pipeline_facts,
                input.available_columns,
            )
        }
        ColumnOperationMode::ConvertType(ref target_type) => {
            validate_type_conversion(input, target_type, &pipeline_facts)
        }
        ColumnOperationMode::None => ValidationResult::new(),
    }
}

fn validate_type_conversion(
    input: &OperationValidationInput<'_>,
    target_type: &str,
    pipeline_facts: &PipelineColumnFacts,
) -> ValidationResult {
    debug_assert!(!target_type.trim().is_empty(), "target type must be set");
    debug_assert!(
        input
            .selected_columns
            .iter()
            .all(|column| !column.is_empty()),
        "selected columns must have non-empty names"
    );

    if input.selected_columns.len() != 1 {
        let mut result = ValidationResult::new();
        result.add_error_with_context(
            "Type conversion requires exactly one column".to_string(),
            Vec::new(), // Tiger Style: empty by design — no specific columns to highlight
            Vec::new(), // Tiger Style: empty by design — no context data for this error
        );
        return result;
    }

    let column_name = match input.selected_columns.iter().next() {
        Some(name) => name,
        None => {
            let mut result = ValidationResult::new();
            result.add_error_with_context(
                "No column selected for type conversion".to_string(),
                Vec::new(), // Tiger Style: empty by design — no specific columns to highlight
                Vec::new(), // Tiger Style: empty by design — no context data for this error
            );
            return result;
        }
    };

    match input.column_types.get(column_name) {
        Some(dtype) => ColumnValidationService::validate_type_conversion_detailed(
            seaglass_validation_core::validation::column_validation::TypeConversionRequest {
                column: column_name,
                from_type: dtype.validation_name(),
                to_type: target_type,
            },
            pipeline_facts,
        ),
        None => {
            let mut result = ValidationResult::new();
            result.add_error_with_context(
                "Column type not found".to_string(),
                input.selected_columns.iter().cloned().collect(),
                Vec::new(), // Tiger Style: empty by design — no context data for this error
            );
            result
        }
    }
}

/// Convert durable pipeline state into backend-neutral column facts.
pub fn pipeline_column_facts(pipeline: &Pipeline) -> PipelineColumnFacts {
    PipelineColumnFacts {
        nodes: pipeline
            .pipeline
            .iter()
            .map(|node| NodeColumnFacts {
                id: node.id.clone(),
                name: node.name.clone(),
                transformations: node
                    .transformations
                    .iter()
                    .map(|transformation| TransformationColumnFacts {
                        enabled: transformation.enabled,
                        column: transformation.column.clone(),
                        type_name: transformation.type_name.to_string(),
                        index: transformation.index,
                        where_clause: transformation.where_clause.clone(),
                        params: transformation.params.clone(),
                    })
                    .collect(),
                validations: node
                    .validations
                    .iter()
                    .map(|validation| ValidationColumnFacts {
                        enabled: validation.enabled,
                        name: validation.name.clone(),
                        index: validation.index,
                        column: validation.column.clone(),
                        expression: validation.expression.clone(),
                        where_clause: validation.where_clause.clone(),
                    })
                    .collect(),
                output_columns: node.output_df.as_ref().map_or_else(Vec::new, |dataframe| {
                    dataframe
                        .get_column_names()
                        .into_iter()
                        .map(|name| name.as_str().to_string())
                        .collect()
                }),
            })
            .collect(),
    }
}

/// Create a transformation for a column operation.
pub fn create_operation_transformation(
    mode: &ColumnOperationMode,
    columns: Vec<String>,
) -> Result<Transformation, String> {
    let operation = match mode {
        ColumnOperationMode::Remove => BulkColumnOperation::Remove,
        ColumnOperationMode::Reorder => BulkColumnOperation::Reorder,
        ColumnOperationMode::ConvertType(ref target_type) => {
            BulkColumnOperation::ConvertType(target_type.clone())
        }
        ColumnOperationMode::None => return Err("No operation selected".to_string()),
    };

    create_bulk_operation(operation, columns).map_err(|e| e.to_string())
}

/// Available type conversion options as (id, label) pairs.
pub fn get_type_conversion_options() -> Vec<(String, String)> {
    vec![
        ("ToInt".to_string(), "Convert to Integer".to_string()),
        ("ToFloat".to_string(), "Convert to Float".to_string()),
        ("ToString".to_string(), "Convert to String".to_string()),
        ("ToDate".to_string(), "Convert to Date".to_string()),
        ("ToBoolean".to_string(), "Convert to Boolean".to_string()),
    ]
}

/// Get columns compatible with a specific type conversion.
pub fn get_compatible_columns_for_type(
    columns: &[String],
    column_types: &HashMap<String, ColumnDataType>,
    target_type: &str,
) -> Vec<String> {
    columns
        .iter()
        .filter(|col| {
            column_types.get(*col).is_some_and(|dtype| {
                let conversions = suggest_type_conversions(col, dtype);
                conversions.iter().any(|(t, _)| *t == target_type)
            })
        })
        .cloned()
        .collect()
}

/// Format an operation mode for display.
pub fn format_operation_name(mode: &ColumnOperationMode) -> &'static str {
    match mode {
        ColumnOperationMode::None => "No Operation",
        ColumnOperationMode::Remove => "Remove Columns",
        ColumnOperationMode::Reorder => "Reorder Columns",
        ColumnOperationMode::ConvertType(t) => match t.as_str() {
            "ToInt" => "Convert to Integer",
            "ToFloat" => "Convert to Float",
            "ToString" => "Convert to String",
            "ToDate" => "Convert to Date",
            "ToBoolean" => "Convert to Boolean",
            _ => "Convert Type",
        },
    }
}

/// Filter columns by a search query (case-insensitive substring match).
/// Returns all columns if query is empty.
/// Pure function: no I/O.
pub fn filter_columns_by_search(columns: &[String], query: &str) -> Vec<String> {
    if query.is_empty() {
        return columns.to_vec();
    }
    let lower = query.to_lowercase();
    columns
        .iter()
        .filter(|col| col.to_lowercase().contains(&lower))
        .cloned()
        .collect()
}
