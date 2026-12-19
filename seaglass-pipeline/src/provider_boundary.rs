//! Provider invocation boundary between durable pipeline state and engine execution.
//!
//! Pipeline transformations remain durable provider/operation requests. The engine
//! resolves those requests through a provider registry, derives stable cache keys,
//! and emits ABI execution receipts without storing backend-specific handles in
//! the pipeline model.

use crate::executor::transformations::schema_ops::{
    lower_schema_transform_plan_to_backend, TransformPlanBackend,
};
use crate::executor::ExecutorError;
use crate::schema::Transformation;
use seaglass_dataframe_model::shared_df::SharedDataFrame;
use seaglass_registry_model::{
    admit_host_capabilities, classify_extension_surface, evaluate_cache_eligibility,
    validate_host_plan_bounds, AbiValue, BuiltInSteelEvaluatorPolicy, CacheDecision,
    CacheDenialReason, CacheEligibility, DataPlanePayload, EndpointMetadata, EndpointMode,
    ExecutionMode, ExecutionReceipt, ExecutionReceiptStatus, ExtensionSurfaceFacts,
    HostCapabilityAdmission, HostPluginPolicy, OperationMetadata, PlanRequest, PlanResponse,
    PluginManifest, ProductKind, ProviderCapability, ProviderDispatchError,
    ProviderEndpointDispatcher, ProviderEndpointPolicy, ProviderEndpointRegistry, SinkRequest,
    SinkResponse, SourceRequest, SourceResponse, TableSchema, TransformPlan, TransformRequest,
    TransformResponse, ValidateRequest, ValidateResponse,
};
use std::collections::BTreeMap;

const COLUMN_PARAM: &str = "__seaglass_column";

/// Registry view needed by the engine boundary.
pub trait ProviderOperationRegistry {
    /// Resolve an operation name to the owning provider manifest and operation metadata.
    fn resolve_operation(&self, operation: &str) -> Option<(PluginManifest, OperationMetadata)>;
}

/// Runtime dispatch seam for invoking provider transform validation and planning.
pub trait ProviderTransformPlanner {
    /// Validate input schema and parameters before planning.
    fn validate(&self, request: ValidateRequest)
        -> Result<ValidateResponse, ProviderDispatchError>;

    /// Return a host-lowerable transform plan for the requested operation.
    fn plan(&self, request: PlanRequest) -> Result<PlanResponse, ProviderDispatchError>;
}

/// Host-owned policy for an explicitly provider-backed transform call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderTransformPolicy {
    /// Host-owned capability, limit, and budget policy.
    pub host_policy: HostPluginPolicy,
    /// Host backend selected for plan lowering.
    pub backend: TransformPlanBackend,
    /// Cache decision captured in provider-aware receipt material.
    pub cache_decision: CacheDecision,
    /// Stable execution identity collected at the shell boundary.
    pub identity: ProviderExecutionIdentity,
}

/// Stable plugin/provider identity material that may affect replay or cache safety.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct ProviderExecutionIdentity {
    pub plugin_artifact_hash: Option<String>,
    pub policy_fingerprint: Option<String>,
    pub runner_fingerprint: Option<String>,
    pub runtime_budget_identity: Option<String>,
    pub adapter_fingerprint: Option<String>,
    pub input_schema_hash: Option<String>,
    pub input_data_hash: Option<String>,
    pub output_schema_hash: Option<String>,
    pub output_data_hash: Option<String>,
    pub credential_ref_hash: Option<String>,
}

#[derive(serde::Serialize)]
struct ProviderPlanCacheKeyFacts<'a> {
    provider_name: &'a str,
    provider_version: &'a str,
    abi_version: &'a str,
    provider_adapter: seaglass_registry_model::ProviderAdapterKind,
    product_kind: ProductKind,
    operation: &'a str,
    params: &'a BTreeMap<String, AbiValue>,
    transformation_index: u32,
    plan_hash: String,
    plugin_artifact_hash: &'a Option<String>,
    manifest_fingerprint: &'a str,
    policy_fingerprint: &'a Option<String>,
    runtime_budget_identity: &'a Option<String>,
    adapter_fingerprint: &'a Option<String>,
    runner_fingerprint: &'a Option<String>,
    input_schema_hash: &'a Option<String>,
    input_data_hash: &'a Option<String>,
    capabilities: &'a [ProviderCapability],
    cache_decision: CacheDecision,
    denial_reason: Option<CacheDenialReason>,
}

