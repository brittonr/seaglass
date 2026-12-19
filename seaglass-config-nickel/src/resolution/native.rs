use super::*;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

#[cfg(unix)]
const PRIVATE_DIRECTORY_MODE: u32 = 0o700;

fn io_error(operation: &str, path: &std::path::Path, error: std::io::Error) -> std::io::Error {
    std::io::Error::new(
        error.kind(),
        format!("{operation} '{}': {error}", path.display()),
    )
}

/// Materialize every embedded stdlib file under `dir`.
///
/// The caller should only publish/cache `dir` after this function returns
/// success; failures include the operation and path that failed.
pub fn materialize_stdlib_at(dir: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)
        .map_err(|error| io_error("create stdlib directory", dir, error))?;

    let bundled_files = embedded_stdlib();
    for (filename, content) in &bundled_files {
        let path = dir.join(filename);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| io_error("create stdlib parent directory", parent, error))?;
        }
        std::fs::write(&path, content)
            .map_err(|error| io_error("write stdlib file", &path, error))?;
    }

    Ok(())
}

/// A private directory holding the materialized stdlib.
///
/// The directory is removed when this value drops, so hold it only while
/// Nickel resolves imports; nothing outlives the evaluation that needed it.
#[derive(Debug)]
pub struct StdlibDir {
    dir: tempfile::TempDir,
}

impl StdlibDir {
    pub fn path(&self) -> &std::path::Path {
        self.dir.path()
    }
}

/// Materialize the bundled stdlib into a fresh private directory.
///
/// Each call creates its own directory, removed when the returned owner
/// drops. On Unix, owner-only permissions are applied at directory creation.
/// Directories left by a process that was killed before its owner dropped are
/// swept first (see `sweep_stale_stdlib_dirs`).
pub fn try_stdlib_dir() -> std::io::Result<StdlibDir> {
    sweep_stale_stdlib_dirs();
    let mut builder = tempfile::Builder::new();
    builder.prefix(STDLIB_DIR_PREFIX);
    #[cfg(unix)]
    builder.permissions(std::fs::Permissions::from_mode(PRIVATE_DIRECTORY_MODE));
    let dir = builder.tempdir()?;
    materialize_stdlib_at(dir.path())?;
    Ok(StdlibDir { dir })
}
