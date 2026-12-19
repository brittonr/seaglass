#[test]
fn source_path_escapes_and_wrong_extensions_are_denied_before_open() {
    let root = TestRoot::new("source-paths");
    let provider = root.provider();

    for path in ["../outside.sqlite", "/tmp/absolute.sqlite", "nested/../data.sqlite", "data.csv", ""] {
        let mut request = table_request("readings");
        request
            .params
            .insert(LOCAL_SQLITE_PATH_PARAM.to_string(), param_string(path));

        let reason = denied_reason(provider.source(&request));

        assert!(reason.contains("database_path"), "{path}: {reason}");
    }
    assert!(!root.database().exists());
}

#[test]
fn source_missing_capability_is_denied_before_the_file_is_opened() {
    let root = TestRoot::new("source-capability");
    let mut request = table_request("readings");
    request.allowed_capabilities = vec![ProviderCapability::SourceRead];
    let host_without_filesystem = LocalSqliteIoProvider::new(
        root.path.clone(),
        default_limits(),
        vec![ProviderCapability::SourceRead],
    );

    let request_denial = denied_reason(root.provider().source(&request));
    let host_denial = denied_reason(host_without_filesystem.source(&table_request("readings")));

    assert!(!request_denial.is_empty());
    assert!(!host_denial.is_empty());
    assert!(!root.database().exists());
}

#[cfg(unix)]
#[test]
fn source_symlink_outside_root_is_denied() {
    let root = TestRoot::new("source-symlink");
    let outside = TestRoot::new("source-symlink-outside");
    outside.seed("CREATE TABLE secrets (value TEXT);");
    std::os::unix::fs::symlink(outside.database(), root.database()).expect("create symlink");

    let reason = denied_reason(root.provider().source(&table_request("secrets")));

    assert!(reason.contains("outside the provider root"), "{reason}");
}

#[test]
fn mutating_attaching_and_pragma_sql_is_refused_before_open() {
    let root = TestRoot::new("source-sql-shape");
    let provider = root.provider();

    for query in [
        "DELETE FROM readings",
        "SELECT 1; SELECT 2",
        "ATTACH DATABASE 'other.sqlite' AS other",
        "SELECT * FROM pragma_table_info('readings')",
        "PRAGMA table_info(readings)",
        "SELECT load_extension('evil')",
        "WITH gone AS (SELECT 1) DELETE FROM readings",
        "VACUUM",
    ] {
        let reason = denied_reason(provider.source(&query_request(query)));

        assert!(reason.contains("read-only SELECT"), "{query}: {reason}");
    }
    assert!(!root.database().exists());
}

#[test]
fn prepared_statement_must_be_read_only() {
    let root = TestRoot::new("source-readonly");
    root.seed("CREATE TABLE readings (id INTEGER);");

    let reason = denied_reason(root.provider().source(&query_request(
        "WITH incoming AS (SELECT 1 AS id) REPLACE INTO readings SELECT id FROM incoming",
    )));

    assert!(reason.contains("read-only SELECT"), "{reason}");
    assert_eq!(root.query_strings("SELECT count(*) || '' FROM readings"), vec!["0"]);
}

#[test]
fn source_parameter_shape_errors_are_refused() {
    let root = TestRoot::new("source-params");
    root.seed("CREATE TABLE readings (id INTEGER);");
    let provider = root.provider();
    let both = source_request(source_params(&[
        (LOCAL_SQLITE_TABLE_PARAM, param_string("readings")),
        (LOCAL_SQLITE_QUERY_PARAM, param_string("SELECT 1")),
    ]));
    let projected_query = source_request(source_params(&[
        (LOCAL_SQLITE_QUERY_PARAM, param_string("SELECT id FROM readings")),
        (LOCAL_SQLITE_COLUMNS_PARAM, param_list(&["id"])),
    ]));
    let arrow = source_request(source_params(&[
        (LOCAL_SQLITE_TABLE_PARAM, param_string("readings")),
        (LOCAL_SQLITE_FORMAT_PARAM, param_string("arrow_ipc")),
    ]));
    let unknown_text = source_request(source_params(&[
        (LOCAL_SQLITE_TABLE_PARAM, param_string("readings")),
        (LOCAL_SQLITE_TEXT_COLUMNS_PARAM, param_list(&["missing"])),
    ]));

    assert!(denied_reason(provider.source(&both)).contains("not both"));
    assert!(denied_reason(provider.source(&projected_query)).contains("table reads only"));
    assert!(denied_reason(provider.source(&arrow)).contains("parquet"));
    assert!(denied_reason(provider.source(&unknown_text)).contains("missing"));
    assert!(denied_reason(provider.source(&table_request("sqlite_schema"))).contains("identifier"));
}

#[test]
fn unknown_table_and_projection_column_fail() {
    let root = TestRoot::new("source-unknown");
    root.seed("CREATE TABLE readings (id INTEGER);");
    let missing_column = source_request(source_params(&[
        (LOCAL_SQLITE_TABLE_PARAM, param_string("readings")),
        (LOCAL_SQLITE_COLUMNS_PARAM, param_list(&["nope"])),
    ]));

    assert!(failed_reason(root.provider().source(&table_request("absent")))
        .contains("unknown SQLite table absent"));
    assert!(failed_reason(root.provider().source(&missing_column)).contains("no column nope"));
}

#[test]
fn oversized_results_are_refused_without_a_payload() {
    let root = TestRoot::new("source-oversized");
    root.seed(
        "CREATE TABLE notes (body TEXT);
         INSERT INTO notes VALUES ('aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa'), ('b'), ('c');",
    );
    let row_bound = LocalSqliteIoProvider::new(
        root.path.clone(),
        row_limits(2),
        all_capabilities(),
    );
    let byte_bound = LocalSqliteIoProvider::new(root.path.clone(), byte_limits(16), all_capabilities());

    assert!(denied_reason(row_bound.source(&table_request("notes"))).contains("row limit"));
    assert!(denied_reason(byte_bound.source(&table_request("notes"))).contains("byte limit"));
}
