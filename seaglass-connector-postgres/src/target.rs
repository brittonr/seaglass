macro_rules! postgres_target_methods {
    () => {
        fn approved_target<'a>(
            &'a self,
            function: &str,
            params: &'a std::collections::BTreeMap<String, AbiValue>,
        ) -> RegistryResult<PostgresRequestTarget<'a>> {
            ensure_no_raw_secret_params(function, params)?;
            let endpoint = required_string_param(function, params, POSTGRES_ENDPOINT_PARAM)?;
            let database = required_string_param(function, params, POSTGRES_DATABASE_PARAM)?;
            let schema = required_string_param(function, params, POSTGRES_SCHEMA_PARAM)?;
            let credential_ref =
                required_string_param(function, params, POSTGRES_CREDENTIAL_REF_PARAM)?;
            let tls_mode = required_string_param(function, params, POSTGRES_TLS_MODE_PARAM)?;
            ensure_allowed(
                function,
                "Postgres endpoint",
                endpoint,
                &self.policy.allowed_endpoints,
            )?;
            ensure_allowed(
                function,
                "Postgres database",
                database,
                &self.policy.allowed_databases,
            )?;
            ensure_allowed(
                function,
                "Postgres schema",
                schema,
                &self.policy.allowed_schemas,
            )?;
            ensure_allowed(
                function,
                "Postgres credential reference",
                credential_ref,
                &self.policy.allowed_credential_refs,
            )?;
            ensure_allowed(
                function,
                "Postgres TLS mode",
                tls_mode,
                &self.policy.allowed_tls_modes,
            )?;
            Ok(PostgresRequestTarget {
                endpoint,
                database,
                schema,
                credential_ref,
                tls_mode,
            })
        }
    };
}
