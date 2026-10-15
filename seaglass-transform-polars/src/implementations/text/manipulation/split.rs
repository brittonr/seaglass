pub struct SplitTransformation;

impl TransformationDefinition for SplitTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "Split".to_string(),
            category: TransformationCategory::String,
            description: "Split text by delimiter, optionally extracting a specific index"
                .to_string(),
            parameters: vec![
                ParameterDef {
                    name: super::common::PARAM_DELIMITER.to_string(),
                    param_type: ParameterType::String,
                    required: true,
                    default_value: None,
                    description: "Delimiter to split by".to_string(),
                    validation: None,
                    ui_hint: UiHint::TextField,
                },
                ParameterDef {
                    name: super::common::PARAM_INDEX.to_string(),
                    param_type: ParameterType::Integer {
                        min: Some(0),
                        max: None,
                    },
                    required: false,
                    default_value: None,
                    description: "Index of split element to extract (optional)".to_string(),
                    validation: None,
                    ui_hint: UiHint::NumberInput,
                },
            ],
            output_modes: vec![OutputMode::Replace],
            examples: vec![super::common::create_example(
                super::common::StringExample {
                    input: "apple,banana,cherry",
                    output: "banana",
                    params: vec![("delimiter", ","), ("index", "1")],
                    description: "Split by comma and get second element",
                },
            )],
            validation_rules: vec![ValidationRule::ColumnType(RegistryColumnType::String)],
            performance_hints: PerformanceHints::moderate_complex(),
            memory_hints: MemoryHints::moderate_memory(),
        }
    }

    fn execute(&self, args: &TransformationArgs) -> Result<Expr, SchemaError> {
        let split_separator = crate::errors::TransformationErrorUtils::get_required_param(
            &args.params,
            super::common::PARAM_DELIMITER,
            "Split",
        )?;

        let index = args
            .params
            .get(super::common::PARAM_INDEX)
            .and_then(|i| i.parse::<usize>().ok());

        match index {
            Some(split_index) => Ok(col(&args.column)
                .str()
                .split(lit(split_separator.clone()))
                .list()
                .get(lit(split_index as i64), true)),
            None => Ok(col(&args.column).str().split(lit(split_separator.clone()))),
        }
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        // Check required parameters
        if !params.contains_key(super::common::PARAM_DELIMITER) {
            return Err(ParamValidationError::MissingParameter(
                super::common::PARAM_DELIMITER.to_string(),
            ));
        }

        // Validate index parameter if present
        if let Some(index) = params.get(super::common::PARAM_INDEX) {
            if index.parse::<usize>().is_err() {
                return Err(ParamValidationError::InvalidParameter {
                    parameter: super::common::PARAM_INDEX.to_string(),
                    message: "must be a positive integer".to_string(),
                });
            }
        }

        Ok(())
    }
}

// Concatenate transformation - joins two columns together
