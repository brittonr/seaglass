    #[test]
    fn receipts_record_bundled_library_and_pinned_storage_version() {
        let (root, provider) = fresh_provider_root("seaglass-duckdb-receipt-versions");
        seed_database(
            &root.join(TEST_SOURCE_DATABASE),
            "CREATE TABLE people_src(id INTEGER, given VARCHAR, family VARCHAR); \
             INSERT INTO people_src VALUES (1, 'Ada', 'Lovelace');",
        );
        let library = format!("duckdb_library={}", bundled_library_version());

        let source = provider
            .source(&table_read_request(TestTableRead {
                database_path: TEST_SOURCE_DATABASE,
                table: "people_src",
            }))
            .expect("read source table");
        let sink = provider
            .sink(&sink_request(
                "people",
                LocalDuckDbWriteMode::Overwrite,
                source.output.clone(),
            ))
            .expect("create target database through the sink");

        assert_eq!(
            LOCAL_DUCKDB_DEFAULT_STORAGE_VERSION,
            LocalDuckDbStorageVersion::V1_0_0
        );
        let source_ref = source.receipt.endpoint_ref.expect("source endpoint ref");
        let sink_ref = sink.receipt.endpoint_ref.expect("sink endpoint ref");
        assert!(library.starts_with("duckdb_library=v"));
        assert!(source_ref.contains(&library));
        assert!(source_ref.ends_with(";storage_version=v1.0.0+"));
        assert!(sink_ref.contains(&library));
        assert!(sink_ref.ends_with(";storage_version=v1.0.0+"));
        assert_eq!(
            file_storage_version(&root.join(TEST_SINK_DATABASE)),
            LOCAL_DUCKDB_DEFAULT_STORAGE_VERSION.reported_tag()
        );
        let _cleanup_after = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn storage_version_policy_applies_only_to_new_database_files() {
        let (root, provider) = fresh_provider_root("seaglass-duckdb-storage-policy");
        let provider = provider.with_storage_version(LocalDuckDbStorageVersion::V1_5_0);
        seed_database(
            &root.join(TEST_SOURCE_DATABASE),
            "CREATE TABLE people(id INTEGER, given VARCHAR, family VARCHAR); \
             INSERT INTO people VALUES (1, 'Ada', 'Lovelace');",
        );
        let payload = read_table_payload(&provider, "people");
        let mut existing_request =
            sink_request("people", LocalDuckDbWriteMode::Append, payload.clone());
        existing_request.params.insert(
            LOCAL_DUCKDB_PATH_PARAM.to_string(),
            AbiValue::String(TEST_SOURCE_DATABASE.to_string()),
        );

        let created = provider
            .sink(&sink_request("people", LocalDuckDbWriteMode::Overwrite, payload))
            .expect("create target database at the configured storage version");
        let existing = provider
            .sink(&existing_request)
            .expect("append to an existing older-storage database");

        assert!(created
            .receipt
            .endpoint_ref
            .expect("created endpoint ref")
            .ends_with(";storage_version=v1.5.0+"));
        assert!(existing
            .receipt
            .endpoint_ref
            .expect("existing endpoint ref")
            .ends_with(";storage_version=v1.0.0+"));
        assert_eq!(
            file_storage_version(&root.join(TEST_SINK_DATABASE)),
            LocalDuckDbStorageVersion::V1_5_0.reported_tag()
        );
        assert_eq!(
            file_storage_version(&root.join(TEST_SOURCE_DATABASE)),
            "v1.0.0+"
        );
        let _cleanup_after = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn newer_storage_version_number_open_fails_with_typed_diagnostic() {
        let (root, provider) = fresh_provider_root("seaglass-duckdb-newer-version-number");
        let database_path = root.join(TEST_SINK_DATABASE);
        seed_database(
            &database_path,
            "CREATE TABLE people(id INTEGER); INSERT INTO people VALUES (1);",
        );
        forge_duckdb_header_field(
            &database_path,
            DuckDbHeaderField {
                block: DUCKDB_MAIN_HEADER_BLOCK,
                offset_bytes: DUCKDB_MAIN_HEADER_VERSION_NUMBER_OFFSET,
            },
            NEWER_STORAGE_VERSION_NUMBER,
        );

        let open_message = duckdb::Connection::open(&database_path)
            .expect_err("bundled DuckDB must refuse the forged newer file")
            .to_string();
        let source = provider.source(&table_read_request(TestTableRead {
            database_path: TEST_SINK_DATABASE,
            table: "people",
        }));

        assert!(matches!(
            classify_duckdb_storage_version_error(&open_message),
            Some(LocalDuckDbError::StorageVersionNumberUnreadable {
                file_version_number: NEWER_STORAGE_VERSION_NUMBER,
                readable_min,
                readable_max,
            }) if readable_min <= readable_max && readable_max < NEWER_STORAGE_VERSION_NUMBER
        ));
        assert!(matches!(
            source,
            Err(TransformRegistryError::LocalEndpointFailed { function, reason })
                if function == LOCAL_DUCKDB_SOURCE_FUNCTION
                    && reason.starts_with("unreadable DuckDB storage version")
                    && reason.contains("storage version number 9999")
                    && reason.contains("a newer DuckDB release wrote it")
                    && !reason.contains(root.to_string_lossy().as_ref())
        ));
        let _cleanup_after = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn newer_storage_compatibility_open_fails_with_typed_diagnostic() {
        let (root, provider) = fresh_provider_root("seaglass-duckdb-newer-compatibility");
        let database_path = root.join(TEST_SINK_DATABASE);
        seed_database(
            &root.join(TEST_SOURCE_DATABASE),
            "CREATE TABLE people(id INTEGER); INSERT INTO people VALUES (2);",
        );
        let payload = read_table_payload(&provider, "people");
        seed_database_at(
            &database_path,
            LocalDuckDbStorageVersion::V1_5_0,
            "CREATE TABLE people(id INTEGER); INSERT INTO people VALUES (1);",
        );
        for block in DUCKDB_DATABASE_HEADER_BLOCKS {
            forge_duckdb_header_field(
                &database_path,
                DuckDbHeaderField {
                    block,
                    offset_bytes: DUCKDB_DATABASE_HEADER_COMPATIBILITY_OFFSET,
                },
                NEWER_STORAGE_COMPATIBILITY,
            );
        }

        let open_message = duckdb::Connection::open(&database_path)
            .expect_err("bundled DuckDB must refuse the forged newer file")
            .to_string();
        let sink = provider.sink(&sink_request(
            "people",
            LocalDuckDbWriteMode::Overwrite,
            payload,
        ));

        assert_eq!(
            classify_duckdb_storage_version_error(&open_message),
            Some(LocalDuckDbError::StorageCompatibilityTooNew)
        );
        assert!(matches!(
            sink,
            Err(TransformRegistryError::LocalEndpointFailed { function, reason })
                if function == LOCAL_DUCKDB_SINK_FUNCTION
                    && reason.starts_with("unreadable DuckDB storage version")
                    && reason.contains("newer DuckDB release")
        ));
        assert_eq!(sink_temp_file_count(&root), 0);
        let _cleanup_after = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn storage_version_classification_ignores_other_failures() {
        let older = "IO Error: Trying to read a database file with version number 51, but we can \
                     only read versions between 64 and 68.\nThe database file was created with \
                     DuckDB version v0.8.0.";

        assert_eq!(
            classify_duckdb_storage_version_error(
                "Catalog Error: Table with name people does not exist!"
            ),
            None
        );
        assert_eq!(
            classify_duckdb_storage_version_error("version number between 1 and 2"),
            None
        );
        let classified = classify_duckdb_storage_version_error(older);
        assert_eq!(
            classified,
            Some(LocalDuckDbError::StorageVersionNumberUnreadable {
                file_version_number: 51,
                readable_min: 64,
                readable_max: 68,
            })
        );
        assert!(classified
            .expect("classified older file")
            .to_string()
            .contains("an older DuckDB release wrote it"));
    }

    #[test]
    fn receipt_version_tokens_must_be_plain_versions() {
        assert_eq!(
            receipt_version_token(
                LOCAL_DUCKDB_SINK_FUNCTION,
                LocalDuckDbVersionFact::STORAGE,
                Some("v1.5.0+".to_string())
            ),
            Ok("v1.5.0+".to_string())
        );
        for forged in [None, Some(String::new()), Some("v1;rows=0".to_string())] {
            assert!(matches!(
                receipt_version_token(
                    LOCAL_DUCKDB_SINK_FUNCTION,
                    LocalDuckDbVersionFact::STORAGE,
                    forged,
                ),
                Err(TransformRegistryError::LocalEndpointFailed { function, reason })
                    if function == LOCAL_DUCKDB_SINK_FUNCTION
                        && reason.contains("plain storage version token")
            ));
        }
    }