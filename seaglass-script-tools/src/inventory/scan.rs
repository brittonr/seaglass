use super::*;

/// Archived Cairn changes keep their notes as history; nothing runs them.
const ARCHIVED_CHANGE_ROOT: &str = ".cairn/archive/";

pub(super) fn tracked_shell_and_python_scripts(
    repo_root: &std::path::Path,
) -> Result<std::collections::BTreeSet<String>> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(repo_root.components().next().is_some());

    let output = std::process::Command::new("git")
        .arg("ls-files")
        .arg("--")
        .arg("*.sh")
        .arg("*.py")
        .current_dir(repo_root)
        .output()
        .map_err(|source| Error::ListTrackedScripts(source.to_string()))?;

    if !output.status.success() {
        return Err(Error::ListTrackedScripts(
            String::from_utf8_lossy(&output.stderr).trim().to_string(),
        ));
    }

    let mut scripts = std::collections::BTreeSet::new();

    for line in String::from_utf8_lossy(&output.stdout).lines() {
        if line.starts_with(ARCHIVED_CHANGE_ROOT) {
            continue;
        }
        let path = repo_root.join(line);
        if path.is_file() && is_shell_or_python(&path) {
            scripts.insert(crate::paths::normalize_relative_path(repo_root, &path));
        }
    }

    Ok(scripts)
}

fn is_shell_or_python(path: &std::path::Path) -> bool {
    matches!(
        path.extension().and_then(|extension| extension.to_str()),
        Some("sh" | "py")
    )
}
