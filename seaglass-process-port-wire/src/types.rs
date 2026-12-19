//! Canonical ABI & manifest types carried on the `seaglass.process-port.v1` wire.

use std::collections::BTreeMap;

/// Semantic version of the provider ABI model emitted by this crate.
pub const PLUGIN_ABI_VERSION: &str = "seaglass.plugin-abi.v1";

/// Stable provider identifier.
pub type ProviderName = String;

/// Stable operation identifier scoped by a provider.
pub type OperationName = String;

/// Stable schema field identifier.
pub type FieldName = String;

/// UTF-8 JSON-ish parameter map used by validation, planning, and execution requests.
pub type AbiParameterMap = BTreeMap<String, AbiValue>;

/// Canonical provider-qualified operation identity.
#[derive(
    Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub struct ProviderOperationId {
    pub provider: ProviderName,
    pub operation: OperationName,
}

impl ProviderOperationId {
    pub fn new(provider: &str, operation: &str) -> Self {
        Self {
            provider: provider.to_string(),
            operation: operation.to_string(),
        }
    }

    pub fn canonical_name(&self) -> String {
        format!("{}/{}", self.provider, self.operation)
    }
}

impl std::fmt::Display for ProviderOperationId {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.canonical_name())
    }
}

/// Backend-neutral scalar/list/object value vocabulary for ABI payloads.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum AbiValue {
    Null,
    Bool(bool),
    I64(i64),
    F64(f64),
    String(String),
    Array(Vec<AbiValue>),
    Object(BTreeMap<String, AbiValue>),
}

/// Explicit table schema or host-resolved schema reference.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum TableSchemaRef {
    Any,
    SameAsInput,
    Schema(TableSchema),
    HostRef(String),
}

/// Backend-neutral tabular schema.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TableSchema {
    pub fields: Vec<FieldSchema>,
}

/// Backend-neutral field schema.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FieldSchema {
    pub name: FieldName,
    pub data_type: AbiDataType,
    pub nullable: bool,
}

/// Backend-neutral data type vocabulary.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "type", content = "inner", rename_all = "snake_case")]
pub enum AbiDataType {
    Utf8,
    Int64,
    Float64,
    Boolean,
    Date,
    DateTime,
    Time,
    Duration,
    Binary,
    List(Box<AbiDataType>),
    Struct(Vec<FieldSchema>),
    Unknown,
}

/// Top-level manifest returned by a plugin/provider package.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PluginManifest {
    pub abi_version: String,
    pub provider: ProviderMetadata,
    pub operations: Vec<OperationMetadata>,
    pub source_endpoints: Vec<EndpointMetadata>,
    pub sink_endpoints: Vec<EndpointMetadata>,
    #[serde(default = "default_empty_vec", skip_serializing_if = "Vec::is_empty")]
    pub transform_endpoints: Vec<EndpointMetadata>,
}

impl PluginManifest {
    pub fn new(provider: ProviderMetadata) -> Self {
        Self {
            abi_version: PLUGIN_ABI_VERSION.to_string(),
            provider,
            operations: Vec::new(),
            source_endpoints: Vec::new(),
            sink_endpoints: Vec::new(),
            transform_endpoints: Vec::new(),
        }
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
    Process,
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
    TransformExecute,
    ScalarUdf,
    BatchUdf,
    TrustedNativeExecutor,
    FilesystemRead,
    FilesystemWrite,
    Network,
    ProcessSpawn,
    CredentialRef,
    Clock,
    CacheRead,
    CacheWrite,
    TransactionalWrite,
    ChunkedStreaming,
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

/// Source, sink, or mid-pipeline transform endpoint metadata.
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

/// Direction of an authority-bearing I/O or transform endpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EndpointMode {
    Source,
    Sink,
    Transform,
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

/// Declared sink write mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginSinkWriteMode {
    DryRunOnly,
    CreateOrOverwrite,
    IdempotentUpsert,
    AppendWithIdempotencyKey,
    TransactionalCommit,
    CompensatingRollback,
    Unsupported,
}

/// Sink write declaration evaluated before write authority admission.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginSinkDeclaration {
    pub mode: PluginSinkWriteMode,
    pub supports_dry_run: bool,
    pub requires_idempotency_key: bool,
    pub supports_retry: bool,
    pub supports_transactional_commit: bool,
    pub supports_rollback: bool,
    pub idempotency_key_scope: Option<String>,
}

