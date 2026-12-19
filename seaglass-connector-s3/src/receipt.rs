fn s3_artifact_ref(backend: ObjectStoreBackend, target: &S3RequestTarget<'_>) -> String {
    format!(
        "{}://{}/{}",
        backend.artifact_scheme(),
        target.bucket,
        hash_redacted(target.key)
    )
}

fn s3_inventory_artifact_ref(
    backend: ObjectStoreBackend,
    target: &S3InventoryTarget<'_>,
) -> String {
    format!(
        "{}-inventory://{}/{}",
        backend.artifact_scheme(),
        target.bucket,
        hash_redacted(target.prefix)
    )
}

fn s3_incremental_artifact_ref(
    backend: ObjectStoreBackend,
    target: &S3IncrementalReadTarget<'_>,
) -> String {
    format!(
        "{}-incremental://{}/{}",
        backend.artifact_scheme(),
        target.bucket,
        hash_redacted(target.prefix)
    )
}

pub(crate) fn s3_inventory_schema() -> TableSchema {
    TableSchema {
        fields: vec![
            FieldSchema {
                name: "key".to_string(),
                data_type: AbiDataType::Utf8,
                nullable: false,
            },
            FieldSchema {
                name: "size_bytes".to_string(),
                data_type: AbiDataType::Int64,
                nullable: false,
            },
            FieldSchema {
                name: "etag_hash".to_string(),
                data_type: AbiDataType::Utf8,
                nullable: true,
            },
            FieldSchema {
                name: "version_hash".to_string(),
                data_type: AbiDataType::Utf8,
                nullable: true,
            },
        ],
    }
}

#[cfg(feature = "object-store-s3-adapter")]
pub(crate) fn s3_prefix_inventory_from_meta(
    prefix: &str,
    max_objects: u32,
    continuation_after: Option<&str>,
    metas: Vec<object_store::ObjectMeta>,
) -> RegistryResult<S3PrefixInventoryMaterial> {
    let mut entries = metas
        .into_iter()
        .map(|meta| S3InventoryEntry {
            key: meta.location.to_string(),
            size_bytes: meta.size,
            etag_hash: meta.e_tag.as_deref().map(hash_redacted),
            version_hash: meta.version.as_deref().map(hash_redacted),
        })
        .collect::<Vec<_>>();
    entries.sort_by(|left, right| left.key.cmp(&right.key));
    let discovered_objects_count = entries.len();
    let requested_objects_count = usize::try_from(max_objects)
        .map_err(|error| local_endpoint_failed("s3 inventory", error))?;
    let is_truncated = discovered_objects_count > requested_objects_count;
    if is_truncated {
        entries.truncate(requested_objects_count);
    }
    debug_assert!(entries.len() <= requested_objects_count);
    debug_assert_eq!(is_truncated, discovered_objects_count > entries.len());
    if entries.iter().any(|entry| !entry.key.starts_with(prefix)) {
        return Err(local_endpoint_failed(
            "s3 inventory",
            "object-store inventory returned an object outside the approved prefix",
        ));
    }
    let total_size_bytes = entries.iter().map(|entry| entry.size_bytes).sum();
    let next_continuation_after_hash = if is_truncated {
        entries.last().map(|entry| hash_redacted(&entry.key))
    } else {
        None
    };
    Ok(S3PrefixInventoryMaterial {
        object_count: entries.len() as u64,
        total_size_bytes,
        is_truncated,
        continuation_after_hash: continuation_after.map(hash_redacted),
        next_continuation_after_hash,
        entries,
    })
}

struct S3PayloadHashes<'a> {
    schema: &'a str,
    data: &'a str,
}

fn s3_incremental_next_bookmark_hash(
    target: &S3IncrementalReadTarget<'_>,
    inventory: &S3PrefixInventoryMaterial,
    hashes: S3PayloadHashes<'_>,
) -> String {
    local_hash_json(&(
        target.endpoint,
        target.bucket,
        target.prefix,
        target.read_mode,
        target.policy_version,
        inventory.next_continuation_after_hash.as_deref(),
        inventory.object_count,
        inventory.total_size_bytes,
        hashes.schema,
        hashes.data,
    ))
}

