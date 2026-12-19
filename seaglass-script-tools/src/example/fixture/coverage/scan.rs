pub(super) fn discover_files(repo_root: &std::path::Path) -> super::Result<super::PathSet> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(super::INITIAL_DIRECTORY_STACK_CAPACITY > 0);

    let mut discovered = super::PathSet::new();
    let mut pending_dirs = Vec::with_capacity(super::INITIAL_DIRECTORY_STACK_CAPACITY);
    pending_dirs.push(repo_root.join(super::EXAMPLES_DIR));

    while let Some(dir) = pending_dirs.pop() {
        let entries = sorted_entries(&dir)?;
        for entry in entries {
            let path = entry.path();
            let file_type = entry.file_type().map_err(|source| super::Error::DirEntry {
                path: path.clone(),
                source,
            })?;
            if file_type.is_dir() {
                pending_dirs.push(path);
                continue;
            }
            if file_type.is_file()
                && path
                    .extension()
                    .is_some_and(|ext| ext == super::NICKEL_EXTENSION)
            {
                discovered.insert(relative_path(repo_root, &path)?);
            }
        }
    }
    Ok(discovered)
}

fn sorted_entries(dir: &std::path::Path) -> super::Result<Vec<super::DirEntry>> {
    debug_assert!(!dir.as_os_str().is_empty());

    let entry_count = std::fs::read_dir(dir)
        .map_err(|source| super::Error::ReadDir {
            path: dir.to_path_buf(),
            source,
        })?
        .count();
    let mut entries = Vec::with_capacity(entry_count);
    for entry in std::fs::read_dir(dir).map_err(|source| super::Error::ReadDir {
        path: dir.to_path_buf(),
        source,
    })? {
        entries.push(entry.map_err(|source| super::Error::DirEntry {
            path: dir.to_path_buf(),
            source,
        })?);
    }
    entries.sort_by_key(std::fs::DirEntry::path);
    Ok(entries)
}

fn relative_path(repo_root: &std::path::Path, path: &std::path::Path) -> super::Result<String> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!path.as_os_str().is_empty());

    let relative = match path.strip_prefix(repo_root) {
        Ok(relative) => relative,
        Err(_) => path,
    };
    let text = relative.to_str().ok_or_else(|| super::Error::NonUtf8Path {
        path: path.to_path_buf(),
    })?;
    Ok(text.replace(std::path::MAIN_SEPARATOR, super::REPO_PATH_SEPARATOR))
}
