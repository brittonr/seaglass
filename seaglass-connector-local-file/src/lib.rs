#![cfg_attr(dylint, feature(register_tool), register_tool(tigerstyle))]

//! Local filesystem source/sink provider adapter.

mod endpoint;
mod policy;
#[cfg(test)]
mod tests;

use seaglass_transform_registry::*;

pub const LOCAL_FILE_PROVIDER_NAME: &str = "seaglass-local-file";
pub const LOCAL_FILE_SOURCE_ENDPOINT: &str = "read_local_artifact";
pub const LOCAL_FILE_SINK_ENDPOINT: &str = "write_local_artifact";
pub const LOCAL_FILE_PATH_PARAM: &str = "path";
pub const LOCAL_FILE_FORMAT_PARAM: &str = "format";
pub const LOCAL_FILE_SCHEMA_HASH_PARAM: &str = "schema_hash";
pub const LOCAL_FILE_ROW_COUNT_PARAM: &str = "row_count";
const LOCAL_FILE_DEFAULT_SCHEMA_HASH: &str = "schema-unknown";

/// Pure local-file path decision returned before filesystem effects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalFileRelativePathDecision {
    pub relative_path: std::path::PathBuf,
}

/// Validate a local-file adapter path without touching the filesystem.
pub fn validate_local_file_relative_path(
    relative: &str,
) -> RegistryResult<LocalFileRelativePathDecision> {
    let requested = std::path::Path::new(relative);
    if requested.as_os_str().is_empty()
        || requested.is_absolute()
        || requested
            .components()
            .any(|component| !matches!(component, std::path::Component::Normal(_)))
    {
        return Err(policy::local_file_denied(
            "local file path",
            "path must be relative to the provider root",
        ));
    }
    Ok(LocalFileRelativePathDecision {
        relative_path: requested.to_path_buf(),
    })
}

/// Static-native local file source/sink provider for bounded fixture artifacts.
#[derive(Debug, Clone)]
pub struct LocalFileIoProvider {
    root: std::path::PathBuf,
    root_directory: Result<std::sync::Arc<policy::RootDirectory>, String>,
    limits: AbiLimits,
    allowed_capabilities: Vec<ProviderCapability>,
}

impl LocalFileIoProvider {
    /// Create a local provider rooted at a host-approved directory.
    pub fn new(
        root: impl Into<std::path::PathBuf>,
        limits: AbiLimits,
        allowed_capabilities: Vec<ProviderCapability>,
    ) -> Self {
        let root = root.into();
        let root_directory = policy::secure::open_root(&root)
            .map(std::sync::Arc::new)
            .map_err(|error| error.to_string());
        Self {
            root,
            root_directory,
            limits,
            allowed_capabilities,
        }
    }

    /// Return the provider manifest with source/sink endpoint metadata.
    pub fn manifest(&self) -> PluginManifest {
        PluginManifest {
            abi_version: PLUGIN_ABI_VERSION.to_string(),
            provider: ProviderMetadata {
                name: LOCAL_FILE_PROVIDER_NAME.to_string(),
                version: env!("CARGO_PKG_VERSION").to_string(),
                display_name: "Seaglass local file I/O".to_string(),
                description: "Static-native local Arrow IPC / Parquet artifact fixture provider"
                    .to_string(),
                adapter: ProviderAdapterKind::StaticNative,
                capabilities: vec![
                    ProviderCapability::SourceRead,
                    ProviderCapability::SinkWrite,
                    ProviderCapability::FilesystemRead,
                    ProviderCapability::FilesystemWrite,
                ],
            },
            operations: Vec::new(),
            source_endpoints: vec![endpoint::metadata(
                LOCAL_FILE_SOURCE_ENDPOINT,
                EndpointMode::Source,
                ProviderCapability::SourceRead,
                ProviderCapability::FilesystemRead,
            )],
            sink_endpoints: vec![endpoint::metadata(
                LOCAL_FILE_SINK_ENDPOINT,
                EndpointMode::Sink,
                ProviderCapability::SinkWrite,
                ProviderCapability::FilesystemWrite,
            )],
            transform_endpoints: Vec::new(),
        }
    }

    /// Read a bounded Arrow IPC or Parquet artifact from an approved local path.
    pub fn source(&self, request: &SourceRequest) -> RegistryResult<SourceResponse> {
        ensure_local_endpoint_allowed(
            "source",
            &[
                ProviderCapability::SourceRead,
                ProviderCapability::FilesystemRead,
            ],
            &request.allowed_capabilities,
            &self.allowed_capabilities,
        )?;
        if request.provider != LOCAL_FILE_PROVIDER_NAME
            || request.endpoint != LOCAL_FILE_SOURCE_ENDPOINT
        {
            return Err(policy::local_file_failed(
                "source",
                "unknown local source endpoint",
            ));
        }
        let path = self.resolve_request_path("source", &request.params)?;
        let format = policy::local_file_request_format("source", &request.params)?;
        let schema_hash = policy::local_file_schema_hash_param(&request.params);
        let row_count = policy::local_file_row_count_param(&request.params)?;
        let bytes = policy::secure::read_local_artifact_bytes(
            self.pinned_root("source")?,
            &path,
            effective_limits(self.limits, request.limits).max_payload_bytes,
        )?;
        let payload = local_payload(
            format,
            bytes,
            "local-artifact",
            schema_hash,
            row_count,
        );
        validate_data_plane_payload(&payload, effective_limits(self.limits, request.limits))
            .map_err(|error| policy::local_file_failed("source", error.message))?;
        Ok(SourceResponse {
            output_schema: TableSchema { fields: Vec::new() },
            receipt: local_endpoint_receipt(
                request,
                ExecutionMode::SourceRead,
                vec![
                    ProviderCapability::SourceRead,
                    ProviderCapability::FilesystemRead,
                ],
                None,
                Some(payload.data_hash.clone()),
                None,
                None,
            ),
            output: payload,
        })
    }

