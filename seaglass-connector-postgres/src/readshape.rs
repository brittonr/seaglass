macro_rules! postgres_read_shape_methods {
    () => {
        fn approved_read_shape<'a>(
            &'a self,
            params: &'a std::collections::BTreeMap<String, AbiValue>,
        ) -> RegistryResult<PostgresReadShape<'a>> {
            match (
                string_param(params, POSTGRES_TABLE_PARAM),
                string_param(params, POSTGRES_QUERY_PARAM),
            ) {
                (Some(table), None) => {
                    validate_postgres_identifier!("postgres source", table)?;
                    ensure_allowed(
                        "postgres source",
                        "Postgres table",
                        table,
                        &self.policy.allowed_tables,
                    )?;
                    Ok(PostgresReadShape::Table { table })
                }
                (None, Some(query)) => {
                    validate_postgres_read_query(query)?;
                    let query_hash = hash_redacted(query.trim());
                    ensure_allowed(
                        "postgres source",
                        "Postgres query hash",
                        &query_hash,
                        &self.policy.allowed_query_hashes,
                    )?;
                    Ok(PostgresReadShape::Query { query, query_hash })
                }
                (Some(_), Some(_)) => Err(local_endpoint_failed(
                    "postgres source",
                    "provide either table or query, not both",
                )),
                (None, None) => Err(local_endpoint_failed(
                    "postgres source",
                    "missing required table or query parameter",
                )),
            }
        }
    };
}
