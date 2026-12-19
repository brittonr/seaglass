mod folders;
mod names;
mod temporary;

fn ok_or_return<T, E>(result: Result<T, E>, context: &str) -> Option<T>
where
    E: std::fmt::Debug,
{
    match result {
        Ok(value) => Some(value),
        Err(error) => {
            assert!(false, "{context}: {error:?}");
            None
        }
    }
}

fn temp_dir_or_return(context: &str) -> Option<tempfile::TempDir> {
    ok_or_return(tempfile::TempDir::new(), context)
}

// --- seaglass_data_io::path_utils::safe_join ---

#[test]
fn safe_join_valid() {
    let Some(result) = ok_or_return(
        seaglass_data_io::path_utils::safe_join("/base", "sub/file.txt"),
        "safe join valid path",
    ) else {
        return;
    };
    assert_eq!(result, std::path::PathBuf::from("/base/sub/file.txt"));
}

#[test]
fn safe_join_parent_dir_fails() {
    assert!(seaglass_data_io::path_utils::safe_join("/base", "../escape").is_err());
}

#[test]
fn safe_join_absolute_relative_fails() {
    assert!(seaglass_data_io::path_utils::safe_join("/base", "/etc/passwd").is_err());
}

#[test]
fn safe_join_existing_descendant_stays_inside_base() {
    let Some(dir) = temp_dir_or_return(
        "create temp dir for seaglass_data_io::path_utils::safe_join descendant",
    ) else {
        return;
    };
    let Some(()) = ok_or_return(
        std::fs::create_dir(dir.path().join("subdir")),
        "create seaglass_data_io::path_utils::safe_join descendant directory",
    ) else {
        return;
    };

    let Some(result) = ok_or_return(
        seaglass_data_io::path_utils::safe_join(dir.path(), "subdir/new.csv"),
        "safe join through existing descendant",
    ) else {
        return;
    };

    assert!(dir.path().join("subdir").is_dir());
    assert_eq!(result, dir.path().join("subdir/new.csv"));
}

#[cfg(unix)]
#[test]
fn safe_join_rejects_symlink_escape_from_base() {
    let Some(base) = temp_dir_or_return("create seaglass_data_io::path_utils::safe_join base")
    else {
        return;
    };
    let Some(outside) =
        temp_dir_or_return("create seaglass_data_io::path_utils::safe_join outside")
    else {
        return;
    };
    let link_path = base.path().join("link");
    let Some(()) = ok_or_return(
        std::os::unix::fs::symlink(outside.path(), &link_path),
        "create symlink escape",
    ) else {
        return;
    };

    let result = seaglass_data_io::path_utils::safe_join(base.path(), "link/escaped.csv");
    assert!(
        link_path.is_symlink(),
        "test fixture should route through a symlink"
    );
    assert!(
        result.is_err(),
        "seaglass_data_io::path_utils::safe_join must reject paths through symlinks outside base"
    );
}

#[cfg(unix)]
#[test]
fn safe_join_rejects_dangling_symlinks_at_leaf_and_parent() -> Result<(), Box<dyn std::error::Error>>
{
    let base = tempfile::tempdir()?;
    let outside = tempfile::tempdir()?;
    for (link_name, relative, target) in [
        ("leaf.csv", "leaf.csv", outside.path().join("missing.csv")),
        (
            "parent",
            "parent/output.csv",
            outside.path().join("missing-directory"),
        ),
    ] {
        std::os::unix::fs::symlink(target, base.path().join(link_name))?;
        let result = seaglass_data_io::path_utils::safe_join(base.path(), relative);
        assert!(result.is_err(), "dangling symlink was admitted: {result:?}");
    }
    Ok(())
}

#[cfg(unix)]
#[test]
fn safe_join_allows_contained_symlink_to_a_missing_leaf() -> Result<(), Box<dyn std::error::Error>>
{
    let base = tempfile::tempdir()?;
    let contained = base.path().join("contained");
    std::fs::create_dir(&contained)?;
    std::os::unix::fs::symlink(&contained, base.path().join("alias"))?;
    let joined = seaglass_data_io::path_utils::safe_join(base.path(), "alias/new.csv")?;
    std::fs::write(joined, b"inside")?;
    assert_eq!(std::fs::read(contained.join("new.csv"))?, b"inside");
    Ok(())
}

// --- seaglass_data_io::path_utils::normalize_path ---

#[test]
fn normalize_removes_dot() {
    let result = seaglass_data_io::path_utils::normalize_path("a/./b/c");
    assert_eq!(result, std::path::PathBuf::from("a/b/c"));
}

#[test]
fn normalize_resolves_parent() {
    let result = seaglass_data_io::path_utils::normalize_path("a/b/../c");
    assert_eq!(result, std::path::PathBuf::from("a/c"));
}

#[test]
fn normalize_simple_path_unchanged() {
    let result = seaglass_data_io::path_utils::normalize_path("a/b/c");
    assert_eq!(result, std::path::PathBuf::from("a/b/c"));
}

// --- seaglass_data_io::path_utils::get_file_stem ---

#[test]
fn file_stem_basic() {
    assert_eq!(
        seaglass_data_io::path_utils::get_file_stem("data.csv"),
        Some("data".to_string())
    );
}

#[test]
fn file_stem_no_extension() {
    assert_eq!(
        seaglass_data_io::path_utils::get_file_stem("readme"),
        Some("readme".to_string())
    );
}

#[test]
fn file_stem_nested_path() {
    assert_eq!(
        seaglass_data_io::path_utils::get_file_stem("/path/to/file.json"),
        Some("file".to_string())
    );
}

// --- seaglass_data_io::path_utils::sanitize_filename ---

#[test]
fn sanitize_valid_filename() {
    let Some(result) = ok_or_return(
        seaglass_data_io::path_utils::sanitize_filename("report.csv"),
        "sanitize valid filename",
    ) else {
        return;
    };
    assert_eq!(result, "report.csv");
}

#[test]
fn sanitize_strips_path_separators() {
    let Some(result) = ok_or_return(
        seaglass_data_io::path_utils::sanitize_filename("../etc/passwd"),
        "sanitize filename with separators",
    ) else {
        return;
    };
    assert!(!result.contains('/'));
    assert!(!result.contains('\\'));
}

#[test]
fn sanitize_empty_fails() {
    assert!(seaglass_data_io::path_utils::sanitize_filename("").is_err());
}

// --- seaglass_data_io::path_utils::create_backup_filename_at ---

#[test]
fn backup_filename_includes_original_name() {
    let result = seaglass_data_io::path_utils::create_backup_filename_at("data.csv", 1_711_500_000);
    let name = result.to_string_lossy().to_string();
    assert!(name.contains("data.csv"));
    assert!(name.contains(".backup."));
    assert!(name.contains("1711500000"));
}

// --- seaglass_data_io::path_utils::is_path_within ---

#[test]
fn path_within_dir() {
    let Some(dir) = temp_dir_or_return("create temp dir for path_within_dir") else {
        return;
    };
    let file_path = dir.path().join("test.txt");
    let Some(()) = ok_or_return(
        std::fs::write(&file_path, "x"),
        "write path_within probe file",
    ) else {
        return;
    };
    let result = seaglass_data_io::path_utils::is_path_within(&file_path, dir.path());
    assert!(result.is_ok());
}
