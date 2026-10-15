#[cfg_attr(
    dylint,
    allow(
        tigerstyle::ambiguous_params,
        reason = "the published connector helper preserves function and parameter-key string arguments"
    )
)]
pub fn required_string_param<'a>(
    function: &str,
    params: &'a std::collections::BTreeMap<String, AbiValue>,
    name: &str,
) -> RegistryResult<&'a str> {
    string_param(params, name).ok_or_else(|| {
        local_endpoint_failed(function, format!("missing required {name} parameter"))
    })
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::ambiguous_params,
        reason = "the published connector helper preserves function and parameter-key string arguments"
    )
)]
pub fn required_u64_param(
    function: &str,
    params: &std::collections::BTreeMap<String, AbiValue>,
    name: &str,
    policy_maximum: u64,
) -> RegistryResult<u64> {
    match params.get(name) {
        Some(AbiValue::I64(value)) if *value > 0 => {
            let requested =
                u64::try_from(*value).map_err(|error| local_endpoint_denied(function, error))?;
            if requested > policy_maximum {
                return Err(local_endpoint_denied(
                    function,
                    format!("{name} exceeds host policy"),
                ));
            }
            Ok(requested)
        }
        Some(AbiValue::I64(_)) => Err(local_endpoint_denied(
            function,
            format!("{name} must be positive"),
        )),
        Some(_) => Err(local_endpoint_denied(
            function,
            format!("{name} must be an integer"),
        )),
        None => Err(local_endpoint_failed(
            function,
            format!("missing required {name} parameter"),
        )),
    }
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::ambiguous_params,
        reason = "the published connector helper preserves function and parameter-key string arguments"
    )
)]
pub fn required_u32_param(
    function: &str,
    params: &std::collections::BTreeMap<String, AbiValue>,
    name: &str,
    policy_maximum: u32,
) -> RegistryResult<u32> {
    let value = required_u64_param(function, params, name, u64::from(policy_maximum))?;
    u32::try_from(value).map_err(|error| local_endpoint_denied(function, error))
}

pub fn ensure_no_raw_secret_params(
    function: &str,
    params: &std::collections::BTreeMap<String, AbiValue>,
) -> RegistryResult<()> {
    for key in params.keys() {
        if has_secret_shaped_material(key) {
            return Err(local_endpoint_denied(
                function,
                "raw credential material is not accepted",
            ));
        }
    }
    Ok(())
}

pub fn has_secret_shaped_material(value: &str) -> bool {
    let lowered = value.to_ascii_lowercase();
    lowered.contains("secret")
        || lowered.contains("access_key")
        || lowered.contains("session_token")
        || lowered.contains("password")
        || lowered.contains("connection_string")
        || lowered == "token"
        || lowered == "bearer_token"
        || lowered.contains("bearer ")
}

const REDACTION_COMPAT_HEX_CHARS: usize = 16;
const REDACTION_UNAVAILABLE_MARKER: &str = "redacted:unavailable";

pub fn hash_redacted(value: &str) -> String {
    blake3::hash(value.as_bytes()).to_hex()[..REDACTION_COMPAT_HEX_CHARS].to_string()
}

pub fn hash_sensitive_ref_redacted(value: &str) -> String {
    hash_sensitive_ref_redacted_with_context(
        value,
        seaglass_content_identity::RedactionContext::missing(),
    )
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "the keyed BLAKE3 redaction adapter is not stable const-compatible"
    )
)]
fn hash_sensitive_ref_redacted_with_context(
    value: &str,
    context: seaglass_content_identity::RedactionContext<'_>,
) -> String {
    match seaglass_content_identity::keyed_redaction_digest(
        seaglass_content_identity::RedactionDomain::ProviderReference,
        context,
        value.as_bytes(),
    ) {
        Ok(digest) => redaction_digest_compat_text(digest),
        Err(_) => REDACTION_UNAVAILABLE_MARKER.to_string(),
    }
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "stable string slicing and owned string conversion are not const-compatible"
    )
)]
fn redaction_digest_compat_text(digest: seaglass_content_identity::KeyedRedactionDigest) -> String {
    match digest.digest.get(..REDACTION_COMPAT_HEX_CHARS) {
        Some(prefix) => prefix.to_string(),
        None => digest.digest,
    }
}

#[cfg(test)]
mod redaction_hash_tests {
    use super::*;

    const SENSITIVE_CREDENTIAL_REF: &str = "cred://provider/analytics";

    #[test]
    fn sensitive_ref_redaction_without_key_is_unavailable_not_unkeyed() {
        let missing_key_marker = hash_sensitive_ref_redacted(SENSITIVE_CREDENTIAL_REF);
        let unkeyed_marker = hash_redacted(SENSITIVE_CREDENTIAL_REF);

        assert_eq!(missing_key_marker, REDACTION_UNAVAILABLE_MARKER);
        assert_ne!(missing_key_marker, unkeyed_marker);
    }
}
