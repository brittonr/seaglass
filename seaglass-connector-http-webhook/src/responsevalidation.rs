macro_rules! http_response_validation_methods {
    () => {
        fn validate_response_shape(
            &self,
            function: &str,
            target: &HttpWebhookRequestTarget<'_>,
            shape: HttpResponseShapeRequest<'_>,
            bytes: &[u8],
        ) -> RegistryResult<HttpResponseShapeSummary> {
            let summary = http_response_shape_summary(HttpShapeInput {
                function,
                content_type: target.content_type,
                envelope: shape.envelope,
                bytes,
            })?;
            if summary.row_count > shape.max_rows {
                return Err(local_endpoint_denied(
                    function,
                    "HTTP response shape exceeds host row limit",
                ));
            }
            if summary.shaped_bytes > self.policy.max_shaped_bytes {
                return Err(local_endpoint_denied(
                    function,
                    "HTTP shaped response exceeds host byte limit",
                ));
            }
            if summary.schema_hash != shape.schema_hash {
                return Err(local_endpoint_denied(
                    function,
                    "HTTP response schema hash does not match host-approved shape",
                ));
            }
            Ok(summary)
        }

        fn ensure_credential_capability(
            &self,
            function: &str,
            credential_ref: Option<&str>,
            request_allowed: &[ProviderCapability],
        ) -> RegistryResult<()> {
            if credential_ref.is_some() {
                ensure_local_endpoint_allowed(
                    function,
                    &[ProviderCapability::CredentialRef],
                    request_allowed,
                    &self.allowed_capabilities,
                )?;
            }
            Ok(())
        }

        fn validate_status(&self, function: &str, status: u16) -> RegistryResult<()> {
            validate_http_webhook_status(status, &self.policy.accepted_statuses).map_err(|_| {
                local_endpoint_denied(function, "HTTP response status is not host-approved")
            })
        }
    };
}
