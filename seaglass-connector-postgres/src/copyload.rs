/// Wire representation the Rust adapter binds or copies for one sink column.
#[cfg(feature = "postgres-rust-adapter")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PostgresWireType {
    Text,
    Int8,
    Float8,
    Bool,
}

#[cfg(feature = "postgres-rust-adapter")]
#[cfg_attr(
    dylint,
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "every wire type needs its own driver type and SQL spelling"
    )
)]
impl PostgresWireType {
    const fn postgres_type(self) -> postgres::types::Type {
        match self {
            Self::Text => postgres::types::Type::TEXT,
            Self::Int8 => postgres::types::Type::INT8,
            Self::Float8 => postgres::types::Type::FLOAT8,
            Self::Bool => postgres::types::Type::BOOL,
        }
    }

    const fn sql_type(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Int8 => "bigint",
            Self::Float8 => "double precision",
            Self::Bool => "boolean",
        }
    }
}

/// How one schema column travels to Postgres: the wire type that is bound or
/// copied, and the declared SQL type it becomes. Date and time columns travel
/// as text and are cast by the server, as `$n::text::<type>` does on the
/// INSERT path, so both paths parse them with the same input functions.
#[cfg(feature = "postgres-rust-adapter")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PostgresSinkColumn {
    wire: PostgresWireType,
    sql_type: &'static str,
}

#[cfg(feature = "postgres-rust-adapter")]
impl PostgresSinkColumn {
    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::missing_const_fn,
            reason = "the pinned compiler does not support string comparison in const functions"
        )
    )]
    fn is_wire_typed(self) -> bool {
        self.sql_type == self.wire.sql_type()
    }

    /// Bind placeholder for parameter `$ordinal` on the INSERT path.
    fn placeholder(self, ordinal: usize) -> String {
        if self.is_wire_typed() {
            format!("${ordinal}::{}", self.sql_type)
        } else {
            format!("${ordinal}::text::{}", self.sql_type)
        }
    }

    /// Value expression that moves a staged column into the target.
    fn staged_value(self, quoted_name: String) -> String {
        if self.is_wire_typed() {
            quoted_name
        } else {
            format!("{quoted_name}::{}", self.sql_type)
        }
    }
}

#[cfg(feature = "postgres-rust-adapter")]
fn postgres_sink_columns(schema: &TableSchema) -> RegistryResult<Vec<PostgresSinkColumn>> {
    schema
        .fields
        .iter()
        .map(|field| {
            let sql_type = postgres_column_type(&field.data_type)?;
            let wire = match sql_type {
                "bigint" => PostgresWireType::Int8,
                "double precision" => PostgresWireType::Float8,
                "boolean" => PostgresWireType::Bool,
                _ => PostgresWireType::Text,
            };
            Ok(PostgresSinkColumn { wire, sql_type })
        })
        .collect()
}

/// Fill `cells` with one row's values in schema order, each bound in its own
/// binary type; a null is a typed null of the column's wire type. A value whose
/// variant does not match the wire type fails the driver's type check instead
/// of being reinterpreted.
#[cfg(feature = "postgres-rust-adapter")]
#[cfg_attr(
    dylint,
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        tigerstyle::borrowed_argument_types,
        tigerstyle::missing_const_fn,
        reason = "every wire type needs its own typed null; the caller reuses one cell buffer across rows, so the helper clears and extends the owned Vec"
    )
)]
fn postgres_row_cells<'a>(
    columns: &[PostgresSinkColumn],
    row: &'a PostgresMaterializedRow,
    cells: &mut Vec<&'a (dyn postgres::types::ToSql + Sync)>,
) -> RegistryResult<()> {
    if row.values.len() != columns.len() {
        return Err(local_endpoint_denied(
            "postgres rust adapter",
            "Postgres row width does not match schema",
        ));
    }
    cells.clear();
    cells.extend(columns.iter().zip(row.values.iter()).map(
        |(column, value)| -> &'a (dyn postgres::types::ToSql + Sync) {
            match value {
                PostgresRowValue::Null => match column.wire {
                    PostgresWireType::Text => &None::<&str>,
                    PostgresWireType::Int8 => &None::<i64>,
                    PostgresWireType::Float8 => &None::<f64>,
                    PostgresWireType::Bool => &None::<bool>,
                },
                PostgresRowValue::Bool(value) => value,
                PostgresRowValue::I64(value) => value,
                PostgresRowValue::F64(value) => value,
                PostgresRowValue::String(value) => value,
            }
        },
    ));
    debug_assert_eq!(cells.len(), columns.len());
    Ok(())
}

