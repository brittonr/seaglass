use super::*;

fn abi_limits() -> AbiLimits {
    AbiLimits {
        max_name_bytes: 64,
        max_parameters: 8,
        max_plan_depth: 4,
        max_plan_steps: 8,
        max_payload_bytes: 16,
        max_rows: 4,
        max_endpoint_bytes: 64,
    }
}

fn data_payload(bytes: Vec<u8>) -> DataPlanePayload {
    data_payload_with_format(DataPlaneFormat::ArrowIpc, bytes)
}

fn data_payload_with_format(format: DataPlaneFormat, bytes: Vec<u8>) -> DataPlanePayload {
    DataPlanePayload {
        format,
        byte_count: bytes.len() as u64,
        bytes: Some(bytes),
        artifact_ref: None,
        row_count: Some(1),
        schema_hash: "schema-hash".to_string(),
        data_hash: "data-hash".to_string(),
    }
}

#[cfg(feature = "object-store-s3-adapter")]
#[derive(Debug, Clone, Default)]
struct FakeS3Client {
    objects: std::sync::Arc<std::sync::Mutex<std::collections::BTreeMap<String, S3ObjectMaterial>>>,
}

#[cfg(feature = "object-store-s3-adapter")]
impl FakeS3Client {
    fn key(target: S3ObjectTarget<'_>) -> String {
        format!("{}|{}|{}", target.endpoint, target.bucket, target.key)
    }

    fn insert(&self, key: &str, bytes: Vec<u8>) {
        self.objects.lock().expect("fake s3 lock").insert(
            Self::key(approved_object_target(key)),
            S3ObjectMaterial {
                bytes,
                etag: Some("etag-secret-free".to_string()),
                version: Some("version-a".to_string()),
            },
        );
    }
}

#[cfg(feature = "object-store-s3-adapter")]
impl S3ObjectStoreClient for FakeS3Client {
    fn get_object(&self, target: S3ObjectTarget<'_>) -> RegistryResult<S3ObjectMaterial> {
        self.objects
            .lock()
            .expect("fake s3 lock")
            .get(&Self::key(target))
            .cloned()
            .ok_or_else(|| local_endpoint_failed("s3 source", "object not found"))
    }

    fn put_object(&self, request: S3ObjectWrite<'_>) -> RegistryResult<S3ObjectMaterial> {
        let object_key = Self::key(request.target);
        let mut objects = self.objects.lock().expect("fake s3 lock");
        if request.is_create_new && objects.contains_key(&object_key) {
            return Err(local_endpoint_denied("s3 sink", "object already exists"));
        }
        let material = S3ObjectMaterial {
            bytes: request.bytes.to_vec(),
            etag: Some("etag-written".to_string()),
            version: Some("version-written".to_string()),
        };
        objects.insert(object_key, material.clone());
        Ok(material)
    }

    fn list_prefix_inventory(
        &self,
        query: S3PrefixInventoryQuery<'_>,
    ) -> RegistryResult<S3PrefixInventoryMaterial> {
        let mut metas = self
            .objects
            .lock()
            .expect("fake s3 lock")
            .iter()
            .filter_map(|(target, material)| {
                let object_prefix = format!("{}|{}|", query.endpoint, query.bucket);
                let key = target.strip_prefix(&object_prefix)?;
                if !key.starts_with(query.prefix) {
                    return None;
                }
                if query.continuation_after.is_some_and(|offset| key <= offset) {
                    return None;
                }
                Some(object_store::ObjectMeta {
                    location: object_store::path::Path::from(key),
                    last_modified: chrono::DateTime::<chrono::Utc>::UNIX_EPOCH,
                    size: material.bytes.len() as u64,
                    e_tag: material.etag.clone(),
                    version: material.version.clone(),
                })
            })
            .collect::<Vec<_>>();
        metas.sort_by(|left, right| left.location.cmp(&right.location));
        let inventory_window = usize::try_from(query.max_objects)
            .map_err(|error| local_endpoint_failed("s3 inventory", error))?
            .saturating_add(1);
        metas.truncate(inventory_window);
        s3_prefix_inventory_from_meta(
            query.prefix,
            query.max_objects,
            query.continuation_after,
            metas,
        )
    }
}

