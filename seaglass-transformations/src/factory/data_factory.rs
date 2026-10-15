//! Data operations transformation factory
//!
//! Functional core: pure data operation transformation creation from parameters.

use super::TransformationFactoryError;
use seaglass_transform_polars::data_param_contracts::{
    canonical_aggregations_json, canonical_sort_columns_json, canonical_string_array_json,
    parse_aggregate_params, parse_deduplicate_params, parse_group_by_params,
    parse_key_value_params, parse_sort_params, DataParamContractError,
};
use seaglass_types::pipeline::Transformation;
use std::collections::HashMap;

/// Factory for creating data operation transformations
pub struct DataTransformationFactory;

fn factory_param_error(error: DataParamContractError) -> TransformationFactoryError {
    match error {
        DataParamContractError::MissingParameter { parameter } => {
            TransformationFactoryError::MissingParameter(parameter)
        }
        DataParamContractError::InvalidParameter { parameter, reason } => {
            TransformationFactoryError::InvalidParameters(format!("{parameter} {reason}"))
        }
    }
}

fn parse_factory_params(
    params: &str,
) -> Result<HashMap<String, String>, TransformationFactoryError> {
    parse_key_value_params(params).map_err(factory_param_error)
}

impl DataTransformationFactory {
    /// Create a data operation transformation
    pub fn create_transformation(
        transformation_type: &str,
        column: &str,
        params: &str,
        _separator: &str,
    ) -> Result<Transformation, TransformationFactoryError> {
        assert!(!transformation_type.trim().is_empty());
        assert!(!column.contains('\n'));

        let transformation = match transformation_type {
            // Column-independent operations
            "Filter" => Self::create_filter_transformation(params),
            "Export" => Self::create_export_transformation(params),
            "RemoveColumn" => Self::create_remove_column_transformation(params),
            "ReorderColumns" => Self::create_reorder_columns_transformation(params),

            // Column-dependent operations
            "RenameColumn" => Self::create_rename_column_transformation(column, params),

            // Data processing operations
            "Sort" => Self::create_sort_transformation(params),
            "Deduplicate" => Self::create_deduplicate_transformation(params),

            // Aggregate transformations
            "Sum" | "Count" | "Average" | "Min" | "Max" => {
                Self::create_simple_aggregate_transformation(transformation_type, column, params)
            }
            "GroupBy" => Self::create_groupby_transformation(column, params),
            "Aggregate" => Self::create_aggregate_transformation(column, params),

            _ => Err(TransformationFactoryError::UnknownType(
                transformation_type.to_string(),
            )),
        }?;

        assert_eq!(transformation.type_name.as_str(), transformation_type);
        if !transformation.is_data_operation() && !transformation.type_name.is_executor_managed() {
            assert!(!transformation.column.is_empty());
        }
        Ok(transformation)
    }

    /// Create a filter transformation
    fn create_filter_transformation(
        params: &str,
    ) -> Result<Transformation, TransformationFactoryError> {
        if params.trim().is_empty() {
            return Err(TransformationFactoryError::MissingParameter(
                "condition".to_string(),
            ));
        }
        Ok(Transformation::filter(params))
    }

    /// Create an export transformation
    fn create_export_transformation(
        params: &str,
    ) -> Result<Transformation, TransformationFactoryError> {
        if params.trim().is_empty() {
            return Err(TransformationFactoryError::MissingParameter(
                "export configuration".to_string(),
            ));
        }

        // Parse export parameters
        let mut output_path = String::new();
        let mut output_format = "csv".to_string();
        let mut is_overwrite = false;
        let mut csv_separator_name = String::new();

        for param in params.split(',') {
            let parts: Vec<&str> = param.splitn(2, '=').collect();
            if parts.len() == 2 {
                let key = parts[0].trim();
                let value = parts[1].trim();
                match key {
                    "output_path" => output_path = value.to_string(),
                    "format" => output_format = value.to_string(),
                    "overwrite" => {
                        is_overwrite = Self::parse_boolean_parameter("overwrite", value)?;
                    }
                    "csv_delimiter" => csv_separator_name = value.to_string(),
                    _ => {}
                }
            }
        }

        if output_path.is_empty() {
            return Err(TransformationFactoryError::MissingParameter(
                "output_path".to_string(),
            ));
        }

        // Set default delimiter for CSV format if not provided
        if output_format == "csv" && csv_separator_name.is_empty() {
            csv_separator_name = "comma".to_string();
        }

        // Create the base export transformation
        let mut result = Transformation::export(&output_path, &output_format, is_overwrite);

        // Add csv_delimiter parameter if we have one
        if !csv_separator_name.is_empty() {
            if let Some(ref mut params) = result.params {
                params.insert("csv_delimiter".to_string(), csv_separator_name);
            }
        }

        assert_eq!(result.type_name.as_str(), "Export");
        assert!(result
            .params
            .as_ref()
            .is_some_and(|params| params.contains_key("output_path")));
        Ok(result)
    }

