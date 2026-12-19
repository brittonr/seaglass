use super::*;

pub(super) fn copy_fixture(
    root: &std::path::Path,
    relative: &str,
    to: &std::path::Path,
) -> Result<()> {
    let from = root.join(relative);
    std::fs::copy(&from, to)
        .map(|_| ())
        .map_err(|source| Error::CopyFixture {
            from,
            to: to.to_path_buf(),
            source,
        })
}

pub(super) struct TempWorkspace {
    pub(super) path: std::path::PathBuf,
}

impl TempWorkspace {
    pub(super) fn create() -> Result<Self> {
        let base = std::env::var_os("TMPDIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        std::fs::create_dir_all(&base).map_err(|source| Error::CreateTempDir {
            path: base.clone(),
            source,
        })?;
        let path = base.join(format!("seaglass-native-cli.{}", unique_suffix()));
        std::fs::create_dir(&path).map_err(|source| Error::CreateTempDir {
            path: path.clone(),
            source,
        })?;
        Ok(Self { path })
    }
}

impl Drop for TempWorkspace {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn unique_suffix() -> String {
    let unique_id = TEMP_WORKSPACE_COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    format!("{}-{unique_id}", std::process::id())
}
