pub(super) mod matches;

// --provider-root is the sole authority for this static-native adapter. A
// durable provider endpoint remains only a request, not a filesystem grant.
const PROVIDER_MAX_NAME_BYTES: u32 = 128;
const PROVIDER_MAX_PARAMETERS: u32 = 4;
const PROVIDER_MAX_PLAN_DEPTH: u32 = 32;
const PROVIDER_MAX_PLAN_STEPS: u32 = 256;
const PROVIDER_MAX_ROWS: u64 = 1_000_000;
const PROVIDER_MAX_BYTES: u64 = 64 * 1024 * 1024;
const PROVIDER_MAX_ENDPOINT_BYTES: u32 = 512;
const LOCAL_FILE_REQUIRED_PARAM_COUNT: usize = 2;

type Outcome<T> = crate::cli::errors::Result<T>;
type EndpointResolution = Option<(
    seaglass_registry_model::PluginManifest,
    seaglass_registry_model::EndpointMetadata,
)>;
type DispatchError = seaglass_registry_model::ProviderDispatchError;
type HostError = seaglass_registry_model::ProviderHostError;
type ProviderParams = std::collections::BTreeMap<String, seaglass_registry_model::AbiValue>;

#[derive(Debug)]
pub(super) struct CliLocalProviderHost {
    registry: seaglass_transform_registry::AbiProviderRegistry,
    provider: seaglass_connector_local_file::LocalFileIoProvider,
    root: std::path::PathBuf,
    pub(super) policy: seaglass_registry_model::ProviderEndpointPolicy,
}

impl CliLocalProviderHost {
    pub(super) fn new(root: std::path::PathBuf) -> Outcome<Self> {
        debug_assert!(PROVIDER_MAX_ROWS > 0);
        debug_assert!(PROVIDER_MAX_BYTES > 0);
        let root = std::fs::canonicalize(&root).map_err(|error| {
            crate::cli::errors::Error::InvalidArguments {
                message: format!("--provider-root must be an existing directory: {error}"),
            }
        })?;
        if !root.is_dir() {
            return Err(crate::cli::errors::Error::InvalidArguments {
                message: "--provider-root must be an existing directory".to_string(),
            });
        }
        let limits = seaglass_registry_model::AbiLimits {
            max_name_bytes: PROVIDER_MAX_NAME_BYTES,
            max_parameters: PROVIDER_MAX_PARAMETERS,
            max_plan_depth: PROVIDER_MAX_PLAN_DEPTH,
            max_plan_steps: PROVIDER_MAX_PLAN_STEPS,
            max_payload_bytes: PROVIDER_MAX_BYTES,
            max_rows: PROVIDER_MAX_ROWS,
            max_endpoint_bytes: PROVIDER_MAX_ENDPOINT_BYTES,
        };
        let capabilities = vec![
            seaglass_registry_model::ProviderCapability::SourceRead,
            seaglass_registry_model::ProviderCapability::SinkWrite,
            seaglass_registry_model::ProviderCapability::FilesystemRead,
            seaglass_registry_model::ProviderCapability::FilesystemWrite,
        ];
        let provider = seaglass_connector_local_file::LocalFileIoProvider::new(
            root.clone(),
            limits,
            capabilities.clone(),
        );
        let mut registry = seaglass_transform_registry::AbiProviderRegistry::new();
        registry
            .register_manifest(provider.manifest())
            .map_err(|error| crate::cli::errors::Error::InvalidArguments {
                message: format!("local provider registration failed: {error}"),
            })?;
        Ok(Self {
            registry,
            provider,
            root,
            policy: seaglass_registry_model::ProviderEndpointPolicy::new(limits, capabilities),
        })
    }

