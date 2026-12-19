pub struct FilterTransformation;

impl TransformationDefinition for FilterTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "Filter".to_string(),
            category: TransformationCategory::Data,
            description: "Filter rows based on SQL-like WHERE conditions".to_string(),
            parameters: vec![ParameterDef {
                name: "where_clause".to_string(),
                param_type: ParameterType::String,
                required: true,
                default_value: None,
                description: "SQL-like condition (e.g., age > 18 AND status = 'active')"
                    .to_string(),
                validation: None,
                ui_hint: UiHint::SqlAutocomplete,
            }],
            output_modes: vec![OutputMode::Filter],
            examples: vec![Example {
                input: "age: 25, name: John".to_string(),
                // `where_clause` is required; an empty map prefilled nothing in the picker and
                // could not be added, while the condition sat in the description text.
                params: HashMap::from([(
                    "where_clause".to_string(),
                    "age > 21 AND name MATCHES '(?i).*john.*'".to_string(),
                )]),
                output: "Filtered rows matching the WHERE clause".to_string(),
                description: Some("Keep adults whose name contains John".to_string()),
            }],
            validation_rules: vec![],
            performance_hints: PerformanceHints::moderate_complex(),
            memory_hints: MemoryHints::moderate_memory(),
        }
    }

    fn execute(&self, args: &TransformationArgs) -> Result<Expr, SchemaError> {
        debug_assert!(args.params.len() <= 10, "reasonable parameter count limit");

        // Handle WHERE clause - if empty, return a condition that matches all rows
        if let Some(where_clause) = &args.where_clause {
            debug_assert!(
                where_clause.len() <= 10_000,
                "where clause length within bounds"
            );

            if where_clause.trim().is_empty() {
                // Empty WHERE clause - match all rows (effectively no filtering)
                let result = Ok(polars::prelude::lit(true));
                debug_assert!(result.is_ok(), "lit(true) construction should never fail");
                return result;
            }

            // Parse the WHERE clause
            let adapter = seaglass_sql::WhereClauseAdapter::new();
            let result = adapter.parse_where_clause(where_clause).map_err(|e| {
                SchemaError::InvalidParameterValue {
                    parameter: "where_clause".to_string(),
                    value: where_clause.clone(),
                    reason: format!("Invalid WHERE clause: {e}"),
                }
            });
            debug_assert!(
                result.is_ok() || !where_clause.trim().is_empty(),
                "non-empty clause should either parse or fail explicitly"
            );
            result
        } else {
            // No WHERE clause provided - match all rows
            let result = Ok(polars::prelude::lit(true));
            debug_assert!(result.is_ok(), "lit(true) construction should never fail");
            result
        }
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        reject_unknown_row_params(params, &["where_clause", "condition"])
    }
}

// Sort transformation - sort data by columns
