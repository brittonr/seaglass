fn abi_limits() -> AbiLimits {
    AbiLimits {
        max_name_bytes: 64,
        max_parameters: 8,
        max_plan_depth: 4,
        max_plan_steps: 8,
        max_payload_bytes: 16,
        max_rows: 4,
        max_endpoint_bytes: 64,
    }
}

#[derive(Debug, Clone, Default)]
struct FakePostgresClient {
    reads: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
    writes: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
}

impl PostgresClient for FakePostgresClient {
    fn read(
        &self,
        target: &PostgresRequestTarget<'_>,
        query: &PostgresReadShape<'_>,
        incremental: &PostgresIncrementalShape<'_>,
        _format: DataPlaneFormat,
    ) -> RegistryResult<PostgresMaterial> {
        self.reads
            .lock()
            .expect("fake postgres read lock")
            .push(format!(
                "{}|{}|{}|{:?}|{:?}",
                target.endpoint, target.database, target.schema, query, incremental
            ));
        Ok(PostgresMaterial {
            bytes: b"postgres-source".to_vec(),
            row_count: Some(2),
            schema_hash: "pg-schema-hash".to_string(),
            transaction_ref: None,
            bookmark_ref: Some("pg-bookmark:next-fixture".to_string()),
            cursor_ref: Some("cursor:people:id:42".to_string()),
        })
    }

    fn discover_schema(
        &self,
        target: &PostgresRequestTarget<'_>,
        table: &str,
    ) -> RegistryResult<PostgresSchemaDiscovery> {
        Ok(PostgresSchemaDiscovery {
            schema: TableSchema {
                fields: vec![
                    FieldSchema {
                        name: "id".to_string(),
                        data_type: AbiDataType::Int64,
                        nullable: false,
                    },
                    FieldSchema {
                        name: "email".to_string(),
                        data_type: AbiDataType::Utf8,
                        nullable: true,
                    },
                ],
            },
            schema_hash: hash_redacted("public.people.id.email"),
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
        self.writes
            .lock()
            .expect("fake postgres write lock")
            .push(format!(
                "{}|{}|{}|{}|{}|{}|{}|{}",
                target.endpoint,
                target.database,
                target.schema,
                write.table,
                write.write_mode,
                write.conflict_policy,
                write
                    .conflict
                    .as_ref()
                    .map(|conflict| format!(
                        "{}:{}:{}:{}",
                        conflict.target,
                        conflict.key_columns.join(","),
                        conflict.action,
                        conflict.update_columns.join(","),
                    ))
                    .unwrap_or_else(|| "no-conflict".to_string()),
                rows.row_count,
            ));
        Ok(PostgresMaterial {
            bytes: Vec::new(),
            row_count: Some(rows.row_count),
            schema_hash: rows.schema_hash.clone(),
            transaction_ref: Some("tx-commit-fixture".to_string()),
            bookmark_ref: None,
            cursor_ref: None,
        })
    }
}
