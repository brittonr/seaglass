pub struct FillNullTransformation;

impl TransformationDefinition for FillNullTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "FillNull".to_string(),
            category: TransformationCategory::Data,
            description: "Fill null values with a specified value".to_string(),
            parameters: vec![ParameterDef {
                name: "value".to_string(),
                param_type: ParameterType::String,
                required: true,
                default_value: None,
                description: "Value to fill nulls with".to_string(),
                validation: None,
                ui_hint: UiHint::TextField,
            }],
            output_modes: vec![OutputMode::Replace],
            examples: vec![Example {
                input: "Column with null values".to_string(),
                params: {
                    let mut map = HashMap::new();
                    map.insert("value".to_string(), "N/A".to_string());
                    map
                },
                output: "Column with nulls replaced by N/A".to_string(),
                description: Some("Fill null values with N/A".to_string()),
            }],
            validation_rules: vec![],
            performance_hints: PerformanceHints::moderate_complex(),
            memory_hints: MemoryHints::moderate_memory(),
        }
    }

    fn execute(&self, args: &TransformationArgs) -> Result<Expr, SchemaError> {
        debug_assert!(!args.column.is_empty(), "column name cannot be empty");
        debug_assert!(args.params.len() <= 10, "reasonable parameter count limit");

        let value = args
            .params
            .get("value")
            .ok_or_else(|| SchemaError::MissingParameter {
                transformation: "FillNull".to_string(),
                parameter: "value".to_string(),
            })?;

        debug_assert!(value.len() <= 10_000, "fill value length within bounds");

        let result = Ok(col(&args.column).fill_null(lit(value.clone())));
        debug_assert!(
            result.is_ok(),
            "fill_null expression construction should never fail"
        );
        result
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        if !params.contains_key("value") {
            return Err(ParamValidationError::MissingParameter("value".to_string()));
        }
        Ok(())
    }
}

// Tiger Style: AggregateTransformation is now imported from data_registry (see imports at top)
// to eliminate duplicate code. The data_registry version validates all required fields.

// Sum transformation - calculates the sum of numeric values
