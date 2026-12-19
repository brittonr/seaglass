//! Handshake and manifest admission helpers for `ProcessPortHost`.

const DEFAULT_MAX_NAME_BYTES: u32 = 128;
const DEFAULT_MAX_PARAMETERS: u32 = 32;
const DEFAULT_MAX_PLAN_DEPTH: u32 = 32;
const DEFAULT_MAX_PLAN_STEPS: u32 = 256;
const DEFAULT_MAX_ENDPOINT_BYTES: u32 = 512;

pub(crate) struct ExchangeTarget<'a> {
    pub(crate) executable: &'a std::path::Path,
    pub(crate) args: &'a [String],
    pub(crate) timeout: std::time::Duration,
    pub(crate) max_response_bytes_u64: u64,
    pub(crate) max_response_bytes: usize,
    pub(crate) session_mode: seaglass_registry_model::ProcessPortSessionMode,
    pub(crate) sandbox: seaglass_registry_model::ProcessPortSandboxPolicy,
    pub(crate) handoff_dir: Option<&'a std::path::Path>,
    pub(crate) executable_blake3: Option<&'a str>,
}

pub(crate) fn resolve_executable(
    raw_path: &str,
) -> Result<std::path::PathBuf, seaglass_registry_model::ProviderHostError> {
    let executable = std::fs::canonicalize(raw_path).map_err(|_| {
        seaglass_registry_model::ProviderHostError::Configuration(
            "process-port executable does not exist or cannot be resolved".to_string(),
        )
    })?;
    if !executable.is_file() {
        return Err(seaglass_registry_model::ProviderHostError::Configuration(
            "process-port executable must be a regular file".to_string(),
        ));
    }
    Ok(executable)
}

pub(crate) const fn host_abi_limits(
    config: &seaglass_registry_model::ProcessPortHostConfig,
) -> seaglass_registry_model::AbiLimits {
    seaglass_registry_model::AbiLimits {
        max_name_bytes: DEFAULT_MAX_NAME_BYTES,
        max_parameters: DEFAULT_MAX_PARAMETERS,
        max_plan_depth: DEFAULT_MAX_PLAN_DEPTH,
        max_plan_steps: DEFAULT_MAX_PLAN_STEPS,
        max_payload_bytes: config.max_payload_bytes,
        max_rows: config.max_rows,
        max_endpoint_bytes: DEFAULT_MAX_ENDPOINT_BYTES,
    }
}

pub(crate) fn perform_manifest_exchange(
    target: &ExchangeTarget<'_>,
) -> Result<
    (
        seaglass_registry_model::PluginManifest,
        Option<super::channel::PersistentProcessPort>,
    ),
    seaglass_registry_model::ProviderHostError,
> {
    debug_assert!(!target.timeout.is_zero());
    let manifest_request = seaglass_registry_model::ProcessPortRequest::Manifest {
        protocol_version: seaglass_registry_model::PROCESS_PORT_PROTOCOL_VERSION.to_string(),
    };
    let (response, persistent_session) = match target.session_mode {
        seaglass_registry_model::ProcessPortSessionMode::SingleShot => {
            let single = super::spawn::SingleShotTarget {
                executable: target.executable,
                args: target.args,
                timeout: target.timeout,
                max_response_bytes_u64: target.max_response_bytes_u64,
                max_response_bytes: target.max_response_bytes,
                sandbox: target.sandbox,
                handoff_dir: target.handoff_dir,
                inherited_fd: None,
                executable_blake3: target.executable_blake3,
            };
            let response = super::spawn::invoke_once(&single, &manifest_request)
                .map_err(seaglass_registry_model::ProviderHostError::Configuration)?;
            (response, None)
        }
        seaglass_registry_model::ProcessPortSessionMode::PersistentNdjson => {
            let spawn_spec = super::framing::PersistentSpawnSpec {
                executable: target.executable,
                args: target.args,
                sandbox: target.sandbox,
                handoff_dir: target.handoff_dir,
                executable_blake3: target.executable_blake3,
            };
            let mut session = super::channel::PersistentProcessPort::spawn_attested(
                &spawn_spec,
                target.max_response_bytes_u64,
            )
            .map_err(seaglass_registry_model::ProviderHostError::Configuration)?;
            let response = session
                .call(&manifest_request, target.timeout)
                .map_err(seaglass_registry_model::ProviderHostError::Configuration)?;
            (response, Some(session))
        }
    };
    let manifest = match response {
        seaglass_registry_model::ProcessPortResponse::Manifest { manifest, .. } => manifest,
        seaglass_registry_model::ProcessPortResponse::Error { message, .. } => {
            return Err(seaglass_registry_model::ProviderHostError::Configuration(
                format!("process-port manifest handshake rejected: {message}"),
            ));
        }
        seaglass_registry_model::ProcessPortResponse::PlanSink { .. }
        | seaglass_registry_model::ProcessPortResponse::InvokeSink { .. }
        | seaglass_registry_model::ProcessPortResponse::InvokeSinkBatch { .. }
        | seaglass_registry_model::ProcessPortResponse::InvokeSource { .. }
        | seaglass_registry_model::ProcessPortResponse::InvokeSourceNext { .. }
        | seaglass_registry_model::ProcessPortResponse::InvokeTransform { .. }
        | seaglass_registry_model::ProcessPortResponse::InvokeTransformBatch { .. } => {
            return Err(
                seaglass_registry_model::ProviderHostError::BoundaryViolation(
                    "process-port returned unexpected response to manifest request".to_string(),
                ),
            );
        }
    };
    debug_assert!(!manifest.provider.name.is_empty());
    Ok((manifest, persistent_session))
}

pub(crate) fn validate_manifest(
    manifest: &seaglass_registry_model::PluginManifest,
    limits: seaglass_registry_model::AbiLimits,
) -> Result<(), seaglass_registry_model::ProviderHostError> {
    debug_assert!(limits.max_name_bytes > 0);
    seaglass_registry_model::validate_plugin_manifest(manifest, limits).map_err(|error| {
        seaglass_registry_model::ProviderHostError::BoundaryViolation(error.message)
    })?;
    if manifest.provider.adapter != seaglass_registry_model::ProviderAdapterKind::Process {
        return Err(
            seaglass_registry_model::ProviderHostError::BoundaryViolation(
                "process-port manifest adapter must be process".to_string(),
            ),
        );
    }
    if !manifest
        .provider
        .capabilities
        .contains(&seaglass_registry_model::ProviderCapability::ProcessSpawn)
    {
        return Err(
            seaglass_registry_model::ProviderHostError::BoundaryViolation(
                "process-port manifest must declare process_spawn capability".to_string(),
            ),
        );
    }
    debug_assert_eq!(
        manifest.provider.adapter,
        seaglass_registry_model::ProviderAdapterKind::Process
    );
    Ok(())
}

pub(crate) fn compute_authority_handle(
    executable: &std::path::Path,
    manifest: &seaglass_registry_model::PluginManifest,
) -> String {
    let authority_material = format!(
        "{}:{}:{}",
        executable.display(),
        manifest.provider.name,
        manifest.provider.version
    );
    format!(
        "redacted:ProcessPort:{}",
        seaglass_registry_model::process_port_blake3_hex(authority_material.as_bytes())
    )
}
