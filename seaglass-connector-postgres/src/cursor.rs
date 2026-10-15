macro_rules! postgres_cursor_methods {
    () => {
        fn approved_cursor_page<'a>(
            &'a self,
            params: &'a std::collections::BTreeMap<String, AbiValue>,
        ) -> RegistryResult<PostgresCursorPage<'a>> {
            let cursor_column =
                required_string_param("postgres source", params, POSTGRES_CURSOR_COLUMN_PARAM)?;
            validate_postgres_identifier!("postgres source", cursor_column)?;
            ensure_allowed(
                "postgres source",
                "Postgres cursor column",
                cursor_column,
                &self.policy.allowed_cursor_columns,
            )?;
            let ordering =
                required_string_param("postgres source", params, POSTGRES_CURSOR_ORDER_PARAM)?;
            ensure_allowed(
                "postgres source",
                "Postgres cursor ordering",
                ordering,
                &self.policy.allowed_cursor_orderings,
            )?;
            let page_rows = required_u64_param(
                "postgres source",
                params,
                POSTGRES_CURSOR_PAGE_SIZE_PARAM,
                self.policy.max_cursor_page_rows,
            )?;
            let max_pages = required_u32_param(
                "postgres source",
                params,
                POSTGRES_CURSOR_MAX_PAGES_PARAM,
                self.policy.max_cursor_pages,
            )?;
            let policy_version = required_string_param(
                "postgres source",
                params,
                POSTGRES_CURSOR_POLICY_VERSION_PARAM,
            )?;
            validate_postgres_policy_version(policy_version)?;
            ensure_allowed(
                "postgres source",
                "Postgres cursor policy version",
                policy_version,
                &self.policy.allowed_cursor_policy_versions,
            )?;
            Ok(PostgresCursorPage {
                cursor_column,
                ordering,
                page_rows,
                max_pages,
                policy_version,
            })
        }
    };
}
