pub struct ModTransformation;

impl TransformationDefinition for ModTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "Mod".to_string(),
            category: TransformationCategory::Numeric,
            description: "Calculate remainder after division (modulo)".to_string(),
            parameters: vec![ParameterDef {
                name: super::common::PARAM_DIVISOR.to_string(),
                param_type: ParameterType::Number {
                    min: None,
                    max: None,
                },
                required: true,
                default_value: None,
                description: "Number to divide by".to_string(),
                validation: None,
                ui_hint: UiHint::NumberInput,
            }],
            output_modes: vec![OutputMode::Replace],
            examples: vec![super::common::create_numeric_example(
                super::common::NumericExample {
                    input: "10",
                    output: "1",
                    param_name: super::common::PARAM_DIVISOR,
                    param_value: "3",
                    description: "10 mod 3 equals 1",
                },
            )],
            validation_rules: vec![],
            performance_hints: PerformanceHints::moderate_complex(),
            memory_hints: MemoryHints::moderate_memory(),
        }
    }

    fn execute(&self, args: &TransformationArgs) -> Result<Expr, SchemaError> {
        let divisor =
            super::common::parse_numeric_param(&args.params, super::common::PARAM_DIVISOR)
                .map_err(|e| match e {
                    ParamValidationError::MissingParameter(_) => SchemaError::MissingParameter {
                        transformation: "Mod".to_string(),
                        parameter: super::common::PARAM_DIVISOR.to_string(),
                    },
                    ParamValidationError::InvalidParameter { .. } => {
                        SchemaError::InvalidParameterValue {
                            parameter: super::common::PARAM_DIVISOR.to_string(),
                            value: args
                                .params
                                .get(super::common::PARAM_DIVISOR)
                                .unwrap_or(&"".to_string())
                                .clone(),
                            reason: "must be a valid number".to_string(),
                        }
                    }
                    ParamValidationError::ColumnTypeMismatch { .. }
                    | ParamValidationError::ValidationFailed(_) => {
                        SchemaError::InvalidParameterValue {
                            parameter: super::common::PARAM_DIVISOR.to_string(),
                            value: args
                                .params
                                .get(super::common::PARAM_DIVISOR)
                                .unwrap_or(&"".to_string())
                                .clone(),
                            reason: "validation failed".to_string(),
                        }
                    }
                })?;

        if divisor == 0.0 {
            return Err(SchemaError::InvalidParameterValue {
                parameter: super::common::PARAM_DIVISOR.to_string(),
                value: divisor.to_string(),
                reason: "cannot calculate modulo with zero".to_string(),
            });
        }

        Ok(col(&args.column).cast(DataType::Float64) % lit(divisor))
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        super::common::validate_numeric_param_non_zero(params, super::common::PARAM_DIVISOR)
    }
}
