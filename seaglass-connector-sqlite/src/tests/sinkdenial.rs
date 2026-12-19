#[test]
fn create_new_refuses_an_existing_table_and_leaves_it_unchanged() {
    let root = TestRoot::new("sink-create-existing");
    root.seed(
        "CREATE TABLE people (id INTEGER, name TEXT, score REAL);
         INSERT INTO people VALUES (0, 'kept', 0.5);",
    );
    let mut frame = sample_frame();

    let reason = denied_reason(root.provider().sink(&sink_request(
        "people",
        "create_new",
        frame_payload(&mut frame),
    )));

    assert!(reason.contains("existing table"), "{reason}");
    assert_eq!(root.query_strings("SELECT name FROM people"), vec!["kept"]);
}

#[test]
fn append_requires_an_existing_compatible_table() {
    let root = TestRoot::new("sink-append-schema");
    root.seed("CREATE TABLE people (id INTEGER, name TEXT, score TEXT);");
    let provider = root.provider();
    let mut frame = sample_frame();

    let mismatch = denied_reason(provider.sink(&sink_request(
        "people",
        "append",
        frame_payload(&mut frame),
    )));
    let missing = failed_reason(provider.sink(&sink_request(
        "absent",
        "append",
        frame_payload(&mut frame),
    )));

    assert!(mismatch.contains("compatible schema"), "{mismatch}");
    assert!(mismatch.contains("score"), "{mismatch}");
    assert!(missing.contains("existing table absent"), "{missing}");
}

#[test]
fn append_to_a_missing_database_creates_nothing() {
    let root = TestRoot::new("sink-append-no-database");
    let mut frame = sample_frame();

    let reason = failed_reason(root.provider().sink(&sink_request(
        "people",
        "append",
        frame_payload(&mut frame),
    )));

    assert!(reason.contains("existing database"), "{reason}");
    assert!(!root.database().exists());
}

#[test]
fn a_failing_row_rolls_back_the_whole_write() {
    let root = TestRoot::new("sink-rollback");
    root.seed(
        "CREATE TABLE people (id INTEGER, name TEXT CHECK (name <> 'grace'), score REAL);
         INSERT INTO people VALUES (0, 'kept', 0.5);",
    );
    let mut frame = sample_frame();

    let reason = failed_reason(root.provider().sink(&sink_request(
        "people",
        "append",
        frame_payload(&mut frame),
    )));

    assert!(reason.contains("row 2"), "{reason}");
    assert!(reason.contains("rolled back"), "{reason}");
    assert_eq!(root.query_strings("SELECT name FROM people"), vec!["kept"]);
}

#[test]
fn a_failed_write_to_a_new_database_removes_the_created_file() {
    let root = TestRoot::new("sink-new-file-failure");
    let mut frame = sample_frame();
    let request = sink_request("people", "create_new", frame_payload(&mut frame));
    let mut plan = root.provider().sink_plan(&request).expect("plan sink write");
    let duplicate = SqliteSinkColumn {
        name: "ID".to_string(),
        ..plan.rows.columns[0].clone()
    };
    plan.rows.columns.push(duplicate);

    let reason = failed_reason(write_local_sqlite_sink(&plan));

    assert!(reason.contains("duplicate column"), "{reason}");
    assert!(!root.database().exists());
}

#[test]
fn sink_policy_denials_happen_before_the_database_is_created() {
    let root = TestRoot::new("sink-policy");
    let provider = root.provider();
    let mut frame = sample_frame();
    let payload = frame_payload(&mut frame);
    let mut no_capability = sink_request("people", "create_new", payload.clone());
    no_capability.allowed_capabilities = vec![ProviderCapability::SinkWrite];
    let mut escaped = sink_request("people", "create_new", payload.clone());
    escaped
        .params
        .insert(LOCAL_SQLITE_PATH_PARAM.to_string(), param_string("../escape.sqlite"));
    let mut tampered = sink_request("people", "create_new", payload.clone());
    tampered.input.data_hash = "0".repeat(64);
    let upsert = sink_request("people", "upsert", payload.clone());
    let bad_table = sink_request("people; DROP", "create_new", payload.clone());
    let oversized = LocalSqliteIoProvider::new(
        root.path.clone(),
        byte_limits(8),
        all_capabilities(),
    );

    assert!(!denied_reason(provider.sink(&no_capability)).is_empty());
    assert!(denied_reason(provider.sink(&escaped)).contains("database_path"));
    assert!(denied_reason(provider.sink(&tampered)).contains("data hash"));
    assert!(denied_reason(provider.sink(&upsert)).contains("write_mode"));
    assert!(denied_reason(provider.sink(&bad_table)).contains("identifier"));
    assert!(!denied_reason(oversized.sink(&sink_request("people", "create_new", payload))).is_empty());
    assert!(!root.database().exists());
}

#[test]
fn unsupported_and_unrepresentable_sink_values_are_refused() {
    use polars::prelude::NamedFrom;

    let root = TestRoot::new("sink-values");
    let provider = root.provider();
    let mut nan_frame = polars::prelude::df!("value" => [1.0_f64, f64::NAN]).expect("nan frame");
    let mut wide_frame = polars::prelude::df!("value" => [u64::MAX]).expect("u64 frame");
    let list = polars::prelude::Series::new(
        "value".into(),
        [polars::prelude::Series::new("".into(), [1_i64, 2])],
    );
    let mut list_frame = polars::prelude::DataFrame::new(1, vec![list.into()]).expect("list frame");

    let nan = denied_reason(provider.sink(&sink_request("t", "create_new", frame_payload(&mut nan_frame))));
    let wide =
        denied_reason(provider.sink(&sink_request("t", "create_new", frame_payload(&mut wide_frame))));
    let list =
        denied_reason(provider.sink(&sink_request("t", "create_new", frame_payload(&mut list_frame))));

    assert!(nan.contains("NaN"), "{nan}");
    assert!(nan.contains("row 2"), "{nan}");
    assert!(wide.contains("signed 64-bit"), "{wide}");
    assert!(list.contains("cast it"), "{list}");
    assert!(!root.database().exists());
}
