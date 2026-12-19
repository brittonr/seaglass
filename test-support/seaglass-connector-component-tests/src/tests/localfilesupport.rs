#[cfg(any(feature = "local-file-adapter", feature = "duckdb-adapter"))]
fn local_file_test_root(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("seaglass-local-file-{name}-{}", std::process::id()))
}

#[cfg(any(feature = "local-file-adapter", feature = "duckdb-adapter"))]
fn local_file_capabilities() -> Vec<ProviderCapability> {
    vec![
        ProviderCapability::SourceRead,
        ProviderCapability::SinkWrite,
        ProviderCapability::FilesystemRead,
        ProviderCapability::FilesystemWrite,
    ]
}

#[cfg(feature = "local-file-adapter")]
struct LocalFileFixture<'a> {
    path: &'a str,
    format: &'a str,
}

#[cfg(feature = "local-file-adapter")]
fn local_file_params(path: &str) -> std::collections::BTreeMap<String, AbiValue> {
    local_file_params_with_format(LocalFileFixture {
        path,
        format: "arrow_ipc",
    })
}

#[cfg(feature = "local-file-adapter")]
fn local_file_params_with_format(
    fixture: LocalFileFixture<'_>,
) -> std::collections::BTreeMap<String, AbiValue> {
    let mut params = std::collections::BTreeMap::new();
    let previous_path = params.insert(
        LOCAL_FILE_PATH_PARAM.to_string(),
        AbiValue::String(fixture.path.to_string()),
    );
    let previous_format = params.insert(
        LOCAL_FILE_FORMAT_PARAM.to_string(),
        AbiValue::String(fixture.format.to_string()),
    );
    assert!(previous_path.is_none());
    assert!(previous_format.is_none());
    params
}

#[cfg(feature = "local-file-adapter")]
macro_rules! local_file_params_with_format {
    ($path:expr, $format:expr) => {
        local_file_params_with_format(LocalFileFixture {
            path: $path,
            format: $format,
        })
    };
}

#[cfg(feature = "local-file-adapter")]
fn local_file_payload_with_format(format: DataPlaneFormat, bytes: Vec<u8>) -> DataPlanePayload {
    DataPlanePayload {
        format,
        byte_count: bytes.len() as u64,
        data_hash: blake3::hash(&bytes).to_hex().to_string(),
        bytes: Some(bytes),
        artifact_ref: None,
        row_count: Some(1),
        schema_hash: "schema-hash".to_string(),
    }
}

#[cfg(feature = "local-file-adapter")]
fn local_file_payload(bytes: Vec<u8>) -> DataPlanePayload {
    local_file_payload_with_format(DataPlaneFormat::ArrowIpc, bytes)
}
