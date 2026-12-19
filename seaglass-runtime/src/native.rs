//! Native process-port session helpers for interactive and embedded runtime hosts.
//!
//! Wraps `seaglass_plugin_host::multi_process_port::MultiProcessPortHost` with
//! `persistent_ndjson` as the default interactive session mode so Studio, Agent,
//! and embedded callers can run hot persistent process-port evaluations without
//! going through the headless CLI.

/// Live handle to one or more authorized out-of-process provider ports.
#[derive(Debug, Clone)]
pub struct ProcessPortSession {
    host: std::sync::Arc<seaglass_plugin_host::multi_process_port::MultiProcessPortHost>,
}

impl ProcessPortSession {
    /// Return the validated manifests of all attached process ports in deterministic provider order.
    pub fn manifests(&self) -> Vec<&seaglass_registry_model::PluginManifest> {
        self.host.manifests()
    }

    /// Return the deterministic provider names registered in this session.
    pub fn provider_names(&self) -> Vec<String> {
        self.host
            .manifests()
            .into_iter()
            .map(|manifest| manifest.provider.name.clone())
            .collect()
    }

    /// Return the number of attached providers in this session.
    pub fn provider_count(&self) -> u32 {
        match u32::try_from(self.host.manifests().len()) {
            Ok(count) => count,
            Err(_) => u32::MAX,
        }
    }

    /// Convert this live process-port session into a caller-owned `ProviderHostCapability`
    /// suitable for `ExecutionOptions::provider_host`.
    pub fn capability(&self) -> seaglass_registry_model::ProviderHostCapability {
        seaglass_registry_model::ProviderHostCapability(std::sync::Arc::clone(&self.host)
            as std::sync::Arc<dyn seaglass_registry_model::ProviderEndpointHost>)
    }
}

/// Validate and canonicalize process-port host config paths against explicit host authority.
///
/// Fails closed if no host-authorized roots/files were granted, if any requested path cannot
/// be canonicalized to a regular file, if a path escapes the authorized roots, or if
/// duplicate canonical paths are supplied.
pub fn canonicalize_authorized_config_paths(
    requested_paths: &[std::path::PathBuf],
    authorized_roots: &[std::path::PathBuf],
    authorized_files: &[std::path::PathBuf],
) -> Result<Vec<std::path::PathBuf>, seaglass_registry_model::ProviderHostError> {
    if requested_paths.is_empty() {
        return Err(seaglass_registry_model::ProviderHostError::Configuration(
            "at least one process-port host config file is required".to_string(),
        ));
    }
    if authorized_roots.is_empty() && authorized_files.is_empty() {
        return Err(
            seaglass_registry_model::ProviderHostError::BoundaryViolation(
                "host has not authorized dynamic process-port attachment".to_string(),
            ),
        );
    }
    debug_assert!(!requested_paths.is_empty());
    debug_assert!(!authorized_roots.is_empty() || !authorized_files.is_empty());
    let canonical_roots = canonicalize_authorized_roots(authorized_roots)?;
    let canonical_files = canonicalize_authorized_files(authorized_files)?;
    let mut resolved = Vec::with_capacity(requested_paths.len());
    for path in requested_paths {
        let canonical = canonicalize_regular_config_file(path.as_path())?;
        let is_allowed = canonical_roots
            .iter()
            .any(|root| canonical.starts_with(root))
            || canonical_files.iter().any(|allowed| allowed == &canonical);
        if !is_allowed {
            return Err(
                seaglass_registry_model::ProviderHostError::BoundaryViolation(
                    "process-port host config path is outside host-authorized roots".to_string(),
                ),
            );
        }
        if resolved.contains(&canonical) {
            return Err(seaglass_registry_model::ProviderHostError::Configuration(
                "duplicate process-port host config path".to_string(),
            ));
        }
        resolved.push(canonical);
    }
    Ok(resolved)
}

/// Validate canonical paths against explicit host authority, then decode and handshake them
/// with `persistent_ndjson` as the default interactive session mode.
pub fn attach_authorized_process_ports_from_files(
    requested_paths: &[std::path::PathBuf],
    authorized_roots: &[std::path::PathBuf],
    authorized_files: &[std::path::PathBuf],
) -> Result<ProcessPortSession, seaglass_registry_model::ProviderHostError> {
    let canonical_paths =
        canonicalize_authorized_config_paths(requested_paths, authorized_roots, authorized_files)?;
    debug_assert_eq!(canonical_paths.len(), requested_paths.len());
    debug_assert!(!canonical_paths.is_empty());
    attach_process_ports_from_files(canonical_paths.as_slice())
}

