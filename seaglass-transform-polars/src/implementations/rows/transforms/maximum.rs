pub struct MaxTransformation;

impl TransformationDefinition for MaxTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "Max".to_string(),
            category: TransformationCategory::Data,
            description: "Add a column with maximum values (window function - preserves all rows)"
                .to_string(),
            parameters: vec![
                ParameterDef {
                    name: "group_by".to_string(),
                    param_type: ParameterType::String,
                    required: false,
                    default_value: None,
                    description: "Optional: Find maximum within groups (window partition)"
                        .to_string(),
                    validation: None,
                    ui_hint: UiHint::MultiColumnSelector,
                },
                ParameterDef {
                    name: "alias".to_string(),
                    param_type: ParameterType::String,
                    required: false,
                    default_value: None,
                    description: "Name for the maximum column (default: column_max)".to_string(),
                    validation: None,
                    ui_hint: UiHint::TextField,
                },
            ],
            output_modes: vec![OutputMode::NewColumn],
            examples: vec![Example {
                input: "score: 80, 95, 75, 90".to_string(),
                params: HashMap::new(),
                output: "score: 80, 95, 75, 90; score_max: 95, 95, 95, 95".to_string(),
                description: Some("Maximum added as new column to all rows".to_string()),
            }],
            validation_rules: vec![],
            performance_hints: PerformanceHints::moderate_complex(),
            memory_hints: MemoryHints::low_memory(),
        }
    }

    fn execute(&self, _args: &TransformationArgs) -> Result<Expr, SchemaError> {
        Ok(lit(true))
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        reject_unknown_row_params(params, &["group_by", "alias"])
    }
}

// Build all Polars-backed data transformations in deterministic registration order.
