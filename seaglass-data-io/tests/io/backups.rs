#[test]
fn repeated_timestamp_preserves_backup_and_blocks_guarded_write()
-> Result<(), Box<dyn std::error::Error>> {
    let fixture = tempfile::tempdir()?;
    let source = fixture.path().join("document.json");
    std::fs::write(&source, b"first version")?;
    let backup = seaglass_data_io::file_io::create_backup_at(&source, "20261026_120000")?;
    std::fs::write(&source, b"second version")?;

    let result = seaglass_data_io::file_io::SafeFileWriter::new(&source)
        .with_backup_at("20261026_120000")
        .and_then(|writer| writer.write_text("third version"));

    assert_eq!(std::fs::read(&backup)?, b"first version");
    assert!(
        result.is_err(),
        "an occupied backup must stop the guarded write"
    );
    assert_eq!(std::fs::read(&source)?, b"second version");
    Ok(())
}

#[cfg(unix)]
#[test]
fn backup_rejects_directory_entry_symlinks_without_touching_their_targets()
-> Result<(), Box<dyn std::error::Error>> {
    let fixture = tempfile::tempdir()?;
    let source = fixture.path().join("source.txt");
    let target = fixture.path().join("unrelated.txt");
    std::fs::write(&source, b"source content")?;
    std::fs::write(&target, b"unrelated content")?;
    let backup = seaglass_data_io::file_io::backup_path_at(&source, "fixed");
    std::os::unix::fs::symlink(&target, &backup)?;

    let result = seaglass_data_io::file_io::create_backup_at(&source, "fixed");

    assert_eq!(std::fs::read(&target)?, b"unrelated content");
    assert!(result.is_err());
    assert!(std::fs::symlink_metadata(&backup)?.file_type().is_symlink());
    assert_eq!(std::fs::read(&source)?, b"source content");
    Ok(())
}

#[cfg(unix)]
#[test]
fn backup_rejects_hard_link_to_source_without_truncating_it()
-> Result<(), Box<dyn std::error::Error>> {
    let fixture = tempfile::tempdir()?;
    let source = fixture.path().join("source.txt");
    std::fs::write(&source, b"irreplaceable content")?;
    let backup = seaglass_data_io::file_io::backup_path_at(&source, "fixed");
    std::fs::hard_link(&source, &backup)?;

    let result = seaglass_data_io::file_io::create_backup_at(&source, "fixed");

    assert_eq!(std::fs::read(&source)?, b"irreplaceable content");
    assert!(result.is_err());
    assert_eq!(std::fs::read(&backup)?, b"irreplaceable content");
    Ok(())
}

#[test]
fn missing_backup_source_does_not_leave_an_output() -> Result<(), Box<dyn std::error::Error>> {
    let fixture = tempfile::tempdir()?;
    let source = fixture.path().join("missing.txt");
    let backup = seaglass_data_io::file_io::backup_path_at(&source, "fixed");

    assert!(seaglass_data_io::file_io::create_backup_at(&source, "fixed").is_err());
    assert!(!std::path::Path::new(&backup).exists());
    Ok(())
}

#[cfg(unix)]
#[test]
fn backup_preserves_private_source_permissions() -> Result<(), Box<dyn std::error::Error>> {
    use std::os::unix::fs::PermissionsExt;

    let fixture = tempfile::tempdir()?;
    let source = fixture.path().join("private.txt");
    std::fs::write(&source, b"private content")?;
    std::fs::set_permissions(&source, std::fs::Permissions::from_mode(0o600))?;

    let backup = seaglass_data_io::file_io::create_backup_at(&source, "fixed")?;

    assert_eq!(
        std::fs::metadata(&backup)?.permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(std::fs::read(&backup)?, b"private content");
    Ok(())
}
