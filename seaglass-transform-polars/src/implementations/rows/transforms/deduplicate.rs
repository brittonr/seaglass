pub struct DeduplicateTransformation;

impl TransformationDefinition for DeduplicateTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "Deduplicate".to_string(),
            category: TransformationCategory::Data,
            description: "Remove duplicate rows based on specified columns".to_string(),
            parameters: vec![
                ParameterDef {
                    name: "columns".to_string(),
                    param_type: ParameterType::String,
                    required: false,
                    default_value: Some("[]".to_string()),
                    description:
                        "JSON array of column names to check for duplicates (empty = all columns)"
                            .to_string(),
                    validation: None,
                    ui_hint: UiHint::TextArea,
                },
                ParameterDef {
                    name: "keep".to_string(),
                    param_type: ParameterType::Enum {
                        options: vec!["first".to_string(), "last".to_string(), "none".to_string()],
                    },
                    required: false,
                    default_value: Some("first".to_string()),
                    description: "Which duplicate to keep: 'first', 'last', or 'none'".to_string(),
                    validation: None,
                    ui_hint: UiHint::Select,
                },
            ],
            output_modes: vec![OutputMode::Filter],
            examples: vec![Example {
                input: "Rows with duplicate values".to_string(),
                params: {
                    let mut map = HashMap::new();
                    map.insert("columns".to_string(), r#"["email"]"#.to_string());
                    map.insert("keep".to_string(), "first".to_string());
                    map
                },
                output: "Unique rows based on email column".to_string(),
                description: Some("Keep first occurrence of each unique email".to_string()),
            }],
            validation_rules: vec![],
            performance_hints: PerformanceHints::moderate_complex(),
            memory_hints: MemoryHints::moderate_memory(),
        }
    }

    fn execute(&self, args: &TransformationArgs) -> Result<Expr, SchemaError> {
        debug_assert!(args.params.len() <= 10, "reasonable parameter count limit");

        let deduplicate =
            crate::contracts::parse_deduplicate_params(&args.params).map_err(schema_param_error)?;

        let config = serde_json::json!({
            "columns": deduplicate.columns,
            "keep": deduplicate.keep.as_str()
        });

        let result = Ok(lit(format!("__DEDUPLICATE__:{config}")));
        debug_assert!(
            result.is_ok(),
            "literal expression construction should never fail"
        );
        result
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        // `subset` is the legacy name `parse_deduplicate_params` reads for `columns`.
        reject_unknown_row_params(params, &["columns", "keep", "subset"])?;
        crate::contracts::parse_deduplicate_params(params)
            .map(|_| ())
            .map_err(validation_param_error)
    }
}

// FillNull transformation - fill null values with specified value
