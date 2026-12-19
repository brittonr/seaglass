const TYPED_TABLE_SQL: &str = "
    CREATE TABLE readings (
        id INTEGER PRIMARY KEY,
        label VARCHAR(16),
        weight DOUBLE,
        payload BLOB,
        amount NUMERIC
    );
    CREATE INDEX readings_label ON readings(label);
    INSERT INTO readings VALUES (3, 'c', 3.5, x'0102', 30);
    INSERT INTO readings VALUES (1, 'z', 1.25, NULL, 10);
    INSERT INTO readings VALUES (2, 'a', NULL, x'ff', 20);
";

#[test]
fn manifest_registers_sqlite_source_and_sink_endpoints() {
    let root = TestRoot::new("manifest");
    let manifest = root.provider().manifest();

    assert_eq!(manifest.provider.name, LOCAL_SQLITE_PROVIDER_NAME);
    assert_eq!(manifest.source_endpoints.len(), 1);
    assert_eq!(manifest.sink_endpoints.len(), 1);
    assert_eq!(
        manifest.source_endpoints[0].capabilities,
        local_sqlite_source_capabilities()
    );
    assert!(manifest.sink_endpoints[0].sink_declaration.is_some());
    assert!(!manifest
        .provider
        .capabilities
        .contains(&ProviderCapability::Network));
}

#[test]
fn table_read_maps_affinities_keeps_table_order_and_hashes_receipt() {
    let root = TestRoot::new("table-read");
    root.seed(TYPED_TABLE_SQL);

    let response = root
        .provider()
        .source(&table_request("readings"))
        .expect("read typed SQLite table");
    let frame = decode_payload(&response.output);

    let types: Vec<AbiDataType> = response
        .output_schema
        .fields
        .iter()
        .map(|field| field.data_type.clone())
        .collect();
    assert_eq!(
        types,
        vec![
            AbiDataType::Int64,
            AbiDataType::Utf8,
            AbiDataType::Float64,
            AbiDataType::Binary,
            AbiDataType::Int64,
        ]
    );
    let ids: Vec<Option<i64>> = frame
        .column("id")
        .expect("id column")
        .i64()
        .expect("id is Int64")
        .iter()
        .collect();
    assert_eq!(ids, vec![Some(1), Some(2), Some(3)]);
    assert_eq!(response.output.row_count, Some(3));
    let endpoint_ref = response.receipt.endpoint_ref.expect("receipt endpoint ref");
    assert!(endpoint_ref.contains("db_hash="));
    assert!(endpoint_ref.contains(&format!("schema_hash={}", response.output.schema_hash)));
    assert!(endpoint_ref.contains("rows=3"));
    assert!(!endpoint_ref.contains("readings"));
    assert!(!endpoint_ref.contains(TEST_DATABASE));
    assert_eq!(
        response.receipt.capabilities_used,
        local_sqlite_source_capabilities()
    );
}

#[test]
fn projection_keeps_requested_columns_in_table_order_despite_covering_index() {
    let root = TestRoot::new("projection");
    root.seed(TYPED_TABLE_SQL);
    let request = source_request(source_params(&[
        (LOCAL_SQLITE_TABLE_PARAM, param_string("readings")),
        (LOCAL_SQLITE_COLUMNS_PARAM, param_list(&["label"])),
    ]));

    let response = root.provider().source(&request).expect("projected read");
    let frame = decode_payload(&response.output);

    assert_eq!(frame.width(), 1);
    let labels: Vec<Option<&str>> = frame
        .column("label")
        .expect("label column")
        .str()
        .expect("label is String")
        .iter()
        .collect();
    assert_eq!(labels, vec![Some("z"), Some("a"), Some("c")]);
}

#[test]
fn query_read_respects_order_and_numeric_real_maps_to_float() {
    let root = TestRoot::new("query-read");
    root.seed(
        "CREATE TABLE prices (sku TEXT, price NUMERIC);
         INSERT INTO prices VALUES ('a', 2), ('b', 1.5);",
    );

    let response = root
        .provider()
        .source(&query_request(
            "SELECT sku, price FROM prices ORDER BY price DESC",
        ))
        .expect("query read");
    let frame = decode_payload(&response.output);

    assert_eq!(response.output_schema.fields[1].data_type, AbiDataType::Float64);
    let prices: Vec<Option<f64>> = frame
        .column("price")
        .expect("price column")
        .f64()
        .expect("price is Float64")
        .iter()
        .collect();
    assert_eq!(prices, vec![Some(2.0), Some(1.5)]);
}

#[test]
fn without_rowid_table_reads_in_primary_key_order() {
    let root = TestRoot::new("without-rowid");
    root.seed(
        "CREATE TABLE codes (code TEXT PRIMARY KEY, rank INTEGER) WITHOUT ROWID;
         INSERT INTO codes VALUES ('b', 2), ('a', 1);",
    );

    let response = root
        .provider()
        .source(&table_request("codes"))
        .expect("without rowid read");
    let frame = decode_payload(&response.output);

    let codes: Vec<Option<&str>> = frame
        .column("code")
        .expect("code column")
        .str()
        .expect("code is String")
        .iter()
        .collect();
    assert_eq!(codes, vec![Some("a"), Some("b")]);
    assert_eq!(response.output.row_count, Some(2));
}

#[test]
fn mixed_storage_class_column_fails_naming_table_column_and_row() {
    let root = TestRoot::new("mixed-types");
    root.seed(
        "CREATE TABLE counts (id INTEGER, total INTEGER);
         INSERT INTO counts VALUES (1, 10), (2, 'n/a'), (3, 'x');",
    );

    let reason = failed_reason(root.provider().source(&table_request("counts")));

    assert!(reason.contains("table counts"), "{reason}");
    assert!(reason.contains("column total"), "{reason}");
    assert!(reason.contains("row 2"), "{reason}");
    assert!(reason.contains("text_columns"), "{reason}");
}

#[test]
fn text_columns_opt_in_reads_mixed_column_as_text() {
    let root = TestRoot::new("text-opt-in");
    root.seed(
        "CREATE TABLE counts (id INTEGER, total INTEGER);
         INSERT INTO counts VALUES (1, 10), (2, 'n/a'), (3, 2.5);",
    );
    let request = source_request(source_params(&[
        (LOCAL_SQLITE_TABLE_PARAM, param_string("counts")),
        (LOCAL_SQLITE_TEXT_COLUMNS_PARAM, param_list(&["total"])),
    ]));

    let response = root.provider().source(&request).expect("text opt-in read");
    let frame = decode_payload(&response.output);

    let totals: Vec<Option<&str>> = frame
        .column("total")
        .expect("total column")
        .str()
        .expect("total is String")
        .iter()
        .collect();
    assert_eq!(totals, vec![Some("10"), Some("n/a"), Some("2.5")]);
    assert_eq!(response.output_schema.fields[1].data_type, AbiDataType::Utf8);
}

#[test]
fn untyped_expression_column_with_mixed_classes_is_refused() {
    let root = TestRoot::new("untyped-mixed");
    root.seed(
        "CREATE TABLE things (value);
         INSERT INTO things VALUES ('text'), (5);",
    );

    let reason = failed_reason(root.provider().source(&table_request("things")));

    assert!(reason.contains("column value"), "{reason}");
    assert!(reason.contains("row 2"), "{reason}");
}
