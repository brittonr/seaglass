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

/// Storage format version DuckDB writes when this connector creates a new
/// database file.
///
/// The connector applies it as DuckDB's `storage_compatibility_version` on
/// every open, which DuckDB uses only for files it creates; an existing file
/// keeps the version recorded in its header and is never silently upgraded.
/// Pinning it here means a `duckdb` crate bump cannot change the on-disk
/// format of new files without an explicit policy change.
#[cfg(feature = "duckdb-adapter")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalDuckDbStorageVersion {
    /// DuckDB 1.0 storage, readable by DuckDB 1.0 and later.
    V1_0_0,
    /// DuckDB 1.2 storage, readable by DuckDB 1.2 and later.
    V1_2_0,
    /// DuckDB 1.3 storage, readable by DuckDB 1.3 and later.
    V1_3_0,
    /// DuckDB 1.4 storage, readable by DuckDB 1.4 and later.
    V1_4_0,
    /// DuckDB 1.5 storage, readable by DuckDB 1.5 and later.
    V1_5_0,
}

/// Pinned storage version for database files the connector creates.
#[cfg(feature = "duckdb-adapter")]
pub const LOCAL_DUCKDB_DEFAULT_STORAGE_VERSION: LocalDuckDbStorageVersion =
    LocalDuckDbStorageVersion::V1_0_0;

#[cfg(feature = "duckdb-adapter")]
impl LocalDuckDbStorageVersion {
    /// Version string passed to DuckDB's `storage_compatibility_version`.
    #[must_use]
    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "each storage policy value must name its exact DuckDB version string"
        )
    )]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::V1_0_0 => "v1.0.0",
            Self::V1_2_0 => "v1.2.0",
            Self::V1_3_0 => "v1.3.0",
            Self::V1_4_0 => "v1.4.0",
            Self::V1_5_0 => "v1.5.0",
        }
    }

    /// Storage version DuckDB reports for a file written at this version
    /// (`duckdb_databases().tags['storage_version']`), as recorded in receipts.
    #[must_use]
    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "each storage policy value must name its exact reported DuckDB tag"
        )
    )]
    pub const fn reported_tag(self) -> &'static str {
        match self {
            Self::V1_0_0 => "v1.0.0+",
            Self::V1_2_0 => "v1.2.0+",
            Self::V1_3_0 => "v1.3.0+",
            Self::V1_4_0 => "v1.4.0+",
            Self::V1_5_0 => "v1.5.0+",
        }
    }
}

/// Static-native local DuckDB source/sink provider manifest shell.
#[cfg(feature = "duckdb-adapter")]
#[derive(Debug, Clone)]
pub struct LocalDuckDbIoProvider {
    root: std::path::PathBuf,
    limits: AbiLimits,
    allowed_capabilities: Vec<ProviderCapability>,
    storage_version: LocalDuckDbStorageVersion,
}

#[cfg(feature = "duckdb-adapter")]
impl LocalDuckDbIoProvider {
    /// Create a local DuckDB provider rooted at a host-approved directory.
    ///
    /// New database files use [`LOCAL_DUCKDB_DEFAULT_STORAGE_VERSION`].
    pub fn new(
        root: impl Into<std::path::PathBuf>,
        limits: AbiLimits,
        allowed_capabilities: Vec<ProviderCapability>,
    ) -> Self {
        Self {
            root: root.into(),
            limits,
            allowed_capabilities,
            storage_version: LOCAL_DUCKDB_DEFAULT_STORAGE_VERSION,
        }
    }

    /// Use an explicit storage version for database files this provider creates.
    #[must_use]
    pub const fn with_storage_version(mut self, storage_version: LocalDuckDbStorageVersion) -> Self {
        self.storage_version = storage_version;
        self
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
            transform_endpoints: Vec::new(),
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
            storage_version: self.storage_version,
        })
    }

}