/// Provider-backed transform execution result plus provider-aware receipt material.
#[derive(Debug, Clone)]
pub struct ProviderTransformExecution {
    /// DataFrame after host-owned plan lowering.
    pub output: SharedDataFrame,
    /// ABI receipt emitted for the provider-backed operation.
    pub receipt: ExecutionReceipt,
    /// Stable provider-aware cache identity.
    pub cache_key: String,
}

/// Validation and planning requests derived from durable pipeline facts.
#[derive(Debug, Clone, PartialEq)]
pub struct ProviderTransformRequests {
    pub validate: ValidateRequest,
    pub plan: PlanRequest,
}

/// Explicit transform routing decision. Built-ins remain authoritative unless selected.
// r[impl pipeline-execution.bounded-phase-route-values]
#[derive(Debug, Clone, PartialEq)]
pub enum ProviderTransformRoute {
    BuiltIn,
    Provider(Box<ResolvedProviderTransform>),
}

/// A resolved source endpoint plus host-owned invocation policy.
#[derive(Debug, Clone, PartialEq)]
pub struct PipelineSourceDispatch {
    /// Resolved provider source endpoint.
    pub source: ResolvedProviderSource,
    /// Host-owned invocation policy.
    pub policy: ProviderEndpointPolicy,
}

/// A resolved sink endpoint plus host-owned invocation policy and input payload.
#[derive(Debug, Clone, PartialEq)]
pub struct PipelineSinkDispatch {
    /// Resolved provider sink endpoint.
    pub sink: ResolvedProviderSink,
    /// Host-owned invocation policy.
    pub policy: ProviderEndpointPolicy,
    /// Data-plane input payload to write.
    pub input: DataPlanePayload,
}

/// A resolved mid-pipeline transform endpoint plus host-owned invocation policy and input payload.
#[derive(Debug, Clone, PartialEq)]
pub struct PipelineTransformDispatch {
    /// Resolved provider transform endpoint.
    pub transform: ResolvedProviderTransformEndpoint,
    /// Host-owned invocation policy.
    pub policy: ProviderEndpointPolicy,
    /// Data-plane input payload to transform.
    pub input: DataPlanePayload,
}

/// Durable pipeline-side provider endpoint invocation.
#[derive(Debug, Clone, PartialEq)]
pub struct ProviderEndpointInvocation {
    /// Durable node identifier that owns the endpoint request.
    pub node_id: String,
    /// Requested provider identity.
    pub provider: String,
    /// Requested endpoint name.
    pub endpoint: String,
    /// Backend-neutral invocation parameters.
    pub params: BTreeMap<String, AbiValue>,
}

impl ProviderEndpointInvocation {
    /// Construct a source/sink endpoint invocation without embedding backend handles.
    pub fn new(provider: &str, endpoint: &str, node_id: &str) -> Self {
        Self {
            node_id: node_id.to_string(),
            provider: provider.to_string(),
            endpoint: endpoint.to_string(),
            params: BTreeMap::new(),
        }
    }

    /// Attach sorted ABI parameters to the endpoint invocation.
    pub fn with_params(mut self, params: BTreeMap<String, AbiValue>) -> Self {
        self.params = params;
        self
    }
}

/// Durable pipeline-side provider/operation invocation.
#[derive(Debug, Clone, PartialEq)]
pub struct ProviderTransformInvocation {
    /// Durable node identifier that owns the transformation request.
    pub node_id: String,
    /// Stable transformation order within the node.
    pub transformation_index: u32,
    /// Requested operation name. Existing pipeline nodes source this from the transformation type.
    pub operation: String,
    /// Backend-neutral invocation parameters. String values preserve current pipeline params.
    pub params: BTreeMap<String, AbiValue>,
}

impl ProviderTransformInvocation {
    /// Convert an existing pipeline transformation into a provider invocation request.
    pub fn from_transformation(node_id: &str, transformation: &Transformation) -> Self {
        let mut params = BTreeMap::new();
        if !transformation.column.is_empty() {
            params.insert(
                COLUMN_PARAM.to_string(),
                AbiValue::String(transformation.column.clone()),
            );
        }
        if let Some(source_params) = &transformation.params {
            let mut sorted: Vec<_> = source_params.iter().collect();
            sorted.sort_by_key(|(key, _)| *key);
            for (key, value) in sorted {
                params.insert(key.clone(), AbiValue::String(value.clone()));
            }
        }

        Self {
            node_id: node_id.to_string(),
            transformation_index: transformation.index,
            operation: transformation.type_name.as_str().to_string(),
            params,
        }
    }
}