    /// Create a remove column transformation
    fn create_remove_column_transformation(
        params: &str,
    ) -> Result<Transformation, TransformationFactoryError> {
        if params.trim().is_empty() {
            return Err(TransformationFactoryError::MissingParameter(
                "columns".to_string(),
            ));
        }

        // Parse columns parameter - handle JSON array format
        let columns_to_remove: Vec<String> = Self::parse_json_array_parameter(params, "columns")?;

        if columns_to_remove.is_empty() {
            return Err(TransformationFactoryError::MissingParameter(
                "columns".to_string(),
            ));
        }

        let mut params_map = HashMap::new();
        let columns_json = serde_json::to_string(&columns_to_remove)?;
        params_map.insert("columns".to_string(), columns_json);
        let transform =
            Transformation::new("RemoveColumn", "", "Remove specified columns from dataset")
                .with_params(params_map);
        assert_eq!(transform.type_name.as_str(), "RemoveColumn");
        assert!(transform
            .params
            .as_ref()
            .is_some_and(|params| params.contains_key("columns")));
        Ok(transform)
    }

    /// Create a reorder columns transformation
    fn create_reorder_columns_transformation(
        params: &str,
    ) -> Result<Transformation, TransformationFactoryError> {
        if params.trim().is_empty() {
            return Err(TransformationFactoryError::MissingParameter(
                "column_order".to_string(),
            ));
        }

        // Parse column_order parameter - handle JSON array format
        let column_order: Vec<String> = Self::parse_json_array_parameter(params, "column_order")?;

        if column_order.is_empty() {
            return Err(TransformationFactoryError::MissingParameter(
                "column_order".to_string(),
            ));
        }

        let mut params_map = HashMap::new();
        let column_order_json = serde_json::to_string(&column_order)?;
        params_map.insert("column_order".to_string(), column_order_json);
        let transform = Transformation::new(
            "ReorderColumns",
            "",
            "Reorder columns in specified sequence",
        )
        .with_params(params_map);
        assert_eq!(transform.type_name.as_str(), "ReorderColumns");
        assert!(transform
            .params
            .as_ref()
            .is_some_and(|params| params.contains_key("column_order")));
        Ok(transform)
    }

    /// Create a rename column transformation
    fn create_rename_column_transformation(
        column: &str,
        params: &str,
    ) -> Result<Transformation, TransformationFactoryError> {
        if column.trim().is_empty() {
            return Err(TransformationFactoryError::EmptyColumnName);
        }
        if params.trim().is_empty() {
            return Err(TransformationFactoryError::MissingParameter(
                "new_name".to_string(),
            ));
        }

        // Parse new_name parameter
        let mut new_name = String::new();
        for param in params.split(',') {
            let parts: Vec<&str> = param.splitn(2, '=').collect();
            if parts.len() == 2 && parts[0].trim() == "new_name" {
                new_name = parts[1].trim().to_string();
                break;
            }
        }

        if new_name.is_empty() {
            return Err(TransformationFactoryError::MissingParameter(
                "new_name".to_string(),
            ));
        }

        let mut params_map = HashMap::new();
        params_map.insert("new_name".to_string(), new_name);
        let transform = Transformation::new("RenameColumn", column, "Rename column to new name")
            .with_params(params_map);
        assert_eq!(transform.type_name.as_str(), "RenameColumn");
        assert_eq!(transform.column, column);
        Ok(transform)
    }