fn s3_policy() -> S3ConnectorPolicy {
    S3ConnectorPolicy::new(
        vec!["https://minio.local".to_string()],
        vec!["us-test-1".to_string()],
        vec!["approved-bucket".to_string()],
        vec!["datasets/".to_string()],
        vec!["cred://s3/test".to_string()],
    )
}

fn s3_capabilities(mode: ProviderCapability) -> Vec<ProviderCapability> {
    vec![
        mode,
        ProviderCapability::Network,
        ProviderCapability::CredentialRef,
    ]
}

#[derive(Debug, Clone, Copy)]
struct TestObjectFormat<'a>(&'a str);

#[derive(Debug, Clone, Copy)]
struct TestReadMode<'a>(&'a str);

fn approved_object_target(key: &str) -> S3ObjectTarget<'_> {
    S3ObjectTarget {
        endpoint: "https://minio.local",
        bucket: "approved-bucket",
        key,
    }
}

fn s3_params(
    key: &str,
    format: TestObjectFormat<'_>,
) -> std::collections::BTreeMap<String, AbiValue> {
    let mut params = s3_authority_params();
    params.insert(S3_KEY_PARAM.to_string(), AbiValue::String(key.to_string()));
    params.insert(
        S3_FORMAT_PARAM.to_string(),
        AbiValue::String(format.0.to_string()),
    );
    params
}

fn s3_inventory_params(
    prefix: &str,
    max_objects: i64,
) -> std::collections::BTreeMap<String, AbiValue> {
    let mut params = s3_authority_params();
    params.insert(
        S3_PREFIX_PARAM.to_string(),
        AbiValue::String(prefix.to_string()),
    );
    params.insert(S3_MAX_OBJECTS_PARAM.to_string(), AbiValue::I64(max_objects));
    params
}

fn s3_incremental_params(
    prefix: &str,
    mode: TestReadMode<'_>,
    max_objects: i64,
) -> std::collections::BTreeMap<String, AbiValue> {
    let mut params = s3_inventory_params(prefix, max_objects);
    params.insert(
        S3_READ_MODE_PARAM.to_string(),
        AbiValue::String(mode.0.to_string()),
    );
    params.insert(
        S3_FORMAT_PARAM.to_string(),
        AbiValue::String("arrow_ipc".to_string()),
    );
    params.insert(S3_MAX_OBJECT_BYTES_PARAM.to_string(), AbiValue::I64(8));
    params.insert(S3_MAX_AGGREGATE_BYTES_PARAM.to_string(), AbiValue::I64(32));
    params.insert(
        S3_POLICY_VERSION_PARAM.to_string(),
        AbiValue::String("s3-policy-v1".to_string()),
    );
    params
}

fn s3_authority_params() -> std::collections::BTreeMap<String, AbiValue> {
    let mut params = std::collections::BTreeMap::new();
    assert!(
        params
            .insert(
                S3_ENDPOINT_PARAM.to_string(),
                AbiValue::String("https://minio.local".to_string()),
            )
            .is_none()
    );
    assert!(
        params
            .insert(
                S3_REGION_PARAM.to_string(),
                AbiValue::String("us-test-1".to_string()),
            )
            .is_none()
    );
    assert!(
        params
            .insert(
                S3_BUCKET_PARAM.to_string(),
                AbiValue::String("approved-bucket".to_string()),
            )
            .is_none()
    );
    assert!(
        params
            .insert(
                S3_CREDENTIAL_REF_PARAM.to_string(),
                AbiValue::String("cred://s3/test".to_string()),
            )
            .is_none()
    );
    params
}

fn s3_inventory_abi_limits() -> AbiLimits {
    AbiLimits {
        max_payload_bytes: 4096,
        max_rows: 32,
        ..abi_limits()
    }
}

#[cfg(feature = "object-store-s3-adapter")]
fn s3_provider() -> S3ObjectStoreIoProvider<FakeS3Client> {
    S3ObjectStoreIoProvider::new(
        FakeS3Client::default(),
        s3_policy(),
        s3_inventory_abi_limits(),
        vec![
            ProviderCapability::SourceRead,
            ProviderCapability::SinkWrite,
            ProviderCapability::Network,
            ProviderCapability::CredentialRef,
        ],
    )
}