/// Engine-owned resolution result for a pipeline transform invocation.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedProviderTransform {
    /// Durable pipeline invocation; contains no backend handles.
    pub invocation: ProviderTransformInvocation,
    /// Provider manifest resolved by the engine registry.
    pub provider: PluginManifest,
    /// Operation metadata resolved by the engine registry.
    pub operation: OperationMetadata,
}

/// Engine-owned resolution result for a source endpoint invocation.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedProviderSource {
    /// Durable pipeline invocation; contains no backend handles.
    pub invocation: ProviderEndpointInvocation,
    /// Provider manifest resolved by the engine registry.
    pub provider: PluginManifest,
    /// Endpoint metadata resolved by the engine registry.
    pub endpoint: EndpointMetadata,
}

/// Engine-owned resolution result for a sink endpoint invocation.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedProviderSink {
    /// Durable pipeline invocation; contains no backend handles.
    pub invocation: ProviderEndpointInvocation,
    /// Provider manifest resolved by the engine registry.
    pub provider: PluginManifest,
    /// Endpoint metadata resolved by the engine registry.
    pub endpoint: EndpointMetadata,
}

/// Engine-owned resolution result for a mid-pipeline transform endpoint invocation.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedProviderTransformEndpoint {
    /// Durable pipeline invocation; contains no backend handles.
    pub invocation: ProviderEndpointInvocation,
    /// Provider manifest resolved by the engine registry.
    pub provider: PluginManifest,
    /// Endpoint metadata resolved by the engine registry.
    pub endpoint: EndpointMetadata,
}

impl ResolvedProviderTransform {
    /// Stable cache key for the resolved provider invocation.
    pub fn cache_key(&self) -> String {
        let bytes = serde_json::to_vec(&(
            &self.provider.provider.name,
            &self.provider.provider.version,
            &self.provider.abi_version,
            &self.invocation.operation,
            &self.invocation.params,
            self.invocation.transformation_index,
        ))
        .unwrap_or_default();
        blake3::hash(&bytes).to_hex().to_string()
    }

    /// Build an ABI receipt for a host-lowered transform plan.
    pub fn plan_receipt(
        &self,
        plan: &TransformPlan,
        cache_decision: CacheDecision,
    ) -> ExecutionReceipt {
        self.plan_receipt_with_identity(plan, cache_decision, &ProviderExecutionIdentity::default())
    }

    /// Stable cache key for a host-lowered plan and explicit execution identity.
    pub fn plan_cache_key(
        &self,
        plan: &TransformPlan,
        identity: &ProviderExecutionIdentity,
        cache_decision: CacheDecision,
    ) -> String {
        let capabilities = stable_capabilities(&self.operation.capabilities);
        let product_kind = product_kind_for_operation(&self.provider, &capabilities);
        let manifest_fingerprint = manifest_fingerprint(&self.provider);
        let denial_reason = cache_denial_reason(&capabilities, cache_decision);
        let facts = ProviderPlanCacheKeyFacts {
            provider_name: &self.provider.provider.name,
            provider_version: &self.provider.provider.version,
            abi_version: &self.provider.abi_version,
            provider_adapter: self.provider.provider.adapter,
            product_kind,
            operation: &self.invocation.operation,
            params: &self.invocation.params,
            transformation_index: self.invocation.transformation_index,
            plan_hash: hash_json(plan),
            plugin_artifact_hash: &identity.plugin_artifact_hash,
            manifest_fingerprint: &manifest_fingerprint,
            policy_fingerprint: &identity.policy_fingerprint,
            runtime_budget_identity: &identity.runtime_budget_identity,
            adapter_fingerprint: &identity.adapter_fingerprint,
            runner_fingerprint: &identity.runner_fingerprint,
            input_schema_hash: &identity.input_schema_hash,
            input_data_hash: &identity.input_data_hash,
            capabilities: &capabilities,
            cache_decision,
            denial_reason,
        };
        let bytes = serde_json::to_vec(&facts).unwrap_or_default();
        blake3::hash(&bytes).to_hex().to_string()
    }

