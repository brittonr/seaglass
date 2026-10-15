macro_rules! postgres_sink_methods {
    () => {
        /// Write bounded approved payload through explicit write/conflict/transaction policy.
        pub fn sink(&self, request: &SinkRequest) -> RegistryResult<SinkResponse> {
            if request.provider != POSTGRES_PROVIDER_NAME
                || request.endpoint != POSTGRES_SINK_ENDPOINT
            {
                return Err(local_endpoint_failed(
                    "postgres sink",
                    "unknown Postgres sink endpoint",
                ));
            }
            validate_postgres_shared_sink_policy(request)?;
            ensure_local_endpoint_allowed(
                "postgres sink",
                &[
                    ProviderCapability::SinkWrite,
                    ProviderCapability::Network,
                    ProviderCapability::CredentialRef,
                    ProviderCapability::TransactionalWrite,
                ],
                &request.allowed_capabilities,
                &self.allowed_capabilities,
            )?;
            let target = self.approved_target("postgres sink", &request.params)?;
            let write_shape = self.approved_write_shape(&request.params)?;
            let idempotency_key = required_string_param(
                "postgres sink",
                &request.params,
                POSTGRES_IDEMPOTENCY_KEY_PARAM,
            )?;
            validate_postgres_idempotency_key(idempotency_key)?;
            validate_data_plane_payload(
                &request.input,
                effective_limits(self.limits, request.limits),
            )
            .map_err(|error| local_endpoint_failed("postgres sink", error.message))?;
            let expected_format = postgres_request_format(&request.params, "postgres sink")?;
            if request.input.format != expected_format {
                return Err(local_endpoint_denied(
                    "postgres sink",
                    "input format does not match approved Postgres format",
                ));
            }
            let materialized_rows = materialize_postgres_rows(&request.input, self.limits)?;
            validate_postgres_conflict_shape(&write_shape, &materialized_rows)?;
            let material = self
                .client
                .write(&target, &write_shape, &materialized_rows)?;
            let mut receipt = local_endpoint_receipt(
                request,
                ExecutionMode::SinkWrite,
                vec![
                    ProviderCapability::SinkWrite,
                    ProviderCapability::Network,
                    ProviderCapability::CredentialRef,
                    ProviderCapability::TransactionalWrite,
                ],
                Some(material.schema_hash),
                Some(request.input.data_hash.clone()),
                Some(request.input.schema_hash.clone()),
                Some(request.input.data_hash.clone()),
            );
            receipt.endpoint_ref = Some(postgres_receipt_endpoint_ref(PostgresReceiptFacts {
                target: &target,
                read: None,
                write: Some(&write_shape),
                incremental: None,
                transaction_ref: material.transaction_ref.as_deref(),
                input_data_hash: Some(request.input.data_hash.as_str()),
                byte_count: request.input.byte_count,
                row_count: request.input.row_count,
            }));
            receipt.credential_ref_hash = Some(hash_sensitive_ref_redacted(target.credential_ref));
            receipt.idempotency_key = Some(hash_redacted(idempotency_key));
            receipt.transaction_ref = material.transaction_ref.map(|value| hash_redacted(&value));
            Ok(SinkResponse { receipt })
        }
    };
}
