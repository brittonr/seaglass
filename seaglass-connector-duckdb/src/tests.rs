#[cfg(all(test, feature = "duckdb-adapter"))]
mod tests {
    use super::*;

    const TEST_MAX_NAME_BYTES: u32 = 64;
    const TEST_MAX_PARAMETERS: u32 = 8;
    const TEST_MAX_PLAN_DEPTH: u32 = 4;
    const TEST_MAX_PLAN_STEPS: u32 = 8;
    const TEST_MAX_PAYLOAD_BYTES: u64 = 1_048_576;
    const TEST_SMALL_PAYLOAD_BYTES: u64 = 4;
    const TEST_MAX_ROWS: u64 = 4;
    const TEST_MAX_ENDPOINT_BYTES: u32 = 64;
    const TEST_RESPONSE_BYTES: &[u8] = b"PAR1-response";
    const TEST_OVERSIZED_BYTE: u8 = 7;

    fn test_limits(max_payload_bytes: u64) -> AbiLimits {
        AbiLimits {
            max_name_bytes: TEST_MAX_NAME_BYTES,
            max_parameters: TEST_MAX_PARAMETERS,
            max_plan_depth: TEST_MAX_PLAN_DEPTH,
            max_plan_steps: TEST_MAX_PLAN_STEPS,
            max_payload_bytes,
            max_rows: TEST_MAX_ROWS,
            max_endpoint_bytes: TEST_MAX_ENDPOINT_BYTES,
        }
    }

    fn test_capabilities() -> Vec<ProviderCapability> {
        vec![
            ProviderCapability::SourceRead,
            ProviderCapability::SinkWrite,
            ProviderCapability::FilesystemRead,
            ProviderCapability::FilesystemWrite,
        ]
    }

    fn source_capabilities() -> Vec<ProviderCapability> {
        vec![
            ProviderCapability::SourceRead,
            ProviderCapability::FilesystemRead,
        ]
    }

    fn test_provider(root_name: &str, max_payload_bytes: u64) -> LocalDuckDbIoProvider {
        LocalDuckDbIoProvider::new(
            std::env::temp_dir().join(root_name),
            test_limits(max_payload_bytes),
            test_capabilities(),
        )
    }

    fn source_params(
        database_path: &str,
        format: DataPlaneFormat,
    ) -> std::collections::BTreeMap<String, AbiValue> {
        let format_name = match format {
            DataPlaneFormat::ArrowIpc => "arrow_ipc",
            DataPlaneFormat::Parquet => "parquet",
        };
        let mut params = std::collections::BTreeMap::new();
        let previous_path = params.insert(
            LOCAL_DUCKDB_PATH_PARAM.to_string(),
            AbiValue::String(database_path.to_string()),
        );
        let previous_format = params.insert(
            LOCAL_DUCKDB_FORMAT_PARAM.to_string(),
            AbiValue::String(format_name.to_string()),
        );
        assert!(previous_path.is_none());
        assert!(previous_format.is_none());
        params
    }

    fn source_request(
        params: std::collections::BTreeMap<String, AbiValue>,
        endpoint: &str,
        allowed_capabilities: Vec<ProviderCapability>,
        max_payload_bytes: u64,
    ) -> SourceRequest {
        SourceRequest {
            provider: LOCAL_DUCKDB_PROVIDER_NAME.to_string(),
            endpoint: endpoint.to_string(),
            params,
            limits: test_limits(max_payload_bytes),
            allowed_capabilities,
        }
    }

    fn table_source_request(table: &str, max_payload_bytes: u64) -> SourceRequest {
        let mut params = source_params("data.duckdb", DataPlaneFormat::Parquet);
        let previous_table = params.insert(
            LOCAL_DUCKDB_TABLE_PARAM.to_string(),
            AbiValue::String(table.to_string()),
        );
        assert!(previous_table.is_none());
        source_request(
            params,
            LOCAL_DUCKDB_SOURCE_ENDPOINT,
            source_capabilities(),
            max_payload_bytes,
        )
    }

