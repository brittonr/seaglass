//! Extism/WASM provider adapter.

use serde::de::DeserializeOwned;

use seaglass_transform_registry::*;

/// Minimal host seam used by the Extism/WASM provider adapter.
pub trait ExtismPluginHost {
    /// Call an exported plugin function with a serialized JSON ABI payload.
    fn call(&mut self, function: &str, input: &[u8]) -> Result<Vec<u8>, String>;
}

/// Bounded Extism/WASM provider adapter.
#[derive(Debug, Clone)]
pub struct ExtismWasmProviderAdapter<H> {
    pub(crate) host: H,
    limits: AbiLimits,
    allowed_capabilities: Vec<ProviderCapability>,
}

impl<H> ExtismWasmProviderAdapter<H>
where
    H: ExtismPluginHost,
{
    /// Create an adapter over an already-configured Extism host/plugin instance.
    pub const fn new(
        host: H,
        limits: AbiLimits,
        allowed_capabilities: Vec<ProviderCapability>,
    ) -> Self {
        Self {
            host,
            limits,
            allowed_capabilities,
        }
    }

    /// Return configured ABI limits.
    pub const fn limits(&self) -> AbiLimits {
        self.limits
    }

    /// Return host policy capabilities allowed for this plugin instance.
    pub fn allowed_capabilities(&self) -> &[ProviderCapability] {
        &self.allowed_capabilities
    }

    /// Borrow the configured host for shell-level diagnostics and tests.
    pub const fn host(&self) -> &H {
        &self.host
    }

    /// Load and validate plugin metadata from the WASM export.
    pub fn load_manifest(&mut self) -> RegistryResult<PluginManifest> {
        let manifest: PluginManifest = self.call_json("metadata", &())?;
        ensure_extism_manifest(&manifest, self.limits, &self.allowed_capabilities)?;
        Ok(manifest)
    }

    /// Ask the plugin to validate parameters under host-owned policy.
    pub fn validate_args(&mut self, request: &ValidateRequest) -> RegistryResult<ValidateResponse> {
        validate_capabilities(&request.allowed_capabilities, &self.allowed_capabilities)
            .map_err(|error| invalid_abi_payload("validate", error))?;
        let response: ValidateResponse = self.call_json("validate", request)?;
        validate_capabilities(
            &response.requested_capabilities,
            &request.allowed_capabilities,
        )
        .map_err(|error| invalid_abi_payload("validate", error))?;
        Ok(response)
    }

    /// Ask the plugin for a declarative transform plan and validate the returned bounds.
    pub fn plan(&mut self, request: &PlanRequest) -> RegistryResult<PlanResponse> {
        validate_capabilities(&request.allowed_capabilities, &self.allowed_capabilities)
            .map_err(|error| invalid_abi_payload("plan", error))?;
        let response: PlanResponse = self.call_json("plan", request)?;
        if let Some(plan) = &response.plan {
            validate_transform_plan(plan, request.limits)
                .map_err(|error| invalid_abi_payload("plan", error))?;
            validate_capabilities(&plan.required_capabilities, &request.allowed_capabilities)
                .map_err(|error| invalid_abi_payload("plan", error))?;
        }
        Ok(response)
    }

    /// Run a bounded materialized plugin path only when policy explicitly allows it.
    pub fn run(&mut self, request: &RunRequest) -> RegistryResult<RunResponse> {
        ensure_materialized_run_allowed(&request.allowed_capabilities, &self.allowed_capabilities)?;
        validate_data_plane_payload(&request.input, request.limits)
            .map_err(|error| invalid_abi_payload("run", error))?;
        let response: RunResponse = self.call_json("run", request)?;
        validate_data_plane_payload(&response.output, request.limits)
            .map_err(|error| invalid_abi_payload("run", error))?;
        validate_capabilities(
            &response.receipt.capabilities_used,
            &request.allowed_capabilities,
        )
        .map_err(|error| invalid_abi_payload("run", error))?;
        Ok(response)
    }

    /// Read from a bounded source endpoint only when source policy explicitly allows it.
    pub fn source(&mut self, request: &SourceRequest) -> RegistryResult<SourceResponse> {
        ensure_endpoint_call_allowed(
            "source",
            ProviderCapability::SourceRead,
            &request.allowed_capabilities,
            &self.allowed_capabilities,
        )?;
        let response: SourceResponse = self.call_json("source", request)?;
        validate_data_plane_payload(&response.output, request.limits)
            .map_err(|error| invalid_abi_payload("source", error))?;
        validate_endpoint_receipt(
            "source",
            &response.receipt,
            ExecutionMode::SourceRead,
            &request.allowed_capabilities,
        )?;
        Ok(response)
    }

    /// Write to a bounded sink endpoint only when sink policy explicitly allows it.
    pub fn sink(&mut self, request: &SinkRequest) -> RegistryResult<SinkResponse> {
        ensure_endpoint_call_allowed(
            "sink",
            ProviderCapability::SinkWrite,
            &request.allowed_capabilities,
            &self.allowed_capabilities,
        )?;
        validate_data_plane_payload(&request.input, request.limits)
            .map_err(|error| invalid_abi_payload("sink", error))?;
        let response: SinkResponse = self.call_json("sink", request)?;
        validate_endpoint_receipt(
            "sink",
            &response.receipt,
            ExecutionMode::SinkWrite,
            &request.allowed_capabilities,
        )?;
        Ok(response)
    }

    fn call_json<Request, Response>(
        &mut self,
        function: &str,
        request: &Request,
    ) -> RegistryResult<Response>
    where
        Request: serde::Serialize,
        Response: DeserializeOwned,
    {
        let input = serde_json::to_vec(request).map_err(|error| {
            TransformRegistryError::ExtismInvalidPayload {
                function: function.to_string(),
                reason: error.to_string(),
            }
        })?;
        let output = self.host.call(function, &input).map_err(|reason| {
            TransformRegistryError::ExtismAdapterFailed {
                function: function.to_string(),
                reason,
            }
        })?;
        serde_json::from_slice(&output).map_err(|error| {
            TransformRegistryError::ExtismInvalidPayload {
                function: function.to_string(),
                reason: error.to_string(),
            }
        })
    }
}