    /// Build an ABI receipt including artifact, policy, runner, schema, data, and redacted credential identity.
    pub fn plan_receipt_with_identity(
        &self,
        plan: &TransformPlan,
        cache_decision: CacheDecision,
        identity: &ProviderExecutionIdentity,
    ) -> ExecutionReceipt {
        let capabilities = stable_capabilities(&self.operation.capabilities);
        let params_hash = hash_json(&self.invocation.params);
        let plan_hash = hash_json(plan);
        ExecutionReceipt {
            provider: self.provider.provider.name.clone(),
            provider_version: self.provider.provider.version.clone(),
            abi_version: self.provider.abi_version.clone(),
            operation: self.operation.name.clone(),
            mode: ExecutionMode::PlanLowered,
            product_kind: Some(product_kind_for_operation(&self.provider, &capabilities)),
            artifact_fingerprint: identity.plugin_artifact_hash.clone(),
            manifest_fingerprint: Some(manifest_fingerprint(&self.provider)),
            policy_fingerprint: identity.policy_fingerprint.clone(),
            runtime_budget_identity: identity.runtime_budget_identity.clone(),
            adapter_fingerprint: identity.adapter_fingerprint.clone(),
            params_hash,
            input_schema_hash: identity.input_schema_hash.clone(),
            input_data_hash: identity.input_data_hash.clone(),
            plan_hash: Some(plan_hash),
            runner_hash: runtime_identity_hash(identity),
            output_schema_hash: identity.output_schema_hash.clone(),
            output_data_hash: identity.output_data_hash.clone(),
            capabilities_used: capabilities.clone(),
            cache_decision,
            cache_denial_reason: cache_denial_reason(&capabilities, cache_decision),
            endpoint_ref: None,
            credential_ref_hash: identity.credential_ref_hash.clone(),
            idempotency_key: None,
            transaction_ref: None,
            status: ExecutionReceiptStatus::Succeeded,
            diagnostics: Vec::new(),
            provenance_edges: Vec::new(),
        }
    }
}

impl ResolvedProviderSource {
    /// Stable cache key for a resolved source endpoint invocation.
    pub fn cache_key(&self) -> String {
        endpoint_cache_key(&self.provider, &self.invocation)
    }

    /// Build an ABI receipt for a host-approved source read.
    pub fn source_receipt(&self, cache_decision: CacheDecision) -> ExecutionReceipt {
        endpoint_receipt(
            &self.provider,
            &self.endpoint,
            &self.invocation,
            ExecutionMode::SourceRead,
            cache_decision,
        )
    }
}

impl ResolvedProviderSink {
    /// Stable cache key for a resolved sink endpoint invocation.
    pub fn cache_key(&self) -> String {
        endpoint_cache_key(&self.provider, &self.invocation)
    }

    /// Build an ABI receipt for a host-approved sink write.
    pub fn sink_receipt(&self, cache_decision: CacheDecision) -> ExecutionReceipt {
        endpoint_receipt(
            &self.provider,
            &self.endpoint,
            &self.invocation,
            ExecutionMode::SinkWrite,
            cache_decision,
        )
    }
}

/// Resolve a pipeline transformation through the engine registry seam.
pub fn resolve_pipeline_transform<R: ProviderOperationRegistry>(
    registry: &R,
    node_id: &str,
    transformation: &Transformation,
) -> Option<ResolvedProviderTransform> {
    let invocation = ProviderTransformInvocation::from_transformation(node_id, transformation);
    let (provider, operation) = registry.resolve_operation(&invocation.operation)?;
    Some(ResolvedProviderTransform {
        invocation,
        provider,
        operation,
    })
}

/// Select the provider ABI route only when the caller explicitly opts in.
pub fn select_provider_transform_route<R: ProviderOperationRegistry>(
    registry: &R,
    node_id: &str,
    transformation: &Transformation,
    provider_backed: bool,
) -> Result<ProviderTransformRoute, ExecutorError> {
    if !provider_backed {
        return Ok(ProviderTransformRoute::BuiltIn);
    }
    let resolved =
        resolve_pipeline_transform(registry, node_id, transformation).ok_or_else(|| {
            ExecutorError::BoundaryViolation(format!(
                "provider operation '{}' could not be resolved",
                transformation.type_name.as_str()
            ))
        })?;
    Ok(ProviderTransformRoute::Provider(Box::new(resolved)))
}

