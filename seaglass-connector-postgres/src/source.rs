macro_rules! postgres_source_methods {
    () => {
        /// Read bounded approved table or constrained read-only SQL through the client seam.
        pub fn source(&self, request: &SourceRequest) -> RegistryResult<SourceResponse> {
            ensure_local_endpoint_allowed(
                "postgres source",
                &[
                    ProviderCapability::SourceRead,
                    ProviderCapability::Network,
                    ProviderCapability::CredentialRef,
                ],
                &request.allowed_capabilities,
                &self.allowed_capabilities,
            )?;
            if request.provider != POSTGRES_PROVIDER_NAME
                || request.endpoint != POSTGRES_SOURCE_ENDPOINT
            {
                return Err(local_endpoint_failed(
                    "postgres source",
                    "unknown Postgres source endpoint",
                ));
            }
            let target = self.approved_target("postgres source", &request.params)?;
            let read_shape = self.approved_read_shape(&request.params)?;
            let incremental = self.approved_incremental_shape(&request.params)?;
            let format = postgres_request_format(&request.params, "postgres source")?;
            let material = self
                .client
                .read(&target, &read_shape, &incremental, format)?;
            let payload = local_payload(
                format,
                material.bytes,
                &postgres_artifact_ref(&target, &read_shape),
                material.schema_hash,
                material.row_count,
            );
            validate_data_plane_payload(&payload, effective_limits(self.limits, request.limits))
                .map_err(|error| local_endpoint_failed("postgres source", error.message))?;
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
            receipt.endpoint_ref = Some(postgres_receipt_endpoint_ref(PostgresReceiptFacts {
                target: &target,
                read: Some(&read_shape),
                write: None,
                incremental: Some(&incremental),
                transaction_ref: None,
                input_data_hash: None,
                byte_count: payload.byte_count,
                row_count: payload.row_count,
            }));
            receipt.credential_ref_hash = Some(hash_sensitive_ref_redacted(target.credential_ref));
            receipt.idempotency_key = material.bookmark_ref.as_deref().map(hash_redacted);
            receipt.transaction_ref = material.cursor_ref.as_deref().map(hash_redacted);
            Ok(SourceResponse {
                output_schema: TableSchema { fields: Vec::new() },
                receipt,
                output: payload,
            })
        }
    };
}
