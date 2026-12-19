macro_rules! s3_incremental_methods {
    () => {
        fn incremental_object_read_source(
            &self,
            request: &SourceRequest,
        ) -> RegistryResult<SourceResponse> {
            let target =
                self.approved_incremental_read_target("s3 incremental read", &request.params)?;
            let inventory = self.client.list_prefix_inventory(S3PrefixInventoryQuery {
                endpoint: target.endpoint,
                bucket: target.bucket,
                prefix: target.prefix,
                max_objects: target.max_objects,
                continuation_after: target.continuation_after,
            })?;
            if inventory.object_count > u64::from(target.max_objects) {
                return Err(local_endpoint_denied(
                    "s3 incremental read",
                    "S3 incremental read exceeded host-approved object count",
                ));
            }
            let limits = effective_limits(self.limits, request.limits);
            let hash_slots = usize::try_from(target.max_objects)
                .map_err(|error| local_endpoint_failed("s3 incremental read", error))?;
            let mut window =
                S3WindowTable::new("s3 incremental read", target.format, limits.max_rows);
            let mut object_hashes = Vec::with_capacity(hash_slots);
            let mut total_object_bytes = 0_u64;
            for entry in &inventory.entries {
                validate_s3_key(S3ValidationFact {
                    function: "s3 incremental read",
                    value: &entry.key,
                })?;
                if !entry.key.starts_with(target.prefix) {
                    return Err(local_endpoint_denied(
                        "s3 incremental read",
                        "S3 incremental read client returned object outside approved prefix",
                    ));
                }
                let object = self.client.get_object(S3ObjectTarget {
                    endpoint: target.endpoint,
                    bucket: target.bucket,
                    key: &entry.key,
                })?;
                let object_bytes = u64::try_from(object.bytes.len())
                    .map_err(|error| local_endpoint_failed("s3 incremental read", error))?;
                if object_bytes > target.max_object_bytes {
                    return Err(local_endpoint_denied(
                        "s3 incremental read",
                        "S3 incremental read object exceeds host-approved per-object byte limit",
                    ));
                }
                total_object_bytes =
                    total_object_bytes
                        .checked_add(object_bytes)
                        .ok_or_else(|| {
                            local_endpoint_denied(
                                "s3 incremental read",
                                "S3 incremental read aggregate byte count overflowed",
                            )
                        })?;
                if total_object_bytes > target.max_aggregate_bytes {
                    return Err(local_endpoint_denied(
                        "s3 incremental read",
                        "S3 incremental read aggregate bytes exceed host policy",
                    ));
                }
                object_hashes.push(local_hash_json(&(
                    &entry.key,
                    object.etag.as_deref(),
                    object.version.as_deref(),
                    object_bytes,
                )));
                window.push_object(&object.bytes)?;
            }
            let encoded = window.finish()?;
            let payload = local_payload(
                target.format,
                encoded.bytes,
                &s3_incremental_artifact_ref(self.policy.backend, &target),
                local_hash_json(&(target.prefix, target.read_mode, target.policy_version)),
                Some(encoded.row_count),
            );
            validate_data_plane_payload(&payload, limits)
                .map_err(|error| local_endpoint_failed("s3 incremental read", error.message))?;
            let next_bookmark_hash = s3_incremental_next_bookmark_hash(
                &target,
                &inventory,
                S3PayloadHashes {
                    schema: &payload.schema_hash,
                    data: &payload.data_hash,
                },
            );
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
            receipt.endpoint_ref = Some(s3_incremental_receipt_endpoint_ref(
                S3IncrementalReceiptFacts {
                    backend: self.policy.backend,
                    target: &target,
                    inventory: &inventory,
                    payload_bytes: payload.byte_count,
                    row_count: payload.row_count,
                    bookmark_ref_hash: target.bookmark_ref.map(hash_redacted),
                    next_bookmark_hash,
                    object_hashes: &object_hashes,
                },
            ));
            receipt.credential_ref_hash = Some(hash_sensitive_ref_redacted(target.credential_ref));
            Ok(SourceResponse {
                output_schema: TableSchema { fields: Vec::new() },
                receipt,
                output: payload,
            })
        }
    };
}
