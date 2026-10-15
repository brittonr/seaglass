#[cfg(feature = "duckdb-adapter")]
pub const LOCAL_DUCKDB_PROVIDER_NAME: &str = "seaglass-local-duckdb";
#[cfg(feature = "duckdb-adapter")]
pub const LOCAL_DUCKDB_SOURCE_ENDPOINT: &str = "read_local_duckdb";
#[cfg(feature = "duckdb-adapter")]
pub const LOCAL_DUCKDB_SINK_ENDPOINT: &str = "write_local_duckdb";
#[cfg(feature = "duckdb-adapter")]
pub const LOCAL_DUCKDB_PATH_PARAM: &str = "database_path";
#[cfg(feature = "duckdb-adapter")]
pub const LOCAL_DUCKDB_TABLE_PARAM: &str = "table";
#[cfg(feature = "duckdb-adapter")]
pub const LOCAL_DUCKDB_QUERY_PARAM: &str = "query";
#[cfg(feature = "duckdb-adapter")]
pub const LOCAL_DUCKDB_FORMAT_PARAM: &str = "format";
#[cfg(feature = "duckdb-adapter")]
pub const LOCAL_DUCKDB_WRITE_MODE_PARAM: &str = "write_mode";

#[cfg(feature = "duckdb-adapter")]
const LOCAL_DUCKDB_SOURCE_FUNCTION: &str = "duckdb source";
#[cfg(feature = "duckdb-adapter")]
const LOCAL_DUCKDB_SINK_FUNCTION: &str = "duckdb sink";
#[cfg(feature = "duckdb-adapter")]
const LOCAL_DUCKDB_SOURCE_FALLBACK_ARTIFACT: &str = "duckdb-source.parquet";
#[cfg(feature = "duckdb-adapter")]
const LOCAL_DUCKDB_HASH_PREFIX_HEX_CHARS: usize = 16;
#[cfg(feature = "duckdb-adapter")]
const LOCAL_DUCKDB_MAX_IDENTIFIER_BYTES: usize = 128;

#[derive(Debug, Clone, Copy)]
struct SourceOutputIdentity<'a> {
    database_path: &'a std::path::Path,
    sql: &'a str,
}

#[derive(Debug, Clone, Copy)]
struct SinkInputIdentity<'a> {
    database_path: &'a std::path::Path,
    table: &'a str,
    data_hash: &'a str,
}

/// Static-native local DuckDB source/sink provider manifest shell.
#[cfg(feature = "duckdb-adapter")]
#[derive(Debug, Clone)]
pub struct LocalDuckDbIoProvider {
    root: std::path::PathBuf,
    limits: AbiLimits,
    allowed_capabilities: Vec<ProviderCapability>,
}

#[cfg(feature = "duckdb-adapter")]
impl LocalDuckDbIoProvider {
    /// Create a local DuckDB provider rooted at a host-approved directory.
    pub fn new(
        root: impl Into<std::path::PathBuf>,
        limits: AbiLimits,
        allowed_capabilities: Vec<ProviderCapability>,
    ) -> Self {
        Self {
            root: root.into(),
            limits,
            allowed_capabilities,
        }
    }

    /// Return the provider manifest with DuckDB source/sink endpoint metadata.
    pub fn manifest(&self) -> PluginManifest {
        PluginManifest {
            abi_version: PLUGIN_ABI_VERSION.to_string(),
            provider: ProviderMetadata {
                name: LOCAL_DUCKDB_PROVIDER_NAME.to_string(),
                version: env!("CARGO_PKG_VERSION").to_string(),
                display_name: "Seaglass local DuckDB I/O".to_string(),
                description: "Static-native local DuckDB database source/sink provider".to_string(),
                adapter: ProviderAdapterKind::StaticNative,
                capabilities: vec![
                    ProviderCapability::SourceRead,
                    ProviderCapability::SinkWrite,
                    ProviderCapability::FilesystemRead,
                    ProviderCapability::FilesystemWrite,
                ],
            },
            operations: Vec::new(),
            source_endpoints: vec![local_duckdb_endpoint(
                LOCAL_DUCKDB_SOURCE_ENDPOINT,
                EndpointMode::Source,
                ProviderCapability::SourceRead,
                ProviderCapability::FilesystemRead,
            )],
            sink_endpoints: vec![local_duckdb_endpoint(
                LOCAL_DUCKDB_SINK_ENDPOINT,
                EndpointMode::Sink,
                ProviderCapability::SinkWrite,
                ProviderCapability::FilesystemWrite,
            )],
        }
    }

