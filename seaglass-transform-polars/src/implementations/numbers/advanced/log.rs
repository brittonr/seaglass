pub struct LogTransformation;

impl TransformationDefinition for LogTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "Log".to_string(),
            category: TransformationCategory::Numeric,
            description: "Calculate natural logarithm of numbers".to_string(),
            parameters: vec![ParameterDef {
                name: super::common::PARAM_BASE.to_string(),
                param_type: ParameterType::Number {
                    min: Some(0.0),
                    max: None,
                },
                required: false,
                default_value: Some("2.718281828459045".to_string()),
                description: "Logarithm base as a number (default: e's value)".to_string(),
                validation: None,
                ui_hint: UiHint::NumberInput,
            }],
            output_modes: vec![OutputMode::Replace],
            examples: vec![super::common::create_simple_numeric_example(
                super::common::SimpleNumericExample {
                    input: "2.718",
                    output: "1",
                    description: "Natural log of e is 1",
                },
            )],
            validation_rules: vec![],
            performance_hints: PerformanceHints::moderate_complex(),
            memory_hints: MemoryHints::moderate_memory(),
        }
    }

    fn execute(&self, args: &TransformationArgs) -> Result<Expr, SchemaError> {
        // Omit base for the natural logarithm; an explicit value is always numeric.
        let Some(base) = args.params.get(super::common::PARAM_BASE) else {
            return Ok(col(&args.column).strict_cast(DataType::Float64).map(
                |s| Ok(s.f64()?.apply_values(f64::ln).into_column()),
                |_, _| Ok(Field::new("".into(), DataType::Float64)),
            ));
        };

        {
            // Parse the base
            let base_value =
                base.parse::<f64>()
                    .map_err(|_| SchemaError::InvalidParameterValue {
                        parameter: super::common::PARAM_BASE.to_string(),
                        value: base.to_string(),
                        reason: "must be a valid number".to_string(),
                    })?;

            // `NaN` compares false with everything, so the range check alone let it (and an
            // overflowing literal such as `1e400`) reach `log` and turn the column into NaN.
            if !base_value.is_finite() {
                return Err(SchemaError::InvalidParameterValue {
                    parameter: super::common::PARAM_BASE.to_string(),
                    value: base.to_string(),
                    reason: "must be finite".to_string(),
                });
            }
            if base_value <= 0.0 || base_value == 1.0 {
                return Err(SchemaError::InvalidParameterValue {
                    parameter: super::common::PARAM_BASE.to_string(),
                    value: base.to_string(),
                    reason: "must be positive and not equal to 1".to_string(),
                });
            }

            // Log with custom base using map
            Ok(col(&args.column).strict_cast(DataType::Float64).map(
                move |s| {
                    Ok(s.f64()?
                        .apply_values(move |v| v.log(base_value))
                        .into_column())
                },
                |_, _| Ok(Field::new("".into(), DataType::Float64)),
            ))
        }
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "the pinned compiler rejects const evaluation because this helper uses allocation-backed, trait, or backend operations"
        )
    )]
    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        if let Some(key) = params
            .keys()
            .find(|key| key.as_str() != super::common::PARAM_BASE)
        {
            return Err(ParamValidationError::InvalidParameter {
                parameter: key.clone(),
                message: "unknown parameter".to_string(),
            });
        }
        if let Some(base) = params.get(super::common::PARAM_BASE) {
            match base.parse::<f64>() {
                Ok(v) if !v.is_finite() => {
                    return Err(ParamValidationError::InvalidParameter {
                        parameter: super::common::PARAM_BASE.to_string(),
                        message: "must be finite".to_string(),
                    });
                }
                Ok(v) if v <= 0.0 || v == 1.0 => {
                    return Err(ParamValidationError::InvalidParameter {
                        parameter: super::common::PARAM_BASE.to_string(),
                        message: "must be positive and not equal to 1".to_string(),
                    });
                }
                Err(_) => {
                    return Err(ParamValidationError::InvalidParameter {
                        parameter: super::common::PARAM_BASE.to_string(),
                        message: "must be a valid number".to_string(),
                    });
                }
                Ok(_) => {}
            }
        }

        Ok(())
    }
}

// ============================================================================
// MODULO TRANSFORMATION
// ============================================================================

// Mod transformation - modulo operation
