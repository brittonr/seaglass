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
                default_value: Some("e".to_string()),
                description: "Logarithm base (default: e for natural log)".to_string(),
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
        // Get base parameter, default to natural log if not specified
        let base = args
            .params
            .get(super::common::PARAM_BASE)
            .map(|s| s.as_str())
            .unwrap_or("e");

        if base == "e" || base.is_empty() {
            // Natural logarithm
            // Natural log using map
            Ok(col(&args.column).cast(DataType::Float64).map(
                |s| {
                    Ok(s.f64()?
                        .apply(|opt_val| opt_val.map(|v| v.ln()))
                        .into_column())
                },
                |_, _| Ok(Field::new("".into(), DataType::Float64)),
            ))
        } else {
            // Parse the base
            let base_value =
                base.parse::<f64>()
                    .map_err(|_| SchemaError::InvalidParameterValue {
                        parameter: super::common::PARAM_BASE.to_string(),
                        value: base.to_string(),
                        reason: "must be a valid number or 'e'".to_string(),
                    })?;

            if base_value <= 0.0 || base_value == 1.0 {
                return Err(SchemaError::InvalidParameterValue {
                    parameter: super::common::PARAM_BASE.to_string(),
                    value: base.to_string(),
                    reason: "must be positive and not equal to 1".to_string(),
                });
            }

            // Log with custom base using map
            Ok(col(&args.column).cast(DataType::Float64).map(
                move |s| {
                    Ok(s.f64()?
                        .apply(|opt_val| opt_val.map(|v| v.log(base_value)))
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
        if let Some(base) = params.get(super::common::PARAM_BASE) {
            if base != "e" && !base.is_empty() {
                match base.parse::<f64>() {
                    Ok(v) if v <= 0.0 || v == 1.0 => {
                        return Err(ParamValidationError::InvalidParameter {
                            parameter: super::common::PARAM_BASE.to_string(),
                            message: "must be positive and not equal to 1".to_string(),
                        });
                    }
                    Err(_) => {
                        return Err(ParamValidationError::InvalidParameter {
                            parameter: super::common::PARAM_BASE.to_string(),
                            message: "must be a valid number or 'e'".to_string(),
                        });
                    }
                    Ok(_) => {}
                }
            }
        }

        Ok(())
    }
}

// ============================================================================
// MODULO TRANSFORMATION
// ============================================================================

// Mod transformation - modulo operation
