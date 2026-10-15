macro_rules! http_sink_methods {
    () => {
        pub fn sink(&self, request: &SinkRequest) -> RegistryResult<SinkResponse> {
            if request.provider != HTTP_WEBHOOK_PROVIDER_NAME
                || request.endpoint != HTTP_WEBHOOK_SINK_ENDPOINT
            {
                return Err(local_endpoint_failed(
                    "webhook sink",
                    "unknown webhook sink endpoint",
                ));
            }
            validate_http_shared_sink_policy(request, self.policy.require_idempotency_key)?;
            ensure_local_endpoint_allowed(
                "webhook sink",
                &[ProviderCapability::SinkWrite, ProviderCapability::Network],
                &request.allowed_capabilities,
                &self.allowed_capabilities,
            )?;
            let target = self.approved_target("webhook sink", &request.params, true)?;
            self.ensure_credential_capability(
                "webhook sink",
                target.credential_ref,
                &request.allowed_capabilities,
            )?;
            if target.method != HTTP_METHOD_POST {
                return Err(local_endpoint_denied(
                    "webhook sink",
                    "webhook sink method must be POST",
                ));
            }
            validate_data_plane_payload(
                &request.input,
                effective_limits(self.limits, request.limits),
            )
            .map_err(|error| local_endpoint_failed("webhook sink", error.message))?;
            if request.input.byte_count > self.policy.max_request_bytes {
                return Err(local_endpoint_denied(
                    "webhook sink",
                    "webhook payload exceeds host byte limit",
                ));
            }
            if request.input.bytes.is_none() {
                return Err(local_endpoint_failed(
                    "webhook sink",
                    "webhook sink requires inline bounded payload bytes",
                ));
            }
            let material = self.client.deliver(&target, &request.input)?;
            self.validate_status("webhook sink", material.status)?;
            let mut receipt = local_endpoint_receipt(
                request,
                ExecutionMode::SinkWrite,
                http_used_capabilities(ProviderCapability::SinkWrite, target.credential_ref),
                Some(material.schema_hash),
                Some(request.input.data_hash.clone()),
                Some(request.input.schema_hash.clone()),
                Some(request.input.data_hash.clone()),
            );
            receipt.endpoint_ref = Some(http_receipt_endpoint_ref(HttpReceiptFacts {
                target: &target,
                status: material.status,
                response_ref: material.response_ref.as_deref(),
                delivery_ref: material.delivery_ref.as_deref(),
                byte_count: request.input.byte_count,
                row_count: request.input.row_count,
            }));
            receipt.credential_ref_hash = target.credential_ref.map(hash_sensitive_ref_redacted);
            receipt.idempotency_key = target.idempotency_key.map(hash_redacted);
            Ok(SinkResponse { receipt })
        }
    };
}