/// Canonical connector family for sink policy facts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SharedSinkTargetKind {
    Memory,
    NativeFile,
    StreamingFile,
    LocalFile,
    LocalDuckDb,
    LocalSqlite,
    S3ObjectStore,
    HttpWebhook,
    Postgres,
    #[serde(rename = "mysql")]
    MySql,
    ExternalProcess,
}

/// Canonical sink payload format vocabulary shared by adapters and receipts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SharedSinkFormat {
    ArrowIpc,
    Parquet,
    Csv,
    Json,
    GeneratedXml,
    Xlsx,
    Xls,
    Binary,
    TableRows,
}

/// Canonical sink write-mode vocabulary shared by adapters and receipts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SharedSinkWriteMode {
    DryRun,
    Create,
    Overwrite,
    Append,
    Upsert,
    TransactionalCommit,
}

/// Deterministic target identity and authority facts for a sink request.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SharedSinkTargetFacts {
    pub kind: SharedSinkTargetKind,
    pub identity: String,
    pub authority_ref: Option<String>,
}

/// Explicit bounds facts consumed by sink policy planning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SharedSinkBoundsFacts {
    pub max_rows: Option<u64>,
    pub max_bytes: Option<u64>,
}

/// Canonical sink policy facts consumed before adapter side effects.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SharedSinkPolicyFacts {
    pub target: SharedSinkTargetFacts,
    pub format: SharedSinkFormat,
    pub write_mode: SharedSinkWriteMode,
    pub allow_overwrite: bool,
    pub require_idempotency: bool,
    pub idempotency_key: Option<String>,
    pub supports_retry: bool,
    pub timeout_millis: Option<u64>,
    pub transaction_ref: Option<String>,
    pub bounds: SharedSinkBoundsFacts,
    pub accepted_schema_columns: Vec<String>,
    pub redaction_fields: Vec<String>,
}

/// Canonical product-facing extension kinds used by docs, policy, receipts, and labels.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum ProductKind {
    StaticNativeBuiltIn,
    DeclarativeTransformPlanProvider,
    MaterializedDataProvider,
    SourceProvider,
    SinkProvider,
    BuiltInSteelEvaluator,
}

impl ProductKind {
    pub fn canonical_name(self) -> &'static str {
        product_kind_definition(self).canonical_name
    }

    pub fn support_status(self) -> ProductSupportStatus {
        product_kind_definition(self).support_status
    }
}

/// Product support state attached to a canonical kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProductSupportStatus {
    Shipped,
    Staged,
    Draft,
    CompatibilityOnly,
    Unsupported,
}

/// Runtime policy class selected from the product kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProductKindPolicy {
    AllowBuiltInStaticNative,
    AllowDeclarativePlanOnly,
    RequireMaterializedRunGrant,
    RequireSourceReadGrant,
    RequireSinkWriteGrant,
    RejectSteelUnlessBuiltInEvaluatorOptIn,
}

/// Durable definition for one product kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProductKindDefinition {
    pub kind: ProductKind,
    pub canonical_name: &'static str,
    pub support_status: ProductSupportStatus,
    pub policy: ProductKindPolicy,
    pub authority_summary: &'static str,
}

pub const PRODUCT_KIND_COUNT: usize = 6;

const STATIC_NATIVE_BUILT_IN_DEFINITION: ProductKindDefinition = ProductKindDefinition {
    kind: ProductKind::StaticNativeBuiltIn,
    canonical_name: "static native built-in",
    support_status: ProductSupportStatus::Shipped,
    policy: ProductKindPolicy::AllowBuiltInStaticNative,
    authority_summary: "compiled Seaglass-owned behavior; not dynamic plugin installation",
};
const DECLARATIVE_TRANSFORM_PLAN_PROVIDER_DEFINITION: ProductKindDefinition =
    ProductKindDefinition {
        kind: ProductKind::DeclarativeTransformPlanProvider,
        canonical_name: "declarative transform-plan provider",
        support_status: ProductSupportStatus::Staged,
        policy: ProductKindPolicy::AllowDeclarativePlanOnly,
        authority_summary:
            "provider emits a host-lowered plan without direct data-plane or shell authority",
    };
