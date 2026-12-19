use super::*;

#[cfg(unix)]
pub(super) struct TestDirectory(pub(super) std::path::PathBuf);

#[cfg(unix)]
impl TestDirectory {
    pub(super) fn new() -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "seaglass-local-connector-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        ));
        std::fs::create_dir(&path).expect("create isolated local connector root");
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700))
            .expect("secure isolated root");
        Self(path)
    }
}

#[cfg(unix)]
impl Drop for TestDirectory {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).expect("clean up isolated local connector root");
    }
}

#[cfg(unix)]
pub(super) fn assert_no_staging_files(directory: &std::path::Path) {
    assert!(
        std::fs::read_dir(directory)
            .expect("list artifact directory")
            .all(|entry| !entry
                .expect("directory entry")
                .file_name()
                .to_string_lossy()
                .starts_with(".seaglass-stage-")),
        "a staging file must not survive a publish attempt"
    );
}
#[cfg(unix)]
pub(super) fn sink_request(path: &str, bytes: &[u8]) -> SinkRequest {
    assert!(
        validate_local_file_relative_path(path).is_ok(),
        "fixture path must be confined"
    );
    assert!(
        u64::try_from(bytes.len()).is_ok_and(|count| count <= test_limits().max_payload_bytes),
        "fixture payload must fit the provider limit"
    );
    let mut input = local_payload(
        DataPlaneFormat::Parquet,
        bytes.to_vec(),
        "artifact",
        "caller-schema".to_string(),
        None,
    );
    input.row_count = Some(1);
    SinkRequest {
        provider: LOCAL_FILE_PROVIDER_NAME.to_string(),
        endpoint: LOCAL_FILE_SINK_ENDPOINT.to_string(),
        params: [
            (
                LOCAL_FILE_PATH_PARAM.to_string(),
                AbiValue::String(path.to_string()),
            ),
            (
                LOCAL_FILE_FORMAT_PARAM.to_string(),
                AbiValue::String("parquet".to_string()),
            ),
        ]
        .into_iter()
        .collect(),
        input,
        limits: test_limits(),
        allowed_capabilities: local_file_capabilities(),
    }
}
