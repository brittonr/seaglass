use super::*;

pub(super) fn text(repo_root: &std::path::Path, path: &'static str) -> Result<String> {
    std::fs::read_to_string(repo_root.join(path)).map_err(|source| Error::ReadFile { path, source })
}

/// Concatenate every Rust source under `dir`, so module splits stay covered.
pub(super) fn rust_tree(repo_root: &std::path::Path, dir: &'static str) -> Result<String> {
    let mut paths = Vec::new();
    collect_rust_files(&repo_root.join(dir), &mut paths)?;
    paths.sort();
    let mut text = String::new();
    for path in paths {
        let source = std::fs::read_to_string(&path).map_err(|source| Error::ReadFile {
            path: dir,
            source,
        })?;
        text.push_str(&source);
        text.push('\n');
    }
    Ok(text)
}

fn collect_rust_files(
    dir: &std::path::Path,
    paths: &mut Vec<std::path::PathBuf>,
) -> Result<()> {
    for entry in std::fs::read_dir(dir).map_err(|source| Error::ReadFile {
        path: "release readiness module directory",
        source,
    })? {
        let entry = entry.map_err(|source| Error::ReadFile {
            path: "release readiness module directory",
            source,
        })?;
        let path = entry.path();
        if path.is_dir() {
            collect_rust_files(&path, paths)?;
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("rs") {
            paths.push(path);
        }
    }
    Ok(())
}

pub(super) fn json(repo_root: &std::path::Path, path: &'static str) -> Result<serde_json::Value> {
    let text = text(repo_root, path)?;
    serde_json::from_str(&text).map_err(|source| Error::ParseJson { path, source })
}