    /// Create a sort transformation from canonical or legacy sort parameters.
    fn create_sort_transformation(
        params: &str,
    ) -> Result<Transformation, TransformationFactoryError> {
        if params.trim().is_empty() {
            return Err(TransformationFactoryError::MissingParameter(
                "sort configuration".to_string(),
            ));
        }

        let raw_params = parse_factory_params(params)?;
        let sort_params = parse_sort_params(&raw_params, "").map_err(factory_param_error)?;
        let mut params_map = HashMap::new();
        params_map.insert(
            "columns".to_string(),
            canonical_sort_columns_json(&sort_params.columns).map_err(factory_param_error)?,
        );
        if raw_params.contains_key("nulls_last") {
            params_map.insert("nulls_last".to_string(), sort_params.nulls_last.to_string());
        }

        let transform = Transformation::new("Sort", "", "Sort data by specified column")
            .with_params(params_map);
        assert_eq!(transform.type_name.as_str(), "Sort");
        assert!(transform
            .params
            .as_ref()
            .is_some_and(|params| params.contains_key("columns")));
        Ok(transform)
    }

    /// Create a deduplicate transformation from canonical or legacy parameters.
    fn create_deduplicate_transformation(
        params: &str,
    ) -> Result<Transformation, TransformationFactoryError> {
        let raw_params = parse_factory_params(params)?;
        let deduplicate_params =
            parse_deduplicate_params(&raw_params).map_err(factory_param_error)?;

        let mut params_map = HashMap::new();
        params_map.insert(
            "columns".to_string(),
            canonical_string_array_json("columns", &deduplicate_params.columns)
                .map_err(factory_param_error)?,
        );
        if raw_params.contains_key("keep") {
            params_map.insert(
                "keep".to_string(),
                deduplicate_params.keep.as_str().to_string(),
            );
        }
        let transform = Transformation::new("Deduplicate", "", "Remove duplicate rows from data")
            .with_params(params_map);
        assert_eq!(transform.type_name.as_str(), "Deduplicate");
        assert!(transform
            .params
            .as_ref()
            .is_some_and(|params| params.contains_key("columns")));
        Ok(transform)
    }

    /// Create a simple aggregate transformation (Sum, Count, Average, Min, Max)
    fn create_simple_aggregate_transformation(
        transformation_type: &str,
        column: &str,
        params: &str,
    ) -> Result<Transformation, TransformationFactoryError> {
        if column.trim().is_empty() {
            return Err(TransformationFactoryError::EmptyColumnName);
        }

        let estimated_params = params
            .split(',')
            .filter(|param| param.splitn(2, '=').count() == 2)
            .count();
        let mut params_map = HashMap::with_capacity(estimated_params);

        // Parse optional parameters
        for param in params.split(',') {
            let parts: Vec<&str> = param.splitn(2, '=').collect();
            if parts.len() == 2 {
                let key = parts[0].trim();
                let value = parts[1].trim();
                params_map.insert(key.to_string(), value.to_string());
            }
        }

        let transform =
            Transformation::new(transformation_type, column, "").with_params(params_map);
        assert_eq!(transform.type_name.as_str(), transformation_type);
        assert_eq!(transform.column, column);
        Ok(transform)
    }

    /// Create a GroupBy transformation.
    fn create_groupby_transformation(
        _column: &str,
        params: &str,
    ) -> Result<Transformation, TransformationFactoryError> {
        let raw_params = parse_factory_params(params)?;
        let group_by_params = parse_group_by_params(&raw_params).map_err(factory_param_error)?;

        let mut params_map = HashMap::new();
        params_map.insert(
            "columns".to_string(),
            canonical_string_array_json("columns", &group_by_params.columns)
                .map_err(factory_param_error)?,
        );
        params_map.insert(
            "aggregations".to_string(),
            canonical_aggregations_json(&group_by_params.aggregations)
                .map_err(factory_param_error)?,
        );

        let transform = Transformation::new("GroupBy", "", "").with_params(params_map);
        assert_eq!(transform.type_name.as_str(), "GroupBy");
        assert!(transform
            .params
            .as_ref()
            .is_some_and(|params| params.contains_key("columns")));
        assert!(transform
            .params
            .as_ref()
            .is_some_and(|params| params.contains_key("aggregations")));
        Ok(transform)
    }

    /// Create an Aggregate transformation.
    fn create_aggregate_transformation(
        _column: &str,
        params: &str,
    ) -> Result<Transformation, TransformationFactoryError> {
        let raw_params = parse_factory_params(params)?;
        let aggregate_params = parse_aggregate_params(&raw_params).map_err(factory_param_error)?;

        let mut params_map = HashMap::new();
        if !aggregate_params.group_by.is_empty() {
            params_map.insert(
                "group_by".to_string(),
                canonical_string_array_json("group_by", &aggregate_params.group_by)
                    .map_err(factory_param_error)?,
            );
        }
        params_map.insert(
            "aggregations".to_string(),
            canonical_aggregations_json(&aggregate_params.aggregations)
                .map_err(factory_param_error)?,
        );

        let transform = Transformation::new("Aggregate", "", "").with_params(params_map);
        assert_eq!(transform.type_name.as_str(), "Aggregate");
        assert!(transform
            .params
            .as_ref()
            .is_some_and(|params| params.contains_key("aggregations")));
        Ok(transform)
    }

