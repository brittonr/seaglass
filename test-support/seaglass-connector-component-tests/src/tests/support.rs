const SMALL_MAX_ENTRIES: u32 = 2;
const SHORT_NAME_LIMIT_BYTES: u32 = 8;
const TEST_MAX_NAME_BYTES: u32 = 64;

struct StaticProvider {
    metadata: TransformationMetadata,
}

impl TransformationMetadataProvider for StaticProvider {
    fn metadata(&self) -> TransformationMetadata {
        self.metadata.clone()
    }
}

fn test_limits(max_entries: u32) -> RegistryLimits {
    RegistryLimits::new(RegistryLimitValues {
        max_entries,
        max_name_bytes: TEST_MAX_NAME_BYTES,
    })
}

fn metadata(name: &str, category: TransformationCategory) -> TransformationMetadata {
    TransformationMetadata {
        name: name.to_string(),
        category,
        description: format!("{name} description"),
        parameters: Vec::new(),
        output_modes: Vec::new(),
        examples: Vec::new(),
        validation_rules: Vec::new(),
        performance_hints: PerformanceHints::default(),
        memory_hints: MemoryHints::default(),
    }
}

fn required_param(name: &str) -> ParameterDef {
    ParameterDef {
        name: name.to_string(),
        param_type: ParameterType::String,
        required: true,
        default_value: None,
        description: format!("{name} parameter"),
        validation: None,
        ui_hint: UiHint::TextField,
    }
}

#[cfg(feature = "extism-wasm-adapter")]
#[derive(Debug, Clone, Default)]
struct MockExtismHost {
    responses: std::collections::BTreeMap<String, Vec<u8>>,
    calls: Vec<String>,
}

#[cfg(feature = "extism-wasm-adapter")]
impl MockExtismHost {
    fn with_json_response<T: serde::Serialize>(mut self, function: &str, response: &T) -> Self {
        let encoded = serde_json::to_vec(response).expect("encode mock response");
        let previous = self.responses.insert(function.to_string(), encoded);
        assert!(previous.is_none());
        self
    }
}

#[cfg(feature = "extism-wasm-adapter")]
impl ExtismPluginHost for MockExtismHost {
    fn call(&mut self, function: &str, _input: &[u8]) -> Result<Vec<u8>, String> {
        self.calls.push(function.to_string());
        self.responses
            .get(function)
            .cloned()
            .ok_or_else(|| format!("missing response for {function}"))
    }
}

#[cfg(any(
    feature = "duckdb-adapter",
    feature = "extism-wasm-adapter",
    feature = "http-webhook-adapter",
    feature = "local-file-adapter"
))]
fn abi_limits() -> AbiLimits {
    AbiLimits {
        max_name_bytes: 64,
        max_parameters: 8,
        max_plan_depth: 4,
        max_plan_steps: 8,
        max_payload_bytes: 16,
        max_rows: 4,
        max_endpoint_bytes: 64,
    }
}

#[cfg(feature = "duckdb-adapter")]
fn duckdb_abi_limits() -> AbiLimits {
    AbiLimits {
        max_payload_bytes: 1_048_576,
        ..abi_limits()
    }
}

#[cfg(feature = "extism-wasm-adapter")]
fn empty_schema() -> TableSchema {
    TableSchema { fields: Vec::new() }
}

#[cfg(feature = "extism-wasm-adapter")]
fn extism_manifest(capabilities: Vec<ProviderCapability>) -> PluginManifest {
    PluginManifest {
        abi_version: PLUGIN_ABI_VERSION.to_string(),
        provider: ProviderMetadata {
            name: "fixture-extism".to_string(),
            version: "1".to_string(),
            display_name: "Fixture Extism".to_string(),
            description: "Fixture Extism provider".to_string(),
            adapter: ProviderAdapterKind::ExtismWasm,
            capabilities: capabilities.clone(),
        },
        operations: vec![OperationMetadata {
            name: "remove_fixture".to_string(),
            display_name: "Remove fixture".to_string(),
            description: "Remove a fixture column".to_string(),
            parameter_schema: seaglass_registry_model::ParameterSchema {
                fields: Vec::new(),
                allow_extra: false,
            },
            input_schema: TableSchemaRef::Any,
            output_schema: TableSchemaRef::SameAsInput,
            capabilities,
            deterministic: true,
        }],
        source_endpoints: Vec::new(),
        sink_endpoints: Vec::new(),
        transform_endpoints: Vec::new(),
    }
}

#[cfg(feature = "extism-wasm-adapter")]
fn plan_response() -> PlanResponse {
    PlanResponse {
        plan: Some(TransformPlan {
            steps: vec![TransformPlanStep {
                id: "remove".to_string(),
                op: TransformPlanOp::RemoveColumn {
                    name: "unused".to_string(),
                },
            }],
            output_schema: TableSchemaRef::SameAsInput,
            required_capabilities: vec![ProviderCapability::PureTransformPlan],
        }),
        diagnostics: Vec::new(),
    }
}

