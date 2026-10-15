use super::*;

pub(super) fn require_non_empty(path: &std::path::Path) -> Result<()> {
    let metadata = std::fs::metadata(path).map_err(|_| Error::MissingArtifact {
        path: path.to_path_buf(),
    })?;
    if metadata.len() == 0 {
        return Err(Error::MissingArtifact {
            path: path.to_path_buf(),
        });
    }
    Ok(())
}

pub(super) fn read_text(path: &std::path::Path) -> Result<String> {
    std::fs::read_to_string(path).map_err(|source| Error::ReadFile {
        path: path.to_path_buf(),
        source,
    })
}

pub(super) fn read_json(path: &std::path::Path) -> Result<serde_json::Value> {
    let content = read_text(path)?;
    serde_json::from_str(&content).map_err(|source| Error::ParseJson {
        path: path.to_path_buf(),
        source,
    })
}
