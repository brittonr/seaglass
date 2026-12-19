use polars::prelude::{SerReader, SerWriter};

pub(crate) const PROVIDER_NAME: &str = "wave8-provider";
pub(crate) const PROVIDER_VERSION: &str = "1.0.0";
pub(crate) const DEFAULT_MAX_ROWS: u64 = 1_000;
pub(crate) const MAX_PAYLOAD_BYTES: u64 = 1_048_576;

#[derive(Debug, Clone)]
pub(crate) struct TestFixtureHost {
    pub(crate) preferred_format: seaglass_registry_model::DataPlaneFormat,
    pub(crate) should_fail_transform: bool,
    pub(crate) should_corrupt_source_magic: bool,
    pub(crate) strict_sink_schema: Option<seaglass_registry_model::TableSchema>,
    pub(crate) max_rows: u64,
}

impl Default for TestFixtureHost {
    fn default() -> Self {
        Self {
            preferred_format: seaglass_registry_model::DataPlaneFormat::ArrowIpc,
            should_fail_transform: false,
            should_corrupt_source_magic: false,
            strict_sink_schema: None,
            max_rows: DEFAULT_MAX_ROWS,
        }
    }
}

pub(crate) fn encode_arrow_ipc(
    frame: &polars::prelude::DataFrame,
) -> Result<Vec<u8>, seaglass_registry_model::ProviderDispatchError> {
    let mut bytes = Vec::new();
    polars::prelude::IpcWriter::new(&mut bytes)
        .finish(&mut frame.clone())
        .map_err(|err| {
            seaglass_registry_model::ProviderDispatchError::provider(format!(
                "encode Arrow IPC: {err}"
            ))
        })?;
    Ok(bytes)
}

pub(crate) fn decode_arrow_ipc(
    bytes: &[u8],
) -> Result<polars::prelude::DataFrame, seaglass_registry_model::ProviderDispatchError> {
    polars::prelude::IpcReader::new(std::io::Cursor::new(bytes))
        .finish()
        .map_err(|err| {
            seaglass_registry_model::ProviderDispatchError::provider(format!(
                "decode Arrow IPC: {err}"
            ))
        })
}

pub(crate) fn params_hash(
    params: &std::collections::BTreeMap<String, seaglass_registry_model::AbiValue>,
) -> Result<String, seaglass_registry_model::ProviderDispatchError> {
    let mut hasher = blake3::Hasher::new();
    serde_json::to_writer(&mut hasher, params).map_err(|err| {
        seaglass_registry_model::ProviderDispatchError::provider(format!("hash params: {err}"))
    })?;
    Ok(hasher.finalize().to_hex().to_string())
}

pub(crate) fn source_endpoints() -> Vec<seaglass_registry_model::EndpointMetadata> {
    let endpoints = vec![
        seaglass_registry_model::EndpointMetadata {
            name: "primary_rows".to_string(),
            mode: seaglass_registry_model::EndpointMode::Source,
            display_name: "Primary Rows".to_string(),
            description: "Primary source table".to_string(),
            parameter_schema: seaglass_registry_model::ParameterSchema {
                fields: Vec::new(),
                allow_extra: false,
            },
            table_schema: seaglass_registry_model::TableSchemaRef::Any,
            capabilities: vec![
                seaglass_registry_model::ProviderCapability::SourceRead,
                seaglass_registry_model::ProviderCapability::ProcessSpawn,
            ],
            sink_declaration: None,
        },
        seaglass_registry_model::EndpointMetadata {
            name: "lookup_table".to_string(),
            mode: seaglass_registry_model::EndpointMode::Source,
            display_name: "Lookup Table".to_string(),
            description: "Named lookup source table".to_string(),
            parameter_schema: seaglass_registry_model::ParameterSchema {
                fields: Vec::new(),
                allow_extra: false,
            },
            table_schema: seaglass_registry_model::TableSchemaRef::Any,
            capabilities: vec![
                seaglass_registry_model::ProviderCapability::SourceRead,
                seaglass_registry_model::ProviderCapability::ProcessSpawn,
            ],
            sink_declaration: None,
        },
    ];
    debug_assert_ne!(endpoints.len(), 0);
    debug_assert_eq!(endpoints[0].name, "primary_rows");
    endpoints
}

pub(crate) fn sink_endpoints(
    strict_sink_schema: Option<seaglass_registry_model::TableSchema>,
) -> Vec<seaglass_registry_model::EndpointMetadata> {
    let schema_ref = strict_sink_schema.map_or(
        seaglass_registry_model::TableSchemaRef::Any,
        seaglass_registry_model::TableSchemaRef::Schema,
    );
    let endpoints = vec![seaglass_registry_model::EndpointMetadata {
        name: "publish_verdict".to_string(),
        mode: seaglass_registry_model::EndpointMode::Sink,
        display_name: "Publish Verdict".to_string(),
        description: "Sink endpoint".to_string(),
        parameter_schema: seaglass_registry_model::ParameterSchema {
            fields: vec![seaglass_registry_model::ParameterField {
                name: "lane".to_string(),
                value_type: seaglass_registry_model::ParameterValueType::String,
                required: true,
                description: "Lane identifier".to_string(),
                default_value: None,
            }],
            allow_extra: false,
        },
        table_schema: schema_ref,
        capabilities: vec![
            seaglass_registry_model::ProviderCapability::SinkWrite,
            seaglass_registry_model::ProviderCapability::ProcessSpawn,
        ],
        sink_declaration: Some(seaglass_registry_model::PluginSinkDeclaration {
            mode: seaglass_registry_model::PluginSinkWriteMode::DryRunOnly,
            supports_dry_run: true,
            requires_idempotency_key: false,
            supports_retry: false,
            supports_transactional_commit: false,
            supports_rollback: false,
            idempotency_key_scope: None,
        }),
    }];
    debug_assert_eq!(endpoints.len(), 1);
    debug_assert_eq!(endpoints[0].name, "publish_verdict");
    endpoints
}