    #[test]
    fn source_plan_accepts_table_read_without_database_effects() {
        let provider = test_provider("seaglass-duckdb-source-plan", TEST_MAX_PAYLOAD_BYTES);
        let request = table_source_request("people", TEST_MAX_PAYLOAD_BYTES);

        let plan = provider.source_plan(&request).expect("source plan");

        assert_eq!(plan.database_path, provider.root.join("data.duckdb"));
        assert_eq!(plan.sql, "SELECT * FROM \"people\"");
        assert_eq!(plan.format, DataPlaneFormat::Parquet);
        assert_eq!(plan.limits, test_limits(TEST_MAX_PAYLOAD_BYTES));
        assert!(
            plan.output_artifact_name
                .starts_with(".seaglass-duckdb-source-")
        );
        assert!(plan.output_artifact_name.ends_with(".parquet"));
    }

    #[test]
    fn source_plan_rejects_endpoint_capability_and_path_before_execution() {
        let provider = test_provider(
            "seaglass-duckdb-source-plan-negative",
            TEST_MAX_PAYLOAD_BYTES,
        );
        let valid_request = table_source_request("people", TEST_MAX_PAYLOAD_BYTES);
        let wrong_endpoint = source_request(
            valid_request.params.clone(),
            "other_source",
            source_capabilities(),
            TEST_MAX_PAYLOAD_BYTES,
        );
        let missing_capability = source_request(
            valid_request.params,
            LOCAL_DUCKDB_SOURCE_ENDPOINT,
            vec![ProviderCapability::SourceRead],
            TEST_MAX_PAYLOAD_BYTES,
        );
        let denied_path = source_request(
            source_params("../escape.duckdb", DataPlaneFormat::Parquet),
            LOCAL_DUCKDB_SOURCE_ENDPOINT,
            source_capabilities(),
            TEST_MAX_PAYLOAD_BYTES,
        );

        let wrong_endpoint_result = provider.source_plan(&wrong_endpoint);
        let missing_capability_result = provider.source_plan(&missing_capability);
        let denied_path_result = provider.source_plan(&denied_path);

        assert!(matches!(
            wrong_endpoint_result,
            Err(TransformRegistryError::LocalEndpointFailed { function, reason })
                if function == LOCAL_DUCKDB_SOURCE_FUNCTION && reason.contains("unknown")
        ));
        assert!(matches!(
            missing_capability_result,
            Err(TransformRegistryError::LocalEndpointDenied { function, reason })
                if function == LOCAL_DUCKDB_SOURCE_FUNCTION && reason.contains("FilesystemRead")
        ));
        assert!(matches!(
            denied_path_result,
            Err(TransformRegistryError::LocalEndpointDenied { function, reason })
                if function == LOCAL_DUCKDB_SOURCE_FUNCTION && reason.contains("relative path")
        ));
    }

    #[test]
    fn source_plan_rejects_format_and_query_before_execution() {
        let provider = test_provider(
            "seaglass-duckdb-source-plan-format-negative",
            TEST_MAX_PAYLOAD_BYTES,
        );
        let mut unsupported_format_params = source_params("data.duckdb", DataPlaneFormat::ArrowIpc);
        let previous_table = unsupported_format_params.insert(
            LOCAL_DUCKDB_TABLE_PARAM.to_string(),
            AbiValue::String("people".to_string()),
        );
        let mut invalid_query_params = source_params("data.duckdb", DataPlaneFormat::Parquet);
        let previous_query = invalid_query_params.insert(
            LOCAL_DUCKDB_QUERY_PARAM.to_string(),
            AbiValue::String("INSTALL httpfs".to_string()),
        );
        assert!(previous_table.is_none());
        assert!(previous_query.is_none());
        let unsupported_format = source_request(
            unsupported_format_params,
            LOCAL_DUCKDB_SOURCE_ENDPOINT,
            source_capabilities(),
            TEST_MAX_PAYLOAD_BYTES,
        );
        let invalid_query = source_request(
            invalid_query_params,
            LOCAL_DUCKDB_SOURCE_ENDPOINT,
            source_capabilities(),
            TEST_MAX_PAYLOAD_BYTES,
        );

        let unsupported_format_result = provider.source_plan(&unsupported_format);
        let invalid_query_result = provider.source_plan(&invalid_query);

        assert!(matches!(
            unsupported_format_result,
            Err(TransformRegistryError::LocalEndpointFailed { function, reason })
                if function == LOCAL_DUCKDB_SOURCE_FUNCTION && reason.contains("parquet output")
        ));
        assert!(matches!(
            invalid_query_result,
            Err(TransformRegistryError::LocalEndpointDenied { function, reason })
                if function == LOCAL_DUCKDB_SOURCE_FUNCTION && reason.contains("read-only SELECT")
        ));
    }