    fn validate_params(
        &self,
        provider: &str,
        endpoint: &str,
        params: &ProviderParams,
        is_sink: bool,
    ) -> Result<std::path::PathBuf, String> {
        debug_assert!(self.policy.limits.max_endpoint_bytes > 0);
        debug_assert!(self.root.is_dir());
        let expected_endpoint = if is_sink {
            seaglass_connector_local_file::LOCAL_FILE_SINK_ENDPOINT
        } else {
            seaglass_connector_local_file::LOCAL_FILE_SOURCE_ENDPOINT
        };
        if provider != seaglass_connector_local_file::LOCAL_FILE_PROVIDER_NAME
            || endpoint != expected_endpoint
        {
            return Err("unregistered local provider endpoint".to_string());
        }
        let has_unknown_key = params.keys().any(|key| {
            key != seaglass_connector_local_file::LOCAL_FILE_PATH_PARAM
                && key != seaglass_connector_local_file::LOCAL_FILE_FORMAT_PARAM
        });
        if params.len() != LOCAL_FILE_REQUIRED_PARAM_COUNT || has_unknown_key {
            return Err("local provider requires only path and format parameters".to_string());
        }
        let Some(seaglass_registry_model::AbiValue::String(format)) =
            params.get(seaglass_connector_local_file::LOCAL_FILE_FORMAT_PARAM)
        else {
            return Err("local provider requires a Parquet format parameter".to_string());
        };
        if format != "parquet" {
            return Err("pipeline local provider only supports bounded Parquet".to_string());
        }
        let Some(seaglass_registry_model::AbiValue::String(path)) =
            params.get(seaglass_connector_local_file::LOCAL_FILE_PATH_PARAM)
        else {
            return Err("local provider requires a relative path parameter".to_string());
        };
        let Ok(path_len) = u32::try_from(path.len()) else {
            return Err("local provider path exceeds the host limit".to_string());
        };
        if path_len > self.policy.limits.max_endpoint_bytes {
            return Err("local provider path exceeds the host limit".to_string());
        }
        // The validator's only failure is the path shape: it refuses an absolute path and every
        // component that is not `Normal`, so a `./name` or a name holding `..` fails even when it
        // resolves inside the root. Say that, instead of claiming the path leaves the root.
        let relative = seaglass_connector_local_file::validate_local_file_relative_path(path)
            .map_err(|_| {
                "local provider path must be a plain relative name inside --provider-root \
                     (no leading './', '..', or '/'): the path resolves against the root"
                    .to_string()
            })?;
        Ok(relative.relative_path)
    }
}

impl seaglass_registry_model::ProviderEndpointRegistry for CliLocalProviderHost {
    fn resolve_source_endpoint(&self, provider: &str, endpoint: &str) -> EndpointResolution {
        self.registry.resolve_source_endpoint(provider, endpoint)
    }

    fn resolve_sink_endpoint(&self, provider: &str, endpoint: &str) -> EndpointResolution {
        self.registry.resolve_sink_endpoint(provider, endpoint)
    }

    fn resolve_transform_endpoint(&self, _provider: &str, _endpoint: &str) -> EndpointResolution {
        None
    }
}

impl seaglass_registry_model::ProviderEndpointDispatcher for CliLocalProviderHost {
    fn source(
        &self,
        request: seaglass_registry_model::SourceRequest,
    ) -> Result<seaglass_registry_model::SourceResponse, DispatchError> {
        self.validate_params(&request.provider, &request.endpoint, &request.params, false)
            .map_err(DispatchError::provider)?;
        self.provider
            .source(&request)
            .map_err(DispatchError::provider)
    }

    fn sink(
        &self,
        request: seaglass_registry_model::SinkRequest,
    ) -> Result<seaglass_registry_model::SinkResponse, DispatchError> {
        self.validate_params(&request.provider, &request.endpoint, &request.params, true)
            .map_err(DispatchError::provider)?;
        if request.input.format != seaglass_registry_model::DataPlaneFormat::Parquet {
            return Err(DispatchError::provider(
                "pipeline local sink requires Parquet payload",
            ));
        }
        self.provider
            .sink(&request)
            .map_err(DispatchError::provider)
    }

