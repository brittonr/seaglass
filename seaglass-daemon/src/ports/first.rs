//! Redacted provider catalog projection for Studio autocomplete and schema validation.

const fn default_empty_vec<T>() -> Vec<T> {
    Vec::new()
}

const fn default_none<T>() -> Option<T> {
    None
}

const fn default_false() -> bool {
    false
}

/// Concrete tabular column projected from an endpoint's `TableSchemaRef::Schema`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ProviderSchemaColumn {
    pub name: String,
    pub data_type: String,
    pub nullable: bool,
}

/// Endpoint summary exposed for Studio autocomplete, schema validation, and capability display.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ProviderEndpointEntry {
    pub name: String,
    pub mode: seaglass_runtime::process_ports::EndpointMode,
    pub display_name: String,
    pub description: String,
    #[serde(default = "default_empty_vec")]
    pub capabilities: Vec<seaglass_runtime::process_ports::ProviderCapability>,
    pub table_schema_ref: seaglass_runtime::process_ports::TableSchemaRef,
    #[serde(default = "default_empty_vec")]
    pub columns: Vec<ProviderSchemaColumn>,
    #[serde(default = "default_empty_vec")]
    pub parameter_names: Vec<String>,
}

/// Provider manifest summary exposed over HTTP, Agent RPC, and MCP bridge.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ProviderManifestEntry {
    pub name: String,
    pub version: String,
    pub display_name: String,
    pub description: String,
    pub adapter: seaglass_runtime::process_ports::ProviderAdapterKind,
    #[serde(default = "default_empty_vec")]
    pub capabilities: Vec<seaglass_runtime::process_ports::ProviderCapability>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub executable_blake3: Option<String>,
    #[serde(default = "default_false")]
    pub attestation_pinned: bool,
    #[serde(default = "default_empty_vec")]
    pub source_endpoints: Vec<ProviderEndpointEntry>,
    #[serde(default = "default_empty_vec")]
    pub sink_endpoints: Vec<ProviderEndpointEntry>,
    #[serde(default = "default_empty_vec")]
    pub transform_endpoints: Vec<ProviderEndpointEntry>,
}

/// Catalog listing of all currently attached process-port providers.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ProviderCatalogResponse {
    pub attached: bool,
    pub provider_count: u32,
    #[serde(default = "default_empty_vec")]
    pub providers: Vec<ProviderManifestEntry>,
}

/// Response returned after detaching active process-port workers.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DetachSessionResponse {
    pub detached_provider_count: u32,
    #[serde(default = "default_empty_vec")]
    pub detached_providers: Vec<String>,
}

/// Project an optional attached process-port session into a path-free provider catalog.
pub fn project_session_catalog(
    session: Option<&seaglass_runtime::process_ports::ProcessPortSession>,
) -> ProviderCatalogResponse {
    let empty = std::collections::BTreeMap::new();
    project_session_catalog_with_attestation(session, &empty)
}

/// Project an optional attached process-port session with resolved `executable_blake3` pins.
pub fn project_session_catalog_with_attestation(
    session: Option<&seaglass_runtime::process_ports::ProcessPortSession>,
    pinned_digests: &std::collections::BTreeMap<String, String>,
) -> ProviderCatalogResponse {
    let Some(session) = session else {
        return ProviderCatalogResponse {
            attached: false,
            provider_count: 0,
            providers: Vec::new(),
        };
    };
    let manifests = session.manifests();
    let providers: Vec<ProviderManifestEntry> = manifests
        .into_iter()
        .map(|manifest| {
            project_manifest_entry_with_attestation(
                manifest,
                pinned_digests.get(&manifest.provider.name),
            )
        })
        .collect();
    let provider_count = count_u32(providers.len());
    debug_assert_eq!(usize::try_from(provider_count).ok(), Some(providers.len()));
    debug_assert!(!providers.is_empty());
    ProviderCatalogResponse {
        attached: true,
        provider_count,
        providers,
    }
}

/// Project one validated `PluginManifest` into a Studio catalog entry.
pub fn project_manifest_entry(
    manifest: &seaglass_runtime::process_ports::PluginManifest,
) -> ProviderManifestEntry {
    project_manifest_entry_with_attestation(manifest, None)
}