/// Build provider validation and planning requests from explicit host facts.
pub fn build_provider_transform_requests(
    resolved: &ResolvedProviderTransform,
    input_schema: &TableSchema,
    policy: &HostPluginPolicy,
) -> ProviderTransformRequests {
    let provider = resolved.provider.provider.name.clone();
    let operation = resolved.operation.name.clone();
    let params = resolved.invocation.params.clone();
    let allowed_capabilities = policy.allowed_capabilities.clone();
    ProviderTransformRequests {
        validate: ValidateRequest {
            provider: provider.clone(),
            operation: operation.clone(),
            params: params.clone(),
            input_schema: input_schema.clone(),
            limits: policy.abi_limits,
            allowed_capabilities: allowed_capabilities.clone(),
        },
        plan: PlanRequest {
            provider,
            operation,
            params,
            input_schema: input_schema.clone(),
            limits: policy.abi_limits,
            allowed_capabilities,
        },
    }
}

/// Execute an explicitly selected provider-backed transform through host lowering.
pub fn execute_provider_transform<P: ProviderTransformPlanner>(
    planner: &P,
    resolved: ResolvedProviderTransform,
    input: SharedDataFrame,
    input_schema: TableSchema,
    policy: ProviderTransformPolicy,
) -> Result<ProviderTransformExecution, ExecutorError> {
    admit_provider_surface_capabilities(
        &resolved,
        &policy.host_policy,
        &resolved.operation.capabilities,
    )?;
    let requests = build_provider_transform_requests(&resolved, &input_schema, &policy.host_policy);
    let validation = planner
        .validate(requests.validate)
        .map_err(provider_dispatch_to_executor)?;
    if !validation.valid {
        return Err(ExecutorError::BoundaryViolation(
            "provider validation rejected transform request".to_string(),
        ));
    }
    admit_provider_surface_capabilities(
        &resolved,
        &policy.host_policy,
        &validation.requested_capabilities,
    )?;

    let response = planner
        .plan(requests.plan)
        .map_err(provider_dispatch_to_executor)?;
    let plan = response.plan.ok_or_else(|| {
        ExecutorError::BoundaryViolation("provider plan response omitted TransformPlan".to_string())
    })?;
    validate_host_plan_bounds(&plan, &policy.host_policy).map_err(abi_error_to_executor)?;
    admit_provider_surface_capabilities(
        &resolved,
        &policy.host_policy,
        &plan.required_capabilities,
    )?;

    let output = lower_schema_transform_plan_to_backend(
        input,
        &plan,
        policy.backend,
        policy.host_policy.abi_limits,
    )?;
    let receipt =
        resolved.plan_receipt_with_identity(&plan, policy.cache_decision, &policy.identity);
    let cache_key = resolved.plan_cache_key(&plan, &policy.identity, policy.cache_decision);
    Ok(ProviderTransformExecution {
        output,
        receipt,
        cache_key,
    })
}

/// Resolve a source endpoint through the engine registry seam.
pub fn resolve_pipeline_source<R: ProviderEndpointRegistry + ?Sized>(
    registry: &R,
    invocation: ProviderEndpointInvocation,
) -> Option<ResolvedProviderSource> {
    let (provider, endpoint) =
        registry.resolve_source_endpoint(&invocation.provider, &invocation.endpoint)?;
    Some(ResolvedProviderSource {
        invocation,
        provider,
        endpoint,
    })
}

/// Resolve a sink endpoint through the engine registry seam.
pub fn resolve_pipeline_sink<R: ProviderEndpointRegistry + ?Sized>(
    registry: &R,
    invocation: ProviderEndpointInvocation,
) -> Option<ResolvedProviderSink> {
    let (provider, endpoint) =
        registry.resolve_sink_endpoint(&invocation.provider, &invocation.endpoint)?;
    Some(ResolvedProviderSink {
        invocation,
        provider,
        endpoint,
    })
}

/// Resolve a mid-pipeline transform endpoint through the engine registry seam.
pub fn resolve_pipeline_transform_endpoint<R: ProviderEndpointRegistry + ?Sized>(
    registry: &R,
    invocation: ProviderEndpointInvocation,
) -> Option<ResolvedProviderTransformEndpoint> {
    let (provider, endpoint) =
        registry.resolve_transform_endpoint(&invocation.provider, &invocation.endpoint)?;
    Some(ResolvedProviderTransformEndpoint {
        invocation,
        provider,
        endpoint,
    })
}

