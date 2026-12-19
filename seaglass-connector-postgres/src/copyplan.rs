/// Session-local staging table for COPY loads that need a server-side cast or
/// whose target column types differ from the wire types.
#[cfg(feature = "postgres-rust-adapter")]
const POSTGRES_COPY_STAGE_TABLE: &str = "seaglass_sink_stage";
#[cfg(feature = "postgres-rust-adapter")]
const POSTGRES_COPY_STAGE_ORDINAL: &str = "seaglass_stage_ordinal";

/// Target column names and type OIDs, read inside the write transaction.
/// Parameter: `$1` = quoted, schema-qualified table name.
#[cfg(feature = "postgres-rust-adapter")]
const POSTGRES_TARGET_COLUMN_TYPES_SQL: &str = "SELECT attname::text, atttypid FROM pg_catalog.pg_attribute WHERE attrelid = $1::text::regclass AND attnum > 0 AND NOT attisdropped";

#[cfg(feature = "postgres-rust-adapter")]
#[derive(Debug, Clone, PartialEq, Eq)]
struct PostgresTargetColumn {
    name: String,
    type_oid: u32,
}

#[cfg(feature = "postgres-rust-adapter")]
#[derive(Debug, Clone, PartialEq, Eq)]
struct PostgresCopyStaging {
    create_sql: String,
    merge_sql: String,
}

/// Binary COPY statements for one append or truncate-then-append write.
///
/// Rows go straight into the target when every column's wire type is exactly
/// the target column's type. Otherwise they are copied into a temporary table
/// in the wire types and moved by one `INSERT ... SELECT`, which applies the
/// same casts and assignment coercions as the per-row INSERT path, in input
/// order.
#[cfg(feature = "postgres-rust-adapter")]
#[derive(Debug, Clone, PartialEq, Eq)]
struct PostgresCopyPlan {
    copy_sql: String,
    staging: Option<PostgresCopyStaging>,
}

/// The schema fields of one sink write paired with how each travels.
#[cfg(feature = "postgres-rust-adapter")]
#[derive(Debug, Clone, Copy)]
struct PostgresSinkLayout<'a> {
    schema: &'a TableSchema,
    columns: &'a [PostgresSinkColumn],
}

#[cfg(feature = "postgres-rust-adapter")]
impl PostgresSinkLayout<'_> {
    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::missing_const_fn,
            reason = "iterator adapters are not const-compatible"
        )
    )]
    fn fields(&self) -> impl Iterator<Item = (&FieldSchema, PostgresSinkColumn)> + '_ {
        self.schema.fields.iter().zip(self.columns.iter().copied())
    }

    fn column_list(&self) -> String {
        self.schema
            .fields
            .iter()
            .map(|field| quote_postgres_identifier(&field.name))
            .collect::<Vec<_>>()
            .join(", ")
    }

    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::missing_const_fn,
            reason = "iterator adapters and string comparison are not const-compatible"
        )
    )]
    fn copies_exactly(&self, target_columns: &[PostgresTargetColumn]) -> bool {
        self.fields().all(|(field, column)| {
            let wire_oid = column.wire.postgres_type().oid();
            let has_wire_typed_target = target_columns
                .iter()
                .any(|target| target.name == field.name && target.type_oid == wire_oid);
            column.is_wire_typed() && has_wire_typed_target
        })
    }

    fn staging(&self, qualified_table: &str) -> PostgresCopyStaging {
        let stage_columns = self
            .fields()
            .map(|(field, column)| {
                format!(
                    "{} {}",
                    quote_postgres_identifier(&field.name),
                    column.wire.sql_type()
                )
            })
            .collect::<Vec<_>>()
            .join(", ");
        let staged_values = self
            .fields()
            .map(|(field, column)| column.staged_value(quote_postgres_identifier(&field.name)))
            .collect::<Vec<_>>()
            .join(", ");
        let column_list = self.column_list();
        PostgresCopyStaging {
            create_sql: format!(
                "CREATE TEMPORARY TABLE {POSTGRES_COPY_STAGE_TABLE} ({POSTGRES_COPY_STAGE_ORDINAL} bigint GENERATED ALWAYS AS IDENTITY, {stage_columns}) ON COMMIT DROP"
            ),
            merge_sql: format!(
                "INSERT INTO {qualified_table} ({column_list}) SELECT {staged_values} FROM {POSTGRES_COPY_STAGE_TABLE} ORDER BY {POSTGRES_COPY_STAGE_ORDINAL}"
            ),
        }
    }

    fn copy_plan(
        &self,
        qualified_table: &str,
        target_columns: &[PostgresTargetColumn],
    ) -> PostgresCopyPlan {
        debug_assert_eq!(self.schema.fields.len(), self.columns.len());
        let column_list = self.column_list();
        if self.copies_exactly(target_columns) {
            return PostgresCopyPlan {
                copy_sql: format!(
                    "COPY {qualified_table} ({column_list}) FROM STDIN (FORMAT binary)"
                ),
                staging: None,
            };
        }
        PostgresCopyPlan {
            copy_sql: format!(
                "COPY {POSTGRES_COPY_STAGE_TABLE} ({column_list}) FROM STDIN (FORMAT binary)"
            ),
            staging: Some(self.staging(qualified_table)),
        }
    }
}

#[cfg(feature = "postgres-rust-adapter")]
fn postgres_target_columns(
    transaction: &mut postgres::Transaction<'_>,
    qualified_table: &str,
) -> RegistryResult<Vec<PostgresTargetColumn>> {
    transaction
        .query(POSTGRES_TARGET_COLUMN_TYPES_SQL, &[&qualified_table])
        .and_then(|rows| {
            rows.iter()
                .map(|row| {
                    Ok(PostgresTargetColumn {
                        name: row.try_get(0)?,
                        type_oid: row.try_get(1)?,
                    })
                })
                .collect()
        })
        .map_err(|error| local_endpoint_failed("postgres rust adapter", error.to_string()))
}
