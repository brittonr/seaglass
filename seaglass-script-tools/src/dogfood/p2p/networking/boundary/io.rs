use super::*;

pub(super) fn text(repo_root: &std::path::Path, path: &'static str) -> Result<String> {
    std::fs::read_to_string(repo_root.join(path)).map_err(|source| Error::ReadFile { path, source })
}

pub(super) fn json(repo_root: &std::path::Path, path: &'static str) -> Result<serde_json::Value> {
    let text = text(repo_root, path)?;
    serde_json::from_str(&text).map_err(|source| Error::ParseJson { path, source })
}
