pub const S3_OBJECT_STORE_PROVIDER_NAME: &str = "s3-object-store";
pub const S3_OBJECT_STORE_SOURCE_ENDPOINT: &str = "read_s3_object";
pub const S3_OBJECT_STORE_INVENTORY_ENDPOINT: &str = "list_s3_prefix_inventory";
pub const S3_OBJECT_STORE_INCREMENTAL_READ_ENDPOINT: &str = "read_s3_incremental_objects";
pub const S3_OBJECT_STORE_SINK_ENDPOINT: &str = "write_s3_object";
pub const S3_ENDPOINT_PARAM: &str = "endpoint_url";
pub const S3_REGION_PARAM: &str = "region";
pub const S3_BUCKET_PARAM: &str = "bucket";
pub const S3_KEY_PARAM: &str = "key";
pub const S3_PREFIX_PARAM: &str = "prefix";
pub const S3_MAX_OBJECTS_PARAM: &str = "max_objects";
pub const S3_CONTINUATION_AFTER_PARAM: &str = "continuation_after";
pub const S3_DELIMITER_PARAM: &str = "delimiter";
pub const S3_READ_MODE_PARAM: &str = "read_mode";
pub const S3_MAX_OBJECT_BYTES_PARAM: &str = "max_object_bytes";
pub const S3_MAX_AGGREGATE_BYTES_PARAM: &str = "max_aggregate_bytes";
pub const S3_BOOKMARK_REF_PARAM: &str = "bookmark_ref";
pub const S3_POLICY_VERSION_PARAM: &str = "policy_version";
pub const S3_FORMAT_PARAM: &str = "format";
pub const S3_CREDENTIAL_REF_PARAM: &str = "credential_ref";
pub const S3_WRITE_MODE_PARAM: &str = "write_mode";
pub const S3_IDEMPOTENCY_KEY_PARAM: &str = "idempotency_key";
pub const S3_WRITE_MODE_CREATE_NEW: &str = "create_new";
pub const S3_WRITE_MODE_OVERWRITE: &str = "overwrite";
pub const S3_MAX_IDEMPOTENCY_KEY_BYTES: usize = 128;
pub const S3_MAX_BOOKMARK_REF_BYTES: usize = 256;
pub const S3_MAX_POLICY_VERSION_BYTES: usize = 128;
pub const S3_MAX_KEY_BYTES: usize = 1024;
pub const S3_DEFAULT_MAX_INVENTORY_OBJECTS: u32 = 1_000;
pub const S3_DEFAULT_MAX_INCREMENTAL_OBJECT_BYTES: u64 = 16_777_216;
pub const S3_DEFAULT_MAX_INCREMENTAL_AGGREGATE_BYTES: u64 = 67_108_864;
pub const S3_READ_MODE_FULL_SCAN: &str = "full_scan";
pub const S3_READ_MODE_OBJECT_WINDOW: &str = "object_window";
pub const S3_READ_MODE_BOOKMARK_RESUME: &str = "bookmark_resume";
const S3_SHARED_POLICY_TIMEOUT_MILLIS: u64 = 30_000;

/// Cloud object-store backend behind the shared connector core.
///
/// The source/sink semantics, budgets, incremental reads and receipts are shared; a
/// backend changes only its provider identity, its authority label (`bucket` for S3 and
/// GCS, `container` for Azure Blob), and the object identity fields its service reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ObjectStoreBackend {
    #[default]
    S3,
    Gcs,
    AzureBlob,
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "each new backend must explicitly define its provider identity, display name, URI scheme, and authority label"
    )
)]
impl ObjectStoreBackend {
    /// Provider name, which is also the connector catalog id.
    pub const fn provider_name(self) -> &'static str {
        match self {
            Self::S3 => S3_OBJECT_STORE_PROVIDER_NAME,
            Self::Gcs => "gcs-object-store",
            Self::AzureBlob => "azure-blob-object-store",
        }
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::S3 => "Seaglass S3-compatible object store",
            Self::Gcs => "Seaglass Google Cloud Storage",
            Self::AzureBlob => "Seaglass Azure Blob Storage",
        }
    }

    /// URI scheme the receipts use for this backend's object identities.
    pub const fn artifact_scheme(self) -> &'static str {
        match self {
            Self::S3 => "s3",
            Self::Gcs => "gs",
            Self::AzureBlob => "az",
        }
    }

    /// What the shared `bucket` policy field authorizes for this backend.
    pub const fn authority_label(self) -> &'static str {
        match self {
            Self::S3 => "bucket",
            Self::Gcs => "bucket",
            Self::AzureBlob => "container",
        }
    }
}

/// Host-owned object-store connector policy. Values are allow-lists, not
/// credentials or backend handles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectStoreConnectorPolicy {
    /// Backend behind the shared source/sink semantics.
    pub backend: ObjectStoreBackend,
    pub allowed_endpoints: Vec<String>,
    pub allowed_regions: Vec<String>,
    pub allowed_buckets: Vec<String>,
    pub allowed_prefixes: Vec<String>,
    pub allowed_credential_refs: Vec<String>,
    pub max_inventory_objects: u32,
    pub max_incremental_object_bytes: u64,
    pub max_incremental_aggregate_bytes: u64,
    pub allowed_incremental_read_modes: Vec<String>,
}

