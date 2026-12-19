pub struct GroupByTransformation;

impl TransformationDefinition for GroupByTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "GroupBy".to_string(),
            category: TransformationCategory::Data,
            description: "Group data by columns and apply multiple aggregations".to_string(),
            parameters: vec![
                ParameterDef {
                    name: "columns".to_string(),
                    param_type: ParameterType::String,
                    required: true,
                    default_value: None,
                    description: "Columns to group by (select multiple)".to_string(),
                    validation: None,
                    ui_hint: UiHint::MultiColumnSelector,
                },
                ParameterDef {
                    name: "aggregations".to_string(),
                    param_type: ParameterType::String,
                    required: true,
                    default_value: None,
                    description: "Configure aggregations to apply (JSON array, e.g. [{\"column\":\"*\",\"function\":\"count\",\"alias\":\"count\"}])"
                        .to_string(),
                    validation: None,
                    ui_hint: UiHint::AggregationBuilder,
                },
            ],
            output_modes: vec![OutputMode::Replace],
            examples: vec![Example {
                input: "company: A, A, B; dept: Sales, IT, Sales; revenue: 100, 50, 200"
                    .to_string(),
                params: {
                    let mut map = HashMap::new();
                    map.insert("columns".to_string(), "company,dept".to_string());
                    map.insert("aggregations".to_string(), r#"[{"column":"revenue","function":"sum","alias":"total_revenue"},{"column":"*","function":"count","alias":"count"}]"#.to_string());
                    map
                },
                output: "Grouped data with sum of revenue and row count per group".to_string(),
                description: Some("Group by company and department".to_string()),
            }],
            validation_rules: vec![],
            performance_hints: PerformanceHints::expensive(),
            memory_hints: MemoryHints::high_memory(),
        }
    }

    fn execute(&self, _args: &TransformationArgs) -> Result<Expr, SchemaError> {
        Ok(lit(true))
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        debug_assert!(params.len() <= 20, "reasonable parameter count limit");
        debug_assert!(!params.is_empty(), "should have at least one parameter");
        reject_unknown_row_params(params, &["columns", "aggregations"])?;
        crate::contracts::parse_group_by_params(params)
            .map(|_| ())
            .map_err(validation_param_error)
    }
}

// Min transformation - finds minimum values
