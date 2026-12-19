/// Concrete MySQL/MariaDB network client behind the `MysqlClient` seam.
///
/// Connects from host-resolved authority for each call, pins the session
/// (UTC time zone, strict SQL mode, utf8mb4), and returns bounded material.
/// Unit tests use fake clients; this adapter is for host-owned native shells.
#[cfg(feature = "mysql-rust-adapter")]
#[derive(Debug, Clone)]
pub struct MysqlRustNetworkAdapter {
    connection: MysqlRustConnection,
}

/// Session settings applied on every connection before any statement runs.
#[cfg(feature = "mysql-rust-adapter")]
const MYSQL_SESSION_SETUP: &[&str] = &[
    "SET NAMES utf8mb4",
    "SET SESSION time_zone = '+00:00'",
    "SET SESSION sql_mode = 'STRICT_ALL_TABLES,NO_ZERO_DATE,NO_ZERO_IN_DATE,ERROR_FOR_DIVISION_BY_ZERO,NO_ENGINE_SUBSTITUTION'",
];

#[cfg(feature = "mysql-rust-adapter")]
impl MysqlRustNetworkAdapter {
    /// Create the adapter from validated host-owned authority.
    pub fn new(connection: MysqlRustConnection) -> Self {
        Self { connection }
    }

    fn connect(&self) -> RegistryResult<mysql::Conn> {
        use mysql::prelude::Queryable;

        let authority = &self.connection;
        let mut builder = mysql::OptsBuilder::new()
            .ip_or_hostname(Some(authority.host.clone()))
            .tcp_port(authority.port)
            .db_name(Some(authority.database.clone()))
            .user(Some(authority.credentials.username.clone()))
            .pass(Some(authority.credentials.password.clone()))
            .prefer_socket(false)
            .tcp_connect_timeout(Some(authority.connect_timeout))
            .read_timeout(Some(authority.io_timeout))
            .write_timeout(Some(authority.io_timeout));
        if authority.tls_mode == MYSQL_TLS_REQUIRE {
            builder = builder.ssl_opts(
                mysql::SslOpts::default().with_root_cert_path(authority.tls_root_certificate.clone()),
            );
        }
        let mut connection =
            mysql::Conn::new(builder).map_err(|error| authority.redacted_failure(&error))?;
        for statement in MYSQL_SESSION_SETUP {
            connection
                .query_drop(statement)
                .map_err(|error| authority.redacted_failure(&error))?;
        }
        Ok(connection)
    }

    /// Collect at most `max_rows + 1` rows within the decoded-byte budget.
    fn collect_rows(
        &self,
        result: &mut mysql::QueryResult<'_, '_, '_, mysql::Binary>,
        statement: &MysqlReadStatement,
    ) -> RegistryResult<MysqlResultSet> {
        let columns = result
            .columns()
            .as_ref()
            .iter()
            .map(mysql_column_meta)
            .collect::<Vec<_>>();
        let mut rows = Vec::new();
        let mut decoded_bytes = 0_u64;
        for _ in 0..=statement.max_rows {
            let Some(row) = result.next() else {
                break;
            };
            let row = row.map_err(|error| self.connection.redacted_failure(&error))?;
            let cells = row.unwrap().into_iter().map(mysql_cell).collect::<Vec<_>>();
            for cell in &cells {
                decoded_bytes = decoded_bytes.saturating_add(mysql_cell_bytes(cell)?);
            }
            if decoded_bytes > statement.max_bytes {
                return Err(local_endpoint_denied(
                    MYSQL_SOURCE_FUNCTION,
                    "MySQL result exceeds the decoded payload byte limit",
                ));
            }
            rows.push(cells);
        }
        debug_assert!(u64::try_from(rows.len()).is_ok_and(|count| count <= statement.max_rows.saturating_add(1)));
        Ok(MysqlResultSet { columns, rows })
    }

    /// Insert every row inside one transaction; any failure rolls the transaction back.
    fn insert_rows(
        &self,
        connection: &mut mysql::Conn,
        insert_sql: &str,
        rows: Vec<Vec<MysqlBindValue>>,
    ) -> RegistryResult<u64> {
        use mysql::prelude::Queryable;

        let fail = |error: mysql::Error| self.connection.redacted_failure(&error);
        let mut transaction = connection.start_transaction(mysql::TxOpts::default()).map_err(fail)?;
        let statement = transaction.prep(insert_sql).map_err(fail)?;
        let mut affected = 0_u64;
        for (index, row) in rows.into_iter().enumerate() {
            let params = mysql::Params::Positional(row.into_iter().map(mysql_bind_value).collect());
            let inserted = transaction
                .exec_iter(&statement, params)
                .map(|result| result.affected_rows())
                .map_err(|error| {
                    local_endpoint_failed(
                        MYSQL_SINK_FUNCTION,
                        format!(
                            "MySQL sink row {} failed ({}); the transaction was rolled back",
                            index.saturating_add(1),
                            fail(error)
                        ),
                    )
                })?;
            affected = affected.saturating_add(inserted);
        }
        transaction.commit().map_err(fail)?;
        Ok(affected)
    }

