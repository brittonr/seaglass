macro_rules! s3_incremental_target_methods {
    () => {
        fn approved_incremental_read_target<'a>(
            &'a self,
            function: &str,
            params: &'a std::collections::BTreeMap<String, AbiValue>,
        ) -> RegistryResult<S3IncrementalReadTarget<'a>> {
            ensure_no_raw_secret_params(function, params)?;
            ensure_incremental_read_param_names(function, params)?;
            let endpoint = required_string_param(function, params, S3_ENDPOINT_PARAM)?;
            let bucket = required_string_param(function, params, S3_BUCKET_PARAM)?;
            let prefix = required_string_param(function, params, S3_PREFIX_PARAM)?;
            let region = required_string_param(function, params, S3_REGION_PARAM)?;
            let credential_ref = required_string_param(function, params, S3_CREDENTIAL_REF_PARAM)?;
            let read_mode = required_string_param(function, params, S3_READ_MODE_PARAM)?;
            let format = s3_request_format(params, function)?;
            let max_objects =
                s3_inventory_max_objects(function, params, self.policy.max_inventory_objects)?;
            let max_object_bytes = s3_u64_limit_param(
                params,
                S3ByteLimitParam {
                    function,
                    name: S3_MAX_OBJECT_BYTES_PARAM,
                    policy_limit_bytes: self.policy.max_incremental_object_bytes,
                },
            )?;
            let max_aggregate_bytes = s3_u64_limit_param(
                params,
                S3ByteLimitParam {
                    function,
                    name: S3_MAX_AGGREGATE_BYTES_PARAM,
                    policy_limit_bytes: self.policy.max_incremental_aggregate_bytes,
                },
            )?;
            let continuation_after = string_param(params, S3_CONTINUATION_AFTER_PARAM);
            let bookmark_ref = string_param(params, S3_BOOKMARK_REF_PARAM);
            let policy_version = required_string_param(function, params, S3_POLICY_VERSION_PARAM)?;
            if !self
                .policy
                .allowed_endpoints
                .iter()
                .any(|value| value == endpoint)
            {
                return Err(local_endpoint_denied(
                    function,
                    "S3 endpoint is not host-approved",
                ));
            }
            if !self
                .policy
                .allowed_regions
                .iter()
                .any(|value| value == region)
            {
                return Err(local_endpoint_denied(
                    function,
                    "S3 region is not host-approved",
                ));
            }
            if !self
                .policy
                .allowed_buckets
                .iter()
                .any(|value| value == bucket)
            {
                return Err(local_endpoint_denied(
                    function,
                    "S3 bucket is not host-approved",
                ));
            }
            if !self
                .policy
                .allowed_credential_refs
                .iter()
                .any(|value| value == credential_ref)
            {
                return Err(local_endpoint_denied(
                    function,
                    "S3 credential reference is not host-approved",
                ));
            }
            if !self
                .policy
                .allowed_incremental_read_modes
                .iter()
                .any(|value| value == read_mode)
            {
                return Err(local_endpoint_denied(
                    function,
                    "S3 incremental read mode is not host-approved",
                ));
            }
            validate_s3_prefix(S3ValidationFact {
                function,
                value: prefix,
            })?;
            if !self
                .policy
                .allowed_prefixes
                .iter()
                .any(|allowed| prefix.starts_with(allowed))
            {
                return Err(local_endpoint_denied(
                    function,
                    "S3 prefix is outside approved prefixes",
                ));
            }
            if let Some(offset) = continuation_after {
                validate_s3_key(S3ValidationFact {
                    function,
                    value: offset,
                })?;
                if !offset.starts_with(prefix) {
                    return Err(local_endpoint_denied(
                        function,
                        "S3 continuation key is outside approved incremental prefix",
                    ));
                }
            }
            if read_mode == S3_READ_MODE_BOOKMARK_RESUME && bookmark_ref.is_none() {
                return Err(local_endpoint_denied(
                    function,
                    "S3 bookmark resume requires an approved bookmark reference",
                ));
            }
            if let Some(bookmark) = bookmark_ref {
                validate_s3_bookmark_ref(S3ValidationFact {
                    function,
                    value: bookmark,
                })?;
            }
            validate_s3_policy_version(S3ValidationFact {
                function,
                value: policy_version,
            })?;
            Ok(S3IncrementalReadTarget {
                endpoint,
                bucket,
                prefix,
                region,
                credential_ref,
                read_mode,
                format,
                max_objects,
                max_object_bytes,
                max_aggregate_bytes,
                continuation_after,
                bookmark_ref,
                policy_version,
            })
        }
    };
}
