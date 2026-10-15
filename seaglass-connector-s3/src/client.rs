/// One object identity admitted by the host policy.
#[derive(Debug, Clone, Copy)]
pub struct S3ObjectTarget<'a> {
    pub endpoint: &'a str,
    pub bucket: &'a str,
    pub key: &'a str,
}

/// One bounded object write request.
#[derive(Debug, Clone, Copy)]
pub struct S3ObjectWrite<'a> {
    pub target: S3ObjectTarget<'a>,
    pub bytes: &'a [u8],
    pub is_create_new: bool,
}

/// One bounded prefix inventory request.
#[derive(Debug, Clone, Copy)]
pub struct S3PrefixInventoryQuery<'a> {
    pub endpoint: &'a str,
    pub bucket: &'a str,
    pub prefix: &'a str,
    pub max_objects: u32,
    pub continuation_after: Option<&'a str>,
}

#[derive(Debug, Clone, Copy)]
struct S3BucketTarget<'a> {
    endpoint: &'a str,
    bucket: &'a str,
}

impl<'a> From<S3ObjectTarget<'a>> for S3BucketTarget<'a> {
    fn from(target: S3ObjectTarget<'a>) -> Self {
        Self {
            endpoint: target.endpoint,
            bucket: target.bucket,
        }
    }
}

impl<'a> From<S3PrefixInventoryQuery<'a>> for S3BucketTarget<'a> {
    fn from(query: S3PrefixInventoryQuery<'a>) -> Self {
        Self {
            endpoint: query.endpoint,
            bucket: query.bucket,
        }
    }
}

/// Testable object-store client seam. Production wiring owns credentials/network outside this trait.
pub trait S3ObjectStoreClient {
    fn get_object(&self, target: S3ObjectTarget<'_>) -> RegistryResult<S3ObjectMaterial>;

    fn put_object(&self, request: S3ObjectWrite<'_>) -> RegistryResult<S3ObjectMaterial>;

    fn list_prefix_inventory(
        &self,
        query: S3PrefixInventoryQuery<'_>,
    ) -> RegistryResult<S3PrefixInventoryMaterial>;
}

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

/// Object-store-backed S3 client adapter. Tests can install an in-memory store;
/// host shells can construct an S3-compatible network store from resolved credentials.
#[cfg(feature = "object-store-s3-adapter")]
pub struct ObjectStoreS3Client {
    endpoint: String,
    bucket: String,
    store: std::sync::Arc<dyn object_store::ObjectStore>,
    runtime: tokio::runtime::Runtime,
}

#[cfg(feature = "object-store-s3-adapter")]
impl std::fmt::Debug for ObjectStoreS3Client {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ObjectStoreS3Client")
            .field("endpoint_hash", &hash_redacted(&self.endpoint))
            .field("bucket_hash", &hash_redacted(&self.bucket))
            .finish_non_exhaustive()
    }
}

#[cfg(feature = "object-store-s3-adapter")]
impl ObjectStoreS3Client {
    /// Construct an adapter over an already-host-approved object store.
    pub fn new(
        endpoint: impl Into<String>,
        bucket: impl Into<String>,
        store: std::sync::Arc<dyn object_store::ObjectStore>,
    ) -> RegistryResult<Self> {
        let endpoint = endpoint.into();
        let bucket = bucket.into();
        if endpoint.trim().is_empty() || bucket.trim().is_empty() {
            return Err(local_endpoint_failed(
                "s3 object store client",
                "endpoint and bucket must be non-empty",
            ));
        }
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .map_err(|error| local_endpoint_failed("s3 object store client", error))?;
        Ok(Self {
            endpoint,
            bucket,
            store,
            runtime,
        })
    }

    /// Construct an adapter backed by a local in-memory object store for deterministic tests.
    pub fn in_memory(
        endpoint: impl Into<String>,
        bucket: impl Into<String>,
    ) -> RegistryResult<Self> {
        Self::new(
            endpoint,
            bucket,
            std::sync::Arc::new(object_store::memory::InMemory::new()),
        )
    }