    /// Fill and publish a staging table; drop it again if anything fails before publishing.
    fn write_staged(&self, connection: &mut mysql::Conn, plan: MysqlWritePlan) -> RegistryResult<u64> {
        use mysql::prelude::Queryable;

        let fail = |error: mysql::Error| self.connection.redacted_failure(&error);
        let missing = || local_endpoint_failed(MYSQL_ADAPTER_FUNCTION, "staged MySQL write plan is incomplete");
        let create_sql = plan.create_staging_sql.as_deref().ok_or_else(missing)?;
        let publish_sql = plan.publish_sql.as_deref().ok_or_else(missing)?;
        let drop_staging_sql = plan.drop_staging_sql.as_deref().ok_or_else(missing)?;
        connection.query_drop(create_sql).map_err(fail)?;
        let published = self
            .insert_rows(connection, &plan.insert_sql, plan.rows)
            .and_then(|rows| connection.query_drop(publish_sql).map(|()| rows).map_err(fail));
        let rows = match published {
            Ok(rows) => rows,
            Err(error) => {
                return Err(match connection.query_drop(drop_staging_sql) {
                    Ok(()) => error,
                    Err(cleanup) => local_endpoint_failed(
                        MYSQL_SINK_FUNCTION,
                        format!("{error}; dropping the staging table also failed: {}", fail(cleanup)),
                    ),
                });
            }
        };
        if let Some(drop_retired_sql) = plan.drop_retired_sql.as_deref() {
            connection.query_drop(drop_retired_sql).map_err(|error| {
                local_endpoint_failed(
                    MYSQL_SINK_FUNCTION,
                    format!(
                        "rows were published, but dropping the replaced table failed: {}",
                        fail(error)
                    ),
                )
            })?;
        }
        Ok(rows)
    }
}

#[cfg(feature = "mysql-rust-adapter")]
impl MysqlClient for MysqlRustNetworkAdapter {
    fn describe_table(
        &self,
        target: &MysqlRequestTarget<'_>,
        table: &str,
    ) -> RegistryResult<Option<MysqlTableFacts>> {
        use mysql::prelude::Queryable;

        self.connection.matches_target(target)?;
        validate_mysql_identifier(MYSQL_ADAPTER_FUNCTION, MysqlIdentifier { label: "table", value: table })?;
        let mut connection = self.connect()?;
        let fail = |error: mysql::Error| self.connection.redacted_failure(&error);
        let key = (target.database, table);
        let found: Vec<(String, Option<String>)> = connection
            .exec(
                "SELECT TABLE_NAME, ENGINE FROM information_schema.TABLES WHERE TABLE_SCHEMA = ? AND TABLE_NAME = ? AND TABLE_TYPE = 'BASE TABLE'",
                key,
            )
            .map_err(fail)?;
        let Some((name, engine)) = found.into_iter().next() else {
            return Ok(None);
        };
        let columns: Vec<String> = connection
            .exec(
                "SELECT COLUMN_NAME FROM information_schema.COLUMNS WHERE TABLE_SCHEMA = ? AND TABLE_NAME = ? ORDER BY ORDINAL_POSITION",
                key,
            )
            .map_err(fail)?;
        let primary_key: Vec<String> = connection
            .exec(
                "SELECT COLUMN_NAME FROM information_schema.KEY_COLUMN_USAGE WHERE TABLE_SCHEMA = ? AND TABLE_NAME = ? AND CONSTRAINT_NAME = 'PRIMARY' ORDER BY ORDINAL_POSITION",
                key,
            )
            .map_err(fail)?;
        debug_assert!(primary_key.len() <= columns.len());
        Ok(Some(MysqlTableFacts {
            name,
            engine: engine.unwrap_or_default(),
            columns,
            primary_key,
        }))
    }

    fn read(
        &self,
        target: &MysqlRequestTarget<'_>,
        statement: &MysqlReadStatement,
    ) -> RegistryResult<MysqlResultSet> {
        use mysql::prelude::Queryable;

        self.connection.matches_target(target)?;
        let mut connection = self.connect()?;
        let fail = |error: mysql::Error| self.connection.redacted_failure(&error);
        connection
            .query_drop(format!(
                "SET SESSION sql_select_limit = {}",
                statement.max_rows.saturating_add(1)
            ))
            .map_err(fail)?;
        let read_only = mysql::TxOpts::default().set_access_mode(Some(mysql::AccessMode::ReadOnly));
        let mut transaction = connection.start_transaction(read_only).map_err(fail)?;
        let collected = {
            let mut result = transaction.exec_iter(statement.sql.as_str(), ()).map_err(fail)?;
            self.collect_rows(&mut result, statement)
        }?;
        transaction.rollback().map_err(fail)?;
        Ok(collected)
    }

    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "each publish strategy must choose its statement sequence explicitly"
        )
    )]
    fn write(&self, target: &MysqlRequestTarget<'_>, plan: MysqlWritePlan) -> RegistryResult<u64> {
        self.connection.matches_target(target)?;
        let mut connection = self.connect()?;
        match plan.publish {
            MysqlPublish::Append => self.insert_rows(&mut connection, &plan.insert_sql, plan.rows),
            MysqlPublish::RenameStaging | MysqlPublish::SwapStaging => self.write_staged(&mut connection, plan),
        }
    }
}
