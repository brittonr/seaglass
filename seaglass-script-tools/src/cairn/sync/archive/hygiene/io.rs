pub(super) fn load(repo_root: &std::path::Path) -> super::Result<super::Input> {
    Ok(super::Input {
        active_changes: directory_names(repo_root, super::ACTIVE_CHANGES_DIR)?,
        archive_names: directory_names(repo_root, super::ARCHIVE_DIR)?,
        delta_specs: delta_specs(repo_root)?,
        accepted_specs: accepted_specs(repo_root)?,
        archived_tasks: archived_tasks(repo_root)?,
    })
}

fn archived_tasks(repo_root: &std::path::Path) -> super::Result<Vec<super::ArchivedTasksInput>> {
    let archive_root = repo_root.join(super::ARCHIVE_DIR);
    let mut tasks = Vec::with_capacity(SPEC_FILE_WALK_CAPACITY);
    for archive_entry in read_dir_entries(&archive_root)? {
        let tasks_path = archive_entry.path().join(super::TASKS_FILE_NAME);
        if !tasks_path.is_file() {
            continue;
        }
        tasks.push(super::ArchivedTasksInput {
            archive_name: file_name(&archive_entry.path())?,
            content: read_to_string(&tasks_path)?,
        });
    }
    Ok(tasks)
}

fn directory_names(
    repo_root: &std::path::Path,
    relative_dir: &'static str,
) -> super::Result<Vec<String>> {
    let dir = repo_root.join(relative_dir);
    if !dir.is_dir() {
        return Err(super::Error::MissingDirectory { path: relative_dir });
    }
    let entries = read_dir_entries(&dir)?;
    let mut names = Vec::with_capacity(entries.len());
    for entry in entries {
        let path = entry.path();
        if path.is_dir() {
            names.push(file_name(&path)?);
        }
    }
    names.sort();
    Ok(names)
}

fn delta_specs(repo_root: &std::path::Path) -> super::Result<Vec<super::DeltaSpec>> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(repo_root.components().next().is_some());

    let archive_root = repo_root.join(super::ARCHIVE_DIR);
    let mut specs = Vec::with_capacity(SPEC_FILE_WALK_CAPACITY);
    for archive_entry in read_dir_entries(&archive_root)? {
        let archive_path = archive_entry.path();
        if !archive_path.is_dir() {
            continue;
        }
        let archive_name = file_name(&archive_path)?;
        let specs_root = archive_path.join(super::SPECS_DIR_NAME);
        if !specs_root.is_dir() {
            continue;
        }
        let spec_paths = spec_files_under(&specs_root)?;
        for spec_path in spec_paths {
            let relative_spec_path = relative_spec_path(&specs_root, &spec_path)?;
            let content = read_to_string(&spec_path)?;
            specs.push(super::DeltaSpec {
                archive_name: archive_name.clone(),
                relative_spec_path,
                content,
            });
        }
    }
    specs.sort_by(|left, right| {
        left.archive_name
            .cmp(&right.archive_name)
            .then(left.relative_spec_path.cmp(&right.relative_spec_path))
    });
    Ok(specs)
}

fn accepted_specs(repo_root: &std::path::Path) -> super::Result<Vec<super::AcceptedSpecInput>> {
    let specs_root = repo_root.join(super::ACCEPTED_SPECS_DIR);
    if !specs_root.is_dir() {
        return Err(super::Error::MissingDirectory {
            path: super::ACCEPTED_SPECS_DIR,
        });
    }
    let spec_paths = spec_files_under(&specs_root)?;
    let mut specs = Vec::with_capacity(spec_paths.len());
    for spec_path in spec_paths {
        specs.push(super::AcceptedSpecInput {
            relative_spec_path: relative_spec_path(&specs_root, &spec_path)?,
            content: read_to_string(&spec_path)?,
        });
    }
    specs.sort_by(|left, right| left.relative_spec_path.cmp(&right.relative_spec_path));
    Ok(specs)
}

const SPEC_FILE_WALK_CAPACITY: usize = 1024;

fn spec_files_under(root: &std::path::Path) -> super::Result<Vec<std::path::PathBuf>> {
    debug_assert!(!root.as_os_str().is_empty());
    debug_assert!(SPEC_FILE_WALK_CAPACITY > 0);

    let mut paths = Vec::with_capacity(SPEC_FILE_WALK_CAPACITY);
    let mut pending = Vec::with_capacity(SPEC_FILE_WALK_CAPACITY);
    pending.push(root.to_path_buf());
    while let Some(dir) = pending.pop() {
        for entry in read_dir_entries(&dir)? {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else if path.file_name().and_then(|name| name.to_str()) == Some(super::SPEC_FILE_NAME)
            {
                paths.push(path);
            }
        }
    }
    paths.sort();
    Ok(paths)
}

const READ_DIR_ENTRY_CAPACITY: usize = 256;

fn read_dir_entries(dir: &std::path::Path) -> super::Result<Vec<std::fs::DirEntry>> {
    debug_assert!(!dir.as_os_str().is_empty());
    debug_assert!(READ_DIR_ENTRY_CAPACITY > 0);

    let mut entries = Vec::with_capacity(READ_DIR_ENTRY_CAPACITY);
    let read_dir = std::fs::read_dir(dir).map_err(|error| super::Error::Read {
        path: dir.display().to_string(),
        message: error.to_string(),
    })?;
    for entry in read_dir {
        entries.push(entry.map_err(|error| super::Error::Read {
            path: dir.display().to_string(),
            message: error.to_string(),
        })?);
    }
    entries.sort_by_key(|entry| entry.path());
    Ok(entries)
}

fn file_name(path: &std::path::Path) -> super::Result<String> {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(ToOwned::to_owned)
        .ok_or_else(|| super::Error::Path {
            path: path.display().to_string(),
            message: "missing UTF-8 file name".to_string(),
        })
}

fn relative_spec_path(root: &std::path::Path, path: &std::path::Path) -> super::Result<String> {
    path.strip_prefix(root)
        .map_err(|error| super::Error::Path {
            path: path.display().to_string(),
            message: error.to_string(),
        })?
        .to_str()
        .map(|value| value.replace('\\', "/"))
        .ok_or_else(|| super::Error::Path {
            path: path.display().to_string(),
            message: "path is not UTF-8".to_string(),
        })
}

fn read_to_string(path: &std::path::Path) -> super::Result<String> {
    std::fs::read_to_string(path).map_err(|error| super::Error::Read {
        path: path.display().to_string(),
        message: error.to_string(),
    })
}
