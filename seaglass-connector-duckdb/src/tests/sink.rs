    const TEST_SINK_DATABASE: &str = "target.duckdb";
    const TEST_SOURCE_DATABASE: &str = "source.duckdb";

    fn fresh_provider_root(root_name: &str) -> (std::path::PathBuf, LocalDuckDbIoProvider) {
        let root = std::env::temp_dir().join(root_name);
        let _cleanup_before = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("create DuckDB provider test root");
        let provider = LocalDuckDbIoProvider::new(
            root.clone(),
            test_limits(TEST_MAX_PAYLOAD_BYTES),
            test_capabilities(),
        );
        (root, provider)
    }

    fn seed_database(path: &std::path::Path, sql: &str) {
        let connection = duckdb::Connection::open(path).expect("open seed DuckDB database");
        connection.execute_batch(sql).expect("seed DuckDB database");
    }

    struct TestTableRead<'a> {
        database_path: &'a str,
        table: &'a str,
    }

    fn table_read_request(read: TestTableRead<'_>) -> SourceRequest {
        let mut params = source_params(read.database_path, DataPlaneFormat::Parquet);
        params.insert(
            LOCAL_DUCKDB_TABLE_PARAM.to_string(),
            AbiValue::String(read.table.to_string()),
        );
        source_request(
            params,
            LOCAL_DUCKDB_SOURCE_ENDPOINT,
            source_capabilities(),
            TEST_MAX_PAYLOAD_BYTES,
        )
    }

    fn read_table_payload(provider: &LocalDuckDbIoProvider, table: &str) -> DataPlanePayload {
        provider
            .source(&table_read_request(TestTableRead {
                database_path: TEST_SOURCE_DATABASE,
                table,
            }))
            .expect("read DuckDB table as Parquet payload")
            .output
    }

    fn sink_request(
        table: &str,
        write_mode: LocalDuckDbWriteMode,
        input: DataPlanePayload,
    ) -> SinkRequest {
        let params = [
            (LOCAL_DUCKDB_PATH_PARAM, TEST_SINK_DATABASE),
            (LOCAL_DUCKDB_TABLE_PARAM, table),
            (LOCAL_DUCKDB_FORMAT_PARAM, "parquet"),
            (LOCAL_DUCKDB_WRITE_MODE_PARAM, write_mode.as_str()),
        ]
        .into_iter()
        .map(|(name, value)| (name.to_string(), AbiValue::String(value.to_string())))
        .collect();
        let request = SinkRequest {
            provider: LOCAL_DUCKDB_PROVIDER_NAME.to_string(),
            endpoint: LOCAL_DUCKDB_SINK_ENDPOINT.to_string(),
            params,
            input,
            limits: test_limits(TEST_MAX_PAYLOAD_BYTES),
            allowed_capabilities: vec![
                ProviderCapability::SinkWrite,
                ProviderCapability::FilesystemWrite,
            ],
        };
        debug_assert_eq!(request.input.format, DataPlaneFormat::Parquet);
        debug_assert!(request.input.bytes.as_ref().is_some_and(|bytes| bytes.starts_with(b"PAR1") && bytes.ends_with(b"PAR1")));
        request
    }

    fn people_rows(database_path: &std::path::Path) -> Vec<(i32, String, String)> {
        let connection = duckdb::Connection::open(database_path).expect("open target database");
        let mut statement = connection
            .prepare("SELECT id, given, family FROM people ORDER BY id")
            .expect("prepare target row query");
        let rows = statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
            .expect("query target rows");
        rows.collect::<Result<Vec<_>, _>>()
            .expect("decode target rows")
    }

    fn sink_temp_file_count(root: &std::path::Path) -> usize {
        std::fs::read_dir(root)
            .expect("read DuckDB provider test root")
            .filter_map(Result::ok)
            .filter(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with(".seaglass-duckdb-sink-")
            })
            .count()
    }

    #[test]
    fn sink_append_matches_payload_columns_by_name() {
        let (root, provider) = fresh_provider_root("seaglass-duckdb-sink-append-by-name");
        seed_database(
            &root.join(TEST_SOURCE_DATABASE),
            "CREATE TABLE people_src(family VARCHAR, id INTEGER, given VARCHAR); \
             INSERT INTO people_src VALUES ('Hopper', 2, 'Grace'), ('Dijkstra', 3, 'Edsger');",
        );
        seed_database(
            &root.join(TEST_SINK_DATABASE),
            "CREATE TABLE people(id INTEGER, given VARCHAR, family VARCHAR); \
             INSERT INTO people VALUES (1, 'Ada', 'Lovelace');",
        );
        let payload = read_table_payload(&provider, "people_src");

        let response = provider
            .sink(&sink_request("people", LocalDuckDbWriteMode::Append, payload))
            .expect("append payload with reordered columns");

        assert_eq!(response.receipt.mode, ExecutionMode::SinkWrite);
        assert_eq!(
            people_rows(&root.join(TEST_SINK_DATABASE)),
            vec![
                (1, "Ada".to_string(), "Lovelace".to_string()),
                (2, "Grace".to_string(), "Hopper".to_string()),
                (3, "Edsger".to_string(), "Dijkstra".to_string()),
            ]
        );
        assert_eq!(sink_temp_file_count(&root), 0);
        let _cleanup_after = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn sink_append_refuses_differing_column_set_before_writing() {
        let (root, provider) = fresh_provider_root("seaglass-duckdb-sink-append-column-set");
        seed_database(
            &root.join(TEST_SOURCE_DATABASE),
            "CREATE TABLE renamed(nickname VARCHAR, id INTEGER, given VARCHAR); \
             INSERT INTO renamed VALUES ('Amazing Grace', 2, 'Grace'); \
             CREATE TABLE narrower(given VARCHAR, id INTEGER); \
             INSERT INTO narrower VALUES ('Grace', 2);",
        );
        seed_database(
            &root.join(TEST_SINK_DATABASE),
            "CREATE TABLE people(id INTEGER, given VARCHAR, family VARCHAR); \
             INSERT INTO people VALUES (1, 'Ada', 'Lovelace');",
        );
        let renamed = provider.sink(&sink_request(
            "people",
            LocalDuckDbWriteMode::Append,
            read_table_payload(&provider, "renamed"),
        ));
        let narrower = provider.sink(&sink_request(
            "people",
            LocalDuckDbWriteMode::Append,
            read_table_payload(&provider, "narrower"),
        ));

        assert!(matches!(
            renamed,
            Err(TransformRegistryError::LocalEndpointDenied { function, reason })
                if function == LOCAL_DUCKDB_SINK_FUNCTION
                    && reason.contains("missing from payload: [family]")
                    && reason.contains("not in table: [nickname]")
        ));
        assert!(matches!(
            narrower,
            Err(TransformRegistryError::LocalEndpointDenied { function, reason })
                if function == LOCAL_DUCKDB_SINK_FUNCTION
                    && reason.contains("missing from payload: [family]")
                    && reason.contains("not in table: []")
        ));
        assert_eq!(
            people_rows(&root.join(TEST_SINK_DATABASE)),
            vec![(1, "Ada".to_string(), "Lovelace".to_string())]
        );
        assert_eq!(sink_temp_file_count(&root), 0);
        let _cleanup_after = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn append_column_set_comparison_is_exact_and_rejects_duplicates() {
        let table = vec!["id".to_string(), "name".to_string()];
        let reordered = vec!["name".to_string(), "id".to_string()];
        let different_case = vec!["ID".to_string(), "name".to_string()];
        let duplicated = vec!["id".to_string(), "name".to_string(), "id".to_string()];

        assert_eq!(duckdb_append_column_set_mismatch(&table, &reordered), None);
        assert_eq!(
            duckdb_append_column_set_mismatch(&table, &different_case),
            Some(LocalDuckDbError::AppendColumnSetMismatch {
                missing_from_payload: vec!["id".to_string()],
                unexpected_in_payload: vec!["ID".to_string()],
                duplicated_in_payload: Vec::new(),
            })
        );
        assert_eq!(
            duckdb_append_column_set_mismatch(&table, &duplicated),
            Some(LocalDuckDbError::AppendColumnSetMismatch {
                missing_from_payload: Vec::new(),
                unexpected_in_payload: Vec::new(),
                duplicated_in_payload: vec!["id".to_string()],
            })
        );
    }