/// Historical name for the shared object-store policy; S3 remains the default backend.
pub type S3ConnectorPolicy = ObjectStoreConnectorPolicy;

impl ObjectStoreConnectorPolicy {
    /// Select the backend this policy governs; S3 is the default.
    pub const fn with_backend(mut self, backend: ObjectStoreBackend) -> Self {
        self.backend = backend;
        self
    }

    /// Construct an object-store connector policy from explicit host-owned allow-lists.
    pub fn new(
        allowed_endpoints: Vec<String>,
        allowed_regions: Vec<String>,
        allowed_buckets: Vec<String>,
        allowed_prefixes: Vec<String>,
        allowed_credential_refs: Vec<String>,
    ) -> Self {
        Self {
            backend: ObjectStoreBackend::S3,
            allowed_endpoints,
            allowed_regions,
            allowed_buckets,
            allowed_prefixes,
            allowed_credential_refs,
            max_inventory_objects: S3_DEFAULT_MAX_INVENTORY_OBJECTS,
            max_incremental_object_bytes: S3_DEFAULT_MAX_INCREMENTAL_OBJECT_BYTES,
            max_incremental_aggregate_bytes: S3_DEFAULT_MAX_INCREMENTAL_AGGREGATE_BYTES,
            allowed_incremental_read_modes: vec![
                S3_READ_MODE_FULL_SCAN.to_string(),
                S3_READ_MODE_OBJECT_WINDOW.to_string(),
                S3_READ_MODE_BOOKMARK_RESUME.to_string(),
            ],
        }
    }
}

/// Minimal object payload material returned by the host-configured object-store seam.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S3ObjectMaterial {
    pub bytes: Vec<u8>,
    pub etag: Option<String>,
    pub version: Option<String>,
}

/// One S3-compatible object discovered by bounded prefix inventory.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct S3InventoryEntry {
    pub key: String,
    pub size_bytes: u64,
    pub etag_hash: Option<String>,
    pub version_hash: Option<String>,
}

/// Bounded S3-compatible prefix inventory material.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct S3PrefixInventoryMaterial {
    pub entries: Vec<S3InventoryEntry>,
    pub object_count: u64,
    pub total_size_bytes: u64,
    pub is_truncated: bool,
    pub continuation_after_hash: Option<String>,
    pub next_continuation_after_hash: Option<String>,
}

/// Deterministic S3 object-store policy validation errors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum S3PolicyError {
    EmptyKey,
    AbsoluteKey,
    ParentTraversal,
    BackslashSeparator,
    KeyTooLong {
        actual_bytes: usize,
        max_bytes: usize,
    },
    PrefixMissingTrailingSeparator,
}

fn validate_s3_key_shape(key: &str) -> Result<(), S3PolicyError> {
    if key.is_empty() {
        return Err(S3PolicyError::EmptyKey);
    }
    if key.starts_with('/') {
        return Err(S3PolicyError::AbsoluteKey);
    }
    if key.contains("..") {
        return Err(S3PolicyError::ParentTraversal);
    }
    if key.contains('\\') {
        return Err(S3PolicyError::BackslashSeparator);
    }
    Ok(())
}

/// Validate a host-approved S3 object key fact without touching object-store clients.
pub fn validate_s3_key_policy(key: &str) -> Result<(), S3PolicyError> {
    validate_s3_key_shape(key)?;
    if key.len() <= S3_MAX_KEY_BYTES {
        return Ok(());
    }
    Err(S3PolicyError::KeyTooLong {
        actual_bytes: key.len(),
        max_bytes: S3_MAX_KEY_BYTES,
    })
}

/// Validate a host-approved S3 prefix fact without touching object-store clients.
pub fn validate_s3_prefix_policy(prefix: &str) -> Result<(), S3PolicyError> {
    validate_s3_key_policy(prefix)?;
    if !prefix.ends_with('/') {
        return Err(S3PolicyError::PrefixMissingTrailingSeparator);
    }
    Ok(())
}

#[cfg(test)]
mod core_tests {
    use super::*;

    const INVALID_PREFIX_WITHOUT_SEPARATOR: &str = "datasets/tenant";
    const INVALID_TRAVERSAL_KEY: &str = "datasets/../secret.parquet";
    const VALID_KEY: &str = "datasets/tenant/a.parquet";
    const VALID_PREFIX: &str = "datasets/tenant/";

    #[test]
    fn s3_key_accepts_relative_key_and_prefix() {
        validate_s3_key_policy(VALID_KEY).expect("relative key should be accepted");
        validate_s3_prefix_policy(VALID_PREFIX)
            .expect("slash-terminated prefix should be accepted");
    }

    #[test]
    fn s3_key_rejects_traversal_and_unterminated_prefix() {
        let key_error = validate_s3_key_policy(INVALID_TRAVERSAL_KEY)
            .expect_err("parent traversal must fail closed");
        let prefix_error = validate_s3_prefix_policy(INVALID_PREFIX_WITHOUT_SEPARATOR)
            .expect_err("unterminated prefixes must fail closed");

        assert_eq!(key_error, S3PolicyError::ParentTraversal);
        assert_eq!(prefix_error, S3PolicyError::PrefixMissingTrailingSeparator);
    }
}
