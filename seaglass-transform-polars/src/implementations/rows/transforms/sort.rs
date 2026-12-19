pub struct SortTransformation;

impl TransformationDefinition for SortTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "Sort".to_string(),
            category: TransformationCategory::Data,
            description: "Sort data by one or more columns".to_string(),
            parameters: vec![
                ParameterDef {
                    name: "columns".to_string(),
                    param_type: ParameterType::String,
                    required: true,
                    default_value: None,
                    description:
                        "JSON array of column sort configs [{\"column\":\"name\",\"descending\":false}]"
                            .to_string(),
                    validation: None,
                    ui_hint: UiHint::TextArea,
                },
                ParameterDef {
                    name: "ascending".to_string(),
                    param_type: ParameterType::Boolean,
                    required: false,
                    default_value: Some("true".to_string()),
                    description:
                        "Direction for `columns` entries written as bare names (default true); a {\"column\", \"descending\"} object keeps its own direction"
                            .to_string(),
                    validation: None,
                    ui_hint: UiHint::Select,
                },
                ParameterDef {
                    name: "nulls_last".to_string(),
                    param_type: ParameterType::Boolean,
                    required: false,
                    default_value: Some("true".to_string()),
                    description:
                        "Place null values after non-nulls (default true); set false for nulls first"
                            .to_string(),
                    validation: None,
                    ui_hint: UiHint::Select,
                },
            ],
            output_modes: vec![OutputMode::Sort],
            examples: vec![Example {
                input: "Multiple rows with age and name columns".to_string(),
                params: {
                    let mut map = HashMap::new();
                    map.insert(
                        "columns".to_string(),
                        r#"[{"column":"age","descending":true}]"#.to_string(),
                    );
                    map
                },
                output: "Rows sorted by age descending".to_string(),
                description: Some("Sort by age in descending order".to_string()),
            }],
            validation_rules: vec![],
            performance_hints: PerformanceHints::moderate_complex(),
            memory_hints: MemoryHints::moderate_memory(),
        }
    }

    fn execute(&self, args: &TransformationArgs) -> Result<Expr, SchemaError> {
        debug_assert!(args.params.len() <= 10, "reasonable parameter count limit");

        let sort = crate::contracts::parse_sort_params(&args.params, &args.column)
            .map_err(schema_param_error)?;
        let columns_json = crate::contracts::canonical_sort_columns_json(&sort.columns)
            .map_err(schema_param_error)?;

        let result = Ok(lit(format!("__SORT__:{columns_json}")));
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
        debug_assert!(params.len() <= 20, "reasonable parameter count limit");
        // `by`, `column`, and `descending` are the legacy shapes `parse_sort_params` reads.
        reject_unknown_row_params(
            params,
            &["columns", "ascending", "nulls_last", "by", "column", "descending"],
        )?;
        crate::contracts::parse_sort_params(params, "")
            .map(|_| ())
            .map_err(validation_param_error)
    }
}

// Deduplicate transformation - remove duplicate rows

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metadata_declares_the_parameters_the_executor_reads() {
        // The strict contract and the picker read this list; `ascending` was read by
        // `parse_sort_params` but missing here, so authored Nickel could not use it and a
        // JSON pipeline using it was told its parameters broke the contract.
        let metadata = SortTransformation.metadata();
        let names: Vec<&str> = metadata
            .parameters
            .iter()
            .map(|parameter| parameter.name.as_str())
            .collect();
        assert_eq!(names, ["columns", "ascending", "nulls_last"]);

        let columns = metadata
            .parameters
            .iter()
            .find(|parameter| parameter.name == "columns")
            .expect("columns parameter");
        assert!(columns.required);
        let ascending = metadata
            .parameters
            .iter()
            .find(|parameter| parameter.name == "ascending")
            .expect("ascending parameter");
        assert!(!ascending.required);
        assert_eq!(ascending.default_value.as_deref(), Some("true"));
    }
}
