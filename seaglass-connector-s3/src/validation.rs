#[derive(Debug, Clone, Copy)]
struct S3ValidationFact<'a> {
    function: &'a str,
    value: &'a str,
}

#[derive(Debug, Clone, Copy)]
struct S3ByteLimitParam<'a> {
    function: &'a str,
    name: &'a str,
    policy_limit_bytes: u64,
}

fn validate_s3_key(fact: S3ValidationFact<'_>) -> RegistryResult<()> {
    validate_s3_key_policy(fact.value).map_err(|_| {
        local_endpoint_denied(
            fact.function,
            "S3 key must be relative and within approved prefixes",
        )
    })
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "policy error mapping constructs owned registry denials"
    )
)]
fn validate_s3_prefix(fact: S3ValidationFact<'_>) -> RegistryResult<()> {
    validate_s3_prefix_policy(fact.value).map_err(|error| match error {
        S3PolicyError::PrefixMissingTrailingSeparator => local_endpoint_denied(
            fact.function,
            "S3 inventory prefix must end with a path separator",
        ),
        _ => local_endpoint_denied(
            fact.function,
            "S3 key must be relative and within approved prefixes",
        ),
    })
}

fn s3_inventory_max_objects(
    function: &str,
    params: &std::collections::BTreeMap<String, AbiValue>,
    approved_objects: u32,
) -> RegistryResult<u32> {
    match params.get(S3_MAX_OBJECTS_PARAM) {
        Some(AbiValue::I64(value)) if *value > 0 => {
            let requested_objects =
                u32::try_from(*value).map_err(|error| local_endpoint_denied(function, error))?;
            if requested_objects > approved_objects {
                return Err(local_endpoint_denied(
                    function,
                    "S3 inventory max_objects exceeds host policy",
                ));
            }
            Ok(requested_objects)
        }
        Some(AbiValue::I64(_)) => Err(local_endpoint_denied(
            function,
            "S3 inventory max_objects must be positive",
        )),
        Some(_) => Err(local_endpoint_denied(
            function,
            "S3 inventory max_objects must be an integer",
        )),
        None => Err(local_endpoint_failed(
            function,
            "missing required max_objects parameter",
        )),
    }
}

fn s3_u64_limit_param(
    params: &std::collections::BTreeMap<String, AbiValue>,
    limit: S3ByteLimitParam<'_>,
) -> RegistryResult<u64> {
    match params.get(limit.name) {
        Some(AbiValue::I64(value)) if *value > 0 => {
            let requested_bytes = u64::try_from(*value)
                .map_err(|error| local_endpoint_denied(limit.function, error))?;
            if requested_bytes > limit.policy_limit_bytes {
                return Err(local_endpoint_denied(
                    limit.function,
                    format!("S3 incremental read {} exceeds host policy", limit.name),
                ));
            }
            Ok(requested_bytes)
        }
        Some(AbiValue::I64(_)) => Err(local_endpoint_denied(
            limit.function,
            format!("S3 incremental read {} must be positive", limit.name),
        )),
        Some(_) => Err(local_endpoint_denied(
            limit.function,
            format!("S3 incremental read {} must be an integer", limit.name),
        )),
        None => Err(local_endpoint_failed(
            limit.function,
            format!("missing required {} parameter", limit.name),
        )),
    }
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "stable string inspection and secret-shape validation are not const-compatible"
    )
)]
fn validate_s3_bookmark_ref(fact: S3ValidationFact<'_>) -> RegistryResult<()> {
    if !fact.value.starts_with("s3-bookmark:")
        || fact.value.len() > S3_MAX_BOOKMARK_REF_BYTES
        || has_secret_shaped_material(fact.value)
    {
        return Err(local_endpoint_denied(
            fact.function,
            "S3 bookmark reference must be host-owned opaque material",
        ));
    }
    Ok(())
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "stable string trimming and secret-shape validation are not const-compatible"
    )
)]
fn validate_s3_policy_version(fact: S3ValidationFact<'_>) -> RegistryResult<()> {
    if fact.value.trim().is_empty()
        || fact.value.len() > S3_MAX_POLICY_VERSION_BYTES
        || has_secret_shaped_material(fact.value)
    {
        return Err(local_endpoint_denied(
            fact.function,
            "S3 policy version identity must be bounded non-secret material",
        ));
    }
    Ok(())
}

fn validate_s3_idempotency_key(key: &str) -> RegistryResult<()> {
    let is_valid = !key.is_empty()
        && key.len() <= S3_MAX_IDEMPOTENCY_KEY_BYTES
        && !has_secret_shaped_material(key)
        && key.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | ':' | '.')
        });
    if is_valid {
        Ok(())
    } else {
        Err(local_endpoint_denied(
            "s3 sink",
            "S3 idempotency key must be a bounded opaque token",
        ))
    }
}

fn validate_s3_sink_payload_identity(payload: &DataPlanePayload) -> RegistryResult<()> {
    if payload.schema_hash.trim().is_empty() || payload.data_hash.trim().is_empty() {
        return Err(local_endpoint_denied(
            "s3 sink",
            "S3 sink payload must carry schema and data hashes",
        ));
    }
    Ok(())
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "BTreeMap lookup and owned diagnostic construction are not const-compatible"
    )
)]
fn s3_request_format(
    params: &std::collections::BTreeMap<String, AbiValue>,
    function: &str,
) -> RegistryResult<DataPlaneFormat> {
    match string_param(params, S3_FORMAT_PARAM) {
        Some("arrow_ipc") => Ok(DataPlaneFormat::ArrowIpc),
        Some("parquet") => Ok(DataPlaneFormat::Parquet),
        Some(_) => Err(local_endpoint_denied(
            function,
            "unsupported S3 object format",
        )),
        None => Err(local_endpoint_failed(
            function,
            "missing required format parameter",
        )),
    }
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "BTreeMap lookup and owned diagnostic construction are not const-compatible"
    )
)]
fn s3_write_mode(
    params: &std::collections::BTreeMap<String, AbiValue>,
) -> RegistryResult<&'static str> {
    match string_param(params, S3_WRITE_MODE_PARAM) {
        Some(S3_WRITE_MODE_CREATE_NEW) => Ok(S3_WRITE_MODE_CREATE_NEW),
        Some(S3_WRITE_MODE_OVERWRITE) => Ok(S3_WRITE_MODE_OVERWRITE),
        Some(_) => Err(local_endpoint_denied(
            "s3 sink",
            "write_mode must be create_new or overwrite",
        )),
        None => Err(local_endpoint_failed(
            "s3 sink",
            "missing required write_mode parameter",
        )),
    }
}
