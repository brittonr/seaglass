use super::support::*;
use super::*;

#[cfg(unix)]
#[test]
fn pinned_root_survives_path_retarget_for_source_and_sink() {
    let base = TestDirectory::new();
    let original = base.0.join("approved");
    let retained = base.0.join("retained");
    let replacement = base.0.join("replacement");
    std::fs::create_dir(&original).expect("create approved root");
    std::fs::create_dir(&replacement).expect("create replacement root");
    use std::os::unix::fs::PermissionsExt;
    for directory in [&original, &replacement] {
        std::fs::set_permissions(directory, std::fs::Permissions::from_mode(0o700))
            .expect("secure child root");
    }
    std::fs::write(original.join("read.parquet"), b"approved").expect("seed approved root");
    std::fs::write(replacement.join("read.parquet"), b"substituted")
        .expect("seed replacement root");
    let provider = LocalFileIoProvider::new(&original, test_limits(), local_file_capabilities());
    std::fs::rename(&original, &retained).expect("retarget approved path");
    std::os::unix::fs::symlink(&replacement, &original).expect("replace pathname with symlink");

    let source = SourceRequest {
        provider: LOCAL_FILE_PROVIDER_NAME.to_string(),
        endpoint: LOCAL_FILE_SOURCE_ENDPOINT.to_string(),
        params: [
            (
                LOCAL_FILE_PATH_PARAM.to_string(),
                AbiValue::String("read.parquet".to_string()),
            ),
            (
                LOCAL_FILE_FORMAT_PARAM.to_string(),
                AbiValue::String("parquet".to_string()),
            ),
        ]
        .into_iter()
        .collect(),
        limits: test_limits(),
        allowed_capabilities: local_file_capabilities(),
    };
    let response = provider.source(&source).expect("read pinned root");
    assert_eq!(response.output.bytes.as_deref(), Some(&b"approved"[..]));
    assert_eq!(
        response.output.artifact_ref.as_deref(),
        Some("local-artifact")
    );
    assert!(response.receipt.output_schema_hash.is_none());
    assert!(
        !response
            .receipt
            .endpoint_ref
            .as_deref()
            .unwrap_or_default()
            .contains("read.parquet")
    );
    provider
        .sink(&sink_request("new.parquet", b"pinned"))
        .expect("write pinned root");
    assert_eq!(
        std::fs::read(retained.join("new.parquet")).unwrap(),
        b"pinned"
    );
    assert!(!replacement.join("new.parquet").exists());
    std::fs::remove_file(&original).expect("remove replacement symlink");
}

#[cfg(unix)]
#[test]
fn sink_rejects_unverified_byte_count_and_hash_without_filesystem_write() {
    let root = TestDirectory::new();
    let provider = LocalFileIoProvider::new(&root.0, test_limits(), local_file_capabilities());
    let mut request = sink_request("private.parquet", b"correct");
    request.input.byte_count += 1;
    assert!(provider.sink(&request).is_err());
    assert!(!root.0.join("private.parquet").exists());
    request.input.byte_count -= 1;
    request.input.data_hash = blake3::hash(b"incorrect").to_hex().to_string();
    assert!(provider.sink(&request).is_err());
    assert!(!root.0.join("private.parquet").exists());
    assert_no_staging_files(&root.0);
}

#[cfg(unix)]
#[test]
fn sink_receipt_redacts_path_and_attests_only_verified_content() {
    let root = TestDirectory::new();
    let provider = LocalFileIoProvider::new(&root.0, test_limits(), local_file_capabilities());
    let request = sink_request("private.parquet", b"correct");
    let receipt = provider
        .sink(&request)
        .expect("publish verified artifact")
        .receipt;
    let endpoint_ref = receipt.endpoint_ref.expect("redacted endpoint reference");
    assert!(endpoint_ref.contains(&hash_redacted("private.parquet")));
    assert!(!endpoint_ref.contains("private.parquet"));
    assert!(!endpoint_ref.contains("caller-schema"));
    assert_eq!(
        receipt.output_data_hash.as_deref(),
        Some(request.input.data_hash.as_str())
    );
    assert!(receipt.output_schema_hash.is_none());
    assert!(receipt.input_schema_hash.is_none());
    assert_eq!(
        std::fs::read(root.0.join("private.parquet")).unwrap(),
        b"correct"
    );
}
