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
        // The typed contract rejects a missing, unparseable, non-finite (`NaN`, `inf`,
        // `1e400`), or zero divisor; `parse_numeric_param` alone let `inf` through and the
        // macro path already refused it.
        let divisor = super::common::parse_non_zero_numeric_value_param(
            &args.params,
            super::common::PARAM_DIVISOR,
        )
        .map_err(|error| match error {
            super::common::NumericValueParamError::Missing { parameter } => {
                SchemaError::MissingParameter {
                    transformation: "Mod".to_string(),
                    parameter,
                }
            }
            super::common::NumericValueParamError::Zero { parameter, .. } => {
                SchemaError::InvalidParameterValue {
                    parameter,
                    value: args
                        .params
                        .get(super::common::PARAM_DIVISOR)
                        .cloned()
                        .unwrap_or_default(),
                    reason: "cannot calculate modulo with zero".to_string(),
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
            super::common::NumericValueParamError::UnsupportedParameter { parameter, value } => {
                SchemaError::InvalidParameterValue {
                    parameter,
                    value,
                    reason: "unsupported parameter".to_string(),
                }
            }
        })?;

        Ok(col(&args.column).strict_cast(DataType::Float64) % lit(divisor.value()))
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        super::common::validate_non_zero_numeric_value_param(params, super::common::PARAM_DIVISOR)
    }
}