/// Invoke a resolved source endpoint through a host-provided dispatcher.
pub fn dispatch_pipeline_source<D: ProviderEndpointDispatcher + ?Sized>(
    dispatcher: &D,
    dispatch: PipelineSourceDispatch,
) -> Result<SourceResponse, ProviderDispatchError> {
    dispatcher.source(SourceRequest {
        provider: dispatch.source.invocation.provider,
        endpoint: dispatch.source.invocation.endpoint,
        params: dispatch.source.invocation.params,
        limits: dispatch.policy.limits,
        allowed_capabilities: dispatch.policy.allowed_capabilities,
    })
}

/// Invoke a resolved sink endpoint through a host-provided dispatcher.
pub fn dispatch_pipeline_sink<D: ProviderEndpointDispatcher + ?Sized>(
    dispatcher: &D,
    dispatch: PipelineSinkDispatch,
) -> Result<SinkResponse, ProviderDispatchError> {
    dispatcher.sink(SinkRequest {
        provider: dispatch.sink.invocation.provider,
        endpoint: dispatch.sink.invocation.endpoint,
        params: dispatch.sink.invocation.params,
        input: dispatch.input,
        limits: dispatch.policy.limits,
        allowed_capabilities: dispatch.policy.allowed_capabilities,
    })
}

/// Invoke a resolved mid-pipeline transform endpoint through a host-provided dispatcher.
pub fn dispatch_pipeline_transform<D: ProviderEndpointDispatcher + ?Sized>(
    dispatcher: &D,
    dispatch: PipelineTransformDispatch,
) -> Result<TransformResponse, ProviderDispatchError> {
    dispatcher.transform(TransformRequest {
        provider: dispatch.transform.invocation.provider,
        endpoint: dispatch.transform.invocation.endpoint,
        params: dispatch.transform.invocation.params,
        input: dispatch.input,
        limits: dispatch.policy.limits,
        allowed_capabilities: dispatch.policy.allowed_capabilities,
    })
}

/// Convenience helper for pure-plan capability checks at the engine boundary.
pub fn requires_pure_transform_plan(receipt: &ExecutionReceipt) -> bool {
    receipt
        .capabilities_used
        .contains(&ProviderCapability::PureTransformPlan)
        && receipt.mode == ExecutionMode::PlanLowered
}

/// Hash a credential, endpoint, or connection reference before it is written to receipts.
pub fn redacted_reference_hash(reference: &str) -> String {
    format!("blake3:{}", blake3::hash(reference.as_bytes()).to_hex())
}

/// Default cache eligibility for plugin/provider capabilities.
pub fn cache_decision_for_capabilities(
    capabilities: &[ProviderCapability],
    explicitly_cache_safe: bool,
) -> CacheDecision {
    cache_eligibility_for_capabilities(capabilities, explicitly_cache_safe).decision
}

/// Default cache eligibility with a stable denial reason for unsafe provider capabilities.
pub fn cache_eligibility_for_capabilities(
    capabilities: &[ProviderCapability],
    explicitly_cache_safe: bool,
) -> CacheEligibility {
    evaluate_cache_eligibility(capabilities, explicitly_cache_safe)
}

fn runtime_identity_hash(identity: &ProviderExecutionIdentity) -> Option<String> {
    if identity.plugin_artifact_hash.is_none()
        && identity.policy_fingerprint.is_none()
        && identity.runner_fingerprint.is_none()
        && identity.runtime_budget_identity.is_none()
        && identity.adapter_fingerprint.is_none()
    {
        return None;
    }
    Some(format!(
        "blake3:{}",
        hash_json(&(
            &identity.plugin_artifact_hash,
            &identity.policy_fingerprint,
            &identity.runner_fingerprint,
            &identity.runtime_budget_identity,
            &identity.adapter_fingerprint,
        ))
    ))
}

fn admit_provider_surface_capabilities(
    resolved: &ResolvedProviderTransform,
    policy: &HostPluginPolicy,
    surface_capabilities: &[ProviderCapability],
) -> Result<(), ExecutorError> {
    admit_host_capabilities(HostCapabilityAdmission {
        manifest_capabilities: &resolved.provider.provider.capabilities,
        surface_capabilities,
        request_capabilities: &policy.allowed_capabilities,
        host_policy: policy,
    })
    .map_err(abi_error_to_executor)
}

fn abi_error_to_executor(error: seaglass_registry_model::AbiError) -> ExecutorError {
    ExecutorError::BoundaryViolation(format!(
        "provider ABI boundary rejected request: {}",
        error.message
    ))
}