struct S3IncrementalReceiptFacts<'a> {
    backend: ObjectStoreBackend,
    target: &'a S3IncrementalReadTarget<'a>,
    inventory: &'a S3PrefixInventoryMaterial,
    payload_bytes: u64,
    row_count: Option<u64>,
    bookmark_ref_hash: Option<String>,
    next_bookmark_hash: String,
    object_hashes: &'a [String],
}

fn s3_incremental_receipt_endpoint_ref(facts: S3IncrementalReceiptFacts<'_>) -> String {
    format!(
        "{}-incremental;endpoint_hash={};region_hash={};bucket_hash={};prefix_hash={};read_mode={};policy_version_hash={};bookmark_ref_hash={};next_bookmark_hash={};continuation_after_hash={};next_continuation_after_hash={};object_hashes={};objects={};bytes={};payload_bytes={};rows={};truncated={}",
        facts.backend.provider_name(),
        hash_redacted(facts.target.endpoint),
        hash_redacted(facts.target.region),
        hash_redacted(facts.target.bucket),
        hash_redacted(facts.target.prefix),
        facts.target.read_mode,
        hash_redacted(facts.target.policy_version),
        facts
            .bookmark_ref_hash
            .unwrap_or_else(|| "none".to_string()),
        facts.next_bookmark_hash,
        facts
            .target
            .continuation_after
            .map(hash_redacted)
            .unwrap_or_else(|| "none".to_string()),
        facts
            .inventory
            .next_continuation_after_hash
            .clone()
            .unwrap_or_else(|| "none".to_string()),
        local_hash_json(&facts.object_hashes),
        facts.inventory.object_count,
        facts.inventory.total_size_bytes,
        facts.payload_bytes,
        facts
            .row_count
            .map(|rows| rows.to_string())
            .unwrap_or_else(|| "unknown".to_string()),
        facts.inventory.is_truncated,
    )
}

fn s3_inventory_receipt_endpoint_ref(
    backend: ObjectStoreBackend,
    target: &S3InventoryTarget<'_>,
    inventory: &S3PrefixInventoryMaterial,
) -> String {
    format!(
        "{}-inventory;endpoint_hash={};region_hash={};bucket_hash={};prefix_hash={};continuation_after_hash={};next_continuation_after_hash={};objects={};bytes={};truncated={}",
        backend.provider_name(),
        hash_redacted(target.endpoint),
        hash_redacted(target.region),
        hash_redacted(target.bucket),
        hash_redacted(target.prefix),
        target
            .continuation_after
            .map(hash_redacted)
            .unwrap_or_else(|| "none".to_string()),
        inventory
            .next_continuation_after_hash
            .clone()
            .unwrap_or_else(|| "none".to_string()),
        inventory.object_count,
        inventory.total_size_bytes,
        inventory.is_truncated,
    )
}

struct S3ReceiptFacts<'a> {
    backend: ObjectStoreBackend,
    target: &'a S3RequestTarget<'a>,
    etag: Option<&'a str>,
    version: Option<&'a str>,
    write_mode: Option<&'a str>,
    byte_count: u64,
    row_count: Option<u64>,
}

fn s3_receipt_endpoint_ref(facts: S3ReceiptFacts<'_>) -> String {
    format!(
        "{};endpoint_hash={};region_hash={};bucket_hash={};key_hash={};etag_hash={};version_hash={};bytes={};rows={};write_mode={}",
        facts.backend.provider_name(),
        hash_redacted(facts.target.endpoint),
        hash_redacted(facts.target.region),
        hash_redacted(facts.target.bucket),
        hash_redacted(facts.target.key),
        facts
            .etag
            .map(hash_redacted)
            .unwrap_or_else(|| "none".to_string()),
        facts
            .version
            .map(hash_redacted)
            .unwrap_or_else(|| "none".to_string()),
        facts.byte_count,
        facts
            .row_count
            .map(|rows| rows.to_string())
            .unwrap_or_else(|| "unknown".to_string()),
        facts.write_mode.unwrap_or("read"),
    )
}
