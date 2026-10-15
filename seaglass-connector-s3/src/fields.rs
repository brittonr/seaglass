struct S3StringField<'a> {
    name: &'a str,
    description: &'a str,
}

fn s3_string_field(field: S3StringField<'_>) -> seaglass_registry_model::ParameterField {
    seaglass_registry_model::ParameterField {
        name: field.name.to_string(),
        value_type: seaglass_registry_model::ParameterValueType::String,
        required: !matches!(
            field.name,
            S3_IDEMPOTENCY_KEY_PARAM | S3_CONTINUATION_AFTER_PARAM | S3_BOOKMARK_REF_PARAM
        ),
        description: field.description.to_string(),
        default_value: None,
    }
}

struct S3ParamPolicy {
    allowed: &'static [&'static str],
    denial: &'static str,
}

const INVENTORY_PARAMS: &[&str] = &[
    S3_ENDPOINT_PARAM,
    S3_REGION_PARAM,
    S3_BUCKET_PARAM,
    S3_PREFIX_PARAM,
    S3_CREDENTIAL_REF_PARAM,
    S3_MAX_OBJECTS_PARAM,
    S3_CONTINUATION_AFTER_PARAM,
];
const INCREMENTAL_PARAMS: &[&str] = &[
    S3_ENDPOINT_PARAM,
    S3_REGION_PARAM,
    S3_BUCKET_PARAM,
    S3_PREFIX_PARAM,
    S3_CREDENTIAL_REF_PARAM,
    S3_READ_MODE_PARAM,
    S3_FORMAT_PARAM,
    S3_MAX_OBJECTS_PARAM,
    S3_MAX_OBJECT_BYTES_PARAM,
    S3_MAX_AGGREGATE_BYTES_PARAM,
    S3_CONTINUATION_AFTER_PARAM,
    S3_BOOKMARK_REF_PARAM,
    S3_POLICY_VERSION_PARAM,
];
const SINK_PARAMS: &[&str] = &[
    S3_ENDPOINT_PARAM,
    S3_REGION_PARAM,
    S3_BUCKET_PARAM,
    S3_KEY_PARAM,
    S3_CREDENTIAL_REF_PARAM,
    S3_FORMAT_PARAM,
    S3_WRITE_MODE_PARAM,
    S3_IDEMPOTENCY_KEY_PARAM,
];

fn ensure_param_names(
    function: &str,
    params: &std::collections::BTreeMap<String, AbiValue>,
    policy: S3ParamPolicy,
) -> RegistryResult<()> {
    for key in params.keys() {
        let is_allowed = key != S3_DELIMITER_PARAM && policy.allowed.contains(&key.as_str());
        if !is_allowed {
            return Err(local_endpoint_denied(function, policy.denial));
        }
    }
    Ok(())
}

fn ensure_inventory_param_names(
    function: &str,
    params: &std::collections::BTreeMap<String, AbiValue>,
) -> RegistryResult<()> {
    ensure_param_names(
        function,
        params,
        S3ParamPolicy {
            allowed: INVENTORY_PARAMS,
            denial: "S3 inventory only accepts bounded prefix inventory parameters",
        },
    )
}

fn ensure_incremental_read_param_names(
    function: &str,
    params: &std::collections::BTreeMap<String, AbiValue>,
) -> RegistryResult<()> {
    ensure_param_names(
        function,
        params,
        S3ParamPolicy {
            allowed: INCREMENTAL_PARAMS,
            denial: "S3 incremental read only accepts bounded object-read parameters",
        },
    )
}

fn ensure_s3_sink_param_names(
    function: &str,
    params: &std::collections::BTreeMap<String, AbiValue>,
) -> RegistryResult<()> {
    ensure_param_names(
        function,
        params,
        S3ParamPolicy {
            allowed: SINK_PARAMS,
            denial: "S3 sink only accepts bounded object-write parameters",
        },
    )
}
