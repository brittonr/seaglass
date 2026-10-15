fn pipeline_facts() -> seaglass_validation_core::validation::PipelineColumnFacts {
    seaglass_validation_core::validation::PipelineColumnFacts {
        nodes: vec![seaglass_validation_core::validation::NodeColumnFacts {
            id: "node-1".to_string(),
            name: "Input".to_string(),
            transformations: vec![
                seaglass_validation_core::validation::TransformationColumnFacts {
                    enabled: true,
                    column: "amount".to_string(),
                    type_name: "Round".to_string(),
                    index: 0,
                    where_clause: None,
                    params: None,
                },
            ],
            validations: vec![
                seaglass_validation_core::validation::ValidationColumnFacts {
                    enabled: true,
                    name: "Amount required".to_string(),
                    index: 0,
                    column: Some("amount".to_string()),
                    expression: None,
                    where_clause: None,
                },
            ],
            output_columns: vec!["amount".to_string(), "status".to_string()],
        }],
    }
}

#[test]
fn dependency_facts_block_column_removal() {
    let result = seaglass_validation_core::validation::ColumnValidationService::validate_column_removal_detailed(
        &["amount".to_string()],
        &pipeline_facts(),
    );

    assert!(!result.is_valid());
    assert!(result.has_errors());
}

#[test]
fn reorder_rejects_a_missing_available_column() {
    let result = seaglass_validation_core::validation::ColumnValidationService::validate_column_reorder_detailed(
        &["missing".to_string()],
        &pipeline_facts(),
        &["amount".to_string()],
    );

    assert!(!result.is_valid());
    assert!(result.errors[0].contains("not found"));
}

#[test]
fn empty_pipeline_facts_have_no_dependencies() {
    let empty_facts =
        seaglass_validation_core::validation::PipelineColumnFacts { nodes: Vec::new() };
    let dependencies =
        seaglass_validation_core::validation::ColumnValidationService::find_column_dependencies(
            "amount",
            &empty_facts,
        );

    assert!(dependencies.is_empty());
}
