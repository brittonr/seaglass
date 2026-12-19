/// Static-native S3-compatible source/sink provider behind a host-owned object-store seam.
#[derive(Debug, Clone)]
pub struct S3ObjectStoreIoProvider<C> {
    pub(crate) client: C,
    policy: S3ConnectorPolicy,
    limits: AbiLimits,
    allowed_capabilities: Vec<ProviderCapability>,
}

impl<C> S3ObjectStoreIoProvider<C>
where
    C: S3ObjectStoreClient,
{
    /// Create an S3-compatible provider from a pre-authorized client seam and policy.
    pub fn new(
        client: C,
        policy: S3ConnectorPolicy,
        limits: AbiLimits,
        allowed_capabilities: Vec<ProviderCapability>,
    ) -> Self {
        Self {
            client,
            policy,
            limits,
            allowed_capabilities,
        }
    }

    /// Return provider manifest metadata for S3-compatible source/sink endpoints.
    pub fn manifest(&self) -> PluginManifest {
        PluginManifest {
            abi_version: PLUGIN_ABI_VERSION.to_string(),
            provider: ProviderMetadata {
                name: self.policy.backend.provider_name().to_string(),
                version: env!("CARGO_PKG_VERSION").to_string(),
                display_name: self.policy.backend.display_name().to_string(),
                description: format!(
                    "Experimental {} object-store source/sink provider",
                    self.policy.backend.display_name()
                ),
                adapter: ProviderAdapterKind::TrustedNative,
                capabilities: vec![
                    ProviderCapability::SourceRead,
                    ProviderCapability::SinkWrite,
                    ProviderCapability::Network,
                    ProviderCapability::CredentialRef,
                ],
            },
            operations: Vec::new(),
            source_endpoints: vec![
                s3_object_store_endpoint(
                    S3_OBJECT_STORE_SOURCE_ENDPOINT,
                    EndpointMode::Source,
                    ProviderCapability::SourceRead,
                ),
                s3_prefix_inventory_endpoint(),
                s3_incremental_object_read_endpoint(),
            ],
            sink_endpoints: vec![s3_object_store_endpoint(
                S3_OBJECT_STORE_SINK_ENDPOINT,
                EndpointMode::Sink,
                ProviderCapability::SinkWrite,
            )],
            transform_endpoints: Vec::new(),
        }
    }

    /// Read a bounded approved Parquet or Arrow object through the host-owned client seam.
    pub fn source(&self, request: &SourceRequest) -> RegistryResult<SourceResponse> {
        ensure_local_endpoint_allowed(
            "s3 source",
            &[
                ProviderCapability::SourceRead,
                ProviderCapability::Network,
                ProviderCapability::CredentialRef,
            ],
            &request.allowed_capabilities,
            &self.allowed_capabilities,
        )?;
        if request.provider != self.policy.backend.provider_name() {
            return Err(local_endpoint_failed(
                "s3 source",
                "unknown S3 source provider",
            ));
        }
        if request.endpoint == S3_OBJECT_STORE_INVENTORY_ENDPOINT {
            return self.prefix_inventory_source(request);
        }
        if request.endpoint == S3_OBJECT_STORE_INCREMENTAL_READ_ENDPOINT {
            return self.incremental_object_read_source(request);
        }
        if request.endpoint != S3_OBJECT_STORE_SOURCE_ENDPOINT {
            return Err(local_endpoint_failed(
                "s3 source",
                "unknown S3 source endpoint",
            ));
        }
        let target = self.approved_target("s3 source", &request.params)?;
        let format = s3_request_format(&request.params, "s3 source")?;
        let object = self.client.get_object(S3ObjectTarget {
            endpoint: target.endpoint,
            bucket: target.bucket,
            key: target.key,
        })?;
        let payload = local_payload(
            format,
            object.bytes,
            &s3_artifact_ref(self.policy.backend, &target),
            local_hash_json(&(
                target.bucket,
                target.key,
                object.etag.as_deref(),
                object.version.as_deref(),
            )),
            None,
        );
        validate_data_plane_payload(&payload, effective_limits(self.limits, request.limits))
            .map_err(|error| local_endpoint_failed("s3 source", error.message))?;
        let mut receipt = local_endpoint_receipt(
            request,
            ExecutionMode::SourceRead,
            vec![
                ProviderCapability::SourceRead,
                ProviderCapability::Network,
                ProviderCapability::CredentialRef,
            ],
            Some(payload.schema_hash.clone()),
            Some(payload.data_hash.clone()),
            None,
            None,
        );
        receipt.endpoint_ref = Some(s3_receipt_endpoint_ref(S3ReceiptFacts {
            backend: self.policy.backend,
            target: &target,
            etag: object.etag.as_deref(),
            version: object.version.as_deref(),
            write_mode: None,
            byte_count: payload.byte_count,
            row_count: payload.row_count,
        }));
        receipt.credential_ref_hash = Some(hash_sensitive_ref_redacted(target.credential_ref));
        Ok(SourceResponse {
            output_schema: TableSchema { fields: Vec::new() },
            receipt,
            output: payload,
        })
    }
}
