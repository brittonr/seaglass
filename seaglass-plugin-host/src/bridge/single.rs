//! Bounded, fail-closed out-of-process provider host (`seaglass.process-port.v1`).
//!
//! Spawns a host-authorized executable with `env_clear()`, framed single-shot or persistent
//! NDJSON over stdin/stdout, strict response byte limits, and enforced wall-clock deadlines.
//! Durable pipeline specs never supply the executable or its arguments.

/// Host-authorized out-of-process provider implementing `ProviderEndpointHost`.
#[derive(Debug)]
pub struct ProcessPortHost {
    pub(crate) executable: std::path::PathBuf,
    pub(crate) args: Vec<String>,
    pub(crate) timeout_ms: u64,
    pub(crate) timeout: std::time::Duration,
    pub(crate) max_response_bytes_u64: u64,
    pub(crate) max_response_bytes: usize,
    pub(crate) handoff_dir: Option<std::path::PathBuf>,
    pub(crate) inline_payload_threshold_bytes: u64,
    pub(crate) policy: seaglass_registry_model::ProviderEndpointPolicy,
    pub(crate) host_policy: seaglass_registry_model::HostPluginPolicy,
    pub(crate) manifest: seaglass_registry_model::PluginManifest,
    pub(crate) authority_handle: String,
    pub(crate) session_mode: seaglass_registry_model::ProcessPortSessionMode,
    pub(crate) sandbox: seaglass_registry_model::ProcessPortSandboxPolicy,
    pub(crate) preferred_format: seaglass_registry_model::DataPlaneFormat,
    pub(crate) handoff_transport: seaglass_registry_model::ProcessPortHandoffTransport,
    pub(crate) executable_blake3: Option<String>,
    pub(crate) resilience: super::recovery::ProcessPortResiliencePolicy,
    pub(crate) session: std::sync::Mutex<super::recovery::ResilientSessionState>,
}

impl ProcessPortHost {
    /// Load, validate, and handshake a host-supplied process-port configuration JSON file.
    pub fn from_config_file(
        path: &std::path::Path,
    ) -> Result<Self, seaglass_registry_model::ProviderHostError> {
        let bytes = std::fs::read(path).map_err(|_| {
            seaglass_registry_model::ProviderHostError::Configuration(
                "process-port host config file could not be read".to_string(),
            )
        })?;
        let config = seaglass_registry_model::decode_process_port_host_config_json(&bytes)
            .map_err(|error| {
                seaglass_registry_model::ProviderHostError::Configuration(error.message)
            })?;
        Self::from_config(config)
    }

    /// Validate a host configuration, perform the initial `Manifest` handshake, and lock capabilities.
    pub fn from_config(
        config: seaglass_registry_model::ProcessPortHostConfig,
    ) -> Result<Self, seaglass_registry_model::ProviderHostError> {
        Self::from_config_with_resilience(
            config,
            super::recovery::ProcessPortResiliencePolicy::fail_closed(),
        )
    }

    /// Validate a host configuration with an explicit crash-respawn and circuit-breaker policy.
    pub fn from_config_with_resilience(
        config: seaglass_registry_model::ProcessPortHostConfig,
        resilience: super::recovery::ProcessPortResiliencePolicy,
    ) -> Result<Self, seaglass_registry_model::ProviderHostError> {
        seaglass_registry_model::validate_process_port_host_config(&config).map_err(|error| {
            seaglass_registry_model::ProviderHostError::Configuration(error.message)
        })?;
        let executable = super::handshake::resolve_executable(&config.executable)?;
        let max_response_bytes = usize::try_from(config.max_response_bytes).map_err(|_| {
            seaglass_registry_model::ProviderHostError::Configuration(
                "process-port max_response_bytes exceeds host address space".to_string(),
            )
        })?;
        debug_assert!(max_response_bytes > 0);
        let limits = super::handshake::host_abi_limits(&config);
        let timeout_ms = config.timeout_ms;
        let timeout = std::time::Duration::from_millis(timeout_ms);
        let session_mode = config.effective_session_mode();
        let sandbox = config.effective_sandbox();
        let preferred_format = config.effective_preferred_format();
        let handoff_transport = config.effective_handoff_transport();
        if handoff_transport == seaglass_registry_model::ProcessPortHandoffTransport::MemfdSealed
            && !super::memfd::is_supported_platform()
        {
            return Err(seaglass_registry_model::ProviderHostError::Configuration(
                "process-port memfd_sealed handoff transport requires Linux".to_string(),
            ));
        }
        let inline_payload_threshold_bytes = config.effective_inline_payload_threshold_bytes();
        let handoff_dir = config.handoff_dir.map(std::path::PathBuf::from);
        let target = super::handshake::ExchangeTarget {
            executable: &executable,
            args: &config.args,
            timeout,
            max_response_bytes_u64: config.max_response_bytes,
            max_response_bytes,
            session_mode,
            sandbox,
            handoff_dir: handoff_dir.as_deref(),
            executable_blake3: config.executable_blake3.as_deref(),
        };
        let (manifest, persistent_session) = super::handshake::perform_manifest_exchange(&target)?;
        super::handshake::validate_manifest(&manifest, limits)?;

        let mut host_policy = seaglass_registry_model::HostPluginPolicy::declarative_only(limits);
        host_policy.allowed_capabilities = config.allowed_capabilities.clone();
        let authority_handle = super::handshake::compute_authority_handle(&executable, &manifest);
        let policy = seaglass_registry_model::ProviderEndpointPolicy::new(
            limits,
            config.allowed_capabilities,
        );
        debug_assert!(!authority_handle.is_empty());
        Ok(Self {
            executable,
            args: config.args,
            timeout_ms,
            timeout,
            max_response_bytes_u64: config.max_response_bytes,
            max_response_bytes,
            handoff_dir,
            inline_payload_threshold_bytes,
            policy,
            host_policy,
            manifest,
            authority_handle,
            session_mode,
            sandbox,
            preferred_format,
            handoff_transport,
            executable_blake3: config.executable_blake3,
            resilience,
            session: std::sync::Mutex::new(super::recovery::ResilientSessionState::new(
                persistent_session,
            )),
        })
    }

