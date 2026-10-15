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
