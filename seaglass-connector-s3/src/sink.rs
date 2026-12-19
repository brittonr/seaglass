macro_rules! s3_sink_methods {
    () => {
        /// Write a bounded approved Parquet or Arrow payload with explicit S3 write mode.
        pub fn sink(&self, request: &SinkRequest) -> RegistryResult<SinkResponse> {
            if request.provider != self.policy.backend.provider_name()
                || request.endpoint != S3_OBJECT_STORE_SINK_ENDPOINT
            {
                return Err(local_endpoint_failed("s3 sink", "unknown S3 sink endpoint"));
            }
            validate_s3_shared_sink_policy(request)?;
            ensure_local_endpoint_allowed(
                "s3 sink",
                &[
                    ProviderCapability::SinkWrite,
                    ProviderCapability::Network,
                    ProviderCapability::CredentialRef,
                ],
                &request.allowed_capabilities,
                &self.allowed_capabilities,
            )?;
            ensure_s3_sink_param_names("s3 sink", &request.params)?;
            let target = self.approved_target("s3 sink", &request.params)?;
            let mode = s3_write_mode(&request.params)?;
            let idempotency_key =
                required_string_param("s3 sink", &request.params, S3_IDEMPOTENCY_KEY_PARAM)?;
            validate_s3_idempotency_key(idempotency_key)?;
            let expected_format = s3_request_format(&request.params, "s3 sink")?;
            validate_data_plane_payload(
                &request.input,
                effective_limits(self.limits, request.limits),
            )
            .map_err(|error| local_endpoint_failed("s3 sink", error.message))?;
            validate_s3_sink_payload_identity(&request.input)?;
            if request.input.format != expected_format {
                return Err(local_endpoint_denied(
                    "s3 sink",
                    "input format does not match approved S3 format",
                ));
            }
            let bytes = request.input.bytes.as_ref().ok_or_else(|| {
                local_endpoint_failed("s3 sink", "S3 sink requires inline bounded payload bytes")
            })?;
            let object = self.client.put_object(S3ObjectWrite {
                target: S3ObjectTarget {
                    endpoint: target.endpoint,
                    bucket: target.bucket,
                    key: target.key,
                },
                bytes,
                is_create_new: mode == S3_WRITE_MODE_CREATE_NEW,
            })?;
            let mut receipt = local_endpoint_receipt(
                request,
                ExecutionMode::SinkWrite,
                vec![
                    ProviderCapability::SinkWrite,
                    ProviderCapability::Network,
                    ProviderCapability::CredentialRef,
                ],
                Some(request.input.schema_hash.clone()),
                Some(request.input.data_hash.clone()),
                Some(request.input.schema_hash.clone()),
                Some(request.input.data_hash.clone()),
            );
            receipt.endpoint_ref = Some(s3_receipt_endpoint_ref(S3ReceiptFacts {
            backend: self.policy.backend,
                target: &target,
                etag: object.etag.as_deref(),
                version: object.version.as_deref(),
                write_mode: Some(mode),
                byte_count: request.input.byte_count,
                row_count: request.input.row_count,
            }));
            receipt.credential_ref_hash = Some(hash_sensitive_ref_redacted(target.credential_ref));
            receipt.idempotency_key = Some(hash_redacted(idempotency_key));
            Ok(SinkResponse { receipt })
        }
    };
}
