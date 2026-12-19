pub struct CountTransformation;

impl TransformationDefinition for CountTransformation {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "the pinned compiler rejects const evaluation because this helper uses allocation-backed, trait, or backend operations"
        )
    )]
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "Count".to_string(),
            category: TransformationCategory::Data,
            description: "Add a column with row counts (window function - preserves all rows)"
                .to_string(),
            parameters: vec![
                ParameterDef {
                    name: "group_by".to_string(),
                    param_type: ParameterType::String,
                    required: false,
                    default_value: None,
                    description: "Optional: Count rows within groups (window partition)"
                        .to_string(),
                    validation: None,
                    ui_hint: UiHint::MultiColumnSelector,
                },
                ParameterDef {
                    name: "count_nulls".to_string(),
                    param_type: ParameterType::Boolean,
                    required: false,
                    default_value: Some("true".to_string()),
                    description: "Include null values in count".to_string(),
                    validation: None,
                    ui_hint: UiHint::Checkbox,
                },
            ],
            output_modes: vec![OutputMode::NewColumn],
            examples: vec![
                Example {
                    input: "Multiple rows of data".to_string(),
                    params: HashMap::new(),
                    output: "count: 42".to_string(),
                    description: Some("Count all rows".to_string()),
                },
                Example {
                    input: "status: active, active, inactive, active".to_string(),
                    params: {
                        let mut map = HashMap::new();
                        map.insert("group_by".to_string(), "status".to_string());
                        map
                    },
                    output: "status: active, inactive; count: 3, 1".to_string(),
                    description: Some("Count by status".to_string()),
                },
            ],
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
        reject_unknown_row_params(params, &["group_by", "count_nulls"])?;
        if let Some(count_nulls) = params.get("count_nulls") {
            if count_nulls.parse::<bool>().is_err() {
                return Err(ParamValidationError::InvalidParameter {
                    parameter: "count_nulls".to_string(),
                    message: "must be true or false".to_string(),
                });
            }
        }
        Ok(())
    }
}

// Average transformation - calculates the average/mean
