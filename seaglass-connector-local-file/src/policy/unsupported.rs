pub(crate) fn open_root(
    root: &std::path::Path,
) -> seaglass_transform_registry::RegistryResult<super::RootDirectory> {
    Ok(root.to_path_buf())
}

pub(crate) fn read_local_artifact_bytes(
    _root: &super::RootDirectory,
    _relative: &std::path::Path,
    _max_bytes: u64,
) -> seaglass_transform_registry::RegistryResult<Vec<u8>> {
    Err(super::local_file_denied(
        "source",
        "secure local file access requires Unix",
    ))
}

pub(crate) fn write_local_artifact_bytes(
    _root: &super::RootDirectory,
    _relative: &std::path::Path,
    _bytes: &[u8],
) -> seaglass_transform_registry::RegistryResult<()> {
    Err(super::local_file_denied(
        "sink",
        "secure local file access requires Unix",
    ))
}
