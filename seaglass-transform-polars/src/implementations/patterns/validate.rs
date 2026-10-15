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

        // Validate regex input without hidden process state.
        seaglass_types::regex_cache::compile_regex_pattern(pattern).map_err(|e| {
            SchemaError::InvalidParameterValue {
                parameter: "pattern".to_string(),
                value: pattern.clone(),
                reason: format!("Invalid regex: {e}"),
            }
        })?;

        Ok(col(&args.column).str().contains(lit(pattern.clone()), true))
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        if !params.contains_key("pattern") {
            return Err(ParamValidationError::MissingParameter(
                "pattern".to_string(),
            ));
        }

        // Validate regex input without hidden process state.
        if let Some(pattern) = params.get("pattern") {
            if let Err(e) = seaglass_types::regex_cache::compile_regex_pattern(pattern) {
                return Err(ParamValidationError::InvalidParameter {
                    parameter: "pattern".to_string(),
                    message: format!("Invalid regex: {e}"),
                });
            }
        }

        Ok(())
    }
}

// RegexReplace transformation - replace text matching a pattern
