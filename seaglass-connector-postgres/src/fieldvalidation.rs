macro_rules! postgres_string_field {
    ($name:expr, $description:expr) => {
        seaglass_registry_model::ParameterField {
            name: $name.to_string(),
            value_type: seaglass_registry_model::ParameterValueType::String,
            required: !matches!(
                $name,
                POSTGRES_TABLE_PARAM
                    | POSTGRES_QUERY_PARAM
                    | POSTGRES_IDEMPOTENCY_KEY_PARAM
                    | POSTGRES_INCREMENTAL_MODE_PARAM
                    | POSTGRES_CURSOR_COLUMN_PARAM
                    | POSTGRES_CURSOR_START_PARAM
                    | POSTGRES_CURSOR_END_PARAM
                    | POSTGRES_CURSOR_ORDER_PARAM
                    | POSTGRES_CURSOR_POLICY_VERSION_PARAM
                    | POSTGRES_BOOKMARK_REF_PARAM
            ),
            description: $description.to_string(),
            default_value: None,
        }
    };
}

struct PostgresIdentifier<'a> {
    function: &'a str,
    value: &'a str,
}

macro_rules! validate_postgres_identifier {
    ($function:expr, $value:expr) => {
        validate_postgres_identifier_fact(PostgresIdentifier {
            function: $function,
            value: $value,
        })
    };
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "BTreeMap lookup and owned diagnostic construction are not const-compatible"
    )
)]
fn postgres_request_format(
    params: &std::collections::BTreeMap<String, AbiValue>,
    function: &str,
) -> RegistryResult<DataPlaneFormat> {
    match string_param(params, POSTGRES_FORMAT_PARAM) {
        Some("arrow_ipc") => Ok(DataPlaneFormat::ArrowIpc),
        Some("parquet") => Ok(DataPlaneFormat::Parquet),
        Some(_) => Err(local_endpoint_denied(
            function,
            "unsupported Postgres data-plane format",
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
        reason = "stable character enumeration is not const-compatible"
    )
)]
fn is_postgres_identifier(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= POSTGRES_MAX_IDENTIFIER_BYTES
        && value.chars().enumerate().all(|(index, character)| {
            character == '_'
                || character.is_ascii_alphanumeric() && (index > 0 || !character.is_ascii_digit())
        })
}

fn validate_postgres_identifier_fact(identifier: PostgresIdentifier<'_>) -> RegistryResult<()> {
    if is_postgres_identifier(identifier.value) {
        return Ok(());
    }
    Err(local_endpoint_denied(
        identifier.function,
        "Postgres identifiers must be simple allow-listed identifiers",
    ))
}

fn validate_postgres_idempotency_key(key: &str) -> RegistryResult<()> {
    let is_valid = !key.is_empty()
        && key.len() <= POSTGRES_MAX_IDEMPOTENCY_KEY_BYTES
        && !has_secret_shaped_material(key)
        && key.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | ':' | '.')
        });
    if is_valid {
        Ok(())
    } else {
        Err(local_endpoint_denied(
            "postgres sink",
            "Postgres idempotency key must be a bounded opaque token",
        ))
    }
}

fn validate_postgres_read_query(query: &str) -> RegistryResult<()> {
    validate_postgres_read_query_policy(query).map_err(|_| {
        local_endpoint_denied(
            "postgres source",
            "query must be a constrained single-statement read-only SELECT",
        )
    })
}