    fn parse_boolean_parameter(
        param_name: &str,
        value: &str,
    ) -> Result<bool, TransformationFactoryError> {
        value.parse::<bool>().map_err(|_| {
            TransformationFactoryError::InvalidParameters(format!(
                "{param_name} must be 'true' or 'false'"
            ))
        })
    }

    fn validate_filter_parameters(params: &str) -> Result<(), TransformationFactoryError> {
        if params.trim().is_empty() {
            return Err(TransformationFactoryError::MissingParameter(
                "condition".to_string(),
            ));
        }
        Ok(())
    }

    fn validate_export_parameters(params: &str) -> Result<(), TransformationFactoryError> {
        if params.trim().is_empty() {
            return Err(TransformationFactoryError::MissingParameter(
                "export configuration".to_string(),
            ));
        }
        if !params.contains("output_path=") {
            return Err(TransformationFactoryError::MissingParameter(
                "output_path".to_string(),
            ));
        }
        Ok(())
    }

    fn validate_json_array_parameter_present(
        params: &str,
        param_name: &str,
    ) -> Result<(), TransformationFactoryError> {
        let values = Self::parse_json_array_parameter(params, param_name)?;
        if values.is_empty() {
            return Err(TransformationFactoryError::MissingParameter(
                param_name.to_string(),
            ));
        }
        Ok(())
    }

    fn validate_rename_parameters(params: &str) -> Result<(), TransformationFactoryError> {
        if params.trim().is_empty() {
            return Err(TransformationFactoryError::MissingParameter(
                "new_name".to_string(),
            ));
        }
        if !params.contains("new_name=") {
            return Err(TransformationFactoryError::MissingParameter(
                "new_name".to_string(),
            ));
        }
        Ok(())
    }

    fn validate_sort_parameters(params: &str) -> Result<(), TransformationFactoryError> {
        if params.trim().is_empty() {
            return Err(TransformationFactoryError::MissingParameter(
                "sort configuration".to_string(),
            ));
        }
        let raw_params = parse_factory_params(params)?;
        parse_sort_params(&raw_params, "")
            .map(|_| ())
            .map_err(factory_param_error)
    }

    fn validate_group_by_parameters(params: &str) -> Result<(), TransformationFactoryError> {
        let raw_params = parse_factory_params(params)?;
        parse_group_by_params(&raw_params)
            .map(|_| ())
            .map_err(factory_param_error)
    }

    fn validate_aggregate_parameters(params: &str) -> Result<(), TransformationFactoryError> {
        let raw_params = parse_factory_params(params)?;
        parse_aggregate_params(&raw_params)
            .map(|_| ())
            .map_err(factory_param_error)
    }

    /// Parse JSON array parameter from parameter string
    fn parse_json_array_parameter(
        params: &str,
        param_name: &str,
    ) -> Result<Vec<String>, TransformationFactoryError> {
        // Look for the parameter prefix and extract everything after it as JSON
        if let Some(param_start_index) = params.find(&format!("{param_name}=")) {
            let prefix_end_index = param_start_index
                .saturating_add(param_name.len())
                .saturating_add(1);
            debug_assert!(prefix_end_index <= params.len());
            let json_part = &params[prefix_end_index..]; // Skip "param_name="

            // Find the end of the JSON array (look for the closing bracket)
            let json_str = if json_part.starts_with('[') {
                if let Some(bracket_end_index) = json_part.find(']') {
                    let json_end_index = bracket_end_index.saturating_add(1);
                    debug_assert!(json_end_index <= json_part.len());
                    &json_part[..json_end_index] // Include the closing bracket
                } else {
                    json_part // Fallback to the entire string
                }
            } else {
                // Not a JSON array, might be a single value
                let comma_end_index = json_part.find(',').unwrap_or(json_part.len());
                &json_part[..comma_end_index]
            };

            serde_json::from_str(json_str.trim()).map_err(|e| {
                TransformationFactoryError::InvalidParameters(format!(
                    "{param_name} must be a valid JSON array: {e}"
                ))
            })
        } else {
            Ok(Vec::new())
        }
    }

