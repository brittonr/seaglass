/// Host-resolved Postgres credential material for the Rust network adapter.
///
/// This type is constructed only at the host shell boundary. It intentionally
/// redacts all fields from `Debug` output so endpoint params and receipts can
/// stay credential-reference-only.
#[cfg(feature = "postgres-rust-adapter")]
#[derive(Clone)]
pub struct PostgresResolvedCredentials {
    username: String,
    password: String,
}

#[cfg(feature = "postgres-rust-adapter")]
impl PostgresResolvedCredentials {
    /// Create resolved credentials after host policy has mapped a credential reference.
    pub fn new(username: impl Into<String>, password: impl Into<String>) -> RegistryResult<Self> {
        let username = username.into();
        let password = password.into();
        validate_resolved_postgres_secret(PostgresSecret {
            label: "postgres username",
            value: &username,
        })?;
        validate_resolved_postgres_secret(PostgresSecret {
            label: "postgres password",
            value: &password,
        })?;
        Ok(Self { username, password })
    }
}

#[cfg(feature = "postgres-rust-adapter")]
impl std::fmt::Debug for PostgresResolvedCredentials {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PostgresResolvedCredentials")
            .field("username", &"[REDACTED]")
            .field("password", &"[REDACTED]")
            .finish()
    }
}

/// Explicit host-owned connection options for the concrete Rust adapter.
#[cfg(feature = "postgres-rust-adapter")]
#[derive(Clone)]
pub struct PostgresRustConnectionOptions {
    pub endpoint: String,
    pub database: String,
    pub credential_ref: String,
    pub credentials: PostgresResolvedCredentials,
    pub tls_mode: String,
    pub connect_timeout: std::time::Duration,
    pub statement_timeout: std::time::Duration,
    pub max_rows: u64,
    pub max_payload_bytes: u64,
}

/// Host-owned connection policy for the concrete Rust Postgres adapter.
#[cfg(feature = "postgres-rust-adapter")]
#[derive(Clone)]
pub struct PostgresRustConnection {
    endpoint: String,
    host: String,
    tcp_service: u16,
    database: String,
    credential_ref: String,
    credentials: PostgresResolvedCredentials,
    tls_mode: String,
    connect_timeout: std::time::Duration,
    statement_timeout: std::time::Duration,
    max_rows: u64,
    max_payload_bytes: u64,
}

#[cfg(feature = "postgres-rust-adapter")]
impl std::fmt::Debug for PostgresRustConnection {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PostgresRustConnection")
            .field("endpoint_hash", &hash_redacted(&self.endpoint))
            .field("host_hash", &hash_redacted(&self.host))
            .field("port", &self.tcp_service)
            .field("database_hash", &hash_redacted(&self.database))
            .field(
                "credential_ref_hash",
                &hash_sensitive_ref_redacted(&self.credential_ref),
            )
            .field("credentials", &"[REDACTED]")
            .field("tls_mode", &self.tls_mode)
            .field("connect_timeout", &self.connect_timeout)
            .field("statement_timeout", &self.statement_timeout)
            .field("max_rows", &self.max_rows)
            .field("max_payload_bytes", &self.max_payload_bytes)
            .finish()
    }
}

#[cfg(feature = "postgres-rust-adapter")]
impl PostgresRustConnection {
    /// Construct a host-approved native Rust Postgres connection description.
    pub fn new(options: PostgresRustConnectionOptions) -> RegistryResult<Self> {
        if options.tls_mode != POSTGRES_TLS_REQUIRE {
            return Err(local_endpoint_denied(
                "postgres rust adapter",
                "Postgres Rust adapter requires TLS mode require",
            ));
        }
        validate_postgres_endpoint_identity(&options.endpoint)?;
        validate_postgres_identifier!("postgres rust adapter", &options.database)?;
        validate_postgres_credential_ref(&options.credential_ref)?;
        if options.connect_timeout.is_zero() || options.statement_timeout.is_zero() {
            return Err(local_endpoint_denied(
                "postgres rust adapter",
                "Postgres Rust adapter timeouts must be explicit and non-zero",
            ));
        }
        if options.max_rows == 0 || options.max_payload_bytes == 0 {
            return Err(local_endpoint_denied(
                "postgres rust adapter",
                "Postgres Rust adapter limits must be explicit and non-zero",
            ));
        }
        let (host, tcp_service) = parse_postgres_endpoint_identity(&options.endpoint)?;
        Ok(Self {
            endpoint: options.endpoint,
            host,
            tcp_service,
            database: options.database,
            credential_ref: options.credential_ref,
            credentials: options.credentials,
            tls_mode: options.tls_mode,
            connect_timeout: options.connect_timeout,
            statement_timeout: options.statement_timeout,
            max_rows: options.max_rows,
            max_payload_bytes: options.max_payload_bytes,
        })
    }

    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::missing_const_fn,
            reason = "stable owned string equality and denial construction are not const-compatible"
        )
    )]
    fn matches_target(&self, target: &PostgresRequestTarget<'_>) -> RegistryResult<()> {
        let is_endpoint_changed = self.endpoint != target.endpoint;
        let is_database_changed = self.database != target.database;
        let is_credential_changed = self.credential_ref != target.credential_ref;
        let is_tls_changed = self.tls_mode != target.tls_mode;
        let is_authority_changed = is_endpoint_changed || is_database_changed;
        let is_security_changed = is_credential_changed || is_tls_changed;
        if is_authority_changed || is_security_changed {
            return Err(local_endpoint_denied(
                "postgres rust adapter",
                "Postgres target does not match host-owned adapter authority",
            ));
        }
        Ok(())
    }
}