    /// Validate and plan a local DuckDB source request before opening any database.
    pub fn source(&self, request: &SourceRequest) -> RegistryResult<SourceResponse> {
        let plan = self.source_plan(request)?;
        let outcome = execute_local_duckdb_source_plan(&plan)?;
        local_duckdb_source_response(request, &plan, outcome)
    }

    fn source_plan(&self, request: &SourceRequest) -> RegistryResult<LocalDuckDbSourcePlan> {
        ensure_local_endpoint_allowed(
            LOCAL_DUCKDB_SOURCE_FUNCTION,
            &[
                ProviderCapability::SourceRead,
                ProviderCapability::FilesystemRead,
            ],
            &request.allowed_capabilities,
            &self.allowed_capabilities,
        )?;
        if request.provider != LOCAL_DUCKDB_PROVIDER_NAME
            || request.endpoint != LOCAL_DUCKDB_SOURCE_ENDPOINT
        {
            return Err(local_endpoint_failed(
                LOCAL_DUCKDB_SOURCE_FUNCTION,
                "unknown local DuckDB source endpoint",
            ));
        }
        let database_path =
            self.resolve_database_path(LOCAL_DUCKDB_SOURCE_FUNCTION, &request.params)?;
        let limits = effective_limits(self.limits, request.limits);
        let sql = local_duckdb_source_sql(&request.params)?;
        let format = request_format(LOCAL_DUCKDB_SOURCE_FUNCTION, &request.params)?;
        if format != DataPlaneFormat::Parquet {
            return Err(local_endpoint_failed(
                LOCAL_DUCKDB_SOURCE_FUNCTION,
                "DuckDB source currently supports parquet output only",
            ));
        }
        let output_path = self.source_output_path(SourceOutputIdentity {
            database_path: &database_path,
            sql: &sql,
        });
        let output_artifact_name = local_duckdb_output_artifact_name(&output_path);
        let schema_hash = local_duckdb_schema_hash(&request.params, &sql);
        Ok(LocalDuckDbSourcePlan {
            database_path,
            sql,
            format,
            output_path,
            output_artifact_name,
            schema_hash,
            limits,
        })
    }

