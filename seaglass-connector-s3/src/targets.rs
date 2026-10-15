struct S3RequestTarget<'a> {
    endpoint: &'a str,
    bucket: &'a str,
    key: &'a str,
    region: &'a str,
    credential_ref: &'a str,
}

struct S3InventoryTarget<'a> {
    endpoint: &'a str,
    bucket: &'a str,
    prefix: &'a str,
    region: &'a str,
    credential_ref: &'a str,
    max_objects: u32,
    continuation_after: Option<&'a str>,
}

struct S3IncrementalReadTarget<'a> {
    endpoint: &'a str,
    bucket: &'a str,
    prefix: &'a str,
    region: &'a str,
    credential_ref: &'a str,
    read_mode: &'a str,
    format: DataPlaneFormat,
    max_objects: u32,
    max_object_bytes: u64,
    max_aggregate_bytes: u64,
    continuation_after: Option<&'a str>,
    bookmark_ref: Option<&'a str>,
    policy_version: &'a str,
}
