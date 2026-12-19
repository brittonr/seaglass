macro_rules! s3_inventory_methods {
    () => {
        fn prefix_inventory_source(
            &self,
            request: &SourceRequest,
        ) -> RegistryResult<SourceResponse> {
            let target = self.approved_inventory_target("s3 inventory", &request.params)?;
            let inventory = self.client.list_prefix_inventory(S3PrefixInventoryQuery {
                endpoint: target.endpoint,
                bucket: target.bucket,
                prefix: target.prefix,
                max_objects: target.max_objects,
                continuation_after: target.continuation_after,
            })?;
            let bytes = serde_json::to_vec(&inventory)
                .map_err(|error| local_endpoint_failed("s3 inventory", error))?;
            let schema = s3_inventory_schema();
            let payload = local_payload(
                DataPlaneFormat::ArrowIpc,
                bytes,
                &s3_inventory_artifact_ref(self.policy.backend, &target),
                local_hash_json(&schema),
                Some(inventory.object_count),
            );
            validate_data_plane_payload(&payload, effective_limits(self.limits, request.limits))
                .map_err(|error| local_endpoint_failed("s3 inventory", error.message))?;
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
            receipt.endpoint_ref = Some(s3_inventory_receipt_endpoint_ref(self.policy.backend, &target, &inventory));
            receipt.credential_ref_hash = Some(hash_sensitive_ref_redacted(target.credential_ref));
            Ok(SourceResponse {
                output_schema: schema,
                receipt,
                output: payload,
            })
        }
    };
}
