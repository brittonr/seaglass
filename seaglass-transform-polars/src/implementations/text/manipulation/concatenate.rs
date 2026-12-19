pub struct ConcatenateTransformation;

impl TransformationDefinition for ConcatenateTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "Concatenate".to_string(),
            category: TransformationCategory::String,
            description: "Join two columns together with an optional separator".to_string(),
            parameters: vec![
                ParameterDef {
                    name: "other_column".to_string(),
                    param_type: ParameterType::Column,
                    required: true,
                    default_value: None,
                    description: "The column to concatenate with".to_string(),
                    validation: None,
                    ui_hint: UiHint::ColumnSelector,
                },
                ParameterDef {
                    name: "separator".to_string(),
                    param_type: ParameterType::String,
                    required: false,
                    default_value: Some("".to_string()),
                    description: "Separator between values (optional)".to_string(),
                    validation: None,
                    ui_hint: UiHint::TextField,
                },
            ],
            output_modes: vec![OutputMode::Replace, OutputMode::NewColumn],
            examples: vec![super::common::create_example(
                super::common::StringExample {
                    input: "First: John, Last: Doe",
                    output: "John Doe",
                    params: vec![("other_column", "last_name"), ("separator", " ")],
                    description: "Concatenate first and last name with space",
                },
            )],
            validation_rules: vec![ValidationRule::ColumnType(RegistryColumnType::String)],
            performance_hints: PerformanceHints::moderate_complex(),
            memory_hints: MemoryHints::moderate_memory(),
        }
    }

    fn execute(&self, args: &TransformationArgs) -> Result<Expr, SchemaError> {
        let other_column = crate::errors::TransformationErrorUtils::get_required_param(
            &args.params,
            "other_column",
            "Concatenate",
        )?;

        // Get separator, default to empty string if not provided
        let separator = crate::errors::TransformationErrorUtils::get_optional_param_with_default(
            &args.params,
            "separator",
            "",
        );

        Ok(concat_str(
            [
                crate::implementations::text::common::text_source(&args.column),
                crate::implementations::text::common::text_source(other_column),
            ],
            separator,
            true,
        ))
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        super::common::reject_unknown_text_params(params, &["other_column", "separator"])?;
        // Check required parameters
        let Some(other_column) = params.get("other_column") else {
            return Err(ParamValidationError::MissingParameter(
                "other_column".to_string(),
            ));
        };
        if other_column.trim().is_empty() {
            return Err(ParamValidationError::InvalidParameter {
                parameter: "other_column".to_string(),
                message: "must name a column".to_string(),
            });
        }
        if other_column.trim() == "*" {
            return Err(ParamValidationError::InvalidParameter {
                parameter: "other_column".to_string(),
                message: "'*' is the whole-row placeholder, not a column name".to_string(),
            });
        }
        Ok(())
    }
}
