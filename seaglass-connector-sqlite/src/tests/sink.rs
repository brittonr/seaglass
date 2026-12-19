#[test]
fn create_new_writes_a_new_database_and_round_trips_through_the_source() {
    let root = TestRoot::new("sink-create");
    let provider = root.provider();
    let mut frame = sample_frame();

    let response = provider
        .sink(&sink_request("people", "create_new", frame_payload(&mut frame)))
        .expect("create_new sink write");
    let read_back = provider
        .source(&table_request("people"))
        .expect("read back written table");
    let decoded = decode_payload(&read_back.output);

    assert!(decoded.equals_missing(&frame), "{decoded:?}");
    let endpoint_ref = response.receipt.endpoint_ref.expect("sink endpoint ref");
    assert!(endpoint_ref.contains("write_mode=create_new"));
    assert!(endpoint_ref.contains("rows=3"));
    assert!(!endpoint_ref.contains("people"));
    assert!(!endpoint_ref.contains(TEST_DATABASE));
    assert!(response
        .receipt
        .transaction_ref
        .is_some_and(|reference| reference.starts_with("sqlite-tx:")));
    assert_eq!(
        response.receipt.capabilities_used,
        local_sqlite_sink_capabilities()
    );
}

#[test]
fn replace_swaps_table_contents_in_one_write() {
    let root = TestRoot::new("sink-replace");
    root.seed(
        "CREATE TABLE people (legacy TEXT);
         INSERT INTO people VALUES ('old');",
    );
    let mut frame = sample_frame();

    root.provider()
        .sink(&sink_request("people", "replace", frame_payload(&mut frame)))
        .expect("replace sink write");

    assert_eq!(
        root.query_strings("SELECT name FROM people ORDER BY id"),
        vec!["ada", "grace", "linus"]
    );
    assert_eq!(
        root.query_strings("SELECT name FROM pragma_table_info('people') ORDER BY cid"),
        vec!["id", "name", "score"]
    );
}

#[test]
fn append_adds_rows_to_a_compatible_table() {
    let root = TestRoot::new("sink-append");
    root.seed(
        "CREATE TABLE people (id INTEGER, name TEXT, score REAL);
         INSERT INTO people VALUES (0, 'first', 0.5);",
    );
    let mut frame = sample_frame();

    root.provider()
        .sink(&sink_request("people", "append", frame_payload(&mut frame)))
        .expect("append sink write");

    assert_eq!(
        root.query_strings("SELECT name FROM people ORDER BY id"),
        vec!["first", "ada", "grace", "linus"]
    );
}

#[test]
fn sink_maps_booleans_unsigned_and_binary_columns() {
    let root = TestRoot::new("sink-types");
    let mut frame = polars::prelude::df!(
        "flag" => [true, false],
        "count" => [7_u32, 9],
        "blob" => [b"ab".to_vec(), b"c".to_vec()],
    )
    .expect("build typed frame");

    root.provider()
        .sink(&sink_request("typed", "create_new", frame_payload(&mut frame)))
        .expect("typed sink write");

    assert_eq!(
        root.query_strings("SELECT flag || ':' || count || ':' || hex(blob) FROM typed ORDER BY rowid"),
        vec!["1:7:6162", "0:9:63"]
    );
}