const MATERIALIZED_DATA_PROVIDER_DEFINITION: ProductKindDefinition = ProductKindDefinition {
    kind: ProductKind::MaterializedDataProvider,
    canonical_name: "materialized data provider",
    support_status: ProductSupportStatus::Staged,
    policy: ProductKindPolicy::RequireMaterializedRunGrant,
    authority_summary:
        "provider receives bounded data-plane payloads only with explicit materialized-run approval",
};
const SOURCE_PROVIDER_DEFINITION: ProductKindDefinition = ProductKindDefinition {
    kind: ProductKind::SourceProvider,
    canonical_name: "source provider",
    support_status: ProductSupportStatus::Staged,
    policy: ProductKindPolicy::RequireSourceReadGrant,
    authority_summary: "provider reads external or local state only with explicit source authority",
};
const SINK_PROVIDER_DEFINITION: ProductKindDefinition = ProductKindDefinition {
    kind: ProductKind::SinkProvider,
    canonical_name: "sink provider",
    support_status: ProductSupportStatus::Staged,
    policy: ProductKindPolicy::RequireSinkWriteGrant,
    authority_summary: "provider writes external or local state only with explicit sink authority",
};
const BUILT_IN_STEEL_EVALUATOR_DEFINITION: ProductKindDefinition = ProductKindDefinition {
    kind: ProductKind::BuiltInSteelEvaluator,
    canonical_name: "built-in Steel evaluator",
    support_status: ProductSupportStatus::Staged,
    policy: ProductKindPolicy::RejectSteelUnlessBuiltInEvaluatorOptIn,
    authority_summary:
        "Seaglass-owned scripted transformation evaluator; not external plugin hosting",
};

pub fn product_kind_definitions() -> [ProductKindDefinition; PRODUCT_KIND_COUNT] {
    [
        STATIC_NATIVE_BUILT_IN_DEFINITION,
        DECLARATIVE_TRANSFORM_PLAN_PROVIDER_DEFINITION,
        MATERIALIZED_DATA_PROVIDER_DEFINITION,
        SOURCE_PROVIDER_DEFINITION,
        SINK_PROVIDER_DEFINITION,
        BUILT_IN_STEEL_EVALUATOR_DEFINITION,
    ]
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "new product kinds must fail compilation until their policy definition is assigned"
    )
)]
pub fn product_kind_definition(kind: ProductKind) -> ProductKindDefinition {
    match kind {
        ProductKind::StaticNativeBuiltIn => STATIC_NATIVE_BUILT_IN_DEFINITION,
        ProductKind::DeclarativeTransformPlanProvider => {
            DECLARATIVE_TRANSFORM_PLAN_PROVIDER_DEFINITION
        }
        ProductKind::MaterializedDataProvider => MATERIALIZED_DATA_PROVIDER_DEFINITION,
        ProductKind::SourceProvider => SOURCE_PROVIDER_DEFINITION,
        ProductKind::SinkProvider => SINK_PROVIDER_DEFINITION,
        ProductKind::BuiltInSteelEvaluator => BUILT_IN_STEEL_EVALUATOR_DEFINITION,
    }
}

pub fn default_policy_for_product_kind(kind: ProductKind) -> ProductKindPolicy {
    product_kind_definition(kind).policy
}

/// Host-owned data-plane artifact reference or bounded inline payload.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DataPlanePayload {
    pub format: DataPlaneFormat,
    pub bytes: Option<Vec<u8>>,
    pub artifact_ref: Option<String>,
    pub row_count: Option<u64>,
    pub byte_count: u64,
    pub schema_hash: String,
    pub data_hash: String,
}

/// Supported data-plane formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DataPlaneFormat {
    ArrowIpc,
    Parquet,
}

/// Shared host-enforced ABI limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AbiLimits {
    pub max_name_bytes: u32,
    pub max_parameters: u32,
    pub max_plan_depth: u32,
    pub max_plan_steps: u32,
    pub max_payload_bytes: u64,
    pub max_rows: u64,
    pub max_endpoint_bytes: u32,
}

/// Stable normalized error produced at the ABI boundary.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AbiError {
    pub code: AbiErrorCode,
    pub message: String,
    pub provider: Option<ProviderName>,
    pub operation: Option<OperationName>,
}

/// ABI error categories.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AbiErrorCode {
    InvalidManifest,
    InvalidParameters,
    InvalidSchema,
    CapabilityDenied,
    LimitExceeded,
    UnsupportedOperation,
    ProviderFailed,
    OutputValidationFailed,
}

/// Validation/planning/execution diagnostic with optional zero-PII cell coordinates.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AbiDiagnostic {
    pub severity: DiagnosticSeverity,
    pub code: String,
    pub message: String,
    pub path: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub row_index: Option<u64>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub column: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub fix_hint: Option<String>,
}

