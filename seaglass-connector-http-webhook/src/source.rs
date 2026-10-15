macro_rules! http_source_methods {
    () => {
        pub fn source(&self, request: &SourceRequest) -> RegistryResult<SourceResponse> {
            ensure_local_endpoint_allowed(
                "http source",
                &[ProviderCapability::SourceRead, ProviderCapability::Network],
                &request.allowed_capabilities,
                &self.allowed_capabilities,
            )?;
            if request.provider != HTTP_WEBHOOK_PROVIDER_NAME
                || request.endpoint != HTTP_WEBHOOK_SOURCE_ENDPOINT
            {
                return Err(local_endpoint_failed(
                    "http source",
                    "unknown HTTP source endpoint",
                ));
            }
            let target = self.approved_target("http source", &request.params, false)?;
            self.ensure_credential_capability(
                "http source",
                target.credential_ref,
                &request.allowed_capabilities,
            )?;
            if target.method != HTTP_METHOD_GET && target.method != HTTP_METHOD_POST {
                return Err(local_endpoint_denied(
                    "http source",
                    "HTTP source method must be GET or approved POST",
                ));
            }
            let format = http_data_plane_format(HttpParameterContext {
                function: "http source",
                params: &request.params,
            })?;
            let material = self.client.read(&target, format)?;
            self.validate_status("http source", material.status)?;
            if material.bytes.len() as u64 > self.policy.max_response_bytes {
                return Err(local_endpoint_denied(
                    "http source",
                    "HTTP response exceeds host byte limit",
                ));
            }
            let shape_summary = target
                .response_shape
                .map(|shape| {
                    self.validate_response_shape("http source", &target, shape, &material.bytes)
                })
                .transpose()?;
            let schema_hash = shape_summary
                .as_ref()
                .map(|summary| summary.schema_hash.clone())
                .unwrap_or(material.schema_hash);
            let row_count = shape_summary
                .as_ref()
                .map(|summary| summary.row_count)
                .or(material.row_count);
            let payload = local_payload(
                format,
                material.bytes,
                &http_artifact_ref(&target),
                schema_hash,
                row_count,
            );
            validate_data_plane_payload(&payload, effective_limits(self.limits, request.limits))
                .map_err(|error| local_endpoint_failed("http source", error.message))?;
            let mut receipt = local_endpoint_receipt(
                request,
                ExecutionMode::SourceRead,
                http_used_capabilities(ProviderCapability::SourceRead, target.credential_ref),
                Some(payload.schema_hash.clone()),
                Some(payload.data_hash.clone()),
                None,
                None,
            );
            receipt.endpoint_ref = Some(http_receipt_endpoint_ref(HttpReceiptFacts {
                target: &target,
                status: material.status,
                response_ref: material.response_ref.as_deref(),
                delivery_ref: None,
                byte_count: payload.byte_count,
                row_count: payload.row_count,
            }));
            receipt.credential_ref_hash = target.credential_ref.map(hash_sensitive_ref_redacted);
            Ok(SourceResponse {
                output_schema: TableSchema { fields: Vec::new() },
                receipt,
                output: payload,
            })
        }
    };
}
