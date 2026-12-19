/// Table-scoped object names derived from one write; none carries a raw value.
#[derive(Debug, Clone)]
struct MysqlWriteNames {
    table: String,
    staging: String,
    retired: String,
}

impl MysqlWriteNames {
    fn new(plan: &MysqlSinkPlan) -> Self {
        let database = &plan.target.database;
        let qualify = |table: &str| format!("{}.{}", quote_mysql_identifier(database), quote_mysql_identifier(table));
        let token = hash_redacted(&format!(
            "{}:{}:{}",
            plan.table,
            plan.write_mode.as_str(),
            plan.rows.data_hash
        ));
        Self {
            table: qualify(&plan.table),
            staging: qualify(&format!("sgstage_{token}")),
            retired: qualify(&format!("sgretired_{token}")),
        }
    }
}

/// Whether an existing table's storage engine commits and rolls back rows atomically.
fn is_transactional_mysql_engine(engine: &str) -> bool {
    engine.eq_ignore_ascii_case(MYSQL_TRANSACTIONAL_ENGINE)
}

fn refuse_non_transactional(facts: &MysqlTableFacts, mode: MysqlWriteMode) -> RegistryResult<()> {
    if is_transactional_mysql_engine(&facts.engine) {
        return Ok(());
    }
    Err(local_endpoint_denied(
        MYSQL_SINK_FUNCTION,
        format!(
            "MySQL table {} uses the {} storage engine, which is not transactional; {} is refused before any row is written",
            facts.name,
            facts.engine,
            mode.as_str()
        ),
    ))
}

/// Append inserts by column name, so the payload must name exactly the table's columns.
fn validate_mysql_append_columns(facts: &MysqlTableFacts, rows: &MysqlSinkRows) -> RegistryResult<()> {
    let is_same_set = facts.columns.len() == rows.columns.len()
        && rows.columns.iter().all(|column| {
            facts
                .columns
                .iter()
                .any(|existing| existing.eq_ignore_ascii_case(&column.name))
        });
    if is_same_set {
        return Ok(());
    }
    Err(local_endpoint_denied(
        MYSQL_SINK_FUNCTION,
        format!(
            "append requires a compatible schema: table {} has columns [{}], payload has [{}]",
            facts.name,
            facts.columns.join(", "),
            rows.columns
                .iter()
                .map(|column| column.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ),
    ))
}

fn mysql_insert_sql(target: &str, rows: &MysqlSinkRows) -> String {
    let names = rows
        .columns
        .iter()
        .map(|column| quote_mysql_identifier(&column.name))
        .collect::<Vec<_>>()
        .join(", ");
    let placeholders = vec!["?"; rows.columns.len()].join(", ");
    format!("INSERT INTO {target} ({names}) VALUES ({placeholders})")
}

fn mysql_create_sql(target: &str, rows: &MysqlSinkRows) -> String {
    let columns = rows
        .columns
        .iter()
        .map(|column| format!("{} {}", quote_mysql_identifier(&column.name), column.declared))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "CREATE TABLE {target} ({columns}) ENGINE={MYSQL_TRANSACTIONAL_ENGINE} DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_bin"
    )
}

/// Bind values in row order; the payload is columnar.
fn mysql_bind_rows(rows: &MysqlSinkRows) -> RegistryResult<Vec<Vec<MysqlBindValue>>> {
    let height = usize::try_from(rows.row_count)
        .map_err(|error| local_endpoint_failed(MYSQL_SINK_FUNCTION, error))?;
    (0..height)
        .map(|row| {
            rows.columns
                .iter()
                .map(|column| {
                    column.values.get(row).cloned().ok_or_else(|| {
                        local_endpoint_failed(MYSQL_SINK_FUNCTION, "MySQL sink column is shorter than the payload")
                    })
                })
                .collect()
        })
        .collect()
}

/// Decide how to publish the rows from the existing table's facts; no row is written here.
#[cfg_attr(
    dylint,
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "each write mode must spell out its existing-table behavior"
    )
)]
fn plan_mysql_write(plan: &MysqlSinkPlan, existing: Option<&MysqlTableFacts>) -> RegistryResult<MysqlWritePlan> {
    let names = MysqlWriteNames::new(plan);
    let rows = mysql_bind_rows(&plan.rows)?;
    debug_assert_eq!(u64::try_from(rows.len()).ok(), Some(plan.rows.row_count));
    let staged = |publish: MysqlPublish, publish_sql: String, drop_retired_sql: Option<String>, rows| MysqlWritePlan {
        publish,
        create_staging_sql: Some(mysql_create_sql(&names.staging, &plan.rows)),
        insert_sql: mysql_insert_sql(&names.staging, &plan.rows),
        publish_sql: Some(publish_sql),
        drop_retired_sql,
        drop_staging_sql: Some(format!("DROP TABLE IF EXISTS {}", names.staging)),
        rows,
    };
    let rename_into_place = format!("RENAME TABLE {} TO {}", names.staging, names.table);
    match (plan.write_mode, existing) {
        (MysqlWriteMode::CreateNew, Some(facts)) => Err(local_endpoint_denied(
            MYSQL_SINK_FUNCTION,
            format!("create_new refuses existing table {}; use replace or append", facts.name),
        )),
        (MysqlWriteMode::CreateNew | MysqlWriteMode::Replace, None) => {
            Ok(staged(MysqlPublish::RenameStaging, rename_into_place, None, rows))
        }
        (MysqlWriteMode::Replace, Some(facts)) => {
            refuse_non_transactional(facts, plan.write_mode)?;
            let swap = format!(
                "RENAME TABLE {} TO {}, {} TO {}",
                names.table, names.retired, names.staging, names.table
            );
            Ok(staged(
                MysqlPublish::SwapStaging,
                swap,
                Some(format!("DROP TABLE {}", names.retired)),
                rows,
            ))
        }
        (MysqlWriteMode::Append, None) => Err(local_endpoint_failed(
            MYSQL_SINK_FUNCTION,
            format!("append requires an existing table {}", plan.table),
        )),
        (MysqlWriteMode::Append, Some(facts)) => {
            refuse_non_transactional(facts, plan.write_mode)?;
            validate_mysql_append_columns(facts, &plan.rows)?;
            Ok(MysqlWritePlan {
                publish: MysqlPublish::Append,
                create_staging_sql: None,
                insert_sql: mysql_insert_sql(&names.table, &plan.rows),
                publish_sql: None,
                drop_retired_sql: None,
                drop_staging_sql: None,
                rows,
            })
        }
    }
}
