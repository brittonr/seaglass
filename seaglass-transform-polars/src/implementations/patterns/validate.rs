pub struct RegexValidateTransformation;

impl TransformationDefinition for RegexValidateTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "RegexValidate".to_string(),
            category: TransformationCategory::Regex,
            description: "Check if text matches a regex pattern".to_string(),
            parameters: vec![ParameterDef {
                name: "pattern".to_string(),
                param_type: ParameterType::Regex,
                required: true,
                default_value: None,
                description: "Regular expression pattern to validate against".to_string(),
                validation: Some(ParameterValidation::Custom(
                    "Valid regex pattern".to_string(),
                )),
                ui_hint: UiHint::RegexBuilder,
            }],
            output_modes: vec![OutputMode::Replace],
            examples: vec![Example {
                input: "john.doe@example.com".to_string(),
                params: {
                    let mut map = HashMap::new();
                    map.insert("pattern".to_string(), r"^[\w.]+@[\w.]+\.\w+$".to_string());
                    map
                },
                output: "true".to_string(),
                description: Some("Validate email format".to_string()),
            }],
            validation_rules: vec![ValidationRule::ColumnType(RegistryColumnType::String)],
            performance_hints: PerformanceHints::expensive(),
            memory_hints: MemoryHints::moderate_memory(),
        }
    }

    fn execute(&self, args: &TransformationArgs) -> Result<Expr, SchemaError> {
        let pattern = args
            .params
            .get("pattern")
            .ok_or_else(|| SchemaError::MissingParameter {
                transformation: "RegexValidate".to_string(),
                parameter: "pattern".to_string(),
            })?;

        let regex_source = resolve_regex_pattern(pattern).map_err(|reason| {
            SchemaError::InvalidParameterValue {
                parameter: "pattern".to_string(),
                value: pattern.clone(),
                reason,
            }
        })?;

        Ok(crate::implementations::text::common::text_source(&args.column).str().contains(lit(regex_source), true))
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        reject_unknown_params(params, &["pattern"])?;
        if !params.contains_key("pattern") {
            return Err(ParamValidationError::MissingParameter(
                "pattern".to_string(),
            ));
        }

        if let Some(pattern) = params.get("pattern") {
            resolve_regex_pattern(pattern).map_err(|message| {
                ParamValidationError::InvalidParameter {
                    parameter: "pattern".to_string(),
                    message,
                }
            })?;
        }

        Ok(())
    }
}

// RegexReplace transformation - replace text matching a pattern
