const PROVIDER_VERSION: &str = "1";
const DOGFOOD_PROVIDER_VERSION: &str = "0.1.0";

fn metadata(name: &str, category: crate::TransformationCategory) -> crate::TransformationMetadata {
    crate::TransformationMetadata {
        name: name.to_string(),
        category,
        description: format!("{name} description"),
        parameters: Vec::new(),
        output_modes: Vec::new(),
        examples: Vec::new(),
        validation_rules: Vec::new(),
        performance_hints: crate::PerformanceHints::default(),
        memory_hints: crate::MemoryHints::default(),
    }
}

fn endpoint_metadata(name: &str, mode: crate::EndpointMode) -> crate::EndpointMetadata {
    let capability = match mode {
        crate::EndpointMode::Source => crate::ProviderCapability::SourceRead,
        crate::EndpointMode::Sink => crate::ProviderCapability::SinkWrite,
        crate::EndpointMode::Transform => crate::ProviderCapability::TransformExecute,
    };
    let metadata = crate::EndpointMetadata {
        name: name.to_string(),
        mode,
        display_name: format!("{name} endpoint"),
        description: format!("{name} fixture endpoint"),
        parameter_schema: seaglass_registry_model::ParameterSchema {
            fields: Vec::new(),
            allow_extra: false,
        },
        table_schema: crate::TableSchemaRef::Any,
        capabilities: vec![capability],
        sink_declaration: match mode {
            crate::EndpointMode::Source | crate::EndpointMode::Transform => None,
            crate::EndpointMode::Sink => Some(crate::dry_run_plugin_sink_declaration()),
        },
    };
    debug_assert_eq!(metadata.name, name);
    debug_assert_eq!(metadata.mode, mode);
    metadata
}

struct ProviderFixtureRequest<'a> {
    name: &'a str,
    version: &'a str,
    capabilities: Vec<crate::ProviderCapability>,
}

fn provider_metadata(request: ProviderFixtureRequest<'_>) -> crate::ProviderMetadata {
    crate::ProviderMetadata {
        name: request.name.to_string(),
        version: request.version.to_string(),
        display_name: request.name.to_string(),
        description: "fixture provider".to_string(),
        adapter: crate::ProviderAdapterKind::StaticNative,
        capabilities: request.capabilities,
    }
}

struct OperationManifestRequest<'a> {
    provider: &'a str,
    operation: &'a str,
}

fn static_manifest_with_operation(request: OperationManifestRequest<'_>) -> crate::PluginManifest {
    crate::PluginManifest {
        abi_version: crate::PLUGIN_ABI_VERSION.to_string(),
        provider: provider_metadata(ProviderFixtureRequest {
            name: request.provider,
            version: PROVIDER_VERSION,
            capabilities: vec![crate::ProviderCapability::PureTransformPlan],
        }),
        operations: vec![crate::operation_metadata_from_registry_metadata(&metadata(
            request.operation,
            crate::TransformationCategory::String,
        ))],
        source_endpoints: Vec::new(),
        sink_endpoints: Vec::new(),
        transform_endpoints: Vec::new(),
    }
}

fn static_manifest_with_endpoints(
    provider: &str,
    source_endpoints: Vec<crate::EndpointMetadata>,
    sink_endpoints: Vec<crate::EndpointMetadata>,
) -> crate::PluginManifest {
    crate::PluginManifest {
        abi_version: crate::PLUGIN_ABI_VERSION.to_string(),
        provider: provider_metadata(ProviderFixtureRequest {
            name: provider,
            version: PROVIDER_VERSION,
            capabilities: vec![
                crate::ProviderCapability::SourceRead,
                crate::ProviderCapability::SinkWrite,
            ],
        }),
        operations: Vec::new(),
        source_endpoints,
        sink_endpoints,
        transform_endpoints: Vec::new(),
    }
}
