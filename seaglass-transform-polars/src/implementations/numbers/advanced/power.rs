pub struct PowerTransformation;

impl TransformationDefinition for PowerTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "Power".to_string(),
            category: TransformationCategory::Numeric,
            description: "Raise each number to a power".to_string(),
            parameters: vec![ParameterDef {
                name: super::common::PARAM_EXPONENT.to_string(),
                param_type: ParameterType::Number {
                    min: None,
                    max: None,
                },
                required: true,
                default_value: None,
                description: "Exponent to raise to".to_string(),
                validation: None,
                ui_hint: UiHint::NumberInput,
            }],
            output_modes: vec![OutputMode::Replace],
            examples: vec![super::common::create_numeric_example(
                super::common::NumericExample {
                    input: "2",
                    output: "8",
                    param_name: super::common::PARAM_EXPONENT,
                    param_value: "3",
                    description: "2 raised to power 3 equals 8",
                },
            )],
            validation_rules: vec![],
            performance_hints: PerformanceHints::moderate_complex(),
            memory_hints: MemoryHints::moderate_memory(),
        }
    }

    fn execute(&self, args: &TransformationArgs) -> Result<Expr, SchemaError> {
        let exponent =
            super::common::parse_numeric_param(&args.params, super::common::PARAM_EXPONENT)
                .map_err(|e| match e {
                    ParamValidationError::MissingParameter(_) => SchemaError::MissingParameter {
                        transformation: "Power".to_string(),
                        parameter: super::common::PARAM_EXPONENT.to_string(),
                    },
                    ParamValidationError::InvalidParameter { .. } => {
                        SchemaError::InvalidParameterValue {
                            parameter: super::common::PARAM_EXPONENT.to_string(),
                            value: args
                                .params
                                .get(super::common::PARAM_EXPONENT)
                                .unwrap_or(&"".to_string())
                                .clone(),
                            reason: "must be a valid number".to_string(),
                        }
                    }
                    ParamValidationError::ColumnTypeMismatch { .. }
                    | ParamValidationError::ValidationFailed(_) => {
                        SchemaError::InvalidParameterValue {
                            parameter: super::common::PARAM_EXPONENT.to_string(),
                            value: args
                                .params
                                .get(super::common::PARAM_EXPONENT)
                                .unwrap_or(&"".to_string())
                                .clone(),
                            reason: "validation failed".to_string(),
                        }
                    }
                })?;

        Ok(col(&args.column).cast(DataType::Float64).pow(lit(exponent)))
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        super::common::validate_required_numeric_param(params, super::common::PARAM_EXPONENT)
    }
}

// ============================================================================
// SQUARE ROOT TRANSFORMATION
// ============================================================================

// Sqrt transformation - square root of numbers
