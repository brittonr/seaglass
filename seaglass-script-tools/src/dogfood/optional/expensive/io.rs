use super::*;

pub(super) fn read_profiles(repo_root: &std::path::Path) -> Result<ReadinessManifest> {
    let text = std::fs::read_to_string(repo_root.join(READINESS_PROFILES)).map_err(|source| {
        Error::ReadFile {
            path: READINESS_PROFILES,
            source,
        }
    })?;
    serde_json::from_str(&text).map_err(|source| Error::ParseJson {
        path: READINESS_PROFILES,
        source,
    })
}

pub(super) fn read_browser_config(repo_root: &std::path::Path) -> Result<BrowserMatrixConfig> {
    let text =
        std::fs::read_to_string(repo_root.join(BROWSER_MATRIX_CONFIG)).map_err(|source| {
            Error::ReadFile {
                path: BROWSER_MATRIX_CONFIG,
                source,
            }
        })?;
    serde_json::from_str(&text).map_err(|source| Error::ParseJson {
        path: BROWSER_MATRIX_CONFIG,
        source,
    })
}
pub(super) fn write_file(path: std::path::PathBuf, content: impl AsRef<[u8]>) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|source| Error::CreateTempDir {
            path: parent.to_path_buf(),
            source,
        })?;
    }
    std::fs::write(&path, content).map_err(|source| Error::WriteSelfTestFile { path, source })
}
