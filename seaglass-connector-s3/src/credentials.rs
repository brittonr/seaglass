/// Resolved S3 credentials used only by host-side adapter construction.
#[cfg(feature = "object-store-s3-adapter")]
pub struct S3ResolvedCredentials {
    access_key_id: String,
    secret_key_material: String,
    session_token: Option<String>,
}

#[cfg(feature = "object-store-s3-adapter")]
impl S3ResolvedCredentials {
    /// Create credentials from host-resolved secret material.
    pub fn new(
        access_key_id: impl Into<String>,
        secret_key_material: impl Into<String>,
        session_token: Option<String>,
    ) -> Self {
        Self {
            access_key_id: access_key_id.into(),
            secret_key_material: secret_key_material.into(),
            session_token,
        }
    }
}

#[cfg(feature = "object-store-s3-adapter")]
impl std::fmt::Debug for S3ResolvedCredentials {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("S3ResolvedCredentials")
            .field("access_key_id_hash", &hash_redacted(&self.access_key_id))
            .field("secret_key_material", &"[REDACTED]")
            .field(
                "session_token",
                &self.session_token.as_ref().map(|_| "[REDACTED]"),
            )
            .finish()
    }
}

/// Resolved Google Cloud Storage credentials; `Debug` redacts the key material.
#[cfg(feature = "object-store-s3-adapter")]
pub struct GcsResolvedCredentials {
    service_account_key: String,
}

#[cfg(feature = "object-store-s3-adapter")]
impl GcsResolvedCredentials {
    /// Accept host-resolved service-account JSON; empty or oversized values are refused.
    pub fn new(service_account_key: impl Into<String>) -> RegistryResult<Self> {
        let service_account_key = service_account_key.into();
        if service_account_key.trim().is_empty() || service_account_key.len() > S3_MAX_KEY_BYTES {
            return Err(local_endpoint_denied(
                "gcs object store client",
                "resolved GCS service-account key is missing or oversized",
            ));
        }
        Ok(Self {
            service_account_key,
        })
    }
}

#[cfg(feature = "object-store-s3-adapter")]
impl std::fmt::Debug for GcsResolvedCredentials {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("GcsResolvedCredentials")
            .field("service_account_key", &"[REDACTED]")
            .finish()
    }
}

/// Resolved Azure Blob credentials; `Debug` redacts the account key.
#[cfg(feature = "object-store-s3-adapter")]
pub struct AzureBlobResolvedCredentials {
    account_name: String,
    access_key: String,
}

#[cfg(feature = "object-store-s3-adapter")]
impl AzureBlobResolvedCredentials {
    /// Accept host-resolved account name and key; empty or oversized values are refused.
    pub fn new(
        account_name: impl Into<String>,
        access_key: impl Into<String>,
    ) -> RegistryResult<Self> {
        let account_name = account_name.into();
        let access_key = access_key.into();
        let valid = |value: &str| !value.trim().is_empty() && value.len() <= S3_MAX_KEY_BYTES;
        if !valid(&account_name) || !valid(&access_key) {
            return Err(local_endpoint_denied(
                "azure blob client",
                "resolved Azure account name or key is missing or oversized",
            ));
        }
        Ok(Self {
            account_name,
            access_key,
        })
    }
}

#[cfg(feature = "object-store-s3-adapter")]
impl std::fmt::Debug for AzureBlobResolvedCredentials {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AzureBlobResolvedCredentials")
            .field("account_name_hash", &hash_redacted(&self.account_name))
            .field("access_key", &"[REDACTED]")
            .finish()
    }
}