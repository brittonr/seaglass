#[test]
fn creates_rename_sort_deduplicate_and_aggregate_transforms() {
    let rename = crate::support::create(crate::support::request(
        "RenameColumn",
        crate::support::STATUS_COLUMN,
        crate::support::RENAME_PARAMS,
    ));
    let sort = crate::support::create(crate::support::request(
        "Sort",
        crate::support::EMPTY_COLUMN,
        crate::support::SORT_PARAMS,
    ));
    assert!(rename.is_ok());
    assert!(sort.is_ok());
    crate::support::assert_transform(
        rename.expect("rename column transform"),
        crate::support::Expected {
            type_name: "RenameColumn",
            column: crate::support::STATUS_COLUMN,
            description: "Rename column to new name",
            params: &[("new_name", crate::support::RENAMED_COLUMN)],
            where_clause: None,
        },
    );
    crate::support::assert_transform(
        sort.expect("sort transform"),
        crate::support::Expected {
            type_name: "Sort",
            column: crate::support::EMPTY_COLUMN,
            description: "Sort data by specified column",
            params: &[("columns", crate::support::SORT_COLUMNS_JSON)],
            where_clause: None,
        },
    );
    crate::support::assert_transform(
        crate::support::create(crate::support::request(
            "Deduplicate",
            crate::support::EMPTY_COLUMN,
            crate::support::DEDUPLICATE_PARAMS,
        ))
        .expect("deduplicate transform"),
        crate::support::Expected {
            type_name: "Deduplicate",
            column: crate::support::EMPTY_COLUMN,
            description: "Remove duplicate rows from data",
            params: &[("columns", crate::support::DEDUPLICATE_COLUMNS_JSON)],
            where_clause: None,
        },
    );
    crate::support::assert_transform(
        crate::support::create(crate::support::request(
            "Deduplicate",
            crate::support::EMPTY_COLUMN,
            crate::support::EMPTY_PARAMS,
        ))
        .expect("deduplicate all columns transform"),
        crate::support::Expected {
            type_name: "Deduplicate",
            column: crate::support::EMPTY_COLUMN,
            description: "Remove duplicate rows from data",
            params: &[("columns", crate::support::EMPTY_COLUMNS_JSON)],
            where_clause: None,
        },
    );
    crate::support::assert_transform(
        crate::support::create(crate::support::request(
            "Sum",
            crate::support::AMOUNT_COLUMN,
            crate::support::SIMPLE_AGGREGATE_PARAMS,
        ))
        .expect("sum transform"),
        crate::support::Expected {
            type_name: "Sum",
            column: crate::support::AMOUNT_COLUMN,
            description: crate::support::EMPTY_PARAMS,
            params: &[("alias", crate::support::RENAMED_COLUMN)],
            where_clause: None,
        },
    );
    crate::support::assert_transform(
        crate::support::create(crate::support::request(
            "GroupBy",
            crate::support::REGION_COLUMN,
            crate::support::GROUPBY_PARAMS,
        ))
        .expect("group by transform"),
        crate::support::Expected {
            type_name: "GroupBy",
            column: crate::support::EMPTY_COLUMN,
            description: crate::support::EMPTY_PARAMS,
            params: &[
                ("columns", r#"["region"]"#),
                ("aggregations", crate::support::AGGREGATION_ARRAY_JSON),
            ],
            where_clause: None,
        },
    );
    crate::support::assert_transform(
        crate::support::create(crate::support::request(
            "Aggregate",
            crate::support::EMPTY_COLUMN,
            crate::support::AGGREGATE_PARAMS,
        ))
        .expect("aggregate transform"),
        crate::support::Expected {
            type_name: "Aggregate",
            column: crate::support::EMPTY_COLUMN,
            description: crate::support::EMPTY_PARAMS,
            params: &[("aggregations", crate::support::AGGREGATION_ARRAY_JSON)],
            where_clause: None,
        },
    );
}