fn provider_dispatch_to_executor(error: ProviderDispatchError) -> ExecutorError {
    ExecutorError::BoundaryViolation(error.to_string())
}

fn endpoint_cache_key(
    provider: &PluginManifest,
    invocation: &ProviderEndpointInvocation,
) -> String {
    let bytes = serde_json::to_vec(&(
        &provider.provider.name,
        &provider.provider.version,
        &provider.abi_version,
        &invocation.endpoint,
        &invocation.params,
    ))
    .unwrap_or_default();
    blake3::hash(&bytes).to_hex().to_string()
}

fn endpoint_receipt(
    provider: &PluginManifest,
    endpoint: &EndpointMetadata,
    invocation: &ProviderEndpointInvocation,
    mode: ExecutionMode,
    cache_decision: CacheDecision,
) -> ExecutionReceipt {
    let capabilities = stable_capabilities(&endpoint.capabilities);
    ExecutionReceipt {
        provider: provider.provider.name.clone(),
        provider_version: provider.provider.version.clone(),
        abi_version: provider.abi_version.clone(),
        operation: endpoint.name.clone(),
        mode,
        product_kind: Some(product_kind_for_endpoint(
            provider,
            &capabilities,
            endpoint.mode,
        )),
        artifact_fingerprint: None,
        manifest_fingerprint: Some(manifest_fingerprint(provider)),
        policy_fingerprint: None,
        runtime_budget_identity: None,
        adapter_fingerprint: Some(adapter_fingerprint(provider)),
        params_hash: hash_json(&invocation.params),
        input_schema_hash: None,
        input_data_hash: None,
        plan_hash: None,
        runner_hash: None,
        output_schema_hash: None,
        output_data_hash: None,
        capabilities_used: capabilities.clone(),
        cache_decision,
        cache_denial_reason: cache_denial_reason(&capabilities, cache_decision),
        endpoint_ref: Some(format!("{}/{}", invocation.provider, invocation.endpoint)),
        credential_ref_hash: None,
        idempotency_key: None,
        transaction_ref: None,
        status: ExecutionReceiptStatus::Succeeded,
        diagnostics: Vec::new(),
        provenance_edges: Vec::new(),
    }
}

fn stable_capabilities(capabilities: &[ProviderCapability]) -> Vec<ProviderCapability> {
    let mut stable = capabilities.to_vec();
    stable.sort();
    stable.dedup();
    stable
}

fn product_kind_for_operation(
    provider: &PluginManifest,
    capabilities: &[ProviderCapability],
) -> ProductKind {
    let facts = ExtensionSurfaceFacts {
        adapter: provider.provider.adapter,
        provider_capabilities: provider.provider.capabilities.clone(),
        operation_capabilities: capabilities.to_vec(),
        endpoint_mode: None,
        steel_policy: BuiltInSteelEvaluatorPolicy::Reject,
    };
    classify_extension_surface(&facts)
}

fn product_kind_for_endpoint(
    provider: &PluginManifest,
    capabilities: &[ProviderCapability],
    endpoint_mode: EndpointMode,
) -> ProductKind {
    let facts = ExtensionSurfaceFacts {
        adapter: provider.provider.adapter,
        provider_capabilities: provider.provider.capabilities.clone(),
        operation_capabilities: capabilities.to_vec(),
        endpoint_mode: Some(endpoint_mode),
        steel_policy: BuiltInSteelEvaluatorPolicy::Reject,
    };
    classify_extension_surface(&facts)
}

fn cache_denial_reason(
    capabilities: &[ProviderCapability],
    cache_decision: CacheDecision,
) -> Option<CacheDenialReason> {
    if cache_decision != CacheDecision::NotEligible {
        return None;
    }
    evaluate_cache_eligibility(capabilities, false).denial_reason
}

fn manifest_fingerprint(provider: &PluginManifest) -> String {
    prefixed_hash_json(provider)
}

fn adapter_fingerprint(provider: &PluginManifest) -> String {
    prefixed_hash_json(&provider.provider.adapter)
}

fn prefixed_hash_json<T: serde::Serialize>(value: &T) -> String {
    format!("blake3:{}", hash_json(value))
}

fn hash_json<T: serde::Serialize>(value: &T) -> String {
    let bytes = serde_json::to_vec(value).unwrap_or_default();
    blake3::hash(&bytes).to_hex().to_string()
}