#[cfg(any(
    feature = "duckdb-adapter",
    feature = "extism-wasm-adapter",
    feature = "http-webhook-adapter",
    feature = "local-file-adapter"
))]
fn data_payload(bytes: Vec<u8>) -> DataPlanePayload {
    data_payload_with_format(DataPlaneFormat::ArrowIpc, bytes)
}

#[cfg(any(
    feature = "duckdb-adapter",
    feature = "extism-wasm-adapter",
    feature = "http-webhook-adapter",
    feature = "local-file-adapter"
))]
fn data_payload_with_format(format: DataPlaneFormat, bytes: Vec<u8>) -> DataPlanePayload {
    DataPlanePayload {
        format,
        byte_count: bytes.len() as u64,
        bytes: Some(bytes),
        artifact_ref: None,
        row_count: Some(1),
        schema_hash: "schema-hash".to_string(),
        data_hash: "data-hash".to_string(),
    }
}

#[cfg(feature = "extism-wasm-adapter")]
fn run_response(output: DataPlanePayload) -> RunResponse {
    RunResponse {
        output,
        output_schema: empty_schema(),
        receipt: ExecutionReceipt {
            provider: "fixture-extism".to_string(),
            provider_version: "1".to_string(),
            abi_version: PLUGIN_ABI_VERSION.to_string(),
            operation: "remove_fixture".to_string(),
            mode: ExecutionMode::MaterializedRun,
            product_kind: Some(ProductKind::MaterializedDataProvider),
            artifact_fingerprint: None,
            manifest_fingerprint: None,
            policy_fingerprint: None,
            runtime_budget_identity: None,
            adapter_fingerprint: None,
            params_hash: "params".to_string(),
            input_schema_hash: Some("schema-hash".to_string()),
            input_data_hash: Some("data-hash".to_string()),
            plan_hash: None,
            runner_hash: Some("runner".to_string()),
            output_schema_hash: Some("schema-hash".to_string()),
            output_data_hash: Some("data-hash".to_string()),
            capabilities_used: vec![ProviderCapability::MaterializedRun],
            cache_decision: CacheDecision::NotEligible,
            cache_denial_reason: Some(
                CacheDenialReason::AuthorityBearingCapabilityRequiresExplicitPolicy,
            ),
            endpoint_ref: None,
            credential_ref_hash: None,
            idempotency_key: None,
            transaction_ref: None,
            status: ExecutionReceiptStatus::Succeeded,
            diagnostics: Vec::new(),
        },
    }
}

#[cfg(feature = "extism-wasm-adapter")]
fn endpoint_receipt(
    mode: ExecutionMode,
    capabilities_used: Vec<ProviderCapability>,
) -> ExecutionReceipt {
    ExecutionReceipt {
        provider: "fixture-extism".to_string(),
        provider_version: "1".to_string(),
        abi_version: PLUGIN_ABI_VERSION.to_string(),
        operation: "fixture_endpoint".to_string(),
        mode,
        product_kind: Some(product_kind_for_execution_mode(mode)),
        artifact_fingerprint: None,
        manifest_fingerprint: None,
        policy_fingerprint: None,
        runtime_budget_identity: None,
        adapter_fingerprint: None,
        params_hash: "params".to_string(),
        input_schema_hash: Some("schema-hash".to_string()),
        input_data_hash: Some("data-hash".to_string()),
        plan_hash: None,
        runner_hash: None,
        output_schema_hash: Some("schema-hash".to_string()),
        output_data_hash: Some("data-hash".to_string()),
        capabilities_used,
        cache_decision: CacheDecision::NotEligible,
        cache_denial_reason: Some(
            CacheDenialReason::AuthorityBearingCapabilityRequiresExplicitPolicy,
        ),
        endpoint_ref: Some("fixture://endpoint".to_string()),
        credential_ref_hash: None,
        idempotency_key: None,
        transaction_ref: None,
        status: ExecutionReceiptStatus::Succeeded,
        diagnostics: Vec::new(),
    }
}

#[cfg(feature = "extism-wasm-adapter")]
fn source_response(output: DataPlanePayload) -> SourceResponse {
    SourceResponse {
        output,
        output_schema: empty_schema(),
        receipt: endpoint_receipt(
            ExecutionMode::SourceRead,
            vec![ProviderCapability::SourceRead],
        ),
    }
}

#[cfg(feature = "extism-wasm-adapter")]
fn sink_response(capabilities_used: Vec<ProviderCapability>) -> SinkResponse {
    SinkResponse {
        receipt: endpoint_receipt(ExecutionMode::SinkWrite, capabilities_used),
    }
}
