#[cfg(feature = "postgres-rust-adapter")]
struct PostgresSecret<'a> {
    label: &'a str,
    value: &'a str,
}

#[cfg(feature = "postgres-rust-adapter")]
fn validate_resolved_postgres_secret(secret: PostgresSecret<'_>) -> RegistryResult<()> {
    let has_invalid_length =
        secret.value.is_empty() || secret.value.len() > POSTGRES_MAX_SECRET_BYTES;
    if has_invalid_length || has_secret_shaped_material(secret.value) {
        return Err(local_endpoint_denied(
            "postgres rust adapter",
            format!("{} is missing or secret-shaped", secret.label),
        ));
    }
    Ok(())
}

#[cfg(feature = "postgres-rust-adapter")]
fn validate_postgres_credential_ref(value: &str) -> RegistryResult<()> {
    if value.starts_with("cred://")
        && value.len() <= POSTGRES_MAX_CREDENTIAL_REF_BYTES
        && !has_secret_shaped_material(value)
    {
        Ok(())
    } else {
        Err(local_endpoint_denied(
            "postgres rust adapter",
            "Postgres credential reference must be a bounded host reference",
        ))
    }
}

#[cfg(feature = "postgres-rust-adapter")]
fn validate_postgres_endpoint_identity(endpoint: &str) -> RegistryResult<()> {
    parse_postgres_endpoint_identity(endpoint).map(|_| ())
}

#[cfg(feature = "postgres-rust-adapter")]
fn validate_postgres_endpoint_suffix(rest: &str) -> RegistryResult<()> {
    let has_userinfo_or_path = rest.contains('@') || rest.contains('/');
    let has_query_or_fragment = rest.contains('?') || rest.contains('#');
    if has_userinfo_or_path || has_query_or_fragment {
        return Err(local_endpoint_denied(
            "postgres rust adapter",
            "Postgres endpoint identity must not contain userinfo, path, query, or fragment",
        ));
    }
    Ok(())
}

#[cfg(feature = "postgres-rust-adapter")]
#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "stable character iteration and owned denial construction are not const-compatible"
    )
)]
fn validate_postgres_host(host: &str) -> RegistryResult<()> {
    let has_invalid_length = host.is_empty() || host.len() > POSTGRES_MAX_HOST_BYTES;
    let has_invalid_character = !host
        .chars()
        .all(|character| character.is_ascii_alphanumeric() || matches!(character, '-' | '.'));
    if has_invalid_length || has_invalid_character {
        return Err(local_endpoint_denied(
            "postgres rust adapter",
            "Postgres endpoint host is not a conservative host identity",
        ));
    }
    Ok(())
}

#[cfg(feature = "postgres-rust-adapter")]
fn parse_postgres_endpoint_identity(endpoint: &str) -> RegistryResult<(String, u16)> {
    let rest = endpoint.strip_prefix("postgres://").ok_or_else(|| {
        local_endpoint_denied(
            "postgres rust adapter",
            "Postgres endpoint identity must use postgres://host:port",
        )
    })?;
    validate_postgres_endpoint_suffix(rest)?;
    let (host, port_text) = rest.rsplit_once(':').ok_or_else(|| {
        local_endpoint_denied(
            "postgres rust adapter",
            "Postgres endpoint identity must include an explicit port",
        )
    })?;
    validate_postgres_host(host)?;
    let tcp_service = port_text.parse::<u16>().map_err(|_| {
        local_endpoint_denied(
            "postgres rust adapter",
            "Postgres endpoint port must be numeric",
        )
    })?;
    if tcp_service == 0 {
        return Err(local_endpoint_denied(
            "postgres rust adapter",
            "Postgres endpoint port must be positive",
        ));
    }
    debug_assert!(!host.is_empty());
    debug_assert!(tcp_service > 0);
    Ok((host.to_string(), tcp_service))
}

#[cfg(feature = "postgres-rust-adapter")]
fn quote_postgres_identifier(identifier: &str) -> String {
    format!("\"{}\"", identifier.replace('"', "\"\""))
}

#[cfg(feature = "postgres-rust-adapter")]
#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "the pinned compiler does not support string matching in const functions"
    )
)]
fn postgres_abi_type(data_type: &str) -> AbiDataType {
    match data_type {
        "bigint" | "integer" | "smallint" => AbiDataType::Int64,
        "double precision" | "real" | "numeric" | "decimal" => AbiDataType::Float64,
        "boolean" => AbiDataType::Boolean,
        _ => AbiDataType::Utf8,
    }
}
