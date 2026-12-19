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

        let resolved =
            resolve_regex(pattern).map_err(|reason| SchemaError::InvalidParameterValue {
                parameter: "pattern".to_string(),
                value: pattern.clone(),
                reason,
            })?;

        let group_text = args.params.get("group");
        let group = select_capture_group(
            group_text.map(String::as_str),
            resolved.capture_groups,
        )
        .map_err(|reason| SchemaError::InvalidParameterValue {
            parameter: "group".to_string(),
            value: group_text.cloned().unwrap_or_default(),
            reason,
        })?;

        Ok(crate::implementations::text::common::text_source(&args.column)
            .str()
            .extract(lit(resolved.source), group))
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        reject_unknown_params(params, &["pattern", "group"])?;
        let pattern = params.get("pattern").ok_or_else(|| {
            ParamValidationError::MissingParameter("pattern".to_string())
        })?;

        let resolved =
            resolve_regex(pattern).map_err(|message| ParamValidationError::InvalidParameter {
                parameter: "pattern".to_string(),
                message,
            })?;

        select_capture_group(
            params.get("group").map(String::as_str),
            resolved.capture_groups,
        )
        .map_err(|message| ParamValidationError::InvalidParameter {
            parameter: "group".to_string(),
            message,
        })?;

        Ok(())
    }
}

// RegexValidate transformation - check if text matches a pattern
