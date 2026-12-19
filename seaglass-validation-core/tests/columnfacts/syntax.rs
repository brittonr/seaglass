fn syntax_where_facts(
    clause: &str,
    referenced: &[&str],
) -> seaglass_validation_core::validation::PipelineColumnFacts {
    let mut facts = pipeline_facts();
    facts.nodes[0].transformations.clear();
    facts.nodes[0].validations[0].column = None;
    facts.nodes[0].validations[0].where_clause = Some(clause.to_string());
    facts.nodes[0].output_columns = referenced.iter().map(|name| (*name).to_string()).collect();
    facts.nodes[0].output_columns.push("unrelated".to_string());
    facts
}

struct SyntaxColumnExpectation<'a> {
    clause: &'a str,
    column: &'a str,
}

fn syntax_assert_referenced_column_guarded(
    expected: SyntaxColumnExpectation<'_>,
    facts: &seaglass_validation_core::validation::PipelineColumnFacts,
) {
    let SyntaxColumnExpectation { clause, column } = expected;
    let dependencies =
        seaglass_validation_core::validation::ColumnValidationService::find_column_dependencies(
            column, facts,
        );
    assert_eq!(dependencies.len(), 1, "{clause}: {column}");
    assert_eq!(
        dependencies[0].reference_type,
        seaglass_validation_core::validation::ColumnReferenceType::WhereClause
    );
    assert!(
        !seaglass_validation_core::validation::ColumnValidationService::validate_column_removal_detailed(
            &[column.to_string()],
            facts
        )
        .is_valid(),
        "removal of {column} must be blocked: {clause}"
    );
    assert!(
        !seaglass_validation_core::validation::ColumnValidationService::validate_column_rename(
            seaglass_validation_core::validation::column_validation::ColumnRenameRequest {
                old_name: column,
                new_name: "renamed",
            },
            facts
        )
        .is_valid,
        "rename of {column} must be blocked: {clause}"
    );
}

fn syntax_assert_unrelated_column_allowed(
    clause: &str,
    facts: &seaglass_validation_core::validation::PipelineColumnFacts,
) {
    assert!(
        seaglass_validation_core::validation::ColumnValidationService::find_column_dependencies(
            "unrelated",
            facts
        )
        .is_empty(),
        "{clause}"
    );
    assert!(
        seaglass_validation_core::validation::ColumnValidationService::validate_column_removal_detailed(
            &["unrelated".to_string()],
            facts
        )
        .is_valid(),
        "unrelated removal should be allowed: {clause}"
    );
    assert!(
        seaglass_validation_core::validation::ColumnValidationService::validate_column_rename(
            seaglass_validation_core::validation::column_validation::ColumnRenameRequest {
                old_name: "unrelated",
                new_name: "renamed",
            },
            facts
        )
        .is_valid,
        "unrelated rename should be allowed: {clause}"
    );
}

#[test]
fn execution_supported_where_clauses_guard_only_referenced_columns() {
    for (clause, referenced) in [
        ("name ~ '^A'", &["name"][..]),
        ("name !~ '^A'", &["name"]),
        ("amount::DOUBLE > 0", &["amount"]),
        (
            "escape > 0 AND status LIKE 'A%' ESCAPE '!'",
            &["escape", "status"],
        ),
        ("name || suffix = 'ab'", &["name", "suffix"]),
        ("score > .5", &["score"]),
        (r"path = 'C:\'", &["path"]),
    ] {
        let facts = syntax_where_facts(clause, referenced);
        for column in referenced {
            syntax_assert_referenced_column_guarded(
                SyntaxColumnExpectation { clause, column },
                &facts,
            );
        }
        syntax_assert_unrelated_column_allowed(clause, &facts);
    }
}

#[test]
fn malformed_regex_and_cast_tokens_still_guard_unrelated_columns() {
    let mut facts = pipeline_facts();
    facts.nodes[0].transformations.clear();
    facts.nodes[0].validations[0].column = None;
    for clause in [
        "name | suffix",
        "name ~~ '^A'",
        "name ~ ~ '^A'",
        "name ~* '^A'",
        "name !~* '^A'",
        "name !~",
        "amount::",
        "amount:::DOUBLE > 0",
    ] {
        facts.nodes[0].validations[0].where_clause = Some(clause.to_string());
        assert!(
            !seaglass_validation_core::validation::ColumnValidationService::validate_column_removal_detailed(
                &["unrelated".to_string()],
                &facts
            )
            .is_valid(),
            "unsupported syntax must block unrelated removal: {clause}"
        );
        assert!(
            !seaglass_validation_core::validation::ColumnValidationService::validate_column_rename(
                seaglass_validation_core::validation::column_validation::ColumnRenameRequest {
                    old_name: "unrelated",
                    new_name: "renamed",
                },
                &facts
            )
            .is_valid,
            "unsupported syntax must block unrelated rename: {clause}"
        );
    }
}
