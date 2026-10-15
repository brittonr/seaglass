#[test]
fn creates_filter_export_and_column_order_transforms() {
    let filter = crate::support::create(crate::support::request(
        "Filter",
        crate::support::EMPTY_COLUMN,
        crate::support::FILTER_CONDITION,
    ));
    let export = crate::support::create(crate::support::request(
        "Export",
        crate::support::EMPTY_COLUMN,
        crate::support::EXPORT_PARAMS,
    ));
    assert!(filter.is_ok());
    assert!(export.is_ok());
    crate::support::assert_transform(
        filter.expect("filter transform"),
        crate::support::Expected {
            type_name: "Filter",
            column: crate::support::EMPTY_COLUMN,
            description: "Filter rows where amount > 10",
            params: &[],
            where_clause: Some(crate::support::FILTER_CONDITION),
        },
    );
    crate::support::assert_transform(
        export.expect("export transform"),
        crate::support::Expected {
            type_name: "Export",
            column: crate::support::EMPTY_COLUMN,
            description: "Export to target/out.csv (csv)",
            params: &[
                ("output_path", crate::support::EXPORT_PATH),
                ("format", crate::support::CSV_FORMAT),
                ("overwrite", crate::support::TRUE_TEXT),
                ("csv_delimiter", crate::support::COMMA_TEXT),
            ],
            where_clause: None,
        },
    );
    crate::support::assert_transform(
        crate::support::create(crate::support::request(
            "Export",
            crate::support::EMPTY_COLUMN,
            crate::support::EXPORT_WITH_DELIMITER_PARAMS,
        ))
        .expect("export transform with delimiter"),
        crate::support::Expected {
            type_name: "Export",
            column: crate::support::EMPTY_COLUMN,
            description: "Export to target/out.csv (csv)",
            params: &[
                ("output_path", crate::support::EXPORT_PATH),
                ("format", crate::support::CSV_FORMAT),
                ("overwrite", crate::support::FALSE_TEXT),
                ("csv_delimiter", crate::support::PIPE_TEXT),
            ],
            where_clause: None,
        },
    );
    crate::support::assert_transform(
        crate::support::create(crate::support::request(
            "RemoveColumn",
            crate::support::EMPTY_COLUMN,
            crate::support::REMOVE_COLUMNS_PARAMS,
        ))
        .expect("remove column transform"),
        crate::support::Expected {
            type_name: "RemoveColumn",
            column: crate::support::EMPTY_COLUMN,
            description: "Remove specified columns from dataset",
            params: &[("columns", crate::support::REMOVE_COLUMNS_JSON)],
            where_clause: None,
        },
    );
    crate::support::assert_transform(
        crate::support::create(crate::support::request(
            "ReorderColumns",
            crate::support::EMPTY_COLUMN,
            crate::support::REORDER_COLUMNS_PARAMS,
        ))
        .expect("reorder columns transform"),
        crate::support::Expected {
            type_name: "ReorderColumns",
            column: crate::support::EMPTY_COLUMN,
            description: "Reorder columns in specified sequence",
            params: &[("column_order", crate::support::REORDER_COLUMNS_JSON)],
            where_clause: None,
        },
    );
}
