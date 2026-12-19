pub struct SubstringTransformation;

impl TransformationDefinition for SubstringTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "Substring".to_string(),
            category: TransformationCategory::String,
            description: "Extract a substring from text".to_string(),
            parameters: vec![
                ParameterDef {
                    name: super::common::PARAM_START.to_string(),
                    param_type: ParameterType::Integer {
                        min: None,
                        max: None,
                    },
                    required: true,
                    default_value: None,
                    description: "Starting position (0-based)".to_string(),
                    validation: None,
                    ui_hint: UiHint::NumberInput,
                },
                ParameterDef {
                    name: super::common::PARAM_LENGTH.to_string(),
                    param_type: ParameterType::Integer {
                        min: Some(0),
                        max: None,
                    },
                    required: false,
                    default_value: None,
                    description: "Number of characters to extract (optional)".to_string(),
                    validation: None,
                    ui_hint: UiHint::NumberInput,
                },
            ],
            output_modes: vec![OutputMode::Replace],
            examples: vec![super::common::create_example(
                super::common::StringExample {
                    input: "Hello World",
                    output: "World",
                    params: vec![("start", "6"), ("length", "5")],
                    description: "Extract 'World' from position 6",
                },
            )],
            validation_rules: vec![ValidationRule::ColumnType(RegistryColumnType::String)],
            performance_hints: PerformanceHints::moderate_complex(),
            memory_hints: MemoryHints::moderate_memory(),
        }
    }

    fn execute(&self, args: &TransformationArgs) -> Result<Expr, SchemaError> {
        let start = crate::errors::TransformationErrorUtils::parse_required_integer(
            &args.params,
            super::common::PARAM_START,
            "Substring",
        )?;

        let substring_char_count =
            crate::errors::TransformationErrorUtils::parse_optional_nonnegative_integer(
                &args.params,
                super::common::PARAM_LENGTH,
            )?;

        if let Some(len) = substring_char_count {
            Ok(crate::implementations::text::common::text_source(&args.column).str().slice(lit(start), lit(len)))
        } else {
            Ok(crate::implementations::text::common::text_source(&args.column).str().slice(lit(start), lit(Null {})))
        }
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        super::common::reject_unknown_text_params(
            params,
            &[super::common::PARAM_START, super::common::PARAM_LENGTH],
        )?;
        // Validate required start parameter as integer
        crate::parameters::validate_required_integer_param(params, super::common::PARAM_START)?;

        // Validate optional length parameter as positive integer if present
        crate::parameters::validate_optional_positive_integer_param(
            params,
            super::common::PARAM_LENGTH,
        )?;

        Ok(())
    }
}

// Split transformation - splits text by delimiter
