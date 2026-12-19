#[cfg(unix)]
#[test]
fn recursive_walk_ignores_directory_symlink_cycles() -> Result<(), Box<dyn std::error::Error>> {
    let base = tempfile::tempdir()?;
    let nested = base.path().join("nested");
    std::fs::create_dir(&nested)?;
    std::fs::write(base.path().join("a.csv"), b"root")?;
    std::fs::write(nested.join("b.csv"), b"nested")?;
    std::os::unix::fs::symlink(base.path(), nested.join("parent"))?;
    assert_eq!(
        seaglass_data_io::directory_ops::get_directory_size(base.path())?,
        10
    );
    assert_eq!(
        seaglass_data_io::directory_ops::list_files_recursive(base.path(), "*.csv")?,
        vec![base.path().join("a.csv"), nested.join("b.csv")],
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn recursive_walk_ignores_external_directory_symlinks() -> Result<(), Box<dyn std::error::Error>> {
    let base = tempfile::tempdir()?;
    let outside = tempfile::tempdir()?;
    std::fs::write(base.path().join("inside.csv"), b"inside")?;
    std::fs::write(outside.path().join("outside.csv"), b"outside")?;
    std::os::unix::fs::symlink(outside.path(), base.path().join("external"))?;
    assert_eq!(
        seaglass_data_io::directory_ops::list_files_recursive(base.path(), "*.csv")?,
        vec![base.path().join("inside.csv")],
    );
    assert_eq!(
        seaglass_data_io::directory_ops::get_directory_size(base.path())?,
        6
    );
    Ok(())
}