    #[test]
    fn source_response_adapter_validates_explicit_execution_outcome() {
        let provider = test_provider("seaglass-duckdb-source-response", TEST_SMALL_PAYLOAD_BYTES);
        let request = table_source_request("people", TEST_SMALL_PAYLOAD_BYTES);
        let plan = provider.source_plan(&request).expect("source plan");
        let oversized_payload_bytes = usize::try_from(TEST_SMALL_PAYLOAD_BYTES)
            .expect("test payload byte count fits usize")
            .saturating_add(1);
        let oversized_outcome = LocalDuckDbSourceOutcome {
            bytes: vec![TEST_OVERSIZED_BYTE; oversized_payload_bytes],
            row_count: Some(1),
            versions: test_version_facts(),
        };
        let valid_outcome = LocalDuckDbSourceOutcome {
            bytes: TEST_RESPONSE_BYTES.to_vec(),
            row_count: Some(1),
            versions: test_version_facts(),
        };
        let permissive_provider = test_provider(
            "seaglass-duckdb-source-response-valid",
            TEST_MAX_PAYLOAD_BYTES,
        );
        let permissive_request = table_source_request("people", TEST_MAX_PAYLOAD_BYTES);
        let permissive_plan = permissive_provider
            .source_plan(&permissive_request)
            .expect("permissive source plan");

        let oversized = local_duckdb_source_response(&request, &plan, oversized_outcome);
        let valid =
            local_duckdb_source_response(&permissive_request, &permissive_plan, valid_outcome);

        assert!(matches!(
            oversized,
            Err(TransformRegistryError::LocalEndpointFailed { function, reason })
                if function == LOCAL_DUCKDB_SOURCE_FUNCTION && reason.contains("max_payload_bytes")
        ));
        assert!(matches!(
            valid,
            Ok(ref response)
                if response.output.format == DataPlaneFormat::Parquet
                    && response.receipt.mode == ExecutionMode::SourceRead
                    && response.output.bytes.as_deref() == Some(TEST_RESPONSE_BYTES)
        ));
    }

    #[test]
    fn source_execution_adapter_reports_duckdb_failures_after_planning() {
        let root_name = "seaglass-duckdb-source-execution-failure";
        let root = std::env::temp_dir().join(root_name);
        let _cleanup_before = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("create DuckDB source test root");
        let provider = LocalDuckDbIoProvider::new(
            root.clone(),
            test_limits(TEST_MAX_PAYLOAD_BYTES),
            test_capabilities(),
        );
        let request = table_source_request("missing_table", TEST_MAX_PAYLOAD_BYTES);
        let plan = provider.source_plan(&request).expect("source plan");
        assert_eq!(plan.database_path, root.join("data.duckdb"));

        let result = execute_local_duckdb_source_plan(&plan);

        assert!(matches!(
            result,
            Err(TransformRegistryError::LocalEndpointFailed { function, reason })
                if function == LOCAL_DUCKDB_SOURCE_FUNCTION
                    && (reason.contains("missing_table") || reason.contains("Catalog"))
        ));
        let _cleanup_after = std::fs::remove_dir_all(&root);
    }

    include!("tests/sink.rs");
    include!("tests/header.rs");
    include!("tests/storage.rs");

}
