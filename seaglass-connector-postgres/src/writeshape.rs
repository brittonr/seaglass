macro_rules! postgres_write_shape_methods {
    () => {
        pub(crate) fn approved_write_shape<'a>(
            &'a self,
            params: &'a std::collections::BTreeMap<String, AbiValue>,
        ) -> RegistryResult<PostgresWriteShape<'a>> {
            let table = required_string_param("postgres sink", params, POSTGRES_TABLE_PARAM)?;
            validate_postgres_identifier!("postgres sink", table)?;
            ensure_allowed(
                "postgres sink",
                "Postgres table",
                table,
                &self.policy.allowed_tables,
            )?;
            let write_mode =
                required_string_param("postgres sink", params, POSTGRES_WRITE_MODE_PARAM)?;
            let conflict_policy =
                required_string_param("postgres sink", params, POSTGRES_CONFLICT_POLICY_PARAM)?;
            let transaction_mode =
                required_string_param("postgres sink", params, POSTGRES_TRANSACTION_MODE_PARAM)?;
            ensure_allowed(
                "postgres sink",
                "Postgres write mode",
                write_mode,
                &self.policy.allowed_write_modes,
            )?;
            ensure_allowed(
                "postgres sink",
                "Postgres conflict policy",
                conflict_policy,
                &self.policy.allowed_conflict_policies,
            )?;
            ensure_allowed(
                "postgres sink",
                "Postgres transaction mode",
                transaction_mode,
                &self.policy.allowed_transaction_modes,
            )?;
            if write_mode == POSTGRES_WRITE_OVERWRITE
                && conflict_policy != POSTGRES_CONFLICT_REPLACE
            {
                return Err(local_endpoint_denied(
                    "postgres sink",
                    "overwrite requires replace conflict policy",
                ));
            }
            let conflict = if write_mode == POSTGRES_WRITE_UPSERT {
                if conflict_policy != POSTGRES_CONFLICT_UPSERT {
                    return Err(local_endpoint_denied(
                        "postgres sink",
                        "upsert requires explicit upsert conflict policy",
                    ));
                }
                let target =
                    required_string_param("postgres sink", params, POSTGRES_CONFLICT_TARGET_PARAM)?;
                ensure_allowed(
                    "postgres sink",
                    "Postgres conflict target",
                    target,
                    &self.policy.allowed_conflict_targets,
                )?;
                let action =
                    required_string_param("postgres sink", params, POSTGRES_CONFLICT_ACTION_PARAM)?;
                ensure_allowed(
                    "postgres sink",
                    "Postgres conflict action",
                    action,
                    &self.policy.allowed_conflict_actions,
                )?;
                let key_columns = parse_postgres_column_list(PostgresColumnList {
                    function: "postgres sink",
                    value: required_string_param(
                        "postgres sink",
                        params,
                        POSTGRES_KEY_COLUMNS_PARAM,
                    )?,
                })?;
                for column in &key_columns {
                    ensure_allowed(
                        "postgres sink",
                        "Postgres key column",
                        column,
                        &self.policy.allowed_key_columns,
                    )?;
                }
                let update_columns = match string_param(params, POSTGRES_UPDATE_COLUMNS_PARAM) {
                    Some(columns) => parse_postgres_column_list(PostgresColumnList {
                        function: "postgres sink",
                        value: columns,
                    })?,
                    None => Vec::new(),
                };
                for column in &update_columns {
                    ensure_allowed(
                        "postgres sink",
                        "Postgres update column",
                        column,
                        &self.policy.allowed_update_columns,
                    )?;
                }
                Some(PostgresConflictShape {
                    target,
                    key_columns,
                    action,
                    update_columns,
                })
            } else {
                let has_conflict_target =
                    string_param(params, POSTGRES_CONFLICT_TARGET_PARAM).is_some();
                let has_key_columns = string_param(params, POSTGRES_KEY_COLUMNS_PARAM).is_some();
                let has_conflict_action =
                    string_param(params, POSTGRES_CONFLICT_ACTION_PARAM).is_some();
                let has_update_columns =
                    string_param(params, POSTGRES_UPDATE_COLUMNS_PARAM).is_some();
                let has_conflict_identity = has_conflict_target || has_key_columns;
                let has_conflict_behavior = has_conflict_action || has_update_columns;
                if has_conflict_identity || has_conflict_behavior {
                    return Err(local_endpoint_denied(
                        "postgres sink",
                        "conflict target parameters require upsert write mode",
                    ));
                }
                None
            };
            Ok(PostgresWriteShape {
                table,
                write_mode,
                conflict_policy,
                transaction_mode,
                conflict,
            })
        }
    };
}
