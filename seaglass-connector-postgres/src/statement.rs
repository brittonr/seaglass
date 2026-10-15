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

#[cfg(feature = "postgres-rust-adapter")]
pub(crate) fn postgres_insert_statement(
    qualified_table: &str,
    schema: &TableSchema,
    row: &PostgresMaterializedRow,
    write: &PostgresWriteShape<'_>,
) -> RegistryResult<(String, Vec<String>)> {
    if row.values.len() != schema.fields.len() {
        return Err(local_endpoint_denied(
            "postgres rust adapter",
            "Postgres row width does not match schema",
        ));
    }
    let columns = schema
        .fields
        .iter()
        .map(|field| quote_postgres_identifier(&field.name))
        .collect::<Vec<_>>()
        .join(", ");
    let mut binds = Vec::with_capacity(row.values.len());
    let mut placeholders = Vec::with_capacity(row.values.len());
    for (field, value) in schema.fields.iter().zip(row.values.iter()) {
        let postgres_type = postgres_column_type(&field.data_type)?;
        match value {
            PostgresRowValue::Null => placeholders.push(format!("NULL::{postgres_type}")),
            PostgresRowValue::Bool(value) => {
                binds.push(value.to_string());
                placeholders.push(format!("${}::{postgres_type}", binds.len()));
            }
            PostgresRowValue::I64(value) => {
                binds.push(value.to_string());
                placeholders.push(format!("${}::{postgres_type}", binds.len()));
            }
            PostgresRowValue::F64(value) => {
                binds.push(value.to_string());
                placeholders.push(format!("${}::{postgres_type}", binds.len()));
            }
            PostgresRowValue::String(value) => {
                binds.push(value.clone());
                placeholders.push(format!("${}::{postgres_type}", binds.len()));
            }
        }
    }
    let conflict_clause = postgres_conflict_clause(write)?;
    let sql = format!(
        "INSERT INTO {qualified_table} ({columns}) VALUES ({}){conflict_clause}",
        placeholders.join(", ")
    );
    debug_assert_eq!(placeholders.len(), row.values.len());
    debug_assert!(binds.len() <= row.values.len());
    Ok((sql, binds))
}