    /// Get list of available data transformations
    pub fn get_available_transformations() -> Vec<String> {
        vec![
            "Filter".to_string(),
            "Export".to_string(),
            "RemoveColumn".to_string(),
            "ReorderColumns".to_string(),
            "RenameColumn".to_string(),
            "Sort".to_string(),
            "Deduplicate".to_string(),
            // Aggregate transformations
            "Sum".to_string(),
            "Count".to_string(),
            "Average".to_string(),
            "Min".to_string(),
            "Max".to_string(),
            "GroupBy".to_string(),
            "Aggregate".to_string(),
        ]
    }

    /// Get transformation description for UI display
    pub fn get_transformation_description(transformation_type: &str) -> Option<String> {
        let description = match transformation_type {
            "Filter" => Some("Filter rows based on specified conditions".to_string()),
            "Export" => Some("Export data to specified format and location".to_string()),
            "RemoveColumn" => Some("Remove specified columns from dataset".to_string()),
            "ReorderColumns" => Some("Reorder columns in specified sequence".to_string()),
            "RenameColumn" => Some("Rename a column to a new name".to_string()),
            "Sort" => Some("Sort data by specified column".to_string()),
            "Deduplicate" => Some("Remove duplicate rows from dataset".to_string()),
            "GroupBy" => Some("Group rows and apply aggregate functions".to_string()),
            "Aggregate" => Some("Aggregate rows with optional grouping".to_string()),
            _ => None,
        };

        if let Some(description) = description.as_ref() {
            assert!(!description.is_empty());
            assert!(!description.contains('\n'));
        }

        description
    }

    /// Get parameter requirements for a transformation
    pub fn get_parameter_requirements(transformation_type: &str) -> Option<String> {
        let requirements = match transformation_type {
            "Filter" => Some("Condition expression (e.g., 'age > 18')".to_string()),
            "Export" => Some("output_path=file.csv,format=csv,overwrite=true".to_string()),
            "RemoveColumn" => Some("columns=[\"col1\",\"col2\"]".to_string()),
            "ReorderColumns" => Some("column_order=[\"col1\",\"col2\",\"col3\"]".to_string()),
            "RenameColumn" => Some("new_name=new_column_name".to_string()),
            "Sort" => {
                Some("columns=[{\"column\":\"sort_column\",\"descending\":false}]".to_string())
            }
            "Deduplicate" => Some("columns=[\"col1\",\"col2\"],keep=first (optional)".to_string()),
            "GroupBy" => Some(
                "columns=[\"region\"],aggregations=[{\"column\":\"amount\",\"function\":\"sum\",\"alias\":\"amount_sum\"}]"
                    .to_string(),
            ),
            "Aggregate" => Some(
                "aggregations=[{\"column\":\"amount\",\"function\":\"sum\",\"alias\":\"amount_sum\"}]"
                    .to_string(),
            ),
            _ => None,
        };

        if let Some(requirements) = requirements.as_ref() {
            assert!(!requirements.is_empty());
            assert!(!requirements.contains('\n'));
        }

        requirements
    }

    /// Validate parameters before creating transformation
    pub fn validate_parameters(
        transformation_type: &str,
        params: &str,
    ) -> Result<(), TransformationFactoryError> {
        assert!(!transformation_type.trim().is_empty());
        if params.contains('\n') {
            assert!(params.contains('='));
        }

        match transformation_type {
            "Filter" => Self::validate_filter_parameters(params),
            "Export" => Self::validate_export_parameters(params),
            "RemoveColumn" => Self::validate_json_array_parameter_present(params, "columns"),
            "ReorderColumns" => Self::validate_json_array_parameter_present(params, "column_order"),
            "RenameColumn" => Self::validate_rename_parameters(params),
            "Sort" => Self::validate_sort_parameters(params),
            "Deduplicate" => {
                let raw_params = parse_factory_params(params)?;
                parse_deduplicate_params(&raw_params)
                    .map(|_| ())
                    .map_err(factory_param_error)
            }
            "GroupBy" => Self::validate_group_by_parameters(params),
            "Aggregate" => Self::validate_aggregate_parameters(params),
            _ => Err(TransformationFactoryError::UnknownType(
                transformation_type.to_string(),
            )),
        }
    }
}
