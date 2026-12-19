/// Host-resolved MySQL credential material for the network adapter.
///
/// Constructed only at the host shell boundary after policy maps a
/// `credential_ref`; `Debug` output redacts every field.
#[cfg(feature = "mysql-rust-adapter")]
#[derive(Clone)]
pub struct MysqlResolvedCredentials {
    username: String,
    password: String,
}

#[cfg(feature = "mysql-rust-adapter")]
impl MysqlResolvedCredentials {
    /// Accept resolved credentials; empty or oversized values are refused.
    pub fn new(username: impl Into<String>, password: impl Into<String>) -> RegistryResult<Self> {
        let username = username.into();
        let password = password.into();
        let is_valid = |value: &str| !value.is_empty() && value.len() <= MYSQL_MAX_SECRET_BYTES;
        if !is_valid(&username) || !is_valid(&password) {
            return Err(local_endpoint_denied(
                MYSQL_ADAPTER_FUNCTION,
                "resolved MySQL credentials are missing or oversized",
            ));
        }
        Ok(Self { username, password })
    }
}

#[cfg(feature = "mysql-rust-adapter")]
impl std::fmt::Debug for MysqlResolvedCredentials {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("MysqlResolvedCredentials")
            .field("username", &"[REDACTED]")
            .field("password", &"[REDACTED]")
            .finish()
    }
}

/// Explicit host-owned connection options for the network adapter.
#[cfg(feature = "mysql-rust-adapter")]
#[derive(Clone)]
pub struct MysqlRustConnectionOptions {
    /// `mysql://host:port`; must equal the request's approved `endpoint_url`.
    pub endpoint: String,
    pub database: String,
    pub credential_ref: String,
    pub credentials: MysqlResolvedCredentials,
    /// `require` (verified TLS) or `disabled` (plaintext, only where host policy allows it).
    pub tls_mode: String,
    /// Extra PEM or DER root certificate for `require`; system roots are always trusted.
    pub tls_root_certificate: Option<std::path::PathBuf>,
    pub connect_timeout: std::time::Duration,
    /// Socket read/write timeout, which bounds every statement.
    pub io_timeout: std::time::Duration,
}

/// Validated connection authority for the network adapter.
#[cfg(feature = "mysql-rust-adapter")]
#[derive(Clone)]
pub struct MysqlRustConnection {
    endpoint: String,
    host: String,
    port: u16,
    database: String,
    credential_ref: String,
    credentials: MysqlResolvedCredentials,
    tls_mode: String,
    tls_root_certificate: Option<std::path::PathBuf>,
    connect_timeout: std::time::Duration,
    io_timeout: std::time::Duration,
}

#[cfg(feature = "mysql-rust-adapter")]
impl std::fmt::Debug for MysqlRustConnection {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("MysqlRustConnection")
            .field("endpoint_hash", &hash_redacted(&self.endpoint))
            .field("database_hash", &hash_redacted(&self.database))
            .field("credential_ref_hash", &hash_sensitive_ref_redacted(&self.credential_ref))
            .field("credentials", &"[REDACTED]")
            .field("tls_mode", &self.tls_mode)
            .field("has_tls_root_certificate", &self.tls_root_certificate.is_some())
            .field("connect_timeout", &self.connect_timeout)
            .field("io_timeout", &self.io_timeout)
            .finish_non_exhaustive()
    }
}

#[cfg(feature = "mysql-rust-adapter")]
impl MysqlRustConnection {
    /// Validate host-approved connection options without any network I/O.
    pub fn new(options: MysqlRustConnectionOptions) -> RegistryResult<Self> {
        let is_known_tls = options.tls_mode == MYSQL_TLS_REQUIRE || options.tls_mode == MYSQL_TLS_DISABLED;
        let has_plaintext_root = options.tls_mode == MYSQL_TLS_DISABLED && options.tls_root_certificate.is_some();
        if !is_known_tls || has_plaintext_root {
            return Err(local_endpoint_denied(
                MYSQL_ADAPTER_FUNCTION,
                "MySQL adapter TLS mode must be require, or disabled without a root certificate",
            ));
        }
        let (host, port) = parse_mysql_endpoint(MYSQL_ADAPTER_FUNCTION, &options.endpoint)?;
        validate_mysql_identifier(
            MYSQL_ADAPTER_FUNCTION,
            MysqlIdentifier { label: "database", value: &options.database },
        )?;
        validate_mysql_credential_ref(MYSQL_ADAPTER_FUNCTION, &options.credential_ref)?;
        if options.connect_timeout.is_zero() || options.io_timeout.is_zero() {
            return Err(local_endpoint_denied(
                MYSQL_ADAPTER_FUNCTION,
                "MySQL adapter timeouts must be explicit and non-zero",
            ));
        }
        debug_assert!(port > 0);
        Ok(Self {
            endpoint: options.endpoint,
            host,
            port,
            database: options.database,
            credential_ref: options.credential_ref,
            credentials: options.credentials,
            tls_mode: options.tls_mode,
            tls_root_certificate: options.tls_root_certificate,
            connect_timeout: options.connect_timeout,
            io_timeout: options.io_timeout,
        })
    }

    /// Refuse a request whose approved target differs from this adapter's authority.
    fn matches_target(&self, target: &MysqlRequestTarget<'_>) -> RegistryResult<()> {
        let is_authority_changed = self.endpoint != target.endpoint || self.database != target.database;
        let is_security_changed =
            self.credential_ref != target.credential_ref || self.tls_mode != target.tls_mode;
        if is_authority_changed || is_security_changed {
            return Err(local_endpoint_denied(
                MYSQL_ADAPTER_FUNCTION,
                "MySQL target does not match host-owned adapter authority",
            ));
        }
        Ok(())
    }

    /// Driver diagnostic with resolved credential material removed.
    fn redacted_failure(&self, error: &impl std::fmt::Display) -> TransformRegistryError {
        let text = error
            .to_string()
            .replace(&self.credentials.password, "[REDACTED]")
            .replace(&self.credentials.username, "[REDACTED]");
        local_endpoint_failed(MYSQL_ADAPTER_FUNCTION, text)
    }
}
