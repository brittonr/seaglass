macro_rules! s3_target_methods {
    () => {
        fn approved_target<'a>(
            &'a self,
            function: &str,
            params: &'a std::collections::BTreeMap<String, AbiValue>,
        ) -> RegistryResult<S3RequestTarget<'a>> {
            ensure_no_raw_secret_params(function, params)?;
            let endpoint = required_string_param(function, params, S3_ENDPOINT_PARAM)?;
            let bucket = required_string_param(function, params, S3_BUCKET_PARAM)?;
            let key = required_string_param(function, params, S3_KEY_PARAM)?;
            let region = required_string_param(function, params, S3_REGION_PARAM)?;
            let credential_ref = required_string_param(function, params, S3_CREDENTIAL_REF_PARAM)?;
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
            validate_s3_key(S3ValidationFact {
                function,
                value: key,
            })?;
            if !self
                .policy
                .allowed_prefixes
                .iter()
                .any(|prefix| key.starts_with(prefix))
            {
                return Err(local_endpoint_denied(
                    function,
                    "S3 key is outside approved prefixes",
                ));
            }
            Ok(S3RequestTarget {
                endpoint,
                bucket,
                key,
                region,
                credential_ref,
            })
        }
    };
}
