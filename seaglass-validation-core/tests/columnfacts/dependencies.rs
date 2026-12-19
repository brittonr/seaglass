#[test]
fn compact_expressions_block_removal_and_rename_across_dependency_sources() {
    let mut facts = pipeline_facts();
    facts.nodes[0].transformations[0].column = "status".to_string();
    facts.nodes[0].validations[0].column = None;
    facts.nodes[0].transformations[0].where_clause = Some("amount>=10".to_string());
    facts.nodes[0].transformations[0].params = Some(std::collections::HashMap::from([
        ("condition".to_string(), "amount>1".to_string()),
        ("expression".to_string(), "amount*2".to_string()),
    ]));
    facts.nodes[0].validations[0].expression = Some("amount>=10".to_string());
    facts.nodes[0].validations[0].where_clause = Some("status='ok' AND amount<=50".to_string());

    let deps =
        seaglass_validation_core::validation::ColumnValidationService::find_column_dependencies(
            "amount", &facts,
        );
    assert!(deps.iter().any(|dep| dep.reference_type
        == seaglass_validation_core::validation::ColumnReferenceType::TransformationParameter));
    assert!(deps.iter().any(|dep| dep.reference_type
        == seaglass_validation_core::validation::ColumnReferenceType::ValidationExpression));
    assert!(deps.iter().any(|dep| dep.reference_type
        == seaglass_validation_core::validation::ColumnReferenceType::WhereClause));
    assert!(!seaglass_validation_core::validation::ColumnValidationService::validate_column_removal_detailed(
        &["amount".to_string()],
        &facts,
    )
    .is_valid());
    assert!(
        !seaglass_validation_core::validation::ColumnValidationService::validate_column_rename(
            seaglass_validation_core::validation::column_validation::ColumnRenameRequest {
                old_name: "amount",
                new_name: "total",
            },
            &facts
        )
        .is_valid
    );
}

#[test]
fn quoted_literals_do_not_block_unreferenced_columns_but_unknown_syntax_does() {
    let mut facts = pipeline_facts();
    facts.nodes[0].transformations.clear();
    facts.nodes[0].validations[0].column = None;
    facts.nodes[0].validations[0].expression = Some("status='amount>=10'".to_string());
    assert!(
        seaglass_validation_core::validation::ColumnValidationService::validate_column_removal_detailed(&["amount".to_string()], &facts,)
            .is_valid()
    );
    facts.nodes[0].validations[0].expression = Some("status ? amount".to_string());
    assert!(!seaglass_validation_core::validation::ColumnValidationService::validate_column_removal_detailed(
        &["amount".to_string()],
        &facts,
    )
    .is_valid());
    assert!(
        !seaglass_validation_core::validation::ColumnValidationService::validate_column_rename(
            seaglass_validation_core::validation::column_validation::ColumnRenameRequest {
                old_name: "amount",
                new_name: "total",
            },
            &facts
        )
        .is_valid
    );
}

#[test]
fn compact_parameter_expressions_guard_each_supported_expression_key() {
    for key in ["condition", "where_clause", "expression", "filter"] {
        let mut facts = pipeline_facts();
        facts.nodes[0].validations.clear();
        facts.nodes[0].transformations[0].column = "status".to_string();
        facts.nodes[0].transformations[0].params = Some(std::collections::HashMap::from([(
            key.to_string(),
            "amount>=10".to_string(),
        )]));
        assert!(
            !seaglass_validation_core::validation::ColumnValidationService::validate_column_removal_detailed(
                &["amount".to_string()],
                &facts,
            )
            .is_valid(),
            "parameter {key} must preserve the referenced column"
        );
        assert!(
            seaglass_validation_core::validation::ColumnValidationService::validate_column_removal_detailed(
                &["unrelated".to_string()],
                &facts,
            )
            .is_valid(),
            "parameter {key} must not protect an unrelated column"
        );
    }
}

