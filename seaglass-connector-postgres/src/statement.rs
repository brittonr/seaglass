#[cfg(feature = "postgres-rust-adapter")]
fn quoted_postgres_columns(columns: &[&str]) -> String {
    columns
        .iter()
        .map(|column| quote_postgres_identifier(column))
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(feature = "postgres-rust-adapter")]
fn postgres_update_assignments(columns: &[&str]) -> String {
    columns
        .iter()
        .map(|column| {
            let quoted = quote_postgres_identifier(column);
            format!("{quoted} = EXCLUDED.{quoted}")
        })
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(feature = "postgres-rust-adapter")]
fn postgres_conflict_clause(write: &PostgresWriteShape<'_>) -> RegistryResult<String> {
    let Some(conflict) = &write.conflict else {
        return Ok(String::new());
    };
    let key_columns = quoted_postgres_columns(&conflict.key_columns);
    match conflict.action {
        POSTGRES_CONFLICT_ACTION_NOTHING => Ok(format!(" ON CONFLICT ({key_columns}) DO NOTHING")),
        POSTGRES_CONFLICT_ACTION_UPDATE => {
            let assignments = postgres_update_assignments(&conflict.update_columns);
            Ok(format!(
                " ON CONFLICT ({key_columns}) DO UPDATE SET {assignments}"
            ))
        }
        _ => Err(local_endpoint_denied(
            "postgres rust adapter",
            "unsupported Postgres conflict action",
        )),
    }
}

/// One INSERT statement for every row of a batch, prepared once. Parameter
/// `$n` binds column `n` in its wire type (a typed null for missing values);
/// date and time columns bind text cast by the server (`$n::text::date`).
#[cfg(feature = "postgres-rust-adapter")]
pub(crate) fn postgres_insert_statement(
    qualified_table: &str,
    schema: &TableSchema,
    write: &PostgresWriteShape<'_>,
) -> RegistryResult<String> {
    let columns = postgres_sink_columns(schema)?;
    let column_list = schema
        .fields
        .iter()
        .map(|field| quote_postgres_identifier(&field.name))
        .collect::<Vec<_>>()
        .join(", ");
    let placeholders = columns
        .iter()
        .enumerate()
        .map(|(index, column)| column.placeholder(index.saturating_add(1)))
        .collect::<Vec<_>>();
    let conflict_clause = postgres_conflict_clause(write)?;
    debug_assert_eq!(placeholders.len(), schema.fields.len());
    debug_assert!(!placeholders.is_empty());
    Ok(format!(
        "INSERT INTO {qualified_table} ({column_list}) VALUES ({}){conflict_clause}",
        placeholders.join(", ")
    ))
}