impl<H> ProviderEndpointManifest for ExtismWasmProviderAdapter<H>
where
    H: ExtismPluginHost,
{
    fn endpoint_manifest(&mut self) -> RegistryResult<PluginManifest> {
        self.load_manifest()
    }
}

impl<H> ProviderSourceEndpoint for ExtismWasmProviderAdapter<H>
where
    H: ExtismPluginHost,
{
    fn dispatch_source_endpoint(
        &mut self,
        request: &SourceRequest,
    ) -> RegistryResult<SourceResponse> {
        ExtismWasmProviderAdapter::source(self, request)
    }
}

impl<H> ProviderSinkEndpoint for ExtismWasmProviderAdapter<H>
where
    H: ExtismPluginHost,
{
    fn dispatch_sink_endpoint(&mut self, request: &SinkRequest) -> RegistryResult<SinkResponse> {
        ExtismWasmProviderAdapter::sink(self, request)
    }
}

impl<H> ProviderEndpointPolicyAccess for ExtismWasmProviderAdapter<H> {
    fn endpoint_limits(&self) -> AbiLimits {
        self.limits
    }

    fn endpoint_allowed_capabilities(&self) -> &[ProviderCapability] {
        &self.allowed_capabilities
    }
}

fn ensure_extism_manifest(
    manifest: &PluginManifest,
    limits: AbiLimits,
    allowed_capabilities: &[ProviderCapability],
) -> RegistryResult<()> {
    validate_plugin_manifest(manifest, limits)
        .map_err(|error| invalid_abi_payload("metadata", error))?;
    if manifest.provider.adapter != ProviderAdapterKind::ExtismWasm {
        return Err(TransformRegistryError::ExtismAdapterKindMismatch {
            adapter: format!("{:?}", manifest.provider.adapter),
        });
    }
    validate_capabilities(&manifest.provider.capabilities, allowed_capabilities)
        .map_err(|error| invalid_abi_payload("metadata", error))?;
    Ok(())
}

fn ensure_materialized_run_allowed(
    request_allowed: &[ProviderCapability],
    host_allowed: &[ProviderCapability],
) -> RegistryResult<()> {
    if !request_allowed.contains(&ProviderCapability::MaterializedRun) {
        return Err(TransformRegistryError::ExtismRunDenied {
            reason: "request policy does not allow materialized_run".to_string(),
        });
    }
    if !host_allowed.contains(&ProviderCapability::MaterializedRun) {
        return Err(TransformRegistryError::ExtismRunDenied {
            reason: "adapter policy does not allow materialized_run".to_string(),
        });
    }
    validate_capabilities(request_allowed, host_allowed)
        .map_err(|error| invalid_abi_payload("run", error))
}

fn ensure_endpoint_call_allowed(
    function: &str,
    required_capability: ProviderCapability,
    request_allowed: &[ProviderCapability],
    host_allowed: &[ProviderCapability],
) -> RegistryResult<()> {
    if !request_allowed.contains(&required_capability) {
        return Err(TransformRegistryError::ExtismEndpointDenied {
            function: function.to_string(),
            reason: format!("request policy does not allow {required_capability:?}"),
        });
    }
    if !host_allowed.contains(&required_capability) {
        return Err(TransformRegistryError::ExtismEndpointDenied {
            function: function.to_string(),
            reason: format!("adapter policy does not allow {required_capability:?}"),
        });
    }
    validate_capabilities(request_allowed, host_allowed)
        .map_err(|error| invalid_abi_payload(function, error))
}

fn validate_endpoint_receipt(
    function: &str,
    receipt: &ExecutionReceipt,
    expected_mode: ExecutionMode,
    request_allowed: &[ProviderCapability],
) -> RegistryResult<()> {
    if receipt.mode != expected_mode {
        return Err(TransformRegistryError::ExtismInvalidPayload {
            function: function.to_string(),
            reason: format!(
                "receipt mode {:?} does not match expected {:?}",
                receipt.mode, expected_mode
            ),
        });
    }
    validate_capabilities(&receipt.capabilities_used, request_allowed)
        .map_err(|error| invalid_abi_payload(function, error))
}

fn invalid_abi_payload(function: &str, error: AbiError) -> TransformRegistryError {
    TransformRegistryError::ExtismInvalidPayload {
        function: function.to_string(),
        reason: error.message,
    }
}
