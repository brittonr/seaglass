macro_rules! http_target_methods {
    () => {
        fn approved_target<'a>(
            &'a self,
            function: &str,
            params: &'a std::collections::BTreeMap<String, AbiValue>,
            sink: bool,
        ) -> RegistryResult<HttpWebhookRequestTarget<'a>> {
            ensure_no_raw_secret_params(function, params)?;
            ensure_no_raw_http_params(function, params)?;
            let template_id = required_string_param(function, params, HTTP_TEMPLATE_PARAM)?;
            let endpoint_id = required_string_param(function, params, HTTP_ENDPOINT_PARAM)?;
            let method = required_string_param(function, params, HTTP_METHOD_PARAM)?;
            let content_type = required_string_param(function, params, HTTP_CONTENT_TYPE_PARAM)?;
            let retry_policy = required_string_param(function, params, HTTP_RETRY_POLICY_PARAM)?;
            let timeout_ms = bounded_timeout_millis(HttpParameterContext { function, params })?;
            let credential_ref = string_param(params, HTTP_CREDENTIAL_REF_PARAM);
            let idempotency_key = string_param(params, HTTP_IDEMPOTENCY_KEY_PARAM);
            let response_shape = if sink {
                None
            } else {
                Some(self.approved_response_shape(function, params)?)
            };
            ensure_allowed(
                function,
                "HTTP template",
                template_id,
                &self.policy.allowed_templates,
            )?;
            ensure_allowed(
                function,
                "HTTP endpoint",
                endpoint_id,
                &self.policy.allowed_endpoints,
            )?;
            ensure_allowed(
                function,
                "HTTP method",
                method,
                &self.policy.allowed_methods,
            )?;
            ensure_allowed(
                function,
                "HTTP content type",
                content_type,
                &self.policy.allowed_content_types,
            )?;
            ensure_allowed(
                function,
                "HTTP retry policy",
                retry_policy,
                &self.policy.allowed_retry_policies,
            )?;
            if let Some(ref_name) = credential_ref {
                ensure_allowed(
                    function,
                    "HTTP credential reference",
                    ref_name,
                    &self.policy.allowed_credential_refs,
                )?;
                if has_secret_shaped_material(ref_name) {
                    return Err(local_endpoint_denied(
                        function,
                        "raw credential material is not accepted",
                    ));
                }
            }
            if let Some(key) = idempotency_key {
                validate_http_idempotency_key(HttpIdempotencyKey {
                    function,
                    value: key,
                })?;
            } else if sink && self.policy.require_idempotency_key {
                return Err(local_endpoint_denied(
                    function,
                    "webhook sink requires an idempotency key",
                ));
            }
            Ok(HttpWebhookRequestTarget {
                template_id,
                endpoint_id,
                method,
                content_type,
                credential_ref,
                retry_policy,
                timeout_ms,
                idempotency_key,
                response_shape,
            })
        }

        fn approved_response_shape<'a>(
            &'a self,
            function: &str,
            params: &'a std::collections::BTreeMap<String, AbiValue>,
        ) -> RegistryResult<HttpResponseShapeRequest<'a>> {
            let shape_id = required_string_param(function, params, HTTP_RESPONSE_SHAPE_PARAM)?;
            let envelope = required_string_param(function, params, HTTP_RESPONSE_ENVELOPE_PARAM)?;
            let schema_hash =
                required_string_param(function, params, HTTP_RESPONSE_SCHEMA_HASH_PARAM)?;
            let contract_id =
                required_string_param(function, params, HTTP_RESPONSE_CONTRACT_PARAM)?;
            let pagination = self.approved_pagination(function, params)?;
            let maximum = i64::try_from(self.policy.max_shape_rows).map_err(|error| {
                local_endpoint_failed(function, format!("invalid HTTP row policy: {error}"))
            })?;
            let max_rows = bounded_http_integer(BoundedHttpInteger {
                context: HttpParameterContext { function, params },
                name: HTTP_RESPONSE_MAX_ROWS_PARAM,
                minimum: HTTP_MIN_PARAMETER_VALUE,
                maximum,
            })?;
            let max_rows = u64::try_from(max_rows).map_err(|error| {
                local_endpoint_failed(function, format!("invalid HTTP row bound: {error}"))
            })?;
            ensure_allowed(
                function,
                "HTTP response shape",
                shape_id,
                &self.policy.allowed_response_shapes,
            )?;
            ensure_allowed(
                function,
                "HTTP response envelope",
                envelope,
                &self.policy.allowed_response_envelopes,
            )?;
            ensure_allowed(
                function,
                "HTTP response contract",
                contract_id,
                &self.policy.allowed_response_contracts,
            )?;
            if has_secret_shaped_material(shape_id)
                || has_secret_shaped_material(schema_hash)
                || has_secret_shaped_material(contract_id)
            {
                return Err(local_endpoint_denied(
                    function,
                    "HTTP response shape identifiers must not contain secret-shaped material",
                ));
            }
            Ok(HttpResponseShapeRequest {
                shape_id,
                envelope,
                schema_hash,
                max_rows,
                contract_id,
                pagination,
            })
        }

        fn approved_pagination<'a>(
            &'a self,
            function: &str,
            params: &'a std::collections::BTreeMap<String, AbiValue>,
        ) -> RegistryResult<HttpPaginationRequest<'a>> {
            let mode = required_string_param(function, params, HTTP_PAGINATION_MODE_PARAM)?;
            ensure_allowed(
                function,
                "HTTP pagination mode",
                mode,
                &self.policy.allowed_pagination_modes,
            )?;
            let page_handle = string_param(params, HTTP_PAGE_HANDLE_PARAM);
            if mode == HTTP_PAGINATION_NONE {
                if page_handle.is_some() {
                    return Err(local_endpoint_denied(
                        function,
                        "HTTP pagination handle is only allowed for paginated modes",
                    ));
                }
            } else {
                let handle = page_handle.ok_or_else(|| {
                    local_endpoint_denied(
                        function,
                        "HTTP paginated reads require a host-owned page handle",
                    )
                })?;
                ensure_allowed(
                    function,
                    "HTTP page handle",
                    handle,
                    &self.policy.allowed_page_handles,
                )?;
                if has_secret_shaped_material(handle) {
                    return Err(local_endpoint_denied(
                        function,
                        "HTTP page handle must not contain secret-shaped material",
                    ));
                }
            }
            Ok(HttpPaginationRequest { mode, page_handle })
        }
    };
}
