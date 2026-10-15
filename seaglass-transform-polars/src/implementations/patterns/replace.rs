pub struct RegexReplaceTransformation;

impl TransformationDefinition for RegexReplaceTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "RegexReplace".to_string(),
            category: TransformationCategory::Regex,
            description: "Replace text matching a regex pattern".to_string(),
            parameters: vec![
                ParameterDef {
                    name: "pattern".to_string(),
                    param_type: ParameterType::Regex,
                    required: true,
                    default_value: None,
                    description: "Regular expression pattern to match".to_string(),
                    validation: Some(ParameterValidation::Custom(
                        "Valid regex pattern".to_string(),
                    )),
                    ui_hint: UiHint::RegexBuilder,
                },
                ParameterDef {
                    name: "replacement".to_string(),
                    param_type: ParameterType::String,
                    required: true,
                    default_value: None,
                    description: "Replacement text (supports capture groups like $1)".to_string(),
                    validation: None,
                    ui_hint: UiHint::TextField,
                },
            ],
            output_modes: vec![OutputMode::Replace],
            examples: vec![Example {
                input: "Phone: 123-456-7890".to_string(),
                params: {
                    let mut map = HashMap::new();
                    map.insert(
                        "pattern".to_string(),
                        r"(\d{3})-(\d{3})-(\d{4})".to_string(),
                    );
                    map.insert("replacement".to_string(), "($1) $2-$3".to_string());
                    map
                },
                output: "Phone: (123) 456-7890".to_string(),
                description: Some("Reformat phone number".to_string()),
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
                transformation: "RegexReplace".to_string(),
                parameter: "pattern".to_string(),
            })?;

        let replacement =
            args.params
                .get("replacement")
                .ok_or_else(|| SchemaError::MissingParameter {
                    transformation: "RegexReplace".to_string(),
                    parameter: "replacement".to_string(),
                })?;

        // Validate regex input without hidden process state.
        seaglass_types::regex_cache::compile_regex_pattern(pattern).map_err(|e| {
            SchemaError::InvalidParameterValue {
                parameter: "pattern".to_string(),
                value: pattern.clone(),
                reason: format!("Invalid regex: {e}"),
            }
        })?;

        // Use str().replace_all for regex replacement
        Ok(col(&args.column).str().replace_all(
            lit(pattern.clone()),
            lit(replacement.clone()),
            true,
        ))
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        // Check required parameters
        for param in &["pattern", "replacement"] {
            if !params.contains_key(*param) {
                return Err(ParamValidationError::MissingParameter(param.to_string()));
            }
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

// Build all Polars-backed regex transformations in deterministic registration order.
