struct FilterPredicates<'a> {
    where_clause: Option<&'a str>,
    parameter_where: &'a str,
    parameter_condition: &'a str,
}

fn filter_facts(
    predicates: FilterPredicates<'_>,
) -> seaglass_validation_core::validation::PipelineColumnFacts {
    let FilterPredicates {
        where_clause,
        parameter_where,
        parameter_condition,
    } = predicates;
    let mut facts = pipeline_facts();
    facts.nodes[0].validations.clear();
    let filter = &mut facts.nodes[0].transformations[0];
    filter.type_name = "Filter".to_string();
    filter.column = "_row".to_string();
    filter.where_clause = where_clause.map(str::to_string);
    filter.params = Some(std::collections::HashMap::from([
        ("where_clause".to_string(), parameter_where.to_string()),
        ("condition".to_string(), parameter_condition.to_string()),
    ]));
    facts
}

fn filter_assert_column_protected(
    facts: &seaglass_validation_core::validation::PipelineColumnFacts,
    column: &str,
    reference_type: seaglass_validation_core::validation::ColumnReferenceType,
) {
    let dependencies =
        seaglass_validation_core::validation::ColumnValidationService::find_column_dependencies(
            column, facts,
        );
    assert_eq!(dependencies.len(), 1, "{column}");
    assert_eq!(dependencies[0].reference_type, reference_type, "{column}");
    let removal =
        seaglass_validation_core::validation::ColumnValidationService::validate_column_removal_detailed(
            &[column.to_string()],
            facts,
        );
    assert!(!removal.is_valid(), "{column}");
    let rename =
        seaglass_validation_core::validation::ColumnValidationService::validate_column_rename(
            seaglass_validation_core::validation::column_validation::ColumnRenameRequest {
                old_name: column,
                new_name: "renamed",
            },
            facts,
        );
    assert!(!rename.is_valid, "{column}");
}

fn filter_assert_column_unreferenced(
    facts: &seaglass_validation_core::validation::PipelineColumnFacts,
    column: &str,
) {
    let dependencies =
        seaglass_validation_core::validation::ColumnValidationService::find_column_dependencies(
            column, facts,
        );
    assert!(dependencies.is_empty(), "{column}");
    let removal =
        seaglass_validation_core::validation::ColumnValidationService::validate_column_removal_detailed(
            &[column.to_string()],
            facts,
        );
    assert!(removal.is_valid(), "{column}");
    let rename =
        seaglass_validation_core::validation::ColumnValidationService::validate_column_rename(
            seaglass_validation_core::validation::column_validation::ColumnRenameRequest {
                old_name: column,
                new_name: "renamed",
            },
            facts,
        );
    assert!(rename.is_valid, "{column}");
}

#[test]
fn filter_top_level_where_shadows_parameter_predicates() {
    let facts = filter_facts(FilterPredicates {
        where_clause: Some("escape > 0"),
        parameter_where: "stale_where > 0",
        parameter_condition: "stale_condition ? 0",
    });
    filter_assert_column_protected(
        &facts,
        "escape",
        seaglass_validation_core::validation::ColumnReferenceType::WhereClause,
    );
    for column in ["stale_where", "stale_condition", "unrelated"] {
        filter_assert_column_unreferenced(&facts, column);
    }
}

#[test]
fn filter_non_filter_transforms_still_inspect_parameter_predicates() {
    let mut facts = filter_facts(FilterPredicates {
        where_clause: Some("escape > 0"),
        parameter_where: "stale_where > 0",
        parameter_condition: "stale_condition > 0",
    });
    facts.nodes[0].transformations[0].type_name = "Round".to_string();
    for column in ["stale_where", "stale_condition"] {
        filter_assert_column_protected(
            &facts,
            column,
            seaglass_validation_core::validation::ColumnReferenceType::TransformationParameter,
        );
    }
}

fn filter_assert_parameter_predicates_protect_columns(where_clause: Option<&str>) {
    let facts = filter_facts(FilterPredicates {
        where_clause,
        parameter_where: "amount::DOUBLE > 0",
        parameter_condition: "name !~ '^A'",
    });
    for column in ["amount", "name"] {
        filter_assert_column_protected(
            &facts,
            column,
            seaglass_validation_core::validation::ColumnReferenceType::TransformationParameter,
        );
    }
    filter_assert_column_unreferenced(&facts, "unrelated");
}

#[test]
fn filter_without_top_level_where_tracks_both_parameter_predicates() {
    filter_assert_parameter_predicates_protect_columns(None);
}

#[test]
fn filter_blank_top_level_where_tracks_both_parameter_predicates() {
    filter_assert_parameter_predicates_protect_columns(Some("   "));
}
