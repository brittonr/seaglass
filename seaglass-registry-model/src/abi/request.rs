/// Request passed to provider validation.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ValidateRequest {
    pub provider: ProviderName,
    pub operation: OperationName,
    pub params: AbiParameterMap,
    pub input_schema: TableSchema,
    pub limits: AbiLimits,
    pub allowed_capabilities: Vec<ProviderCapability>,
}

/// Provider validation result.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ValidateResponse {
    pub valid: bool,
    pub output_schema: Option<TableSchema>,
    pub diagnostics: Vec<AbiDiagnostic>,
    pub requested_capabilities: Vec<ProviderCapability>,
}

/// Request passed to the declarative planning path.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PlanRequest {
    pub provider: ProviderName,
    pub operation: OperationName,
    pub params: AbiParameterMap,
    pub input_schema: TableSchema,
    pub limits: AbiLimits,
    pub allowed_capabilities: Vec<ProviderCapability>,
}

/// Provider planning response.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PlanResponse {
    pub plan: Option<TransformPlan>,
    pub diagnostics: Vec<AbiDiagnostic>,
}

/// Declarative host-lowered transformation plan.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TransformPlan {
    pub steps: Vec<TransformPlanStep>,
    pub output_schema: TableSchemaRef,
    pub required_capabilities: Vec<ProviderCapability>,
}

/// One host-lowerable transformation step.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TransformPlanStep {
    pub id: String,
    pub op: TransformPlanOp,
}

/// Bounded intent vocabulary for the initial control-plane IR.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "op", content = "args", rename_all = "snake_case")]
pub enum TransformPlanOp {
    RenameColumn { from: FieldName, to: FieldName },
    RemoveColumn { name: FieldName },
    ReorderColumns { names: Vec<FieldName> },
    AddLiteralColumn { name: FieldName, value: AbiValue },
    FilterExpr { expression: String },
    Project { expressions: Vec<PlanExpression> },
}

/// Backend-neutral expression placeholder for host-owned lowering.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PlanExpression {
    pub output_name: FieldName,
    pub expression: String,
}

/// Bounded materialized-run request using host-owned data-plane artifacts.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RunRequest {
    pub provider: ProviderName,
    pub operation: OperationName,
    pub params: AbiParameterMap,
    pub input: DataPlanePayload,
    pub limits: AbiLimits,
    pub allowed_capabilities: Vec<ProviderCapability>,
}

/// Bounded materialized-run response.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RunResponse {
    pub output: DataPlanePayload,
    pub output_schema: TableSchema,
    pub receipt: ExecutionReceipt,
}

/// Source-provider request.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SourceRequest {
    pub provider: ProviderName,
    pub endpoint: OperationName,
    pub params: AbiParameterMap,
    pub limits: AbiLimits,
    pub allowed_capabilities: Vec<ProviderCapability>,
}

/// Source-provider response.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SourceResponse {
    pub output: DataPlanePayload,
    pub output_schema: TableSchema,
    pub receipt: ExecutionReceipt,
}

/// Sink-provider request.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SinkRequest {
    pub provider: ProviderName,
    pub endpoint: OperationName,
    pub params: AbiParameterMap,
    pub input: DataPlanePayload,
    pub limits: AbiLimits,
    pub allowed_capabilities: Vec<ProviderCapability>,
}

/// Sink-provider response.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SinkResponse {
    pub receipt: ExecutionReceipt,
}

/// Transform-endpoint request (table-in -> table-out).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TransformRequest {
    pub provider: ProviderName,
    pub endpoint: OperationName,
    pub params: AbiParameterMap,
    pub input: DataPlanePayload,
    pub limits: AbiLimits,
    pub allowed_capabilities: Vec<ProviderCapability>,
}

/// Transform-endpoint response (table-in -> table-out).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TransformResponse {
    pub output: DataPlanePayload,
    pub output_schema: TableSchema,
    pub receipt: ExecutionReceipt,
}

const fn default_none_request<T>() -> Option<T> {
    None
}

/// Source-provider streaming and column-projection request.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SourceStreamRequest {
    pub request: SourceRequest,
    #[serde(
        default = "default_none_request",
        skip_serializing_if = "Option::is_none"
    )]
    pub projected_columns: Option<Vec<String>>,
}

/// One decoded batch emitted by a streaming source endpoint.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SourceBatch {
    pub output: DataPlanePayload,
    pub output_schema: TableSchema,
    pub batch_index: u64,
    pub is_final: bool,
}

/// Verified summary returned after all batches of a source stream complete.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SourceStreamSummary {
    pub receipt: ExecutionReceipt,
    pub expected_output_data_hash: String,
    pub batch_count: u64,
    pub chunked: bool,
}

/// Sink-provider chunked streaming request metadata (batch payloads supplied via callback).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SinkStreamRequest {
    pub provider: ProviderName,
    pub endpoint: OperationName,
    pub params: AbiParameterMap,
    pub limits: AbiLimits,
    pub allowed_capabilities: Vec<ProviderCapability>,
}

/// Verified summary returned after all batches of a chunked sink stream complete.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SinkStreamSummary {
    pub receipt: ExecutionReceipt,
    pub expected_input_data_hash: String,
    pub batch_count: u64,
}

/// Transform-provider chunked streaming request metadata (batch payloads supplied via callback).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TransformStreamRequest {
    pub provider: ProviderName,
    pub endpoint: OperationName,
    pub params: AbiParameterMap,
    pub limits: AbiLimits,
    pub allowed_capabilities: Vec<ProviderCapability>,
}

/// One decoded batch emitted by a streaming transform endpoint.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TransformBatch {
    pub output: DataPlanePayload,
    pub output_schema: TableSchema,
    pub batch_index: u64,
    pub is_final: bool,
}

/// Verified summary returned after all batches of a chunked transform stream complete.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TransformStreamSummary {
    pub receipt: ExecutionReceipt,
    pub expected_input_data_hash: String,
    pub expected_output_data_hash: String,
    pub batch_count: u64,
}
