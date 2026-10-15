//! Pure column-management display and transformation-planning logic.
//!
//! This owner module contains deterministic column operation helpers used by
//! frontend/viewmodel code. Backend table inspection and shell effects stay in
//! service or adapter crates.

use seaglass_dataframe_model::table_operations::ColumnDataType;
use seaglass_types::pipeline::Transformation;

pub use crate::column_management_core::ColumnManagementError;

const PARAM_COLUMNS: &str = "columns";
const PARAM_COLUMN_ORDER: &str = "column_order";
const TRANSFORMATION_REMOVE_COLUMN: &str = "RemoveColumn";
const TRANSFORMATION_REORDER_COLUMNS: &str = "ReorderColumns";
const TRANSFORMATION_TO_INT: &str = "ToInt";
const TRANSFORMATION_TO_FLOAT: &str = "ToFloat";
const TRANSFORMATION_TO_STRING: &str = "ToString";
const TRANSFORMATION_TO_DATE: &str = "ToDate";
const TRANSFORMATION_TO_BOOLEAN: &str = "ToBoolean";
const TRANSFORMATION_ROUND: &str = "Round";
const TRANSFORMATION_EXTRACT_YEAR: &str = "ExtractYear";
const TRANSFORMATION_EXTRACT_MONTH: &str = "ExtractMonth";
const TRANSFORMATION_EXTRACT_DAY: &str = "ExtractDay";

/// Types of bulk column operations.
#[derive(Debug, Clone)]
pub enum BulkColumnOperation {
    Remove,
    ConvertType(String),
    Reorder,
}

/// Suggest type conversions for a column dtype.
pub fn suggest_type_conversions(
    _column_name: &str,
    current_type: &ColumnDataType,
) -> Vec<(&'static str, &'static str)> {
    match current_type {
        ColumnDataType::Text => vec![
            (TRANSFORMATION_TO_INT, "Convert to integer"),
            (TRANSFORMATION_TO_FLOAT, "Convert to float"),
            (TRANSFORMATION_TO_DATE, "Convert to date"),
            (TRANSFORMATION_TO_BOOLEAN, "Convert to boolean"),
        ],
        ColumnDataType::Integer => vec![
            (TRANSFORMATION_TO_FLOAT, "Convert to float"),
            (TRANSFORMATION_TO_STRING, "Convert to string"),
            (TRANSFORMATION_TO_BOOLEAN, "Convert to boolean (0/1)"),
        ],
        ColumnDataType::Decimal => vec![
            (TRANSFORMATION_TO_INT, "Convert to integer"),
            (TRANSFORMATION_TO_STRING, "Convert to string"),
            (TRANSFORMATION_ROUND, "Round to integer"),
        ],
        ColumnDataType::Boolean => vec![
            (TRANSFORMATION_TO_INT, "Convert to integer (0/1)"),
            (TRANSFORMATION_TO_STRING, "Convert to string"),
        ],
        ColumnDataType::Date | ColumnDataType::DateTime => vec![
            (TRANSFORMATION_TO_STRING, "Convert to string"),
            (TRANSFORMATION_EXTRACT_YEAR, "Extract year"),
            (TRANSFORMATION_EXTRACT_MONTH, "Extract month"),
            (TRANSFORMATION_EXTRACT_DAY, "Extract day"),
        ],
        ColumnDataType::Other(_) => vec![(TRANSFORMATION_TO_STRING, "Convert to string")],
    }
}

/// Create a bulk column operation transformation.
pub fn create_bulk_operation(
    operation: BulkColumnOperation,
    columns: Vec<String>,
) -> Result<Transformation, ColumnManagementError> {
    match operation {
        BulkColumnOperation::Remove => create_remove_operation(columns),
        BulkColumnOperation::ConvertType(target_type) => {
            create_convert_type_operation(ConvertTypeOperation {
                target_type,
                columns,
            })
        }
        BulkColumnOperation::Reorder => create_reorder_operation(columns),
    }
}

fn create_remove_operation(columns: Vec<String>) -> Result<Transformation, ColumnManagementError> {
    if columns.is_empty() {
        return Err(ColumnManagementError::ValidationError(
            "No columns selected for removal".to_string(),
        ));
    }

    let mut params = std::collections::HashMap::with_capacity(1);
    params.insert(PARAM_COLUMNS.to_string(), serialize_columns(&columns)?);

    Ok(
        Transformation::new(TRANSFORMATION_REMOVE_COLUMN, "", "Remove selected columns")
            .with_params(params),
    )
}

struct ConvertTypeOperation {
    target_type: String,
    columns: Vec<String>,
}

