pub struct ConditionalNullTransformation;

impl TransformationDefinition for ConditionalNullTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "ConditionalNull".to_string(),
            category: TransformationCategory::Conditional,
            description: "Set values to null based on condition".to_string(),
            parameters: vec![ParameterDef {
                name: "condition".to_string(),
                param_type: ParameterType::String,
                required: true,
                default_value: None,
                description: "Condition to check for nulling values".to_string(),
                validation: None,
                ui_hint: UiHint::SqlAutocomplete,
            }],
            output_modes: vec![OutputMode::Replace],
            examples: vec![Example {
                input: "value: -999".to_string(),
                params: {
                    let mut map = HashMap::new();
                    map.insert("condition".to_string(), "value = -999".to_string());
                    map
                },
                output: "null".to_string(),
                description: Some("Set sentinel values to null".to_string()),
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
                    transformation: "ConditionalNull".to_string(),
                    parameter: "condition".to_string(),
                })?;

        // Parse the condition
        let condition_expr = seaglass_sql::WhereClauseAdapter::new()
            .parse_where_clause(condition)
            .map_err(|e| SchemaError::InvalidParameterValue {
                parameter: "condition".to_string(),
                value: condition.clone(),
                reason: format!("Invalid condition: {e}"),
            })?;

        // Set to null when condition is true
        Ok(when(condition_expr)
            .then(lit(Null {}))
            .otherwise(col(&args.column)))
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        reject_unknown_branch_params(params, &["condition"])?;
        reject_blank_condition(params)?;
        if !params.contains_key("condition") {
            return Err(ParamValidationError::MissingParameter(
                "condition".to_string(),
            ));
        }
        Ok(())
    }
}