    fn transform(
        &self,
        _request: seaglass_registry_model::TransformRequest,
    ) -> Result<seaglass_registry_model::TransformResponse, DispatchError> {
        Err(DispatchError::provider(
            "local file provider does not support transform endpoints",
        ))
    }
}

impl seaglass_registry_model::ProviderEndpointHost for CliLocalProviderHost {
    fn endpoint_policy(&self) -> seaglass_registry_model::ProviderEndpointPolicy {
        self.policy.clone()
    }

    fn endpoint_policy_for_provider(
        &self,
        _provider: &str,
    ) -> seaglass_registry_model::ProviderEndpointPolicy {
        self.endpoint_policy()
    }

    fn validate_transform_invocation(
        &self,
        _endpoint: &seaglass_kernel::pipeline::ProviderEndpointSpec,
        _params: &ProviderParams,
    ) -> Result<(), HostError> {
        Err(HostError::Configuration(
            "local file provider does not support transform endpoints".to_string(),
        ))
    }

    fn preferred_data_plane_format(
        &self,
        _provider: &str,
    ) -> seaglass_registry_model::DataPlaneFormat {
        seaglass_registry_model::DataPlaneFormat::Parquet
    }

    fn stream_host(&self) -> Option<&dyn seaglass_registry_model::ProviderEndpointStreamHost> {
        None
    }

    fn validate_source_invocation(
        &self,
        endpoint: &seaglass_kernel::pipeline::ProviderEndpointSpec,
        params: &ProviderParams,
    ) -> Result<(), HostError> {
        self.validate_params(endpoint.provider(), endpoint.endpoint(), params, false)
            .map(|_| ())
            .map_err(HostError::Configuration)
    }

    fn sink_facts(
        &self,
        endpoint: &seaglass_kernel::pipeline::ProviderEndpointSpec,
        max_rows: u64,
        max_bytes: u64,
    ) -> Result<seaglass_registry_model::SharedSinkPolicyFacts, HostError> {
        debug_assert!(self.policy.limits.max_rows > 0);
        debug_assert!(self.policy.limits.max_payload_bytes > 0);
        let params = endpoint
            .params()
            .iter()
            .map(|(key, value)| {
                (
                    key.clone(),
                    seaglass_registry_model::AbiValue::String(value.clone()),
                )
            })
            .collect();
        let relative = self
            .validate_params(endpoint.provider(), endpoint.endpoint(), &params, true)
            .map_err(HostError::Configuration)?;
        let identity_hash = seaglass_transform_registry::hash_redacted(&relative.to_string_lossy());
        let authority_hash =
            seaglass_transform_registry::hash_redacted(&self.root.to_string_lossy());
        Ok(seaglass_registry_model::SharedSinkPolicyFacts {
            target: seaglass_registry_model::SharedSinkTargetFacts {
                kind: seaglass_registry_model::SharedSinkTargetKind::LocalFile,
                identity: format!("redacted:LocalFile:{identity_hash}"),
                authority_ref: Some(format!("redacted:ProviderRoot:{authority_hash}")),
            },
            format: seaglass_registry_model::SharedSinkFormat::Parquet,
            write_mode: seaglass_registry_model::SharedSinkWriteMode::Create,
            allow_overwrite: false,
            require_idempotency: false,
            idempotency_key: None,
            supports_retry: false,
            timeout_millis: None,
            transaction_ref: None,
            bounds: seaglass_registry_model::SharedSinkBoundsFacts {
                max_rows: Some(max_rows.min(self.policy.limits.max_rows)),
                max_bytes: Some(max_bytes.min(self.policy.limits.max_payload_bytes)),
            },
            accepted_schema_columns: Vec::new(),
            redaction_fields: vec!["path".to_string()],
        })
    }
}