fn create_convert_type_operation(
    operation: ConvertTypeOperation,
) -> Result<Transformation, ColumnManagementError> {
    if operation.columns.len() != 1 {
        return Err(ColumnManagementError::ValidationError(
            "Type conversion requires exactly one column".to_string(),
        ));
    }

    let transformation_type = validated_type_conversion(&operation.target_type)?;
    let column = &operation.columns[0];
    Ok(Transformation::new(
        transformation_type,
        column,
        &format!("Convert {column} to {}", operation.target_type),
    ))
}

fn create_reorder_operation(columns: Vec<String>) -> Result<Transformation, ColumnManagementError> {
    let mut params = std::collections::HashMap::with_capacity(1);
    params.insert(PARAM_COLUMN_ORDER.to_string(), serialize_columns(&columns)?);

    Ok(
        Transformation::new(TRANSFORMATION_REORDER_COLUMNS, "", "Reorder columns")
            .with_params(params),
    )
}

fn validated_type_conversion(target_type: &str) -> Result<&'static str, ColumnManagementError> {
    match target_type {
        TRANSFORMATION_TO_INT => Ok(TRANSFORMATION_TO_INT),
        TRANSFORMATION_TO_FLOAT => Ok(TRANSFORMATION_TO_FLOAT),
        TRANSFORMATION_TO_STRING => Ok(TRANSFORMATION_TO_STRING),
        TRANSFORMATION_TO_DATE => Ok(TRANSFORMATION_TO_DATE),
        TRANSFORMATION_TO_BOOLEAN => Ok(TRANSFORMATION_TO_BOOLEAN),
        _ => Err(ColumnManagementError::ValidationError(format!(
            "Unknown type conversion: {target_type}"
        ))),
    }
}

fn serialize_columns(columns: &[String]) -> Result<String, ColumnManagementError> {
    serde_json::to_string(columns).map_err(|error| {
        ColumnManagementError::ValidationError(format!("Failed to serialize columns: {error}"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const INTEGER_COLUMN: &str = "age";
    const FIRST_COLUMN: &str = "first";
    const SECOND_COLUMN: &str = "second";
    const UNKNOWN_TYPE: &str = "ToMagic";

    #[test]
    fn suggest_type_conversions_accepts_string_dtype() {
        let suggestions = suggest_type_conversions(INTEGER_COLUMN, &ColumnDataType::Text);

        assert!(suggestions
            .iter()
            .any(|(name, _)| *name == TRANSFORMATION_TO_INT));
        assert!(suggestions
            .iter()
            .any(|(name, _)| *name == TRANSFORMATION_TO_BOOLEAN));
    }

    #[test]
    fn suggest_type_conversions_defaults_unknown_dtype_to_string() {
        let suggestions =
            suggest_type_conversions(INTEGER_COLUMN, &ColumnDataType::Other("Null".to_string()));

        assert_eq!(
            suggestions,
            vec![(TRANSFORMATION_TO_STRING, "Convert to string")]
        );
    }

    #[test]
    fn create_bulk_operation_accepts_remove_columns() {
        let transformation = create_bulk_operation(
            BulkColumnOperation::Remove,
            vec![FIRST_COLUMN.to_string(), SECOND_COLUMN.to_string()],
        )
        .expect("valid remove columns should create a transformation");

        assert_eq!(
            transformation.type_name.as_str(),
            TRANSFORMATION_REMOVE_COLUMN
        );
        assert!(transformation.params.is_some());
    }

    #[test]
    fn create_bulk_operation_rejects_empty_remove_columns() {
        let error = create_bulk_operation(BulkColumnOperation::Remove, Vec::new())
            .expect_err("empty remove request should fail closed");

        assert!(matches!(error, ColumnManagementError::ValidationError(_)));
    }

    #[test]
    fn create_bulk_operation_accepts_single_type_conversion() {
        let transformation = create_bulk_operation(
            BulkColumnOperation::ConvertType(TRANSFORMATION_TO_INT.to_string()),
            vec![INTEGER_COLUMN.to_string()],
        )
        .expect("single-column type conversion should create a transformation");

        assert_eq!(transformation.type_name.as_str(), TRANSFORMATION_TO_INT);
        assert_eq!(transformation.column, INTEGER_COLUMN);
    }

    #[test]
    fn create_bulk_operation_rejects_unknown_type_conversion() {
        let error = create_bulk_operation(
            BulkColumnOperation::ConvertType(UNKNOWN_TYPE.to_string()),
            vec![INTEGER_COLUMN.to_string()],
        )
        .expect_err("unknown type conversion should fail closed");

        assert!(error.to_string().contains(UNKNOWN_TYPE));
    }
}
