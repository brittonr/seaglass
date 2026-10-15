pub(crate) fn validate_postgres_conflict_shape(
    write: &PostgresWriteShape<'_>,
    rows: &PostgresMaterializedRows,
) -> RegistryResult<()> {
    let Some(conflict) = &write.conflict else {
        return Ok(());
    };
    if conflict.key_columns.is_empty() {
        return Err(local_endpoint_denied(
            "postgres sink",
            "upsert requires key columns",
        ));
    }
    if conflict.action == POSTGRES_CONFLICT_ACTION_UPDATE && conflict.update_columns.is_empty() {
        return Err(local_endpoint_denied(
            "postgres sink",
            "update_columns conflict action requires update columns",
        ));
    }
    if conflict.action == POSTGRES_CONFLICT_ACTION_NOTHING && !conflict.update_columns.is_empty() {
        return Err(local_endpoint_denied(
            "postgres sink",
            "do_nothing conflict action must not include update columns",
        ));
    }
    let schema_columns = rows
        .schema
        .fields
        .iter()
        .map(|field| field.name.as_str())
        .collect::<std::collections::HashSet<_>>();
    for column in conflict
        .key_columns
        .iter()
        .chain(conflict.update_columns.iter())
    {
        if !schema_columns.contains(column) {
            return Err(local_endpoint_denied(
                "postgres sink",
                "Postgres conflict column is missing from row schema",
            ));
        }
    }
    if conflict
        .update_columns
        .iter()
        .any(|column| conflict.key_columns.contains(column))
    {
        return Err(local_endpoint_denied(
            "postgres sink",
            "Postgres update columns must not include key columns",
        ));
    }
    let expected_target = format!("{}:{}", write.table, conflict.key_columns.join(","));
    if conflict.target != expected_target {
        return Err(local_endpoint_denied(
            "postgres sink",
            "Postgres conflict target does not match approved key columns",
        ));
    }
    debug_assert!(!conflict.key_columns.is_empty());
    debug_assert_eq!(conflict.target, expected_target);
    Ok(())
}
