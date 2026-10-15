/// Top-level manifest returned by a plugin/provider package.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PluginManifest {
    pub abi_version: String,
    pub provider: ProviderMetadata,
    pub operations: Vec<OperationMetadata>,
    pub source_endpoints: Vec<EndpointMetadata>,
    pub sink_endpoints: Vec<EndpointMetadata>,
}

impl PluginManifest {
    pub fn new(provider: ProviderMetadata) -> Self {
        Self {
            abi_version: PLUGIN_ABI_VERSION.to_string(),
            provider,
            operations: Vec::new(),
            source_endpoints: Vec::new(),
            sink_endpoints: Vec::new(),
        }
    }
}

/// Deterministically migrate decoded manifest metadata to a host-accepted ABI version.
pub fn migrate_manifest_abi_version(
    manifest: &PluginManifest,
    target_version: &str,
    policy: &AbiVersionPolicy,
) -> Result<PluginManifest, AbiVersionDiagnostic> {
    let source_decision = evaluate_abi_version(&manifest.abi_version, policy);
    if !source_decision.accepted {
        return Err(first_abi_diagnostic(source_decision));
    }
    let target_decision = evaluate_abi_version(target_version, policy);
    if !target_decision.accepted {
        return Err(first_abi_diagnostic(target_decision));
    }
    let mut migrated = manifest.clone();
    migrated.abi_version = target_version.to_string();
    Ok(migrated)
}

fn first_abi_diagnostic(decision: AbiVersionDecision) -> AbiVersionDiagnostic {
    let mut diagnostics = decision.diagnostics.into_iter();
    if let Some(diagnostic) = diagnostics.next() {
        return diagnostic;
    }
    AbiVersionDiagnostic {
        code: "abi_version_missing_diagnostic".to_string(),
        message: "ABI version decision did not include a diagnostic".to_string(),
        next_step: "report the ABI policy mismatch".to_string(),
    }
}

/// Provider-package metadata independent of a concrete loader.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ProviderMetadata {
    pub name: ProviderName,
    pub version: String,
    pub display_name: String,
    pub description: String,
    pub adapter: ProviderAdapterKind,
    pub capabilities: Vec<ProviderCapability>,
}

/// Loader/adapter family that can supply a provider.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum ProviderAdapterKind {
    StaticNative,
    ExtismWasm,
    TrustedNative,
}

/// Explicit authority classes a provider may request.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum ProviderCapability {
    PureTransformPlan,
    MaterializedRun,
    SourceRead,
    SinkWrite,
    ScalarUdf,
    BatchUdf,
    TrustedNativeExecutor,
    FilesystemRead,
    FilesystemWrite,
    Network,
    CredentialRef,
    Clock,
    CacheRead,
    CacheWrite,
    TransactionalWrite,
}

/// Transformation operation metadata exposed by any provider.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct OperationMetadata {
    pub name: OperationName,
    pub display_name: String,
    pub description: String,
    pub parameter_schema: ParameterSchema,
    pub input_schema: TableSchemaRef,
    pub output_schema: TableSchemaRef,
    pub capabilities: Vec<ProviderCapability>,
    pub deterministic: bool,
}

/// Source or sink endpoint metadata.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct EndpointMetadata {
    pub name: OperationName,
    pub mode: EndpointMode,
    pub display_name: String,
    pub description: String,
    pub parameter_schema: ParameterSchema,
    pub table_schema: TableSchemaRef,
    pub capabilities: Vec<ProviderCapability>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sink_declaration: Option<PluginSinkDeclaration>,
}

/// Direction of an authority-bearing I/O endpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EndpointMode {
    Source,
    Sink,
}

/// Object-like parameter schema for provider requests.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ParameterSchema {
    pub fields: Vec<ParameterField>,
    pub allow_extra: bool,
}

/// One parameter accepted by an operation or endpoint.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ParameterField {
    pub name: String,
    pub value_type: ParameterValueType,
    pub required: bool,
    pub description: String,
    pub default_value: Option<AbiValue>,
}

/// Backend-neutral parameter type vocabulary.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "type", content = "items", rename_all = "snake_case")]
pub enum ParameterValueType {
    String,
    Integer,
    Float,
    Boolean,
    Column,
    Regex,
    Enum(Vec<String>),
    Array(Box<ParameterValueType>),
    Object(Vec<ParameterField>),
}