    /// Attach or override the crash-respawn and circuit-breaker policy for this host.
    pub const fn with_resilience_policy(
        mut self,
        resilience: super::recovery::ProcessPortResiliencePolicy,
    ) -> Self {
        self.resilience = resilience;
        self
    }

    /// Return the configured crash-respawn and circuit-breaker policy for this host.
    pub const fn resilience_policy(&self) -> super::recovery::ProcessPortResiliencePolicy {
        self.resilience
    }

    /// Return a snapshot of runtime restart and circuit-breaker counters for this host.
    pub fn resilience_metrics(&self) -> super::recovery::ProcessPortResilienceMetrics {
        self.session.lock().map(|guard| guard.metrics()).unwrap_or(
            super::recovery::ProcessPortResilienceMetrics {
                total_restarts: 0,
                consecutive_failures: 0,
                circuit_open: true,
            },
        )
    }

    /// Return the validated manifest obtained during handshake.
    pub const fn manifest(&self) -> &seaglass_registry_model::PluginManifest {
        &self.manifest
    }

    /// Return the redacted authority handle bound to this process port.
    pub fn authority_handle(&self) -> &str {
        &self.authority_handle
    }

    /// Return the configured preferred data-plane wire format for this port.
    pub const fn preferred_format(&self) -> seaglass_registry_model::DataPlaneFormat {
        self.preferred_format
    }

    /// Return the configured OS sandbox policy for this port.
    pub const fn sandbox_policy(&self) -> seaglass_registry_model::ProcessPortSandboxPolicy {
        self.sandbox
    }

    /// Return the configured out-of-band handoff transport for this port.
    pub const fn handoff_transport(&self) -> seaglass_registry_model::ProcessPortHandoffTransport {
        self.handoff_transport
    }

    /// Return the pinned lowercase BLAKE3 executable digest configured for this port, if any.
    pub fn executable_blake3(&self) -> Option<&str> {
        self.executable_blake3.as_deref()
    }

    pub(crate) fn persistent_child_pid(&self) -> Option<u32> {
        match self.session_mode {
            seaglass_registry_model::ProcessPortSessionMode::SingleShot => None,
            seaglass_registry_model::ProcessPortSessionMode::PersistentNdjson => {
                self.session.lock().ok().and_then(|guard| {
                    guard
                        .session
                        .as_ref()
                        .and_then(super::channel::PersistentProcessPort::child_pid)
                })
            }
        }
    }

    pub(crate) fn call(
        &self,
        request: &seaglass_registry_model::ProcessPortRequest,
    ) -> Result<seaglass_registry_model::ProcessPortResponse, String> {
        self.call_with_inherited_fd(request, None)
    }

    pub(crate) fn call_with_inherited_fd(
        &self,
        request: &seaglass_registry_model::ProcessPortRequest,
        inherited_fd: Option<std::ffi::c_int>,
    ) -> Result<seaglass_registry_model::ProcessPortResponse, String> {
        debug_assert!(self.max_response_bytes > 0);
        match self.session_mode {
            seaglass_registry_model::ProcessPortSessionMode::SingleShot => {
                let target = super::spawn::SingleShotTarget {
                    executable: &self.executable,
                    args: &self.args,
                    timeout: self.timeout,
                    max_response_bytes_u64: self.max_response_bytes_u64,
                    max_response_bytes: self.max_response_bytes,
                    sandbox: self.sandbox,
                    handoff_dir: self.handoff_dir.as_deref(),
                    inherited_fd,
                    executable_blake3: self.executable_blake3.as_deref(),
                };
                super::spawn::invoke_once(&target, request)
            }
            seaglass_registry_model::ProcessPortSessionMode::PersistentNdjson => {
                let mut guard = self
                    .session
                    .lock()
                    .map_err(|_| "persistent process-port session mutex poisoned".to_string())?;
                super::recovery::call_persistent_with_resilience(self, &mut guard, request)
            }
        }
    }

    pub(crate) fn admit_endpoint(
        &self,
        endpoint: &seaglass_registry_model::EndpointMetadata,
        requested_capabilities: &[seaglass_registry_model::ProviderCapability],
    ) -> Result<(), seaglass_registry_model::ProviderHostError> {
        seaglass_registry_model::admit_host_capabilities(
            seaglass_registry_model::HostCapabilityAdmission {
                manifest_capabilities: &self.manifest.provider.capabilities,
                surface_capabilities: &endpoint.capabilities,
                request_capabilities: requested_capabilities,
                host_policy: &self.host_policy,
            },
        )
        .map_err(|error| {
            seaglass_registry_model::ProviderHostError::BoundaryViolation(error.message)
        })
    }

    pub(crate) fn timeout_millis(&self) -> u64 {
        self.timeout_ms.max(1)
    }
}