/// Load rows with `COPY ... FROM STDIN (FORMAT binary)` inside `transaction`,
/// returning the number of rows added to the target table.
#[cfg(feature = "postgres-rust-adapter")]
fn postgres_copy_rows(
    transaction: &mut postgres::Transaction<'_>,
    qualified_table: &str,
    rows: &PostgresMaterializedRows,
) -> RegistryResult<u64> {
    let columns = postgres_sink_columns(&rows.schema)?;
    let layout = PostgresSinkLayout {
        schema: &rows.schema,
        columns: &columns,
    };
    let target_columns = postgres_target_columns(transaction, qualified_table)?;
    let plan = layout.copy_plan(qualified_table, &target_columns);
    if let Some(staging) = &plan.staging {
        transaction
            .batch_execute(&staging.create_sql)
            .map_err(|error| local_endpoint_failed("postgres rust adapter", error.to_string()))?;
    }
    let wire_types = columns
        .iter()
        .map(|column| column.wire.postgres_type())
        .collect::<Vec<_>>();
    let copy_in = transaction
        .copy_in(plan.copy_sql.as_str())
        .map_err(|error| local_endpoint_failed("postgres rust adapter", error.to_string()))?;
    let mut writer = postgres::binary_copy::BinaryCopyInWriter::new(copy_in, &wire_types);
    debug_assert_eq!(wire_types.len(), rows.schema.fields.len());
    let mut cells = Vec::with_capacity(columns.len());
    for row in &rows.rows {
        postgres_row_cells(&columns, row, &mut cells)?;
        writer
            .write(&cells)
            .map_err(|error| local_endpoint_failed("postgres rust adapter", error.to_string()))?;
    }
    let copied_rows = writer
        .finish()
        .map_err(|error| local_endpoint_failed("postgres rust adapter", error.to_string()))?;
    if copied_rows != rows.row_count {
        return Err(local_endpoint_failed(
            "postgres rust adapter",
            "Postgres COPY row count does not match the materialized rows",
        ));
    }
    debug_assert_eq!(copied_rows, rows.row_count);
    match &plan.staging {
        Some(staging) => transaction
            .execute(staging.merge_sql.as_str(), &[])
            .map_err(|error| local_endpoint_failed("postgres rust adapter", error.to_string())),
        None => Ok(copied_rows),
    }
}

/// Insert rows through one statement prepared once per batch; used for writes
/// with an `ON CONFLICT` clause.
#[cfg(feature = "postgres-rust-adapter")]
fn postgres_insert_rows(
    transaction: &mut postgres::Transaction<'_>,
    qualified_table: &str,
    rows: &PostgresMaterializedRows,
    write: &PostgresWriteShape<'_>,
) -> RegistryResult<u64> {
    let columns = postgres_sink_columns(&rows.schema)?;
    let sql = postgres_insert_statement(qualified_table, &rows.schema, write)?;
    let statement = transaction
        .prepare(&sql)
        .map_err(|error| local_endpoint_failed("postgres rust adapter", error.to_string()))?;
    debug_assert_eq!(columns.len(), rows.schema.fields.len());
    debug_assert!(sql.starts_with("INSERT INTO "));
    let mut cells = Vec::with_capacity(columns.len());
    let mut affected_rows = 0_u64;
    for row in &rows.rows {
        postgres_row_cells(&columns, row, &mut cells)?;
        let inserted_rows = transaction
            .execute(&statement, &cells)
            .map_err(|error| local_endpoint_failed("postgres rust adapter", error.to_string()))?;
        affected_rows = affected_rows.checked_add(inserted_rows).ok_or_else(|| {
            local_endpoint_failed(
                "postgres rust adapter",
                "Postgres inserted row count overflowed",
            )
        })?;
    }
    Ok(affected_rows)
}