const fn default_none<T>() -> Option<T> {
    None
}

const fn default_empty_vec<T>() -> Vec<T> {
    Vec::new()
}

impl AbiDiagnostic {
    /// Construct a baseline diagnostic without optional cell coordinates.
    pub fn new(
        severity: DiagnosticSeverity,
        code: impl Into<String>,
        message: impl Into<String>,
        path: Option<String>,
    ) -> Self {
        Self {
            severity,
            code: code.into(),
            message: message.into(),
            path,
            row_index: None,
            column: None,
            rule_id: None,
            fix_hint: None,
        }
    }

    pub fn with_row_index(mut self, row_index: u64) -> Self {
        self.row_index = Some(row_index);
        self
    }

    pub fn with_column(mut self, column: impl Into<String>) -> Self {
        self.column = Some(column.into());
        self
    }

    pub fn with_rule_id(mut self, rule_id: impl Into<String>) -> Self {
        self.rule_id = Some(rule_id.into());
        self
    }

    pub fn with_fix_hint(mut self, fix_hint: impl Into<String>) -> Self {
        self.fix_hint = Some(fix_hint.into());
        self
    }
}

/// Diagnostic severity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Error,
}

/// Vendor-agnostic cross-boundary cell/column lineage edge emitted on execution receipts.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AbiProvenanceEdge {
    pub source_column: String,
    pub target_column: String,
    pub derivation_op: String,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
}

impl AbiProvenanceEdge {
    /// Construct a lineage edge without an optional rule identifier.
    pub fn new(
        source_column: impl Into<String>,
        target_column: impl Into<String>,
        derivation_op: impl Into<String>,
    ) -> Self {
        Self {
            source_column: source_column.into(),
            target_column: target_column.into(),
            derivation_op: derivation_op.into(),
            rule_id: None,
        }
    }

    pub fn with_rule_id(mut self, rule_id: impl Into<String>) -> Self {
        self.rule_id = Some(rule_id.into());
        self
    }
}

/// Receipt emitted by host-owned execution or a bounded materialized provider.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ExecutionReceipt {
    pub provider: ProviderName,
    pub provider_version: String,
    pub abi_version: String,
    pub operation: OperationName,
    pub mode: ExecutionMode,
    pub product_kind: Option<ProductKind>,
    pub artifact_fingerprint: Option<String>,
    pub manifest_fingerprint: Option<String>,
    pub policy_fingerprint: Option<String>,
    pub runtime_budget_identity: Option<String>,
    pub adapter_fingerprint: Option<String>,
    pub params_hash: String,
    pub input_schema_hash: Option<String>,
    pub input_data_hash: Option<String>,
    pub plan_hash: Option<String>,
    pub runner_hash: Option<String>,
    pub output_schema_hash: Option<String>,
    pub output_data_hash: Option<String>,
    pub capabilities_used: Vec<ProviderCapability>,
    pub cache_decision: CacheDecision,
    pub cache_denial_reason: Option<CacheDenialReason>,
    pub endpoint_ref: Option<String>,
    pub credential_ref_hash: Option<String>,
    pub idempotency_key: Option<String>,
    pub transaction_ref: Option<String>,
    #[serde(default)]
    pub status: ExecutionReceiptStatus,
    #[serde(default = "empty_abi_diagnostics")]
    pub diagnostics: Vec<AbiDiagnostic>,
    #[serde(default = "default_empty_vec", skip_serializing_if = "Vec::is_empty")]
    pub provenance_edges: Vec<AbiProvenanceEdge>,
}

fn empty_abi_diagnostics() -> Vec<AbiDiagnostic> {
    Vec::new()
}

/// Which ABI path produced a receipt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionMode {
    PlanLowered,
    MaterializedRun,
    SourceRead,
    SinkWrite,
    TransformExecute,
}

/// Cache decision recorded in execution receipts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CacheDecision {
    NotEligible,
    Miss,
    Hit,
    Stored,
    Bypassed,
}

/// Receipt status recorded without embedding raw provider payloads.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionReceiptStatus {
    Planned,
    #[default]
    Succeeded,
    Failed,
    Denied,
}

/// Stable reason a provider call is not eligible for cache reuse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CacheDenialReason {
    MissingCacheSafeCapability,
    AuthorityBearingCapabilityRequiresExplicitPolicy,
    CacheMutationRequiresExplicitPolicy,
}
