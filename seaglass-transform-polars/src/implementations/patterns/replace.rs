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

        let regex_source = resolve_regex_pattern(pattern).map_err(|reason| {
            SchemaError::InvalidParameterValue {
                parameter: "pattern".to_string(),
                value: pattern.clone(),
                reason,
            }
        })?;

        // `literal = false`: match the regex and expand `$1`/`${name}` capture references
        // in `replacement`.
        Ok(crate::implementations::text::common::text_source(&args.column).str().replace_all(
            lit(regex_source),
            lit(replacement.clone()),
            false,
        ))
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        reject_unknown_params(params, &["pattern", "replacement"])?;
        // Check required parameters
        for param in &["pattern", "replacement"] {
            if !params.contains_key(*param) {
                return Err(ParamValidationError::MissingParameter(param.to_string()));
            }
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

// Build all Polars-backed regex transformations in deterministic registration order.
