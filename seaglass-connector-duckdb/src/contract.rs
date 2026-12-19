#[cfg(feature = "duckdb-adapter")]
fn local_duckdb_endpoint(
    name: &str,
    mode: EndpointMode,
    mode_capability: ProviderCapability,
    filesystem_capability: ProviderCapability,
) -> EndpointMetadata {
    debug_assert!(!name.is_empty());
    debug_assert_ne!(mode_capability, filesystem_capability);

    let mut fields = vec![
        seaglass_registry_model::ParameterField {
            name: LOCAL_DUCKDB_PATH_PARAM.to_string(),
            value_type: seaglass_registry_model::ParameterValueType::String,
            required: true,
            description: "Relative DuckDB database path under the host-approved provider root"
                .to_string(),
            default_value: None,
        },
        seaglass_registry_model::ParameterField {
            name: LOCAL_DUCKDB_TABLE_PARAM.to_string(),
            value_type: seaglass_registry_model::ParameterValueType::String,
            required: false,
            description: "Approved DuckDB table name for table-mode reads or writes".to_string(),
            default_value: None,
        },
        seaglass_registry_model::ParameterField {
            name: LOCAL_DUCKDB_FORMAT_PARAM.to_string(),
            value_type: seaglass_registry_model::ParameterValueType::Enum(vec![
                "arrow_ipc".to_string(),
                "parquet".to_string(),
            ]),
            required: true,
            description: "Bounded data-plane payload format".to_string(),
            default_value: None,
        },
    ];
    if mode == EndpointMode::Source {
        fields.push(seaglass_registry_model::ParameterField {
            name: LOCAL_DUCKDB_QUERY_PARAM.to_string(),
            value_type: seaglass_registry_model::ParameterValueType::String,
            required: false,
            description: "Optional constrained single-statement read-only SQL query".to_string(),
            default_value: None,
        });
    } else {
        fields.push(seaglass_registry_model::ParameterField {
            name: LOCAL_DUCKDB_WRITE_MODE_PARAM.to_string(),
            value_type: seaglass_registry_model::ParameterValueType::Enum(vec![
                "append".to_string(),
                "overwrite".to_string(),
            ]),
            required: true,
            description: "Explicit table write policy".to_string(),
            default_value: None,
        });
    }
    EndpointMetadata {
        name: name.to_string(),
        mode,
        display_name: name.replace('_', " "),
        description: "Static-native local DuckDB source/sink endpoint".to_string(),
        parameter_schema: seaglass_registry_model::ParameterSchema {
            fields,
            allow_extra: false,
        },
        table_schema: TableSchemaRef::Any,
        capabilities: vec![mode_capability, filesystem_capability],
        sink_declaration: duckdb_sink_declaration(mode),
    }
}
#[cfg(feature = "duckdb-adapter")]
#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "the sink declaration constructor allocates owned ABI metadata"
    )
)]
fn duckdb_sink_declaration(mode: EndpointMode) -> Option<PluginSinkDeclaration> {
    match mode {
        EndpointMode::Source | EndpointMode::Transform => None,
        EndpointMode::Sink => Some(transactional_plugin_sink_declaration("duckdb-table")),
    }
}
#[cfg(feature = "duckdb-adapter")]
fn local_duckdb_source_sql(
    params: &std::collections::BTreeMap<String, AbiValue>,
) -> RegistryResult<String> {
    match (
        string_param(params, LOCAL_DUCKDB_TABLE_PARAM),
        string_param(params, LOCAL_DUCKDB_QUERY_PARAM),
    ) {
        (Some(table), None) => Ok(format!("SELECT * FROM {}", duckdb_identifier(table)?)),
        (None, Some(query)) => validate_duckdb_read_query(query),
        (Some(_), Some(_)) => Err(local_endpoint_failed(
            "duckdb source",
            "provide either table or query, not both",
        )),
        (None, None) => Err(local_endpoint_failed(
            "duckdb source",
            "missing required table or query parameter",
        )),
    }
}