fn project_manifest_entry_with_attestation(
    manifest: &seaglass_runtime::process_ports::PluginManifest,
    pinned_digest: Option<&String>,
) -> ProviderManifestEntry {
    ProviderManifestEntry {
        name: manifest.provider.name.clone(),
        version: manifest.provider.version.clone(),
        display_name: manifest.provider.display_name.clone(),
        description: manifest.provider.description.clone(),
        adapter: manifest.provider.adapter,
        capabilities: manifest.provider.capabilities.clone(),
        executable_blake3: pinned_digest.cloned(),
        attestation_pinned: pinned_digest.is_some(),
        source_endpoints: manifest
            .source_endpoints
            .iter()
            .map(project_endpoint_entry)
            .collect(),
        sink_endpoints: manifest
            .sink_endpoints
            .iter()
            .map(project_endpoint_entry)
            .collect(),
        transform_endpoints: manifest
            .transform_endpoints
            .iter()
            .map(project_endpoint_entry)
            .collect(),
    }
}

fn project_endpoint_entry(
    endpoint: &seaglass_runtime::process_ports::EndpointMetadata,
) -> ProviderEndpointEntry {
    let columns = extract_concrete_columns(&endpoint.table_schema);
    let parameter_names = endpoint
        .parameter_schema
        .fields
        .iter()
        .map(|field| field.name.clone())
        .collect();
    ProviderEndpointEntry {
        name: endpoint.name.clone(),
        mode: endpoint.mode,
        display_name: endpoint.display_name.clone(),
        description: endpoint.description.clone(),
        capabilities: endpoint.capabilities.clone(),
        table_schema_ref: endpoint.table_schema.clone(),
        columns,
        parameter_names,
    }
}

fn extract_concrete_columns(
    schema_ref: &seaglass_runtime::process_ports::TableSchemaRef,
) -> Vec<ProviderSchemaColumn> {
    match schema_ref {
        seaglass_runtime::process_ports::TableSchemaRef::Schema(table_schema) => table_schema
            .fields
            .iter()
            .map(project_field_schema)
            .collect(),
        seaglass_runtime::process_ports::TableSchemaRef::Any
        | seaglass_runtime::process_ports::TableSchemaRef::SameAsInput
        | seaglass_runtime::process_ports::TableSchemaRef::HostRef(_) => Vec::new(),
    }
}

fn project_field_schema(
    field: &seaglass_runtime::process_ports::FieldSchema,
) -> ProviderSchemaColumn {
    ProviderSchemaColumn {
        name: field.name.clone(),
        data_type: format_abi_data_type(&field.data_type),
        nullable: field.nullable,
    }
}

/// Format an `AbiDataType` iteratively (non-recursive) for display and autocomplete.
pub fn format_abi_data_type(data_type: &seaglass_runtime::process_ports::AbiDataType) -> String {
    match data_type {
        seaglass_runtime::process_ports::AbiDataType::Utf8 => "utf8".to_string(),
        seaglass_runtime::process_ports::AbiDataType::Int64 => "int64".to_string(),
        seaglass_runtime::process_ports::AbiDataType::Float64 => "float64".to_string(),
        seaglass_runtime::process_ports::AbiDataType::Boolean => "boolean".to_string(),
        seaglass_runtime::process_ports::AbiDataType::Date => "date".to_string(),
        seaglass_runtime::process_ports::AbiDataType::DateTime => "datetime".to_string(),
        seaglass_runtime::process_ports::AbiDataType::Time => "time".to_string(),
        seaglass_runtime::process_ports::AbiDataType::Duration => "duration".to_string(),
        seaglass_runtime::process_ports::AbiDataType::Binary => "binary".to_string(),
        seaglass_runtime::process_ports::AbiDataType::List(_) => "list".to_string(),
        seaglass_runtime::process_ports::AbiDataType::Struct(_) => "struct".to_string(),
        seaglass_runtime::process_ports::AbiDataType::Unknown => "unknown".to_string(),
    }
}

pub(crate) fn count_u32(len: usize) -> u32 {
    match u32::try_from(len) {
        Ok(value) => value,
        Err(_) => u32::MAX,
    }
}
