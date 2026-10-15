macro_rules! s3_inventory_target_methods {
    () => {
        fn approved_inventory_target<'a>(
            &'a self,
            function: &str,
            params: &'a std::collections::BTreeMap<String, AbiValue>,
        ) -> RegistryResult<S3InventoryTarget<'a>> {
            ensure_no_raw_secret_params(function, params)?;
            ensure_inventory_param_names(function, params)?;
            let endpoint = required_string_param(function, params, S3_ENDPOINT_PARAM)?;
            let bucket = required_string_param(function, params, S3_BUCKET_PARAM)?;
            let prefix = required_string_param(function, params, S3_PREFIX_PARAM)?;
            let region = required_string_param(function, params, S3_REGION_PARAM)?;
            let credential_ref = required_string_param(function, params, S3_CREDENTIAL_REF_PARAM)?;
            let max_objects =
                s3_inventory_max_objects(function, params, self.policy.max_inventory_objects)?;
            let continuation_after = string_param(params, S3_CONTINUATION_AFTER_PARAM);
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
                        "S3 continuation key is outside approved inventory prefix",
                    ));
                }
            }
            Ok(S3InventoryTarget {
                endpoint,
                bucket,
                prefix,
                region,
                credential_ref,
                max_objects,
                continuation_after,
            })
        }
    };
}