    /// Write a bounded Arrow IPC or Parquet artifact to an approved local path.
    pub fn sink(&self, request: &SinkRequest) -> RegistryResult<SinkResponse> {
        if request.provider != LOCAL_FILE_PROVIDER_NAME
            || request.endpoint != LOCAL_FILE_SINK_ENDPOINT
        {
            return Err(policy::local_file_failed(
                "sink",
                "unknown local sink endpoint",
            ));
        }
        policy::validate_shared_sink(request, &self.root)?;
        ensure_local_endpoint_allowed(
            "sink",
            &[
                ProviderCapability::SinkWrite,
                ProviderCapability::FilesystemWrite,
            ],
            &request.allowed_capabilities,
            &self.allowed_capabilities,
        )?;
        validate_data_plane_payload(
            &request.input,
            effective_limits(self.limits, request.limits),
        )
        .map_err(|error| policy::local_file_failed("sink", error.message))?;
        let expected_format = policy::local_file_request_format("sink", &request.params)?;
        if request.input.format != expected_format {
            return Err(policy::local_file_denied(
                "sink",
                "local sink payload format must match requested artifact format",
            ));
        }
        let bytes = request.input.bytes.as_ref().ok_or_else(|| {
            policy::local_file_failed("sink", "local sink requires inline payload bytes")
        })?;
        let actual_byte_count = u64::try_from(bytes.len())
            .map_err(|_| policy::local_file_denied("sink", "payload length exceeds u64"))?;
        if request.input.byte_count != actual_byte_count
            || request.input.data_hash != blake3::hash(bytes).to_hex().as_str()
        {
            return Err(policy::local_file_denied(
                "sink",
                "payload byte count or data hash does not match inline bytes",
            ));
        }
        let path = self.resolve_request_path("sink", &request.params)?;
        policy::secure::write_local_artifact_bytes(self.pinned_root("sink")?, &path, bytes)?;
        let mut receipt = local_endpoint_receipt(
            request,
            ExecutionMode::SinkWrite,
            vec![
                ProviderCapability::SinkWrite,
                ProviderCapability::FilesystemWrite,
            ],
            None,
            Some(request.input.data_hash.clone()),
            None,
            Some(request.input.data_hash.clone()),
        );
        receipt.endpoint_ref = Some(endpoint::sink_ref(request));
        Ok(SinkResponse { receipt })
    }

    fn pinned_root(&self, function: &str) -> RegistryResult<&policy::RootDirectory> {
        self.root_directory
            .as_deref()
            .map_err(|reason| policy::local_file_failed(function, reason))
    }

    fn resolve_request_path(
        &self,
        function: &str,
        params: &std::collections::BTreeMap<String, AbiValue>,
    ) -> RegistryResult<std::path::PathBuf> {
        let relative = string_param(params, LOCAL_FILE_PATH_PARAM).ok_or_else(|| {
            policy::local_file_failed(function, "missing required path parameter")
        })?;
        validate_local_file_relative_path(relative)
            .map(|decision| decision.relative_path)
            .map_err(|_| {
                policy::local_file_denied(function, "path must be relative to the provider root")
            })
    }
}

impl ProviderEndpointManifest for LocalFileIoProvider {
    fn endpoint_manifest(&mut self) -> RegistryResult<PluginManifest> {
        Ok(LocalFileIoProvider::manifest(self))
    }
}

impl ProviderSourceEndpoint for LocalFileIoProvider {
    fn dispatch_source_endpoint(
        &mut self,
        request: &SourceRequest,
    ) -> RegistryResult<SourceResponse> {
        LocalFileIoProvider::source(self, request)
    }
}

impl ProviderSinkEndpoint for LocalFileIoProvider {
    fn dispatch_sink_endpoint(&mut self, request: &SinkRequest) -> RegistryResult<SinkResponse> {
        LocalFileIoProvider::sink(self, request)
    }
}

impl ProviderEndpointPolicyAccess for LocalFileIoProvider {
    fn endpoint_limits(&self) -> AbiLimits {
        self.limits
    }

    fn endpoint_allowed_capabilities(&self) -> &[ProviderCapability] {
        &self.allowed_capabilities
    }
}
