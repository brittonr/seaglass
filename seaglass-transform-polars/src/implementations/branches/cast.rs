/// Cast to Boolean, parsing text with the same spellings as `ToBoolean`.
///
/// Polars' text-to-Boolean cast has no kernel for arbitrary text; without this
/// map `ConditionalCast` failed on text that was not `true`/`false` instead of
/// producing the null value its contract promises.
fn cast_to_boolean_with_text(expr: Expr) -> Expr {
    expr.map(
        |column| {
            if column.dtype().is_bool() {
                return Ok(column);
            }
            if !column.dtype().is_string() {
                return column.cast(&DataType::Boolean);
            }
            let name = column.name().clone();
            let values: Vec<Option<bool>> = column
                .str()?
                .iter()
                .map(|value| {
                    value.and_then(|text| {
                        match text.trim().to_ascii_lowercase().as_str() {
                            "true" | "yes" | "1" | "y" | "t" => Some(true),
                            "false" | "no" | "0" | "n" | "f" => Some(false),
                            _ => None,
                        }
                    })
                })
                .collect();
            Ok(BooleanChunked::from_iter_options(name, values.into_iter()).into_column())
        },
        |_, field| Ok(Field::new(field.name().clone(), DataType::Boolean)),
    )
}

pub struct ConditionalCastTransformation;

impl TransformationDefinition for ConditionalCastTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "ConditionalCast".to_string(),
            category: TransformationCategory::Conditional,
            description: "Cast column to different type based on condition".to_string(),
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
                    name: "to_type".to_string(),
                    param_type: ParameterType::Enum {
                        options: vec![
                            "String".to_string(),
                            "Int32".to_string(),
                            "Int64".to_string(),
                            "Float32".to_string(),
                            "Float64".to_string(),
                            "Boolean".to_string(),
                            "Date".to_string(),
                        ],
                    },
                    required: true,
                    default_value: None,
                    description: "Data type to cast to".to_string(),
                    validation: None,
                    ui_hint: UiHint::Select,
                },
            ],
            output_modes: vec![OutputMode::Replace],
            examples: vec![Example {
                input: "value: '123'".to_string(),
                params: {
                    let mut map = HashMap::new();
                    map.insert(
                        "condition".to_string(),
                        "value MATCHES '^[0-9]+$'".to_string(),
                    );
                    map.insert("to_type".to_string(), "Int32".to_string());
                    map
                },
                output: "123 (as integer)".to_string(),
                description: Some("Cast numeric strings to integers".to_string()),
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
                    transformation: "ConditionalCast".to_string(),
                    parameter: "condition".to_string(),
                })?;

        let to_type_str =
            args.params
                .get("to_type")
                .ok_or_else(|| SchemaError::MissingParameter {
                    transformation: "ConditionalCast".to_string(),
                    parameter: "to_type".to_string(),
                })?;

        // Parse the condition
        let condition_expr = seaglass_sql::WhereClauseAdapter::new()
            .parse_where_clause(condition)
            .map_err(|e| SchemaError::InvalidParameterValue {
                parameter: "condition".to_string(),
                value: condition.clone(),
                reason: format!("Invalid condition: {e}"),
            })?;

        let cast_type: super::casts::CastDataType =
            to_type_str
                .parse()
                .map_err(|_| SchemaError::InvalidParameterValue {
                    parameter: "to_type".to_string(),
                    value: to_type_str.clone(),
                    reason: format!(
                        "Unknown data type. Valid types are: {}",
                        super::casts::CastDataType::all_names().join(", ")
                    ),
                })?;

        // Convert to Polars DataType
        let data_type = cast_type.to_polars_datatype();

        let cast_expr = if data_type == DataType::Boolean {
            cast_to_boolean_with_text(col(&args.column))
        } else {
            col(&args.column).cast(data_type)
        };

        // Apply conditional cast
        Ok(when(condition_expr)
            .then(cast_expr)
            .otherwise(col(&args.column)))
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        reject_unknown_branch_params(params, &["condition", "to_type"])?;
        reject_blank_condition(params)?;
        // Check required parameters
        for param in &["condition", "to_type"] {
            if !params.contains_key(*param) {
                return Err(ParamValidationError::MissingParameter(param.to_string()));
            }
        }

        if let Some(to_type) = params.get("to_type") {
            if to_type.parse::<super::casts::CastDataType>().is_err() {
                return Err(ParamValidationError::InvalidParameter {
                    parameter: "to_type".to_string(),
                    message: format!(
                        "Must be one of: {}",
                        super::casts::CastDataType::all_names().join(", ")
                    ),
                });
            }
        }

        Ok(())
    }
}

// ConditionalNull transformation - set values to null based on conditions
