#[cfg(feature = "postgres-rust-adapter")]
impl PostgresClient for PostgresRustNetworkAdapter {
    fn read(
        &self,
        target: &PostgresRequestTarget<'_>,
        query: &PostgresReadShape<'_>,
        incremental: &PostgresIncrementalShape<'_>,
        _format: DataPlaneFormat,
    ) -> RegistryResult<PostgresMaterial> {
        self.connection.matches_target(target)?;
        let mut client = self.connect()?;
        client
            .execute(
                "SET statement_timeout = $1",
                &[&self.bounded_statement_timeout_ms()?],
            )
            .map_err(|error| local_endpoint_failed("postgres rust adapter", error.to_string()))?;
        let (base_sql, query_identity) = match query {
            PostgresReadShape::Table { table } => {
                validate_postgres_identifier!("postgres rust adapter", table)?;
                let sql = format!(
                    "SELECT * FROM {}.{}",
                    quote_postgres_identifier(target.schema),
                    quote_postgres_identifier(table),
                );
                (sql, hash_redacted(table))
            }
            PostgresReadShape::Query { query, query_hash } => {
                validate_postgres_read_query(query)?;
                (query.to_string(), query_hash.clone())
            }
        };
        let (sql, row_count, bookmark_ref, cursor_ref) = match incremental {
            PostgresIncrementalShape::FullSnapshot => {
                let sql = format!("SELECT count(*)::bigint FROM ({base_sql}) AS seaglass_source");
                let row = client.query_one(&sql, &[]).map_err(|error| {
                    local_endpoint_failed("postgres rust adapter", error.to_string())
                })?;
                let row_count_i64: i64 = row.try_get(0).map_err(|error| {
                    local_endpoint_failed("postgres rust adapter", error.to_string())
                })?;
                (sql, row_count_i64, None, None)
            }
            PostgresIncrementalShape::CursorWindow { cursor, start, end } => {
                validate_postgres_identifier!("postgres rust adapter", cursor.cursor_column)?;
                let row_window = cursor
                    .page_rows
                    .saturating_mul(u64::from(cursor.max_pages))
                    .min(self.connection.max_rows);
                let order = if cursor.ordering == POSTGRES_CURSOR_ORDER_DESC {
                    "DESC"
                } else {
                    "ASC"
                };
                let cursor_ident = quote_postgres_identifier(cursor.cursor_column);
                let sql = format!(
                    "SELECT count(*)::bigint FROM (SELECT 1 FROM ({base_sql}) AS seaglass_source WHERE {cursor_ident}::text >= $1 AND {cursor_ident}::text < $2 ORDER BY {cursor_ident} {order} LIMIT {row_window}) AS seaglass_page"
                );
                let row = client.query_one(&sql, &[start, end]).map_err(|error| {
                    local_endpoint_failed("postgres rust adapter", error.to_string())
                })?;
                let row_count_i64: i64 = row.try_get(0).map_err(|error| {
                    local_endpoint_failed("postgres rust adapter", error.to_string())
                })?;
                let state_ref = format!(
                    "{}:{}:{}:{}:{}:{}:{}:{}",
                    target.endpoint,
                    target.database,
                    target.schema,
                    query_identity,
                    cursor.cursor_column,
                    cursor.ordering,
                    cursor.policy_version,
                    hash_redacted(end),
                );
                (
                    sql,
                    row_count_i64,
                    Some(format!("pg-bookmark:{}", hash_redacted(&state_ref))),
                    Some(format!("pg-cursor:{}", hash_redacted(&state_ref))),
                )
            }
            PostgresIncrementalShape::BookmarkResume { .. } => {
                return Err(local_endpoint_denied(
                    "postgres rust adapter",
                    "bookmark_resume requires a host-resolved cursor window in this adapter slice",
                ));
            }
        };
        let row_count = u64::try_from(row_count).map_err(|_| {
            local_endpoint_failed("postgres rust adapter", "Postgres row count was negative")
        })?;
        if row_count > self.connection.max_rows {
            return Err(local_endpoint_denied(
                "postgres rust adapter",
                "Postgres read exceeded host row limit",
            ));
        }
        let bytes = format!(
            "postgres-row-count:{}:{}:{}",
            query_identity,
            row_count,
            hash_redacted(&sql)
        )
        .into_bytes();
        let payload_bytes = u64::try_from(bytes.len())
            .map_err(|error| local_endpoint_failed("postgres rust adapter", error.to_string()))?;
        if payload_bytes > self.connection.max_payload_bytes {
            return Err(local_endpoint_denied(
                "postgres rust adapter",
                "Postgres read exceeded host payload limit",
            ));
        }
        Ok(PostgresMaterial {
            bytes,
            row_count: Some(row_count),
            schema_hash: hash_redacted(&format!(
                "{}:{}:{}:{}",
                target.endpoint, target.database, target.schema, query_identity
            )),
            transaction_ref: None,
            bookmark_ref,
            cursor_ref,
        })
    }
    fn discover_schema(
        &self,
        target: &PostgresRequestTarget<'_>,
        table: &str,
    ) -> RegistryResult<PostgresSchemaDiscovery> {
        self.connection.matches_target(target)?;
        validate_postgres_identifier!("postgres rust adapter", table)?;
        let mut client = self.connect()?;
        client
            .execute(
                "SET statement_timeout = $1",
                &[&self.bounded_statement_timeout_ms()?],
            )
            .map_err(|error| local_endpoint_failed("postgres rust adapter", error.to_string()))?;
        let rows = client
            .query(
                "SELECT column_name, data_type, is_nullable FROM information_schema.columns WHERE table_schema = $1 AND table_name = $2 ORDER BY ordinal_position",
                &[&target.schema, &table],
            )
            .map_err(|error| local_endpoint_failed("postgres rust adapter", error.to_string()))?;
        let fields = rows
            .iter()
            .map(|row| {
                let name: String = row.try_get(0).map_err(|error| {
                    local_endpoint_failed("postgres rust adapter", error.to_string())
                })?;
                validate_postgres_identifier!("postgres rust adapter", &name)?;
                let data_type: String = row.try_get(1).map_err(|error| {
                    local_endpoint_failed("postgres rust adapter", error.to_string())
                })?;
                let nullable: String = row.try_get(2).map_err(|error| {
                    local_endpoint_failed("postgres rust adapter", error.to_string())
                })?;
                Ok(FieldSchema {
                    name,
                    data_type: postgres_abi_type(&data_type),
                    nullable: nullable == "YES",
                })
            })
            .collect::<RegistryResult<Vec<_>>>()?;
        let schema = TableSchema { fields };
        let schema_hash =
            hash_redacted(&serde_json::to_string(&schema).map_err(|error| {
                local_endpoint_failed("postgres rust adapter", error.to_string())
            })?);
        Ok(PostgresSchemaDiscovery {
            schema,
            schema_hash,
            table_identity_hash: hash_redacted(&format!(
                "{}:{}:{}:{}",
                target.endpoint, target.database, target.schema, table
            )),
        })
    }
    fn write(
        &self,
        target: &PostgresRequestTarget<'_>,
        write: &PostgresWriteShape<'_>,
        rows: &PostgresMaterializedRows,
    ) -> RegistryResult<PostgresMaterial> {
        self.connection.matches_target(target)?;
        validate_postgres_identifier!("postgres rust adapter", write.table)?;
        if write.transaction_mode != POSTGRES_TRANSACTION_SINGLE {
            return Err(local_endpoint_denied(
                "postgres rust adapter",
                "Postgres Rust adapter sink requires single_transaction",
            ));
        }
        if write.write_mode == POSTGRES_WRITE_OVERWRITE
            && write.conflict_policy != POSTGRES_CONFLICT_REPLACE
        {
            return Err(local_endpoint_denied(
                "postgres rust adapter",
                "Postgres overwrite requires replace conflict policy",
            ));
        }
        if rows.row_count > self.connection.max_rows {
            return Err(local_endpoint_denied(
                "postgres rust adapter",
                "Postgres sink exceeded host row limit",
            ));
        }
        validate_postgres_rust_shared_sink_policy(
            target,
            write,
            rows,
            Some(self.bounded_statement_timeout_u64()?),
        )?;
        let mut client = self.connect()?;
        client
            .execute(
                "SET statement_timeout = $1",
                &[&self.bounded_statement_timeout_ms()?],
            )
            .map_err(|error| local_endpoint_failed("postgres rust adapter", error.to_string()))?;
        let mut transaction = client
            .transaction()
            .map_err(|error| local_endpoint_failed("postgres rust adapter", error.to_string()))?;
        let qualified_table = format!(
            "{}.{}",
            quote_postgres_identifier(target.schema),
            quote_postgres_identifier(write.table)
        );
        if write.write_mode == POSTGRES_WRITE_OVERWRITE {
            let truncate_sql = format!("TRUNCATE TABLE {qualified_table}");
            transaction.execute(&truncate_sql, &[]).map_err(|error| {
                local_endpoint_failed("postgres rust adapter", error.to_string())
            })?;
        }
        let mut affected_rows = 0_u64;
        for row in &rows.rows {
            let (sql, binds) =
                postgres_insert_statement(&qualified_table, &rows.schema, row, write)?;
            let bind_refs = binds
                .iter()
                .map(|value| value as &(dyn postgres::types::ToSql + Sync))
                .collect::<Vec<_>>();
            let inserted = transaction.execute(&sql, &bind_refs).map_err(|error| {
                local_endpoint_failed("postgres rust adapter", error.to_string())
            })?;
            affected_rows = affected_rows.checked_add(inserted).ok_or_else(|| {
                local_endpoint_failed(
                    "postgres rust adapter",
                    "Postgres inserted row count overflowed",
                )
            })?;
        }
        transaction
            .commit()
            .map_err(|error| local_endpoint_failed("postgres rust adapter", error.to_string()))?;
        Ok(PostgresMaterial {
            bytes: Vec::new(),
            row_count: Some(affected_rows),
            schema_hash: rows.schema_hash.clone(),
            transaction_ref: Some(hash_redacted(&format!(
                "{}:{}:{}:{}:{}",
                target.endpoint, target.database, target.schema, write.table, rows.data_hash
            ))),
            bookmark_ref: None,
            cursor_ref: None,
        })
    }
}
