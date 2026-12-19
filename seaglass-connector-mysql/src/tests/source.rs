// Source read tests: one Parquet payload from one approved table, query, or projection,
// with receipt identity hashes and fail-closed budgets.

fn people_result() -> MysqlResultSet {
    MysqlResultSet {
        columns: vec![
            column("id", MysqlColumnType::Int),
            column("name", MysqlColumnType::String),
        ],
        rows: vec![
            vec![MysqlCell::Int(1), text("ada")],
            vec![MysqlCell::Int(2), MysqlCell::Null],
        ],
    }
}

fn people_table() -> MysqlTableFacts {
    table_facts(TEST_TABLE, "InnoDB", &["id", "name"])
}

#[test]
fn table_read_returns_one_parquet_payload_and_a_hashed_receipt() {
    let client = FakeMysqlClient {
        tables: vec![people_table()],
        result: Some(people_result()),
        ..FakeMysqlClient::default()
    };
    let response = provider(client)
        .source(&table_request(TEST_TABLE))
        .expect("approved table read");
    assert_eq!(response.output.format, DataPlaneFormat::Parquet);
    assert_eq!(response.output.row_count, Some(2));
    assert!(!response.output.schema_hash.is_empty());
    assert!(!response.output.data_hash.is_empty());
    let frame = decode_payload(&response.output);
    assert_eq!(frame.height(), 2);
    assert_eq!(
        frame.column("name").expect("name column").get(1).expect("second row"),
        polars::prelude::AnyValue::Null
    );

    let receipt = response.receipt;
    assert_eq!(receipt.mode, ExecutionMode::SourceRead);
    let endpoint_ref = receipt.endpoint_ref.expect("endpoint reference");
    assert!(!endpoint_ref.contains(TEST_ENDPOINT), "endpoint url must not appear raw");
    assert!(!endpoint_ref.contains(TEST_TABLE), "table name must not appear raw");
    let credential_hash = receipt.credential_ref_hash.expect("credential hash");
    assert_ne!(credential_hash, TEST_CREDENTIAL_REF);
    assert!(!credential_hash.contains("mysql/analytics"));
}

#[test]
fn query_read_requires_the_approved_query_hash() {
    let client = FakeMysqlClient {
        result: Some(people_result()),
        ..FakeMysqlClient::default()
    };
    let provider = provider(client);
    let response = provider
        .source(&source_request(target_params(&[(
            MYSQL_QUERY_PARAM,
            param(APPROVED_QUERY),
        )])))
        .expect("approved query read");
    assert_eq!(response.output.row_count, Some(2));

    let changed = format!("{APPROVED_QUERY} -- changed");
    let denied = denied_reason(provider.source(&source_request(target_params(&[(
        MYSQL_QUERY_PARAM,
        param(&changed),
    )]))));
    assert!(
        denied.contains("query") || denied.contains("approved"),
        "unexpected diagnostic: {denied}"
    );
}

#[test]
fn column_projection_is_applied_to_the_table_read() {
    let client = FakeMysqlClient {
        tables: vec![people_table()],
        result: Some(MysqlResultSet {
            columns: vec![column("name", MysqlColumnType::String)],
            rows: vec![vec![text("ada")]],
        }),
        ..FakeMysqlClient::default()
    };
    let response = provider(client)
        .source(&source_request(target_params(&[
            (MYSQL_TABLE_PARAM, param(TEST_TABLE)),
            (MYSQL_COLUMNS_PARAM, param_list(&["name"])),
        ])))
        .expect("projection read");
    let frame = decode_payload(&response.output);
    assert_eq!(frame.get_column_names(), vec!["name"]);
}

#[test]
fn results_over_the_row_budget_are_refused_without_a_payload() {
    let rows = (0..=TEST_MAX_ROWS)
        .map(|index| {
            vec![
                MysqlCell::Int(i64::try_from(index).expect("row index")),
                text("name"),
            ]
        })
        .collect::<Vec<_>>();
    let client = FakeMysqlClient {
        tables: vec![people_table()],
        result: Some(MysqlResultSet {
            columns: people_result().columns,
            rows,
        }),
        ..FakeMysqlClient::default()
    };
    let denied = denied_reason(provider(client).source(&table_request(TEST_TABLE)));
    assert!(
        denied.contains("row limit"),
        "unexpected diagnostic: {denied}"
    );
}

#[test]
fn repeated_result_column_names_are_refused() {
    let client = FakeMysqlClient {
        tables: vec![table_facts(TEST_TABLE, "InnoDB", &["id"])],
        result: Some(MysqlResultSet {
            columns: vec![column("id", MysqlColumnType::Int), column("id", MysqlColumnType::Int)],
            rows: vec![vec![MysqlCell::Int(1), MysqlCell::Int(2)]],
        }),
        ..FakeMysqlClient::default()
    };
    let denied = denied_reason(provider(client).source(&table_request(TEST_TABLE)));
    assert!(
        denied.contains("repeats a column name"),
        "unexpected diagnostic: {denied}"
    );
}

#[test]
fn a_missing_table_is_refused_before_the_read() {
    let client = FakeMysqlClient {
        tables: Vec::new(),
        result: Some(people_result()),
        ..FakeMysqlClient::default()
    };
    let error = provider(client)
        .source(&table_request(TEST_TABLE))
        .expect_err("unknown table must fail");
    assert!(
        error.to_string().contains(TEST_TABLE),
        "unexpected diagnostic: {error}"
    );
}
