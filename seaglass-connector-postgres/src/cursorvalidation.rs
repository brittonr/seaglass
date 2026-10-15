fn validate_postgres_cursor_bound(bound: &str) -> RegistryResult<()> {
    let is_valid = !bound.is_empty()
        && bound.len() <= POSTGRES_MAX_CURSOR_BOUND_BYTES
        && bound.chars().all(|character| {
            character.is_ascii_alphanumeric()
                || matches!(character, '-' | '_' | ':' | '.' | '+' | 'Z')
        });
    if is_valid {
        Ok(())
    } else {
        Err(local_endpoint_denied(
            "postgres source",
            "Postgres cursor bounds must be bounded scalar tokens",
        ))
    }
}

fn validate_postgres_bookmark_ref(bookmark_ref: &str) -> RegistryResult<()> {
    if bookmark_ref.starts_with("pg-bookmark:")
        && bookmark_ref.len() <= POSTGRES_MAX_BOOKMARK_REF_BYTES
        && !has_secret_shaped_material(bookmark_ref)
    {
        Ok(())
    } else {
        Err(local_endpoint_denied(
            "postgres source",
            "Postgres bookmark reference is malformed or stale",
        ))
    }
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "stable character iteration and secret-shape validation are not const-compatible"
    )
)]
fn validate_postgres_policy_version(policy_version: &str) -> RegistryResult<()> {
    let has_invalid_length =
        policy_version.is_empty() || policy_version.len() > POSTGRES_MAX_POLICY_VERSION_BYTES;
    let has_invalid_character = !policy_version
        .chars()
        .all(|character| character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.'));
    let has_invalid_material = has_secret_shaped_material(policy_version) || has_invalid_character;
    if has_invalid_length || has_invalid_material {
        return Err(local_endpoint_denied(
            "postgres source",
            "Postgres cursor policy version must be bounded non-secret material",
        ));
    }
    Ok(())
}
