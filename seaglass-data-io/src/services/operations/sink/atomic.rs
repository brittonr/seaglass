static EXPORT_TEMP_COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub(super) fn temporary_path(
    target: &std::path::Path,
) -> Result<std::path::PathBuf, super::FileExportError> {
    let parent = target.parent().unwrap_or_else(|| std::path::Path::new("."));
    let file_name = target
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| {
            super::FileExportError::FileWrite("export target must include a file name".to_string())
        })?;
    let sequence = EXPORT_TEMP_COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    Ok(parent.join(format!(
        ".{file_name}.{}.{sequence}.tmp",
        std::process::id()
    )))
}

pub(super) fn file(
    file_path: &str,
    write: impl FnOnce(&mut std::fs::File) -> Result<(), super::FileExportError>,
) -> Result<(), super::FileExportError> {
    debug_assert!(!file_path.is_empty());
    let target = std::path::Path::new(file_path);
    let temp_path = temporary_path(target)?;
    debug_assert_ne!(temp_path, target);

    if temp_path.exists() {
        std::fs::remove_file(&temp_path)
            .map_err(|error| super::FileExportError::FileWrite(error.to_string()))?;
    }

    let mut temp_file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp_path)
        .map_err(|error| super::FileExportError::FileWrite(error.to_string()))?;

    let write_result = write(&mut temp_file).and_then(|()| {
        temp_file
            .sync_all()
            .map_err(|error| super::FileExportError::FileWrite(error.to_string()))
    });
    drop(temp_file);

    if let Err(error) = write_result {
        if temp_path.exists() {
            std::fs::remove_file(&temp_path).map_err(|remove_error| {
                super::FileExportError::FileWrite(remove_error.to_string())
            })?;
        }
        return Err(error);
    }

    std::fs::rename(&temp_path, target)
        .map_err(|error| super::FileExportError::FileWrite(error.to_string()))?;
    Ok(())
}
