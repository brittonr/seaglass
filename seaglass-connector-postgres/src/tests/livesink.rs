// Default-off live sink tests; same opt-in as `tests/live.rs`. They compare
// the binary COPY paths with the prepared per-row INSERT path on generated rows.

#[cfg(feature = "postgres-rust-adapter")]
#[derive(Debug, Clone, Copy)]
enum PostgresLiveSinkPath {
    /// Binary COPY into an emptied table.
    Append,
    /// TRUNCATE then binary COPY.
    Overwrite,
    /// Prepared per-row INSERT with `ON CONFLICT (id) DO NOTHING`.
    Upsert,
}

#[cfg(feature = "postgres-rust-adapter")]
impl PostgresLiveSinkPath {
    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "each live sink path maps to its own write policy"
        )
    )]
    fn write_shape(self, table: &str) -> PostgresWriteShape<'_> {
        let (write_mode, conflict_policy, conflict) = match self {
            Self::Append => (POSTGRES_WRITE_APPEND, POSTGRES_CONFLICT_ERROR, None),
            Self::Overwrite => (POSTGRES_WRITE_OVERWRITE, POSTGRES_CONFLICT_REPLACE, None),
            Self::Upsert => (
                POSTGRES_WRITE_UPSERT,
                POSTGRES_CONFLICT_UPSERT,
                Some(PostgresConflictShape {
                    target: "live:id",
                    key_columns: vec!["id"],
                    action: POSTGRES_CONFLICT_ACTION_NOTHING,
                    update_columns: Vec::new(),
                }),
            ),
        };
        PostgresWriteShape {
            table,
            write_mode,
            conflict_policy,
            transaction_mode: POSTGRES_TRANSACTION_SINGLE,
            conflict,
        }
    }
}

/// A generated live table: its name and column DDL.
#[cfg(feature = "postgres-rust-adapter")]
#[derive(Debug, Clone, Copy)]
struct PostgresLiveTableSpec {
    table: &'static str,
    columns_ddl: &'static str,
}

#[cfg(feature = "postgres-rust-adapter")]
const POSTGRES_LIVE_NATIVE_DDL: &str =
    "(id bigint PRIMARY KEY, big bigint, ratio double precision, flag boolean, label text)";

#[cfg(feature = "postgres-rust-adapter")]
const POSTGRES_LIVE_MIXED_DDL: &str = "(id bigint PRIMARY KEY, small integer, label varchar(64), day date, seen_at timestamptz, clock time, ratio double precision)";

#[cfg(feature = "postgres-rust-adapter")]
struct PostgresLiveSinkTable<'a> {
    scratch: &'a PostgresLiveScratch,
    table: &'static str,
    qualified: String,
}

#[cfg(feature = "postgres-rust-adapter")]
impl<'a> PostgresLiveSinkTable<'a> {
    fn create(scratch: &'a PostgresLiveScratch, spec: PostgresLiveTableSpec) -> Result<Self, String> {
        let qualified = scratch.table(spec.table);
        scratch
            .admin()?
            .batch_execute(&format!(
                "DROP TABLE IF EXISTS {qualified}; CREATE TABLE {qualified} {}",
                spec.columns_ddl
            ))
            .map_err(|error| error.to_string())?;
        Ok(Self {
            scratch,
            table: spec.table,
            qualified,
        })
    }

    /// The COPY plan the adapter will choose for this table and row schema.
    fn copy_plan(&self, rows: &PostgresMaterializedRows) -> Result<PostgresCopyPlan, String> {
        let columns = postgres_sink_columns(&rows.schema).map_err(|error| error.to_string())?;
        let mut admin = self.scratch.admin()?;
        let mut transaction = admin.transaction().map_err(|error| error.to_string())?;
        let target_columns = postgres_target_columns(&mut transaction, &self.qualified)
            .map_err(|error| error.to_string())?;
        Ok(PostgresSinkLayout {
            schema: &rows.schema,
            columns: &columns,
        }
        .copy_plan(&self.qualified, &target_columns))
    }

    fn truncate(&self) -> Result<(), String> {
        self.scratch
            .admin()?
            .batch_execute(&format!("TRUNCATE TABLE {}", self.qualified))
            .map_err(|error| error.to_string())
    }

    fn write(
        &self,
        path: PostgresLiveSinkPath,
        rows: &PostgresMaterializedRows,
    ) -> Result<PostgresMaterial, String> {
        self.scratch
            .adapter(1_000_000)?
            .write(&self.scratch.target(), &path.write_shape(self.table), rows)
            .map_err(|error| error.to_string())
    }

    /// Every row rendered by the server's record output, in key order.
    fn contents(&self) -> Result<Vec<String>, String> {
        self.scratch
            .admin()?
            .query(
                &format!("SELECT t::text FROM {} AS t ORDER BY id", self.qualified),
                &[],
            )
            .and_then(|rows| rows.iter().map(|row| row.try_get(0)).collect())
            .map_err(|error| error.to_string())
    }

