pub struct AverageTransformation;

impl TransformationDefinition for AverageTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "Average".to_string(),
            category: TransformationCategory::Data,
            description: "Add a column with average values (window function - preserves all rows)"
                .to_string(),
            parameters: vec![
                ParameterDef {
                    name: "group_by".to_string(),
                    param_type: ParameterType::String,
                    required: false,
                    default_value: None,
                    description: "Optional: Calculate average within groups (window partition)"
                        .to_string(),
                    validation: None,
                    ui_hint: UiHint::MultiColumnSelector,
                },
                ParameterDef {
                    name: "alias".to_string(),
                    param_type: ParameterType::String,
                    required: false,
                    default_value: None,
                    description: "Name for the average column (default: column_avg)".to_string(),
                    validation: None,
                    ui_hint: UiHint::TextField,
                },
            ],
            output_modes: vec![OutputMode::NewColumn],
            examples: vec![Example {
                input: "score: 80, 90, 75, 85".to_string(),
                params: HashMap::new(),
                output: "score: 80, 90, 75, 85; score_avg: 82.5, 82.5, 82.5, 82.5".to_string(),
                description: Some("Average added as new column to all rows".to_string()),
            }],
            validation_rules: vec![],
            performance_hints: PerformanceHints::moderate_complex(),
            memory_hints: MemoryHints::moderate_memory(),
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

// GroupBy transformation - groups data by specified columns with multiple aggregations
