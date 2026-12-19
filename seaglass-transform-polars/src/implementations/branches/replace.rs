pub struct ConditionalReplaceTransformation;

impl TransformationDefinition for ConditionalReplaceTransformation {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "the pinned compiler rejects const evaluation because this helper uses allocation-backed, trait, or backend operations"
        )
    )]
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "ConditionalReplace".to_string(),
            category: TransformationCategory::Conditional,
            description: "Replace values based on conditions".to_string(),
            parameters: vec![
                ParameterDef {
                    name: "condition".to_string(),
                    param_type: ParameterType::String,
                    required: true,
                    default_value: None,
                    description: "Condition to check (e.g., 'value > 100')".to_string(),
                    validation: None,
                    ui_hint: UiHint::SqlAutocomplete,
                },
                ParameterDef {
                    name: "if_true".to_string(),
                    param_type: ParameterType::String,
                    required: true,
                    default_value: None,
                    description: "Value to use when condition is true".to_string(),
                    validation: None,
                    ui_hint: UiHint::TextField,
                },
                ParameterDef {
                    name: "if_false".to_string(),
                    param_type: ParameterType::String,
                    required: true,
                    default_value: None,
                    description: "Value to use when condition is false".to_string(),
                    validation: None,
                    ui_hint: UiHint::TextField,
                },
            ],
            output_modes: vec![OutputMode::Replace],
            examples: vec![Example {
                input: "age: 25".to_string(),
                params: {
                    let mut map = HashMap::new();
                    map.insert("condition".to_string(), "age >= 18".to_string());
                    map.insert("if_true".to_string(), "Adult".to_string());
                    map.insert("if_false".to_string(), "Minor".to_string());
                    map
                },
                output: "Adult".to_string(),
                description: Some("Categorize based on age".to_string()),
            }],
            validation_rules: vec![],
            performance_hints: PerformanceHints::moderate_complex(),
            memory_hints: MemoryHints::moderate_memory(),
        }
    }

    fn execute(&self, args: &TransformationArgs) -> Result<Expr, SchemaError> {
        let condition =
            args.params
                .get("condition")
                .ok_or_else(|| SchemaError::MissingParameter {
                    transformation: "ConditionalReplace".to_string(),
                    parameter: "condition".to_string(),
                })?;

        let if_true = args
            .params
            .get("if_true")
            .ok_or_else(|| SchemaError::MissingParameter {
                transformation: "ConditionalReplace".to_string(),
                parameter: "if_true".to_string(),
            })?;

        let if_false =
            args.params
                .get("if_false")
                .ok_or_else(|| SchemaError::MissingParameter {
                    transformation: "ConditionalReplace".to_string(),
                    parameter: "if_false".to_string(),
                })?;

        // Parse the condition
        let condition_expr = seaglass_sql::WhereClauseAdapter::new()
            .parse_where_clause(condition)
            .map_err(|e| SchemaError::InvalidParameterValue {
                parameter: "condition".to_string(),
                value: condition.clone(),
                reason: format!("Invalid condition: {e}"),
            })?;

        Ok(when(condition_expr)
            .then(lit(if_true.clone()))
            .otherwise(lit(if_false.clone())))
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        reject_unknown_branch_params(params, &["condition", "if_true", "if_false"])?;
        reject_blank_condition(params)?;
        // Check required parameters
        for param in &["condition", "if_true", "if_false"] {
            if !params.contains_key(*param) {
                return Err(ParamValidationError::MissingParameter(param.to_string()));
            }
        }
        Ok(())
    }
}

// ConditionalTransform transformation - apply transformations conditionally
