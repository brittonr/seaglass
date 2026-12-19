fn inner_transformation_reshapes_the_frame(transformation_name: &str) -> bool {
    transformation_name
        .parse::<seaglass_types::parsed::TransformationType>()
        .unwrap_or_else(|never| match never {})
        .is_frame_shaping()
}

pub struct ConditionalTransformTransformation;

impl TransformationDefinition for ConditionalTransformTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "ConditionalTransform".to_string(),
            category: TransformationCategory::Conditional,
            description: "Apply a transformation only when a condition is met".to_string(),
            parameters: vec![
                ParameterDef {
                    name: "condition".to_string(),
                    param_type: ParameterType::String,
                    required: true,
                    default_value: None,
                    description: "Condition to check".to_string(),
                    validation: None,
                    ui_hint: UiHint::SqlAutocomplete,
                },
                ParameterDef {
                    name: "transformation".to_string(),
                    param_type: ParameterType::String,
                    required: true,
                    default_value: None,
                    description: "Transformation to apply (e.g., 'UpperCase')".to_string(),
                    validation: None,
                    ui_hint: UiHint::Select,
                },
                ParameterDef {
                    name: "transform_params".to_string(),
                    param_type: ParameterType::String,
                    required: false,
                    default_value: Some("{}".to_string()),
                    description: "Parameters for the transformation (JSON)".to_string(),
                    validation: None,
                    ui_hint: UiHint::TextArea,
                },
            ],
            output_modes: vec![OutputMode::Replace],
            examples: vec![Example {
                input: "status: pending".to_string(),
                params: {
                    let mut map = HashMap::new();
                    map.insert("condition".to_string(), "status = 'pending'".to_string());
                    map.insert("transformation".to_string(), "UpperCase".to_string());
                    map
                },
                output: "PENDING".to_string(),
                description: Some("Apply uppercase only to pending status".to_string()),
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
                    transformation: "ConditionalTransform".to_string(),
                    parameter: "condition".to_string(),
                })?;

        let transformation_name =
            args.params
                .get("transformation")
                .ok_or_else(|| SchemaError::MissingParameter {
                    transformation: "ConditionalTransform".to_string(),
                    parameter: "transformation".to_string(),
                })?;

        let transform_params_json = args
            .params
            .get("transform_params")
            .map(|s| s.as_str())
            .unwrap_or("{}");

        // Parse the condition
        let condition_expr = seaglass_sql::WhereClauseAdapter::new()
            .parse_where_clause(condition)
            .map_err(|e| SchemaError::InvalidParameterValue {
                parameter: "condition".to_string(),
                value: condition.clone(),
                reason: format!("Invalid condition: {e}"),
            })?;

        // Parse transformation parameters
        let transform_params: HashMap<String, String> = serde_json::from_str(transform_params_json)
            .map_err(|e| SchemaError::InvalidParameterValue {
                parameter: "transform_params".to_string(),
                value: transform_params_json.to_string(),
                reason: format!("Invalid JSON: {e}"),
            })?;

        if inner_transformation_reshapes_the_frame(transformation_name) {
            return Err(SchemaError::InvalidParameterValue {
                parameter: "transformation".to_string(),
                value: transformation_name.clone(),
                reason: format!(
                    concat!(
                        "'{}' reshapes rows or the frame and cannot run ",
                        "inside ConditionalTransform; choose a column transformation"
                    ),
                    transformation_name
                ),
            });
        }

        // Get the transformation from registry
        let transform = get_transformation(transformation_name)
            .map_err(|e| SchemaError::InvalidParameterValue {
                parameter: "transformation".to_string(),
                value: transformation_name.clone(),
                reason: format!("Registry error: {e:?}"),
            })?
            .ok_or_else(|| SchemaError::InvalidParameterValue {
                parameter: "transformation".to_string(),
                value: transformation_name.clone(),
                reason: format!("Unknown transformation: {transformation_name}"),
            })?;

        // Create transformation args
        let transform_args = TransformationArgs {
            column: args.column.clone(),
            params: transform_params,
            where_clause: None,
        };

        // Execute the transformation
        let transform_expr = transform.execute(&transform_args)?;

        // Apply conditionally
        Ok(when(condition_expr)
            .then(transform_expr)
            .otherwise(col(&args.column)))
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        reject_unknown_branch_params(
            params,
            &["condition", "transformation", "transform_params"],
        )?;
        reject_blank_condition(params)?;
        // Check required parameters
        for param in &["condition", "transformation"] {
            if !params.contains_key(*param) {
                return Err(ParamValidationError::MissingParameter(param.to_string()));
            }
        }

        let transform_params = match params.get("transform_params") {
            Some(transform_params) => Some(
                serde_json::from_str::<HashMap<String, String>>(transform_params).map_err(
                    |e| ParamValidationError::InvalidParameter {
                        parameter: "transform_params".to_string(),
                        message: format!("Invalid JSON: {e}"),
                    },
                )?,
            ),
            None => None,
        };

        if let Some(transformation_name) = params.get("transformation") {
            if transformation_name.trim().is_empty() {
                return Err(ParamValidationError::InvalidParameter {
                    parameter: "transformation".to_string(),
                    message: "must not be blank".to_string(),
                });
            }
            if inner_transformation_reshapes_the_frame(transformation_name) {
                return Err(ParamValidationError::InvalidParameter {
                    parameter: "transformation".to_string(),
                    message: format!(
                        concat!(
                            "'{}' reshapes rows or the frame and cannot run ",
                            "inside ConditionalTransform; choose a column transformation"
                        ),
                        transformation_name
                    ),
                });
            }
            match get_transformation(transformation_name) {
                Ok(Some(transformation)) => {
                    transformation
                        .validate_params(transform_params.as_ref().unwrap_or(&HashMap::new()))?;
                }
                Ok(None) => {
                    return Err(ParamValidationError::InvalidParameter {
                        parameter: "transformation".to_string(),
                        message: format!("Unknown transformation: {transformation_name}"),
                    });
                }
                Err(crate::registry::RegistryError::RegistrationFailed { reason, .. })
                    if reason.contains("transformation lookup is not configured") =>
                {
                    // A bare transform-polars caller has no installed registry to consult;
                    // the pipeline validator still resolves the inner name when available.
                }
                Err(error) => {
                    return Err(ParamValidationError::InvalidParameter {
                        parameter: "transformation".to_string(),
                        message: format!("Registry error: {error}"),
                    });
                }
            }
        }

        Ok(())
    }
}

// ConditionalCast transformation - cast types based on conditions