/// Handshake one or more process-port host configs for interactive runtime sessions.
///
/// Any config whose `session_mode` is `None` defaults to `ProcessPortSessionMode::PersistentNdjson`
/// so repeated live evaluations reuse warm out-of-process workers.
pub fn attach_process_ports_from_configs(
    configs: Vec<seaglass_registry_model::ProcessPortHostConfig>,
) -> Result<ProcessPortSession, seaglass_registry_model::ProviderHostError> {
    let interactive_configs: Vec<seaglass_registry_model::ProcessPortHostConfig> = configs
        .into_iter()
        .map(|mut config| {
            if config.session_mode.is_none() {
                config.session_mode =
                    Some(seaglass_registry_model::ProcessPortSessionMode::PersistentNdjson);
            }
            config
        })
        .collect();
    let host = seaglass_plugin_host::multi_process_port::MultiProcessPortHost::from_configs(
        interactive_configs,
    )?;
    Ok(ProcessPortSession {
        host: std::sync::Arc::new(host),
    })
}

/// Load, decode, and handshake one or more process-port host config JSON files for
/// interactive runtime sessions (defaulting unset `session_mode` to `persistent_ndjson`).
pub fn attach_process_ports_from_files(
    paths: &[std::path::PathBuf],
) -> Result<ProcessPortSession, seaglass_registry_model::ProviderHostError> {
    if paths.is_empty() {
        return Err(seaglass_registry_model::ProviderHostError::Configuration(
            "at least one process-port host config file is required".to_string(),
        ));
    }
    debug_assert!(!paths.is_empty());
    let configs = paths
        .iter()
        .map(|path| load_process_port_config_file(path.as_path()))
        .collect::<Result<Vec<_>, _>>()?;
    debug_assert_eq!(configs.len(), paths.len());
    attach_process_ports_from_configs(configs)
}

pub(crate) fn canonicalize_authorized_roots(
    roots: &[std::path::PathBuf],
) -> Result<Vec<std::path::PathBuf>, seaglass_registry_model::ProviderHostError> {
    let mut canonical = Vec::with_capacity(roots.len());
    for root in roots {
        let resolved = std::fs::canonicalize(root).map_err(|_| {
            seaglass_registry_model::ProviderHostError::Configuration(
                "host-authorized process-port root directory could not be resolved".to_string(),
            )
        })?;
        if !resolved.is_dir() {
            return Err(seaglass_registry_model::ProviderHostError::Configuration(
                "host-authorized process-port root must be a directory".to_string(),
            ));
        }
        canonical.push(resolved);
    }
    Ok(canonical)
}

fn canonicalize_authorized_files(
    files: &[std::path::PathBuf],
) -> Result<Vec<std::path::PathBuf>, seaglass_registry_model::ProviderHostError> {
    let mut canonical = Vec::with_capacity(files.len());
    for file in files {
        canonical.push(canonicalize_regular_config_file(file.as_path())?);
    }
    Ok(canonical)
}

pub(crate) fn canonicalize_regular_config_file(
    path: &std::path::Path,
) -> Result<std::path::PathBuf, seaglass_registry_model::ProviderHostError> {
    let resolved = std::fs::canonicalize(path).map_err(|_| {
        seaglass_registry_model::ProviderHostError::Configuration(
            "process-port host config file could not be resolved".to_string(),
        )
    })?;
    if !resolved.is_file() {
        return Err(seaglass_registry_model::ProviderHostError::Configuration(
            "process-port host config path must be a regular file".to_string(),
        ));
    }
    Ok(resolved)
}

/// Decode one host-authorized process-port config file (`.json` or `.ncl`).
pub fn decode_process_port_config_file(
    path: &std::path::Path,
) -> Result<
    seaglass_registry_model::ProcessPortHostConfig,
    seaglass_registry_model::ProviderHostError,
> {
    load_process_port_config_file(path)
}

pub(crate) fn load_process_port_config_file(
    path: &std::path::Path,
) -> Result<
    seaglass_registry_model::ProcessPortHostConfig,
    seaglass_registry_model::ProviderHostError,
> {
    let canonical = canonicalize_regular_config_file(path)?;
    debug_assert!(canonical.is_file());
    let is_nickel = canonical
        .extension()
        .and_then(std::ffi::OsStr::to_str)
        .is_some_and(|ext| ext.eq_ignore_ascii_case("ncl"));
    let bytes = if is_nickel {
        seaglass_pipeline::validation::evaluate_nickel_descriptor_to_json_bytes(&canonical)
            .map_err(|error| {
                seaglass_registry_model::ProviderHostError::Configuration(format!(
                    "failed to evaluate Nickel process-port descriptor: {error}"
                ))
            })?
    } else {
        std::fs::read(&canonical).map_err(|_| {
            seaglass_registry_model::ProviderHostError::Configuration(
                "process-port host config file could not be read".to_string(),
            )
        })?
    };
    debug_assert!(!bytes.is_empty());
    seaglass_registry_model::decode_process_port_host_config_json(&bytes)
        .map_err(|error| seaglass_registry_model::ProviderHostError::Configuration(error.message))
}