    /// Empty the table, write through `path`, and return the material and contents.
    fn round(
        &self,
        path: PostgresLiveSinkPath,
        rows: &PostgresMaterializedRows,
    ) -> Result<(PostgresMaterial, Vec<String>), String> {
        self.truncate()?;
        let material = self.write(path, rows)?;
        Ok((material, self.contents()?))
    }

    fn drop_table(self) -> Result<(), String> {
        postgres_live_drop_table(self.scratch, &self.qualified)
    }
}

#[cfg(feature = "postgres-rust-adapter")]
#[test]
#[ignore = "requires SEAGLASS_POSTGRES_RUST_ADAPTER_LIVE_SMOKE=1, host-owned PG* variables, and SEAGLASS_POSTGRES_SCRATCH_SCHEMA"]
fn postgres_rust_adapter_live_sink_copy_matches_insert_contents() -> Result<(), String> {
    let scratch = postgres_live_scratch()?;
    let table = PostgresLiveSinkTable::create(
        &scratch,
        PostgresLiveTableSpec {
            table: "seaglass_live_sink_native",
            columns_ddl: POSTGRES_LIVE_NATIVE_DDL,
        },
    )?;
    let rows = postgres_live_native_rows(168)?;
    assert_eq!(table.copy_plan(&rows)?.staging, None);
    let (overwrite, overwrite_contents) = table.round(PostgresLiveSinkPath::Overwrite, &rows)?;
    let (append, append_contents) = table.round(PostgresLiveSinkPath::Append, &rows)?;
    let (upsert, upsert_contents) = table.round(PostgresLiveSinkPath::Upsert, &rows)?;
    assert_eq!(overwrite.row_count, Some(168));
    assert_eq!(overwrite, append);
    assert_eq!(overwrite, upsert);
    assert_eq!(overwrite_contents.len(), 168);
    assert_eq!(overwrite_contents, upsert_contents);
    assert_eq!(append_contents, upsert_contents);
    for expected in [
        "NaN",
        "-Infinity",
        "-0",
        "-9223372036854775808",
        "9007199254740993",
        "日本語テキスト",
        "emoji 🦀🐘",
    ] {
        assert!(
            upsert_contents.iter().any(|row| row.contains(expected)),
            "missing {expected}"
        );
    }
    // Overwrite replaces the rows the upsert left behind.
    let replaced = table.write(PostgresLiveSinkPath::Overwrite, &rows)?;
    assert_eq!(replaced, overwrite);
    assert_eq!(table.contents()?, overwrite_contents);
    table.drop_table()
}

#[cfg(feature = "postgres-rust-adapter")]
#[test]
#[ignore = "requires SEAGLASS_POSTGRES_RUST_ADAPTER_LIVE_SMOKE=1, host-owned PG* variables, and SEAGLASS_POSTGRES_SCRATCH_SCHEMA"]
fn postgres_rust_adapter_live_sink_staged_copy_matches_insert_contents() -> Result<(), String> {
    let scratch = postgres_live_scratch()?;
    let table = PostgresLiveSinkTable::create(
        &scratch,
        PostgresLiveTableSpec {
            table: "seaglass_live_sink_mixed",
            columns_ddl: POSTGRES_LIVE_MIXED_DDL,
        },
    )?;
    let rows = postgres_live_mixed_rows(140)?;
    assert!(table.copy_plan(&rows)?.staging.is_some());
    let (append, append_contents) = table.round(PostgresLiveSinkPath::Append, &rows)?;
    let (overwrite, overwrite_contents) = table.round(PostgresLiveSinkPath::Overwrite, &rows)?;
    let (upsert, upsert_contents) = table.round(PostgresLiveSinkPath::Upsert, &rows)?;
    assert_eq!(append.row_count, Some(140));
    assert_eq!(append, overwrite);
    assert_eq!(append, upsert);
    assert_eq!(append_contents.len(), 140);
    assert_eq!(append_contents, upsert_contents);
    assert_eq!(overwrite_contents, upsert_contents);
    for expected in ["-2147483648", "0001-01-01", "23:59:59.999999", "Infinity"] {
        assert!(
            upsert_contents.iter().any(|row| row.contains(expected)),
            "missing {expected}"
        );
    }
    // A value the target column cannot hold fails the whole COPY transaction.
    let mut too_wide = rows.clone();
    too_wide.rows[0].values[1] = PostgresRowValue::I64(i64::MAX);
    table.truncate()?;
    assert!(table.write(PostgresLiveSinkPath::Append, &too_wide).is_err());
    assert!(table.contents()?.is_empty());
    table.drop_table()
}