#[test]
fn executable_qualified_where_column_blocks_only_its_exact_column() {
    let mut facts = pipeline_facts();
    facts.nodes[0].transformations.clear();
    facts.nodes[0].validations[0].column = None;
    facts.nodes[0].validations[0].where_clause =
        Some("t.amount > 1 AND \"t\".\"status\" = 'ok'".to_string());

    for column in ["t.amount", "t.status"] {
        let dependencies =
            seaglass_validation_core::validation::ColumnValidationService::find_column_dependencies(
                column, &facts,
            );
        assert!(dependencies.iter().any(|dep| dep.reference_type
            == seaglass_validation_core::validation::ColumnReferenceType::WhereClause));
        assert!(
            !seaglass_validation_core::validation::ColumnValidationService::validate_column_removal_detailed(
                &[column.to_string()],
                &facts
            )
            .is_valid(),
            "WHERE must protect the executable qualified column {column}"
        );
    }
    assert!(
        seaglass_validation_core::validation::ColumnValidationService::validate_column_removal_detailed(&["amount".to_string()], &facts)
            .is_valid(),
        "a qualified column must not be mistaken for its suffix"
    );
}

#[test]
fn commented_columns_do_not_block_removal_but_executable_columns_do() {
    let mut facts = pipeline_facts();
    facts.nodes[0].transformations.clear();
    facts.nodes[0].validations[0].column = None;
    for clause in [
        "status = 'ok' -- amount > 1",
        "status = 'ok' /* amount > 1 */",
        "status = 'ok' -- amount > 1\nAND status != 'bad'",
        "status = 'ok' -- amount > 1\rAND status != 'bad'",
    ] {
        facts.nodes[0].validations[0].where_clause = Some(clause.to_string());
        assert!(seaglass_validation_core::validation::ColumnValidationService::find_column_dependencies("amount", &facts).is_empty());
        assert!(
            seaglass_validation_core::validation::ColumnValidationService::validate_column_removal_detailed(
                &["amount".to_string()],
                &facts
            )
            .is_valid(),
            "commented amount should not prevent removal: {clause}"
        );
        assert!(
            seaglass_validation_core::validation::ColumnValidationService::find_column_dependencies("status", &facts)
                .iter()
                .any(|dep| dep.reference_type == seaglass_validation_core::validation::ColumnReferenceType::WhereClause)
        );
        assert!(
            !seaglass_validation_core::validation::ColumnValidationService::validate_column_removal_detailed(
                &["status".to_string()],
                &facts
            )
            .is_valid(),
            "executable status should remain protected: {clause}"
        );
    }

    facts.nodes[0].validations[0].where_clause = Some("status = 'ok' /* amount".to_string());
    assert!(
        !seaglass_validation_core::validation::ColumnValidationService::validate_column_removal_detailed(&["amount".to_string()], &facts)
            .is_valid(),
        "unterminated comments cannot justify removing any column"
    );
}

#[test]
fn similar_to_operator_does_not_block_unrelated_keyword_named_columns() {
    let mut facts = pipeline_facts();
    facts.nodes[0].transformations.clear();
    facts.nodes[0].validations[0].column = None;
    facts.nodes[0].output_columns =
        vec!["email".to_string(), "SIMILAR".to_string(), "TO".to_string()];
    facts.nodes[0].validations[0].where_clause = Some("email SIMILAR TO 'A%'".to_string());

    for column in ["SIMILAR", "TO"] {
        assert!(
            seaglass_validation_core::validation::ColumnValidationService::validate_column_removal_detailed(
                &[column.to_string()],
                &facts
            )
            .is_valid(),
            "operator word {column} must not block removal of an unrelated column"
        );
    }
    assert!(
        !seaglass_validation_core::validation::ColumnValidationService::validate_column_removal_detailed(&["email".to_string()], &facts)
            .is_valid()
    );

    facts.nodes[0].validations[0].where_clause = Some("TO SIMILAR TO 'A%'".to_string());
    assert!(
        !seaglass_validation_core::validation::ColumnValidationService::validate_column_removal_detailed(&["TO".to_string()], &facts)
            .is_valid(),
        "an unquoted TO column used as the predicate operand must stay protected"
    );
}
