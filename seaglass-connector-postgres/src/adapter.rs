/// Concrete native Rust Postgres client behind the deterministic `PostgresClient` seam.
///
/// The adapter connects from host-resolved components and returns only bounded,
/// hash-friendly material to the provider. Normal unit tests should keep using
/// fake clients; this adapter is for explicit host-owned native shells.
#[cfg(feature = "postgres-rust-adapter")]
#[derive(Debug, Clone)]
pub struct PostgresRustNetworkAdapter {
    connection: PostgresRustConnection,
}

#[cfg(feature = "postgres-rust-adapter")]
impl PostgresRustNetworkAdapter {
    /// Create a concrete native Postgres adapter from host-owned authority.
    pub fn new(connection: PostgresRustConnection) -> Self {
        Self { connection }
    }

    /// Connect with the host statement timeout applied as a startup option.
    /// `SET` cannot take bind parameters, so the bounded integer is sent in the
    /// startup packet instead of a separate statement.
    fn connect(&self) -> RegistryResult<postgres::Client> {
        let statement_timeout_ms = self.bounded_statement_timeout_ms()?;
        let mut config = postgres::Config::new();
        config
            .host(&self.connection.host)
            .port(self.connection.tcp_service)
            .dbname(&self.connection.database)
            .user(&self.connection.credentials.username)
            .password(&self.connection.credentials.password)
            .options(&format!("-c statement_timeout={statement_timeout_ms}"))
            .connect_timeout(self.connection.connect_timeout);
        let tls_connector = native_tls::TlsConnector::builder()
            .build()
            .map_err(|error| local_endpoint_failed("postgres rust adapter", error.to_string()))?;
        let tls_connector = postgres_native_tls::MakeTlsConnector::new(tls_connector);
        config
            .connect(tls_connector)
            .map_err(|error| local_endpoint_failed("postgres rust adapter", error.to_string()))
    }

    fn bounded_statement_timeout_ms(&self) -> RegistryResult<i64> {
        let millis = self.connection.statement_timeout.as_millis();
        let timeout_millis = i64::try_from(millis)
            .map_err(|error| local_endpoint_denied("postgres rust adapter", error.to_string()))?;
        Ok(timeout_millis.max(1))
    }

    fn bounded_statement_timeout_u64(&self) -> RegistryResult<u64> {
        u64::try_from(self.bounded_statement_timeout_ms()?)
            .map_err(|error| local_endpoint_failed("postgres rust adapter", error.to_string()))
    }
}
