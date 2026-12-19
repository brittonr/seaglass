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
        // The typed contract rejects a missing, unparseable, or non-finite (`NaN`, `inf`,
        // `1e400`) exponent; `parse_numeric_param` alone let those through.
        let exponent = super::common::parse_required_numeric_value_param(
            &args.params,
            super::common::PARAM_EXPONENT,
        )
        .map_err(|error| match error {
            super::common::NumericValueParamError::Missing { parameter } => {
                SchemaError::MissingParameter {
                    transformation: "Power".to_string(),
                    parameter,
                }
            }
            super::common::NumericValueParamError::InvalidNumber { parameter, value } => {
                SchemaError::InvalidParameterValue {
                    parameter,
                    value,
                    reason: "must be a valid number".to_string(),
                }
            }
            super::common::NumericValueParamError::NonFinite { parameter, value } => {
                SchemaError::InvalidParameterValue {
                    parameter,
                    value,
                    reason: "must be finite".to_string(),
                }
            }
            super::common::NumericValueParamError::Zero { parameter, value }
            | super::common::NumericValueParamError::UnsupportedParameter { parameter, value } => {
                SchemaError::InvalidParameterValue {
                    parameter,
                    value,
                    reason: "unsupported parameter".to_string(),
                }
            }
        })?;

        Ok(col(&args.column)
            .strict_cast(DataType::Float64)
            .pow(lit(exponent.value())))
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        super::common::validate_required_numeric_value_param(params, super::common::PARAM_EXPONENT)
    }
}

// ============================================================================
// SQUARE ROOT TRANSFORMATION
// ============================================================================

// Sqrt transformation - square root of numbers
