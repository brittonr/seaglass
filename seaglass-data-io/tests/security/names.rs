#[cfg(unix)]
#[test]
fn unique_filename_skips_dangling_original_and_numbered_entries()
-> Result<(), Box<dyn std::error::Error>> {
    let base = tempfile::tempdir()?;
    let outside = tempfile::tempdir()?;
    for name in ["export.csv", "export_1.csv"] {
        std::os::unix::fs::symlink(outside.path().join(name), base.path().join(name))?;
    }
    let selected = seaglass_data_io::path_utils::get_unique_filename(base.path(), "export.csv", 0)?;
    std::fs::write(&selected, b"chosen")?;
    assert!(!outside.path().join("export.csv").exists());
    assert!(!outside.path().join("export_1.csv").exists());
    assert_eq!(std::fs::read(base.path().join("export_2.csv"))?, b"chosen");
    Ok(())
}

#[test]
fn unique_filename_propagates_metadata_errors() -> Result<(), Box<dyn std::error::Error>> {
    let base = tempfile::tempdir()?;
    let not_directory = base.path().join("file.csv");
    std::fs::write(&not_directory, b"existing")?;
    let selected =
        seaglass_data_io::path_utils::get_unique_filename(&not_directory, "export.csv", 0);
    assert!(matches!(
        selected,
        Err(seaglass_data_io::errors::FileError::IoError { .. })
    ));
    assert_eq!(std::fs::read(not_directory)?, b"existing");
    Ok(())
}
