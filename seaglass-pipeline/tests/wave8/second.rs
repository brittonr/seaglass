impl seaglass_registry_model::ProviderEndpointDispatcher for crate::first::TestFixtureHost {
    fn source(
        &self,
        request: seaglass_registry_model::SourceRequest,
    ) -> Result<
        seaglass_registry_model::SourceResponse,
        seaglass_registry_model::ProviderDispatchError,
    > {
        let frame = crate::fourth::build_source_frame(request.endpoint.as_str())?;
        let bytes = if self.should_corrupt_source_magic {
            b"NOT_ARROW_MAGIC_BYTES".to_vec()
        } else {
            crate::first::encode_arrow_ipc(&frame)?
        };
        let data_hash = blake3::hash(&bytes).to_hex().to_string();
        let output_schema =
            seaglass_pipeline::provider_execution::dataframe_to_table_schema(&frame);
        let output = crate::fourth::build_payload(&frame, bytes, data_hash.clone())?;
        let receipt = crate::fourth::build_source_receipt(request, data_hash)?;
        debug_assert!(!receipt.operation.is_empty());
        debug_assert!(output.byte_count > 0);
        Ok(seaglass_registry_model::SourceResponse {
            output,
            output_schema,
            receipt,
        })
    }

    fn sink(
        &self,
        request: seaglass_registry_model::SinkRequest,
    ) -> Result<seaglass_registry_model::SinkResponse, seaglass_registry_model::ProviderDispatchError>
    {
        assert_eq!(request.input.format, self.preferred_format);
        debug_assert!(!request.provider.is_empty());
        let hashed_params = crate::first::params_hash(&request.params)?;
        let output_hash = blake3::hash(
            format!("verdict:{}:{}", request.input.data_hash, hashed_params).as_bytes(),
        )
        .to_hex()
        .to_string();
        Ok(seaglass_registry_model::SinkResponse {
            receipt: seaglass_registry_model::ExecutionReceipt {
                provider: request.provider,
                provider_version: crate::first::PROVIDER_VERSION.to_string(),
                abi_version: seaglass_registry_model::PLUGIN_ABI_VERSION.to_string(),
                operation: request.endpoint,
                mode: seaglass_registry_model::ExecutionMode::SinkWrite,
                product_kind: None,
                artifact_fingerprint: None,
                manifest_fingerprint: None,
                policy_fingerprint: None,
                runtime_budget_identity: None,
                adapter_fingerprint: None,
                params_hash: hashed_params,
                input_schema_hash: None,
                input_data_hash: Some(request.input.data_hash),
                plan_hash: None,
                runner_hash: None,
                output_schema_hash: None,
                output_data_hash: Some(output_hash),
                capabilities_used: vec![
                    seaglass_registry_model::ProviderCapability::SinkWrite,
                    seaglass_registry_model::ProviderCapability::ProcessSpawn,
                ],
                cache_decision: seaglass_registry_model::CacheDecision::NotEligible,
                cache_denial_reason: None,
                endpoint_ref: Some("redacted:Wave8Sink:publish_verdict".to_string()),
                credential_ref_hash: None,
                idempotency_key: None,
                transaction_ref: None,
                status: seaglass_registry_model::ExecutionReceiptStatus::Succeeded,
                diagnostics: Vec::new(),
                provenance_edges: Vec::new(),
            },
        })
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "ProviderEndpointDispatcher::transform trait method cannot be const fn"
        )
    )]
    fn transform(
        &self,
        request: seaglass_registry_model::TransformRequest,
    ) -> Result<
        seaglass_registry_model::TransformResponse,
        seaglass_registry_model::ProviderDispatchError,
    > {
        assert_eq!(request.input.format, self.preferred_format);
        let input_bytes = request.input.bytes.as_deref().ok_or_else(|| {
            seaglass_registry_model::ProviderDispatchError::provider("inline Arrow IPC bytes")
        })?;
        let input_df = crate::first::decode_arrow_ipc(input_bytes)?;
        let id_col = input_df
            .column("id")
            .map_err(|err| {
                seaglass_registry_model::ProviderDispatchError::provider(format!("id col: {err}"))
            })?
            .as_materialized_series()
            .clone();
        let dept_col = input_df
            .column("dept_name")
            .map_err(|err| {
                seaglass_registry_model::ProviderDispatchError::provider(format!(
                    "dept_name col: {err}"
                ))
            })?
            .as_materialized_series()
            .clone();
        let output_df = polars::prelude::df![
            "id" => id_col,
            "dept_name" => dept_col,
            "verdict" => ["PASS", "WARN"]
        ]
        .map_err(|err| {
            seaglass_registry_model::ProviderDispatchError::provider(format!(
                "transformed df: {err}"
            ))
        })?;
        let output_bytes = crate::first::encode_arrow_ipc(&output_df)?;
        let output_hash = blake3::hash(&output_bytes).to_hex().to_string();
        let output_schema =
            seaglass_pipeline::provider_execution::dataframe_to_table_schema(&output_df);
        let output = crate::fourth::build_payload(&output_df, output_bytes, output_hash.clone())?;
        let receipt = crate::fourth::build_transform_receipt(
            request,
            output_hash,
            self.should_fail_transform,
        )?;
        debug_assert!(!receipt.diagnostics.is_empty());
        Ok(seaglass_registry_model::TransformResponse {
            output,
            output_schema,
            receipt,
        })
    }
}
