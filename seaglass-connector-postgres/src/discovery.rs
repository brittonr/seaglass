macro_rules! postgres_discovery_methods {
    () => {
        /// Discover an approved table schema through the deterministic client seam.
        pub fn discover_schema(
            &self,
            params: &std::collections::BTreeMap<String, AbiValue>,
            allowed_capabilities: &[ProviderCapability],
        ) -> RegistryResult<PostgresSchemaDiscovery> {
            ensure_local_endpoint_allowed(
                "postgres schema discovery",
                &[
                    ProviderCapability::SourceRead,
                    ProviderCapability::Network,
                    ProviderCapability::CredentialRef,
                ],
                allowed_capabilities,
                &self.allowed_capabilities,
            )?;
            let target = self.approved_target("postgres schema discovery", params)?;
            let table =
                required_string_param("postgres schema discovery", params, POSTGRES_TABLE_PARAM)?;
            validate_postgres_identifier!("postgres schema discovery", table)?;
            ensure_allowed(
                "postgres schema discovery",
                "Postgres table",
                table,
                &self.policy.allowed_tables,
            )?;
            let discovery = self.client.discover_schema(&target, table)?;
            self.validate_schema_discovery(&discovery)?;
            Ok(discovery)
        }
    };
}
