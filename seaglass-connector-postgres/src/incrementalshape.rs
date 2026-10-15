macro_rules! postgres_incremental_shape_methods {
    () => {
        fn approved_incremental_shape<'a>(
            &'a self,
            params: &'a std::collections::BTreeMap<String, AbiValue>,
        ) -> RegistryResult<PostgresIncrementalShape<'a>> {
            let mode = string_param(params, POSTGRES_INCREMENTAL_MODE_PARAM)
                .unwrap_or(POSTGRES_INCREMENTAL_FULL);
            ensure_allowed(
                "postgres source",
                "Postgres incremental mode",
                mode,
                &self.policy.allowed_incremental_modes,
            )?;
            match mode {
                POSTGRES_INCREMENTAL_FULL => Ok(PostgresIncrementalShape::FullSnapshot),
                POSTGRES_INCREMENTAL_CURSOR => {
                    let cursor = self.approved_cursor_page(params)?;
                    let start = required_string_param(
                        "postgres source",
                        params,
                        POSTGRES_CURSOR_START_PARAM,
                    )?;
                    let end = required_string_param(
                        "postgres source",
                        params,
                        POSTGRES_CURSOR_END_PARAM,
                    )?;
                    validate_postgres_cursor_bound(start)?;
                    validate_postgres_cursor_bound(end)?;
                    Ok(PostgresIncrementalShape::CursorWindow { cursor, start, end })
                }
                POSTGRES_INCREMENTAL_BOOKMARK => {
                    let cursor = self.approved_cursor_page(params)?;
                    let bookmark_ref = required_string_param(
                        "postgres source",
                        params,
                        POSTGRES_BOOKMARK_REF_PARAM,
                    )?;
                    validate_postgres_bookmark_ref(bookmark_ref)?;
                    let bookmark_hash = hash_redacted(bookmark_ref);
                    ensure_allowed(
                        "postgres source",
                        "Postgres bookmark hash",
                        &bookmark_hash,
                        &self.policy.allowed_bookmark_hashes,
                    )?;
                    Ok(PostgresIncrementalShape::BookmarkResume {
                        cursor,
                        bookmark_hash,
                    })
                }
                _ => Err(local_endpoint_denied(
                    "postgres source",
                    "unsupported Postgres incremental mode",
                )),
            }
        }
    };
}
