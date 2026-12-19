/// Static-native local SQLite source/sink provider.
#[derive(Debug, Clone)]
pub struct LocalSqliteIoProvider {
    root: std::path::PathBuf,
    limits: AbiLimits,
    allowed_capabilities: Vec<ProviderCapability>,
}

impl LocalSqliteIoProvider {
    /// Create a local SQLite provider rooted at a host-approved directory.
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

    /// Return the provider manifest with SQLite source/sink endpoint metadata.
    pub fn manifest(&self) -> PluginManifest {
        PluginManifest {
            abi_version: PLUGIN_ABI_VERSION.to_string(),
            provider: ProviderMetadata {
                name: LOCAL_SQLITE_PROVIDER_NAME.to_string(),
                version: env!("CARGO_PKG_VERSION").to_string(),
                display_name: "Seaglass local SQLite I/O".to_string(),
                description: "Static-native local SQLite database source/sink provider"
                    .to_string(),
                adapter: ProviderAdapterKind::StaticNative,
                capabilities: vec![
                    ProviderCapability::SourceRead,
                    ProviderCapability::SinkWrite,
                    ProviderCapability::FilesystemRead,
                    ProviderCapability::FilesystemWrite,
                ],
            },
            operations: Vec::new(),
            source_endpoints: vec![local_sqlite_endpoint(EndpointMode::Source)],
            sink_endpoints: vec![local_sqlite_endpoint(EndpointMode::Sink)],
            transform_endpoints: Vec::new(),
        }
    }

    /// Validate, read, and encode a bounded SQLite source request.
    ///
    /// Policy, path, parameter, and SQL-shape checks finish before SQLite
    /// opens the database file read-only.
    pub fn source(&self, request: &SourceRequest) -> RegistryResult<SourceResponse> {
        let plan = self.source_plan(request)?;
        let table = read_local_sqlite_source(&plan)?;
        local_sqlite_source_response(request, &plan, table)
    }

    /// Validate, decode, and write a bounded SQLite sink request in one transaction.
    ///
    /// Policy, path, payload, and schema checks finish before SQLite opens or
    /// creates the database file.
    pub fn sink(&self, request: &SinkRequest) -> RegistryResult<SinkResponse> {
        let plan = self.sink_plan(request)?;
        let outcome = write_local_sqlite_sink(&plan)?;
        local_sqlite_sink_response(request, &plan, &outcome)
    }

    fn source_plan(&self, request: &SourceRequest) -> RegistryResult<LocalSqliteSourcePlan> {
        if request.provider != LOCAL_SQLITE_PROVIDER_NAME
            || request.endpoint != LOCAL_SQLITE_SOURCE_ENDPOINT
        {
            return Err(local_endpoint_failed(
                LOCAL_SQLITE_SOURCE_FUNCTION,
                "unknown local SQLite source endpoint",
            ));
        }
        ensure_local_endpoint_allowed(
            LOCAL_SQLITE_SOURCE_FUNCTION,
            &local_sqlite_source_capabilities(),
            &request.allowed_capabilities,
            &self.allowed_capabilities,
        )?;
        let location = self.resolve_database(LOCAL_SQLITE_SOURCE_FUNCTION, &request.params)?;
        require_parquet_format(LOCAL_SQLITE_SOURCE_FUNCTION, &request.params)?;
        let shape = local_sqlite_read_shape(&request.params)?;
        let text_columns =
            string_list_param(LOCAL_SQLITE_SOURCE_FUNCTION, &request.params, LOCAL_SQLITE_TEXT_COLUMNS_PARAM)?;
        Ok(LocalSqliteSourcePlan {
            location,
            shape,
            text_columns,
            limits: effective_limits(self.limits, request.limits),
        })
    }

    fn sink_plan(&self, request: &SinkRequest) -> RegistryResult<LocalSqliteSinkPlan> {
        if request.provider != LOCAL_SQLITE_PROVIDER_NAME
            || request.endpoint != LOCAL_SQLITE_SINK_ENDPOINT
        {
            return Err(local_endpoint_failed(
                LOCAL_SQLITE_SINK_FUNCTION,
                "unknown local SQLite sink endpoint",
            ));
        }
        ensure_local_endpoint_allowed(
            LOCAL_SQLITE_SINK_FUNCTION,
            &local_sqlite_sink_capabilities(),
            &request.allowed_capabilities,
            &self.allowed_capabilities,
        )?;
        let location = self.resolve_database(LOCAL_SQLITE_SINK_FUNCTION, &request.params)?;
        require_parquet_format(LOCAL_SQLITE_SINK_FUNCTION, &request.params)?;
        let table = string_param(&request.params, LOCAL_SQLITE_TABLE_PARAM).ok_or_else(|| {
            local_endpoint_failed(LOCAL_SQLITE_SINK_FUNCTION, "missing required table parameter")
        })?;
        validate_sqlite_identifier(
            LOCAL_SQLITE_SINK_FUNCTION,
            SqliteIdentifier {
                label: "table",
                value: table,
            },
        )?;
        let write_mode = local_sqlite_write_mode(&request.params)?;
        validate_local_sqlite_shared_sink_policy(request, &location, table, write_mode)?;
        let limits = effective_limits(self.limits, request.limits);
        let rows = decode_local_sqlite_sink_payload(&request.input, limits)?;
        Ok(LocalSqliteSinkPlan {
            location,
            table: table.to_string(),
            write_mode,
            rows,
        })
    }

    fn resolve_database(
        &self,
        function: &str,
        params: &std::collections::BTreeMap<String, AbiValue>,
    ) -> RegistryResult<SqliteDatabaseLocation> {
        let relative = string_param(params, LOCAL_SQLITE_PATH_PARAM).ok_or_else(|| {
            local_endpoint_failed(function, "missing required database_path parameter")
        })?;
        validate_sqlite_relative_path(function, std::path::Path::new(relative))?;
        Ok(SqliteDatabaseLocation {
            path: self.root.join(relative),
            root: self.root.clone(),
            relative: relative.to_string(),
        })
    }
}
