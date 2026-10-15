pub struct RegexExtractTransformation;

impl TransformationDefinition for RegexExtractTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "RegexExtract".to_string(),
            category: TransformationCategory::Regex,
            description: "Extract text matching a regex pattern".to_string(),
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
                    name: "group".to_string(),
                    param_type: ParameterType::Integer {
                        min: Some(0),
                        max: None,
                    },
                    required: false,
                    default_value: Some("0".to_string()),
                    description: "Capture group to extract (0 = whole match)".to_string(),
                    validation: None,
                    ui_hint: UiHint::NumberInput,
                },
            ],
            output_modes: vec![OutputMode::Replace, OutputMode::NewColumn],
            examples: vec![Example {
                input: "Contact: john.doe@example.com".to_string(),
                params: {
                    let mut map = HashMap::new();
                    map.insert("pattern".to_string(), r"[\w.]+@[\w.]+".to_string());
                    map
                },
                output: "john.doe@example.com".to_string(),
                description: Some("Extract email address".to_string()),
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
                transformation: "RegexExtract".to_string(),
                parameter: "pattern".to_string(),
            })?;

        let group = args
            .params
            .get("group")
            .and_then(|g| g.parse::<usize>().ok())
            .unwrap_or(0);

        // Validate regex input without hidden process state.
        seaglass_types::regex_cache::compile_regex_pattern(pattern).map_err(|e| {
            SchemaError::InvalidParameterValue {
                parameter: "pattern".to_string(),
                value: pattern.clone(),
                reason: format!("Invalid regex: {e}"),
            }
        })?;

        Ok(col(&args.column)
            .str()
            .extract(lit(pattern.as_str()), group))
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

        // Validate group if present
        if let Some(group) = params.get("group") {
            if group.parse::<usize>().is_err() {
                return Err(ParamValidationError::InvalidParameter {
                    parameter: "group".to_string(),
                    message: "must be a non-negative integer".to_string(),
                });
            }
        }

        Ok(())
    }
}

// RegexValidate transformation - check if text matches a pattern