pub(crate) fn transform_endpoints() -> Vec<seaglass_registry_model::EndpointMetadata> {
    let endpoints = vec![seaglass_registry_model::EndpointMetadata {
        name: "score_rows".to_string(),
        mode: seaglass_registry_model::EndpointMode::Transform,
        display_name: "Score Rows".to_string(),
        description: "Mid-pipeline provider transform".to_string(),
        parameter_schema: seaglass_registry_model::ParameterSchema {
            fields: vec![seaglass_registry_model::ParameterField {
                name: "ruleset".to_string(),
                value_type: seaglass_registry_model::ParameterValueType::String,
                required: true,
                description: "Ruleset identifier".to_string(),
                default_value: None,
            }],
            allow_extra: false,
        },
        table_schema: seaglass_registry_model::TableSchemaRef::Schema(
            seaglass_registry_model::TableSchema {
                fields: vec![
                    seaglass_registry_model::FieldSchema {
                        name: "id".to_string(),
                        data_type: seaglass_registry_model::AbiDataType::Int64,
                        nullable: false,
                    },
                    seaglass_registry_model::FieldSchema {
                        name: "dept_name".to_string(),
                        data_type: seaglass_registry_model::AbiDataType::Utf8,
                        nullable: true,
                    },
                ],
            },
        ),
        capabilities: vec![
            seaglass_registry_model::ProviderCapability::TransformExecute,
            seaglass_registry_model::ProviderCapability::ProcessSpawn,
        ],
        sink_declaration: None,
    }];
    debug_assert_eq!(endpoints.len(), 1);
    debug_assert_eq!(endpoints[0].name, "score_rows");
    endpoints
}

impl TestFixtureHost {
    pub(crate) fn manifest(&self) -> seaglass_registry_model::PluginManifest {
        let caps = vec![
            seaglass_registry_model::ProviderCapability::SourceRead,
            seaglass_registry_model::ProviderCapability::TransformExecute,
            seaglass_registry_model::ProviderCapability::SinkWrite,
            seaglass_registry_model::ProviderCapability::ProcessSpawn,
        ];
        debug_assert_ne!(caps.len(), 0);
        let manifest = seaglass_registry_model::PluginManifest {
            abi_version: seaglass_registry_model::PLUGIN_ABI_VERSION.to_string(),
            provider: seaglass_registry_model::ProviderMetadata {
                name: PROVIDER_NAME.to_string(),
                version: PROVIDER_VERSION.to_string(),
                display_name: "Wave8 Provider".to_string(),
                description: "Vendor-agnostic Arrow IPC / multi-endpoint / transform fixture"
                    .to_string(),
                adapter: seaglass_registry_model::ProviderAdapterKind::Process,
                capabilities: caps,
            },
            operations: Vec::new(),
            source_endpoints: source_endpoints(),
            sink_endpoints: sink_endpoints(self.strict_sink_schema.clone()),
            transform_endpoints: transform_endpoints(),
        };
        debug_assert_eq!(manifest.provider.name, PROVIDER_NAME);
        manifest
    }
}

impl seaglass_registry_model::ProviderEndpointRegistry for TestFixtureHost {
    fn resolve_source_endpoint(
        &self,
        provider: &str,
        endpoint: &str,
    ) -> Option<(
        seaglass_registry_model::PluginManifest,
        seaglass_registry_model::EndpointMetadata,
    )> {
        if provider != PROVIDER_NAME {
            return None;
        }
        let manifest = self.manifest();
        let meta = manifest
            .source_endpoints
            .iter()
            .find(|entry| entry.name == endpoint)?
            .clone();
        Some((manifest, meta))
    }

    fn resolve_sink_endpoint(
        &self,
        provider: &str,
        endpoint: &str,
    ) -> Option<(
        seaglass_registry_model::PluginManifest,
        seaglass_registry_model::EndpointMetadata,
    )> {
        if provider != PROVIDER_NAME {
            return None;
        }
        let manifest = self.manifest();
        let meta = manifest
            .sink_endpoints
            .iter()
            .find(|entry| entry.name == endpoint)?
            .clone();
        Some((manifest, meta))
    }

    fn resolve_transform_endpoint(
        &self,
        provider: &str,
        endpoint: &str,
    ) -> Option<(
        seaglass_registry_model::PluginManifest,
        seaglass_registry_model::EndpointMetadata,
    )> {
        if provider != PROVIDER_NAME {
            return None;
        }
        let manifest = self.manifest();
        let meta = manifest
            .transform_endpoints
            .iter()
            .find(|entry| entry.name == endpoint)?
            .clone();
        Some((manifest, meta))
    }
}
