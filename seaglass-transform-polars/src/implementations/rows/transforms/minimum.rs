pub struct MinTransformation;

impl TransformationDefinition for MinTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "Min".to_string(),
            category: TransformationCategory::Data,
            description: "Add a column with minimum values (window function - preserves all rows)"
                .to_string(),
            parameters: vec![
                ParameterDef {
                    name: "group_by".to_string(),
                    param_type: ParameterType::String,
                    required: false,
                    default_value: None,
                    description: "Optional: Find minimum within groups (window partition)"
                        .to_string(),
                    validation: None,
                    ui_hint: UiHint::MultiColumnSelector,
                },
                ParameterDef {
                    name: "alias".to_string(),
                    param_type: ParameterType::String,
                    required: false,
                    default_value: None,
                    description: "Name for the minimum column (default: column_min)".to_string(),
                    validation: None,
                    ui_hint: UiHint::TextField,
                },
            ],
            output_modes: vec![OutputMode::NewColumn],
            examples: vec![Example {
                input: "price: 10, 25, 5, 30".to_string(),
                params: HashMap::new(),
                output: "price: 10, 25, 5, 30; price_min: 5, 5, 5, 5".to_string(),
                description: Some("Minimum added as new column to all rows".to_string()),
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

// Max transformation - finds maximum values
