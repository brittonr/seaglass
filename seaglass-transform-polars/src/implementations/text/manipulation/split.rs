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

        // Polkars' `str.split` with an empty literal returns each input unchanged, so an empty
        // delimiter looked like a successful step that split nothing.
        if split_separator.is_empty() {
            return Err(SchemaError::InvalidParameterValue {
                parameter: super::common::PARAM_DELIMITER.to_string(),
                value: split_separator.clone(),
                reason: "Split: must not be empty; there is no literal text to split on"
                    .to_string(),
            });
        }

        let index = crate::errors::TransformationErrorUtils::parse_optional_nonnegative_integer(
            &args.params,
            super::common::PARAM_INDEX,
        )?;

        match index {
            Some(split_index) => Ok(crate::implementations::text::common::text_source(&args.column)
                .str()
                .split(lit(split_separator.clone()))
                .list()
                .get(lit(i64::from(split_index)), true)),
            None => Ok(crate::implementations::text::common::text_source(&args.column).str().split(lit(split_separator.clone()))),
        }
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        super::common::reject_unknown_text_params(
            params,
            &[super::common::PARAM_DELIMITER, super::common::PARAM_INDEX],
        )?;
        // Check required parameters
        let Some(delimiter) = params.get(super::common::PARAM_DELIMITER) else {
            return Err(ParamValidationError::MissingParameter(
                super::common::PARAM_DELIMITER.to_string(),
            ));
        };
        if delimiter.is_empty() {
            return Err(ParamValidationError::InvalidParameter {
                parameter: super::common::PARAM_DELIMITER.to_string(),
                message: "must not be empty".to_string(),
            });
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
