macro_rules! postgres_schema_validation_methods {
    () => {
        fn validate_schema_discovery(
            &self,
            discovery: &PostgresSchemaDiscovery,
        ) -> RegistryResult<()> {
            let field_count = u32::try_from(discovery.schema.fields.len()).map_err(|error| {
                local_endpoint_denied("postgres schema discovery", error.to_string())
            })?;
            if field_count > self.policy.max_schema_fields {
                return Err(local_endpoint_denied(
                    "postgres schema discovery",
                    "Postgres schema discovery response exceeds host field limit",
                ));
            }
            for field in &discovery.schema.fields {
                validate_postgres_identifier!("postgres schema discovery", &field.name)?;
            }
            debug_assert!(field_count <= self.policy.max_schema_fields);
            debug_assert!(
                discovery
                    .schema
                    .fields
                    .iter()
                    .all(|field| !field.name.is_empty())
            );
            Ok(())
        }
    };
}
