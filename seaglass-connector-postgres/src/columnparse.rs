struct PostgresColumnList<'a> {
    function: &'a str,
    value: &'a str,
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "stable string inspection and owned denial construction are not const-compatible"
    )
)]
fn validate_postgres_column_list_text(list: &PostgresColumnList<'_>) -> RegistryResult<()> {
    if list.value.is_empty() || list.value.len() > POSTGRES_MAX_COLUMN_LIST_BYTES {
        return Err(local_endpoint_denied(
            list.function,
            "Postgres column list must be bounded and non-secret",
        ));
    }
    if list.value.contains(';') || has_secret_shaped_material(list.value) {
        return Err(local_endpoint_denied(
            list.function,
            "Postgres column list must be bounded and non-secret",
        ));
    }
    Ok(())
}

fn parse_postgres_column_list(list: PostgresColumnList<'_>) -> RegistryResult<Vec<&str>> {
    validate_postgres_column_list_text(&list)?;
    let column_slots = list.value.split(',').count();
    let mut seen = std::collections::HashSet::with_capacity(column_slots);
    let mut columns = Vec::with_capacity(column_slots);
    for raw in list.value.split(',') {
        let column = raw.trim();
        validate_postgres_identifier!(list.function, column)?;
        if !seen.insert(column) {
            return Err(local_endpoint_denied(
                list.function,
                "Postgres column list contains duplicates",
            ));
        }
        columns.push(column);
    }
    if columns.is_empty() {
        return Err(local_endpoint_denied(
            list.function,
            "Postgres column list must not be empty",
        ));
    }
    debug_assert_eq!(seen.len(), columns.len());
    debug_assert!(columns.len() <= column_slots);
    Ok(columns)
}