#[cfg(feature = "duckdb-adapter")]
fn validate_local_duckdb_shared_sink_policy(
    request: &SinkRequest,
    root: &std::path::Path,
) -> RegistryResult<()> {
    debug_assert_eq!(request.provider, LOCAL_DUCKDB_PROVIDER_NAME);
    debug_assert_eq!(request.endpoint, LOCAL_DUCKDB_SINK_ENDPOINT);

    let database_path = string_param(&request.params, LOCAL_DUCKDB_PATH_PARAM).unwrap_or_default();
    let table = string_param(&request.params, LOCAL_DUCKDB_TABLE_PARAM).unwrap_or_default();
    let target_identity = if database_path.trim().is_empty() || table.trim().is_empty() {
        String::new()
    } else {
        hash_redacted(&format!("{database_path}:{table}"))
    };
    let requested_write_mode = string_param(&request.params, LOCAL_DUCKDB_WRITE_MODE_PARAM);
    let shared_write_mode = if requested_write_mode == Some("overwrite") {
        SharedSinkWriteMode::Overwrite
    } else {
        SharedSinkWriteMode::Append
    };
    let format = match request.input.format {
        DataPlaneFormat::ArrowIpc => SharedSinkFormat::ArrowIpc,
        DataPlaneFormat::Parquet => SharedSinkFormat::Parquet,
    };
    let accepted_schema_columns = if request.input.schema_hash.trim().is_empty() {
        Vec::new()
    } else {
        vec![request.input.schema_hash.clone()]
    };
    let facts = SharedSinkPolicyFacts {
        target: SharedSinkTargetFacts {
            kind: SharedSinkTargetKind::LocalDuckDb,
            identity: target_identity,
            authority_ref: Some(hash_redacted(&root.to_string_lossy())),
        },
        format,
        write_mode: shared_write_mode,
        allow_overwrite: shared_write_mode == SharedSinkWriteMode::Overwrite,
        require_idempotency: false,
        idempotency_key: None,
        supports_retry: false,
        timeout_millis: None,
        transaction_ref: None,
        bounds: SharedSinkBoundsFacts {
            max_rows: request.input.row_count,
            max_bytes: Some(request.input.byte_count),
        },
        accepted_schema_columns,
        redaction_fields: vec![
            LOCAL_DUCKDB_PATH_PARAM.to_string(),
            LOCAL_DUCKDB_TABLE_PARAM.to_string(),
        ],
    };
    ensure_shared_sink_admitted(LOCAL_DUCKDB_SINK_FUNCTION, &facts)
}

#[cfg(feature = "duckdb-adapter")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LocalDuckDbWriteMode {
    Append,
    Overwrite,
}

#[cfg(feature = "duckdb-adapter")]
impl LocalDuckDbWriteMode {
    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "new internal write modes must receive explicit wire semantics"
        )
    )]
    const fn as_str(self) -> &'static str {
        match self {
            Self::Append => "append",
            Self::Overwrite => "overwrite",
        }
    }
}

#[cfg(feature = "duckdb-adapter")]
struct DuckDbReceiptRef<'a> {
    provider: &'a str,
    endpoint: &'a str,
    database_path: &'a std::path::Path,
    identity: &'a str,
    row_count: Option<u64>,
    byte_count: u64,
    write_mode: Option<&'a str>,
    versions: &'a LocalDuckDbVersionFacts,
}

#[cfg(feature = "duckdb-adapter")]
fn duckdb_receipt_endpoint_ref(material: DuckDbReceiptRef<'_>) -> String {
    debug_assert!(!material.provider.is_empty());
    debug_assert!(!material.endpoint.is_empty());

    let db_hash = blake3::hash(material.database_path.to_string_lossy().as_bytes())
        .to_hex()
        .to_string();
    let identity_hash = blake3::hash(material.identity.as_bytes())
        .to_hex()
        .to_string();
    let write_mode = material.write_mode.unwrap_or("read");
    format!(
        "{}/{};db_hash={};identity_hash={};rows={};bytes={};write_mode={};duckdb_library={};storage_version={}",
        material.provider,
        material.endpoint,
        &db_hash[..LOCAL_DUCKDB_HASH_PREFIX_HEX_CHARS],
        &identity_hash[..LOCAL_DUCKDB_HASH_PREFIX_HEX_CHARS],
        material
            .row_count
            .map(|rows| rows.to_string())
            .unwrap_or_else(|| "unknown".to_string()),
        material.byte_count,
        write_mode,
        material.versions.library_version,
        material.versions.storage_version,
    )
}
