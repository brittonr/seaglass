pub struct ReplaceTransformation;

impl TransformationDefinition for ReplaceTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "Replace".to_string(),
            category: TransformationCategory::String,
            description: "Replace all occurrences of a substring with another string".to_string(),
            parameters: vec![
                ParameterDef {
                    name: super::common::PARAM_FROM.to_string(),
                    param_type: ParameterType::String,
                    required: true,
                    default_value: None,
                    description: "Text to search for".to_string(),
                    validation: None,
                    ui_hint: UiHint::TextField,
                },
                ParameterDef {
                    name: super::common::PARAM_TO.to_string(),
                    param_type: ParameterType::String,
                    required: true,
                    default_value: None,
                    description: "Replacement text".to_string(),
                    validation: None,
                    ui_hint: UiHint::TextField,
                },
            ],
            output_modes: vec![OutputMode::Replace],
            examples: vec![super::common::create_example(
                super::common::StringExample {
                    input: "Hello World",
                    output: "Hello Rust",
                    params: vec![("from", "World"), ("to", "Rust")],
                    description: "Replace World with Rust",
                },
            )],
            validation_rules: vec![],
            performance_hints: PerformanceHints::moderate_complex(),
            memory_hints: MemoryHints::moderate_memory(),
        }
    }

    fn execute(&self, args: &TransformationArgs) -> Result<Expr, SchemaError> {
        // Optimized parameter retrieval with reduced allocations
        let from = args.params.get(super::common::PARAM_FROM).ok_or_else(|| {
            SchemaError::MissingParameter {
                transformation: "Replace".to_string(),
                parameter: super::common::PARAM_FROM.to_string(),
            }
        })?;

        let to = args.params.get(super::common::PARAM_TO).ok_or_else(|| {
            SchemaError::MissingParameter {
                transformation: "Replace".to_string(),
                parameter: super::common::PARAM_TO.to_string(),
            }
        })?;

        // Use cloned strings for Literal trait compliance
        Ok(col(&args.column)
            .str()
            .replace_all(lit(from.clone()), lit(to.clone()), true))
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        // Use the ParameterValidator trait method for required parameters
        crate::parameters::validate_required_params(
            params,
            &[super::common::PARAM_FROM, super::common::PARAM_TO],
        )
    }
}

// Substring transformation - extracts a portion of text
