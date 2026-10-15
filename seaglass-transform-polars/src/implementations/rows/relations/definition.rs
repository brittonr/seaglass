pub struct JoinTransformation;

impl TransformationDefinition for JoinTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "Join".to_string(),
            category: TransformationCategory::Data,
            description: "Join two data sources by matching key columns".to_string(),
            parameters: vec![
                ParameterDef {
                    name: "join_type".to_string(),
                    param_type: ParameterType::Enum {
                        options: vec![
                            "inner".to_string(),
                            "left".to_string(),
                            "right".to_string(),
                            "full".to_string(),
                            "cross".to_string(),
                        ],
                    },
                    required: true,
                    default_value: Some("inner".to_string()),
                    description: "Type of join: inner, left, right, full, or cross".to_string(),
                    validation: None,
                    ui_hint: UiHint::Select,
                },
                ParameterDef {
                    name: "left_on".to_string(),
                    param_type: ParameterType::String,
                    required: true,
                    default_value: None,
                    description: "Key columns from the primary input (JSON array)".to_string(),
                    validation: None,
                    ui_hint: UiHint::MultiColumnSelector,
                },
                ParameterDef {
                    name: "right_on".to_string(),
                    param_type: ParameterType::String,
                    required: true,
                    default_value: None,
                    description: "Join source key columns (comma-separated names or JSON array)".to_string(),
                    validation: None,
                    ui_hint: UiHint::TextField,
                },
                ParameterDef {
                    name: "suffix".to_string(),
                    param_type: ParameterType::String,
                    required: false,
                    default_value: Some("_right".to_string()),
                    description: "Suffix for duplicate column names from the right side"
                        .to_string(),
                    validation: None,
                    ui_hint: UiHint::TextField,
                },
            ],
            output_modes: vec![OutputMode::Replace],
            examples: vec![Example {
                input: "Left: id=1,2,3 name=A,B,C | Right: id=2,3,4 value=X,Y,Z".to_string(),
                params: {
                    let mut map = HashMap::new();
                    map.insert("join_type".to_string(), "inner".to_string());
                    map.insert("left_on".to_string(), r#"["id"]"#.to_string());
                    map.insert("right_on".to_string(), r#"["id"]"#.to_string());
                    map
                },
                output: "id=2,3 name=B,C value=X,Y".to_string(),
                description: Some("Inner join on id column".to_string()),
            }],
            validation_rules: vec![],
            performance_hints: PerformanceHints::expensive(),
            memory_hints: MemoryHints::high_memory(),
        }
    }

    fn execute(
        &self,
        args: &TransformationArgs,
    ) -> Result<Expr, seaglass_types::errors::SchemaError> {
        // Return marker expression — actual join handled by executor
        // which has access to both DataFrames.
        if !args.params.contains_key("join_type") {
            assert!(!args.column.is_empty());
        }
        assert!(
            args.params.len()
                <= maximum_parameter_entries_as_usize(
                    seaglass_types::plugin_limits::MAX_PARAMETERS_PER_TRANSFORMATION,
                )
        );

        let join_type = args
            .params
            .get("join_type")
            .cloned()
            .unwrap_or_else(|| "inner".to_string());
        let left_on = args
            .params
            .get("left_on")
            .cloned()
            .unwrap_or_else(|| "[]".to_string());
        let right_on = args
            .params
            .get("right_on")
            .cloned()
            .unwrap_or_else(|| "[]".to_string());
        let suffix = args
            .params
            .get("suffix")
            .cloned()
            .unwrap_or_else(|| "_right".to_string());

        let config = serde_json::json!({
            "join_type": join_type,
            "left_on": left_on,
            "right_on": right_on,
            "suffix": suffix,
        });

        Ok(lit(format!("__JOIN__:{config}")))
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        assert!(MAX_JOIN_KEYS > 0);
        assert!(seaglass_types::plugin_limits::MAX_PARAMETERS_PER_TRANSFORMATION > 0);

        if params.len()
            > maximum_parameter_entries_as_usize(
                seaglass_types::plugin_limits::MAX_PARAMETERS_PER_TRANSFORMATION,
            )
        {
            return Err(ParamValidationError::ValidationFailed(format!(
                "Too many parameters for Join (max {})",
                seaglass_types::plugin_limits::MAX_PARAMETERS_PER_TRANSFORMATION
            )));
        }

        // Validate join_type if present
        if let Some(join_type) = params.get("join_type") {
            let valid = [
                "inner",
                "left",
                "right",
                "full",
                "cross",
                "outer",
                "full_outer",
            ];
            if !valid.contains(&join_type.to_lowercase().as_str()) {
                return Err(ParamValidationError::InvalidParameter {
                    parameter: "join_type".to_string(),
                    message: format!(
                        "Must be one of: inner, left, right, full, cross. Got: {join_type}"
                    ),
                });
            }
        }

        // Cross joins don't need key columns
        let is_cross = params
            .get("join_type")
            .map(|t| t.to_lowercase() == "cross")
            .unwrap_or(false);

        if !is_cross {
            // Validate left_on
            if let Some(left_on) = params.get("left_on") {
                let cols: Vec<String> = serde_json::from_str(left_on).map_err(|e| {
                    ParamValidationError::InvalidParameter {
                        parameter: "left_on".to_string(),
                        message: format!("Invalid JSON array: {e}"),
                    }
                })?;
                if cols.is_empty() {
                    return Err(ParamValidationError::InvalidParameter {
                        parameter: "left_on".to_string(),
                        message: "At least one key column required".to_string(),
                    });
                }
                if cols.len() > MAX_JOIN_KEYS {
                    return Err(ParamValidationError::InvalidParameter {
                        parameter: "left_on".to_string(),
                        message: format!("Too many join keys (max {MAX_JOIN_KEYS})"),
                    });
                }
            }

            // Validate right_on
            if let Some(right_on) = params.get("right_on") {
                let cols: Vec<String> = serde_json::from_str(right_on).map_err(|e| {
                    ParamValidationError::InvalidParameter {
                        parameter: "right_on".to_string(),
                        message: format!("Invalid JSON array: {e}"),
                    }
                })?;
                if cols.is_empty() {
                    return Err(ParamValidationError::InvalidParameter {
                        parameter: "right_on".to_string(),
                        message: "At least one key column required".to_string(),
                    });
                }
            }

            // Validate matching lengths if both present
            if let (Some(left_on), Some(right_on)) = (params.get("left_on"), params.get("right_on"))
            {
                let left_cols: Result<Vec<String>, _> = serde_json::from_str(left_on);
                let right_cols: Result<Vec<String>, _> = serde_json::from_str(right_on);
                if let (Ok(l), Ok(r)) = (left_cols, right_cols) {
                    if l.len() != r.len() {
                        return Err(ParamValidationError::InvalidParameter {
                            parameter: "right_on".to_string(),
                            message: format!(
                                "left_on has {} keys but right_on has {} keys — they must match",
                                l.len(),
                                r.len()
                            ),
                        });
                    }
                }
            }
        }

        Ok(())
    }
}
