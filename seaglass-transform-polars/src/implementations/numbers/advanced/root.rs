pub struct SqrtTransformation;

impl TransformationDefinition for SqrtTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "Sqrt".to_string(),
            category: TransformationCategory::Numeric,
            description: "Calculate square root of numbers".to_string(),
            parameters: vec![],
            output_modes: vec![OutputMode::Replace],
            examples: vec![super::common::create_simple_numeric_example(
                super::common::SimpleNumericExample {
                    input: "16",
                    output: "4",
                    description: "Square root of 16 is 4",
                },
            )],
            validation_rules: vec![],
            performance_hints: PerformanceHints::moderate_complex(),
            memory_hints: MemoryHints::moderate_memory(),
        }
    }

    fn execute(&self, args: &TransformationArgs) -> Result<Expr, SchemaError> {
        Ok(col(&args.column).strict_cast(DataType::Float64).sqrt())
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        crate::parameters::validate_no_params(params)
    }
}

// ============================================================================
// LOGARITHM TRANSFORMATION
// ============================================================================

// Log transformation - natural logarithm
