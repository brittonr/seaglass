pub struct SumTransformation;

impl TransformationDefinition for SumTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "Sum".to_string(),
            category: TransformationCategory::Data,
            description: "Add a column with sum values (window function - preserves all rows)"
                .to_string(),
            parameters: vec![
                ParameterDef {
                    name: "group_by".to_string(),
                    param_type: ParameterType::String,
                    required: false,
                    default_value: None,
                    description: "Optional: Calculate sum within groups (window partition)"
                        .to_string(),
                    validation: None,
                    ui_hint: UiHint::MultiColumnSelector,
                },
                ParameterDef {
                    name: "alias".to_string(),
                    param_type: ParameterType::String,
                    required: false,
                    default_value: None,
                    description: "Name for the result column (default: column_sum)".to_string(),
                    validation: None,
                    ui_hint: UiHint::TextField,
                },
            ],
            output_modes: vec![OutputMode::NewColumn],
            examples: vec![
                Example {
                    input: "sales: 100, 200, 150, 300".to_string(),
                    params: HashMap::new(),
                    output: "sales_sum: 750".to_string(),
                    description: Some("Sum all values".to_string()),
                },
                Example {
                    input: "company: A, A, B, B; sales: 100, 50, 200, 75".to_string(),
                    params: {
                        let mut map = HashMap::new();
                        map.insert("group_by".to_string(), "company".to_string());
                        map
                    },
                    output: "company: A, B; sales_sum: 150, 275".to_string(),
                    description: Some("Sum sales by company".to_string()),
                },
            ],
            validation_rules: vec![],
            performance_hints: PerformanceHints::moderate_complex(),
            memory_hints: MemoryHints::moderate_memory(),
        }
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "the pinned compiler rejects const evaluation because this helper uses allocation-backed, trait, or backend operations"
        )
    )]
    fn execute(&self, _args: &TransformationArgs) -> Result<Expr, SchemaError> {
        // Return dummy expression - actual aggregation is handled by the executor
        Ok(lit(true))
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        reject_unknown_row_params(params, &["group_by", "alias"])
    }
}

// Count transformation - counts rows