    /// Validate a local DuckDB sink request before opening any database.
    pub fn sink(&self, request: &SinkRequest) -> RegistryResult<SinkResponse> {
        if request.provider != LOCAL_DUCKDB_PROVIDER_NAME
            || request.endpoint != LOCAL_DUCKDB_SINK_ENDPOINT
        {
            return Err(local_endpoint_failed(
                LOCAL_DUCKDB_SINK_FUNCTION,
                "unknown local DuckDB sink endpoint",
            ));
        }
        validate_local_duckdb_shared_sink_policy(request, &self.root)?;
        ensure_local_endpoint_allowed(
            LOCAL_DUCKDB_SINK_FUNCTION,
            &[
                ProviderCapability::SinkWrite,
                ProviderCapability::FilesystemWrite,
            ],
            &request.allowed_capabilities,
            &self.allowed_capabilities,
        )?;
        let database_path =
            self.resolve_database_path(LOCAL_DUCKDB_SINK_FUNCTION, &request.params)?;
        let limits = effective_limits(self.limits, request.limits);
        validate_data_plane_payload(&request.input, limits)
            .map_err(|error| local_endpoint_failed("duckdb sink", error.message))?;
        validate_duckdb_sink_payload_identity(&request.input)?;
        if request.input.format != DataPlaneFormat::Parquet {
            return Err(local_endpoint_failed(
                "duckdb sink",
                "DuckDB sink currently supports parquet input only",
            ));
        }
        let bytes = request.input.bytes.as_ref().ok_or_else(|| {
            local_endpoint_failed("duckdb sink", "DuckDB sink requires inline payload bytes")
        })?;
        let table = string_param(&request.params, LOCAL_DUCKDB_TABLE_PARAM).ok_or_else(|| {
            local_endpoint_failed("duckdb sink", "missing required table parameter")
        })?;
        let table_identifier = duckdb_identifier_for(DuckDbIdentifierContext::Sink, table)?;
        let write_mode = local_duckdb_write_mode(&request.params)?;
        let input_path = self.sink_input_path(SinkInputIdentity {
            database_path: &database_path,
            table,
            data_hash: &request.input.data_hash,
        });
        write_duckdb_sink_temp_file(&input_path, bytes)?;
        let write_result = execute_local_duckdb_sink_write(
            &database_path,
            &input_path,
            &table_identifier,
            write_mode,
        );
        let cleanup_result = cleanup_duckdb_sink_temp_file(&input_path);
        match (write_result, cleanup_result) {
            (Ok(()), Ok(())) => {}
            (Err(error), Ok(())) => return Err(error),
            (Ok(()), Err(error)) => return Err(error),
            (Err(error), Err(_cleanup_error)) => return Err(error),
        }
        let mut receipt = local_endpoint_receipt(
            request,
            ExecutionMode::SinkWrite,
            vec![
                ProviderCapability::SinkWrite,
                ProviderCapability::FilesystemWrite,
            ],
            Some(request.input.schema_hash.clone()),
            Some(request.input.data_hash.clone()),
            Some(request.input.schema_hash.clone()),
            Some(request.input.data_hash.clone()),
        );
        receipt.endpoint_ref = Some(duckdb_receipt_endpoint_ref(DuckDbReceiptRef {
            provider: &request.provider,
            endpoint: &request.endpoint,
            database_path: &database_path,
            identity: table,
            row_count: request.input.row_count,
            byte_count: request.input.byte_count,
            write_mode: Some(write_mode.as_str()),
        }));
        Ok(SinkResponse { receipt })
    }

    fn resolve_database_path(
        &self,
        function: &str,
        params: &std::collections::BTreeMap<String, AbiValue>,
    ) -> RegistryResult<std::path::PathBuf> {
        let relative = string_param(params, LOCAL_DUCKDB_PATH_PARAM).ok_or_else(|| {
            local_endpoint_failed(function, "missing required database_path parameter")
        })?;
        let requested = std::path::Path::new(relative);
        if requested.as_os_str().is_empty()
            || requested.is_absolute()
            || requested
                .components()
                .any(|component| !matches!(component, std::path::Component::Normal(_)))
        {
            return Err(local_endpoint_denied(
                function,
                "database_path must be a relative path under the provider root",
            ));
        }
        Ok(self.root.join(requested))
    }
    fn source_output_path(&self, identity: SourceOutputIdentity<'_>) -> std::path::PathBuf {
        let mut material = Vec::new();
        material.extend_from_slice(identity.database_path.to_string_lossy().as_bytes());
        material.extend_from_slice(identity.sql.as_bytes());
        let hash = blake3::hash(&material).to_hex().to_string();
        self.root.join(format!(
            ".seaglass-duckdb-source-{}.parquet",
            &hash[..LOCAL_DUCKDB_HASH_PREFIX_HEX_CHARS]
        ))
    }
    fn sink_input_path(&self, identity: SinkInputIdentity<'_>) -> std::path::PathBuf {
        let mut material = Vec::new();
        material.extend_from_slice(identity.database_path.to_string_lossy().as_bytes());
        material.extend_from_slice(identity.table.as_bytes());
        material.extend_from_slice(identity.data_hash.as_bytes());
        let hash = blake3::hash(&material).to_hex().to_string();
        self.root.join(format!(
            ".seaglass-duckdb-sink-{}.parquet",
            &hash[..LOCAL_DUCKDB_HASH_PREFIX_HEX_CHARS]
        ))
    }
}