    /// Construct an S3-compatible adapter from host-resolved authority and credentials.
    pub fn s3_compatible(
        endpoint: impl Into<String>,
        region: impl Into<String>,
        bucket: impl Into<String>,
        credentials: S3ResolvedCredentials,
        allow_http: bool,
    ) -> RegistryResult<Self> {
        let endpoint = endpoint.into();
        let bucket = bucket.into();
        let mut builder = object_store::aws::AmazonS3Builder::new()
            .with_endpoint(endpoint.clone())
            .with_region(region)
            .with_bucket_name(bucket.clone())
            .with_access_key_id(credentials.access_key_id)
            .with_secret_access_key(credentials.secret_key_material)
            .with_allow_http(allow_http);
        if let Some(token) = credentials.session_token {
            builder = builder.with_token(token);
        }
        let store = builder
            .build()
            .map_err(|error| local_endpoint_failed("s3 object store client", error))?;
        Self::new(endpoint, bucket, std::sync::Arc::new(store))
    }

    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::missing_const_fn,
            reason = "stable owned string equality and denial construction are not const-compatible"
        )
    )]
    fn ensure_target(&self, function: &str, target: S3BucketTarget<'_>) -> RegistryResult<()> {
        if self.endpoint != target.endpoint || self.bucket != target.bucket {
            return Err(local_endpoint_denied(
                function,
                "object-store client target does not match approved request",
            ));
        }
        Ok(())
    }
}

#[cfg(feature = "object-store-s3-adapter")]
impl S3ObjectStoreClient for ObjectStoreS3Client {
    fn get_object(&self, target: S3ObjectTarget<'_>) -> RegistryResult<S3ObjectMaterial> {
        self.ensure_target("s3 source", target.into())?;
        let location = object_store::path::Path::from(target.key);
        let result = self
            .runtime
            .block_on(self.store.get(&location))
            .map_err(|error| local_endpoint_failed("s3 source", error))?;
        let etag = result.meta.e_tag.clone();
        let version = result.meta.version.clone();
        let bytes = self
            .runtime
            .block_on(result.bytes())
            .map_err(|error| local_endpoint_failed("s3 source", error))?;
        Ok(S3ObjectMaterial {
            bytes: bytes.to_vec(),
            etag,
            version,
        })
    }

    fn put_object(&self, request: S3ObjectWrite<'_>) -> RegistryResult<S3ObjectMaterial> {
        self.ensure_target("s3 sink", request.target.into())?;
        let location = object_store::path::Path::from(request.target.key);
        let mode = if request.is_create_new {
            object_store::PutMode::Create
        } else {
            object_store::PutMode::Overwrite
        };
        let result = self
            .runtime
            .block_on(self.store.put_opts(
                &location,
                request.bytes.to_vec().into(),
                object_store::PutOptions::from(mode),
            ))
            .map_err(|error| local_endpoint_failed("s3 sink", error))?;
        Ok(S3ObjectMaterial {
            bytes: Vec::new(),
            etag: result.e_tag,
            version: result.version,
        })
    }

    fn list_prefix_inventory(
        &self,
        query: S3PrefixInventoryQuery<'_>,
    ) -> RegistryResult<S3PrefixInventoryMaterial> {
        self.ensure_target("s3 inventory", query.into())?;
        let prefix_path = object_store::path::Path::from(query.prefix);
        let offset_path = query.continuation_after.map(object_store::path::Path::from);
        let requested_objects = usize::try_from(query.max_objects)
            .map_err(|error| local_endpoint_failed("s3 inventory", error))?;
        let inventory_window = requested_objects.saturating_add(1);
        let stream = match offset_path.as_ref() {
            Some(offset) => self.store.list_with_offset(Some(&prefix_path), offset),
            None => self.store.list(Some(&prefix_path)),
        };
        let metas = self
            .runtime
            .block_on(stream.take(inventory_window).try_collect::<Vec<_>>())
            .map_err(|error| local_endpoint_failed("s3 inventory", error))?;
        s3_prefix_inventory_from_meta(
            query.prefix,
            query.max_objects,
            query.continuation_after,
            metas,
        )
    }
}
