#[derive(Debug, thiserror::Error)]
pub enum PathError {
    #[error("could not find repository root from {start}")]
    RepoRootNotFound { start: String },
    #[error("current directory unavailable: {0}")]
    CurrentDir(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, PathError>;

pub fn current_repo_root() -> Result<std::path::PathBuf> {
    let current = std::env::current_dir()?;
    find_repo_root(&current)
}

pub fn find_repo_root(start: &std::path::Path) -> Result<std::path::PathBuf> {
    for candidate in start.ancestors() {
        if is_repo_root(candidate) {
            return Ok(candidate.to_path_buf());
        }
    }

    Err(PathError::RepoRootNotFound {
        start: start.display().to_string(),
    })
}

fn is_repo_root(candidate: &std::path::Path) -> bool {
    candidate.join("Cargo.toml").is_file()
        && candidate.join("scripts").is_dir()
        && candidate.join(".cairn").is_dir()
}

pub fn normalize_relative_path(repo_root: &std::path::Path, path: &std::path::Path) -> String {
    let relative = path.strip_prefix(repo_root).unwrap_or(path);
    relative.to_string_lossy().replace('\\', "/")
}

#[derive(Debug, thiserror::Error)]
pub enum TrackedFilesError {
    #[error("could not run git ls-files in {root}: {source}")]
    Spawn {
        root: String,
        source: std::io::Error,
    },
    #[error("git ls-files failed in {root}: {stderr}")]
    Failed { root: String, stderr: String },
}

/// Repo-relative paths of every file in the git index of `repo_root`, sorted.
pub fn tracked_files(
    repo_root: &std::path::Path,
) -> std::result::Result<Vec<String>, TrackedFilesError> {
    assert!(!repo_root.as_os_str().is_empty());
    let output = std::process::Command::new("git")
        .args(["ls-files", "-z"])
        .current_dir(repo_root)
        .output()
        .map_err(|source| TrackedFilesError::Spawn {
            root: repo_root.display().to_string(),
            source,
        })?;
    if !output.status.success() {
        return Err(TrackedFilesError::Failed {
            root: repo_root.display().to_string(),
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        });
    }
    let mut files: Vec<String> = String::from_utf8_lossy(&output.stdout)
        .split('\0')
        .filter(|path| !path.is_empty())
        .map(str::to_string)
        .collect();
    files.sort();
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_repo_root_from_nested_directory() {
        let temp = tempfile::tempdir().expect("tempdir");
        std::fs::write(temp.path().join("Cargo.toml"), "[workspace]\n").expect("cargo");
        std::fs::create_dir(temp.path().join("scripts")).expect("scripts");
        std::fs::create_dir(temp.path().join(".cairn")).expect("cairn");
        let nested = temp.path().join("scripts/nested");
        std::fs::create_dir_all(&nested).expect("nested");

        let root = find_repo_root(&nested).expect("root");

        assert_eq!(root, temp.path());
    }

    #[test]
    fn reports_missing_repo_root() {
        let temp = tempfile::tempdir().expect("tempdir");
        let error = find_repo_root(temp.path()).expect_err("missing root");

        assert!(error.to_string().contains("could not find repository root"));
    }

    #[test]
    fn normalizes_relative_to_forward_slashes() {
        let repo = std::path::Path::new("/repo");
        let path = std::path::Path::new("/repo/scripts/check.sh");

        assert_eq!(normalize_relative_path(repo, path), "scripts/check.sh");
    }
}
