use std::io::Read;
use std::os::fd::{AsRawFd, FromRawFd};

mod directory;
mod publication;
mod staging;

pub(crate) fn open_root(
    root: &std::path::Path,
) -> seaglass_transform_registry::RegistryResult<std::fs::File> {
    let path = directory::name(root.as_os_str(), "local file root")?;
    // Pin the directory inode once; later pathname swaps cannot redirect I/O.
    // SAFETY: path is NUL-terminated and a successful descriptor is owned.
    let fd = unsafe {
        libc::open(
            path.as_ptr(),
            libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC,
        )
    };
    let directory = directory::owned(fd, "local file root")?;
    directory::check(&directory, "local file root")?;
    Ok(directory)
}

pub(crate) fn read_local_artifact_bytes(
    root: &std::fs::File,
    relative: &std::path::Path,
    max_bytes: u64,
) -> seaglass_transform_registry::RegistryResult<Vec<u8>> {
    let (parent, basename) = directory::resolve(root, relative, "source", false)?;
    let mut file = open_artifact(&parent, &basename, relative)?;
    validate_source(&file, max_bytes)?;
    read_bounded(&mut file, max_bytes)
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "helper performs a libc syscall through an unsafe block, which cannot be const"
    )
)]
fn open_artifact(
    parent: &std::fs::File,
    basename: &std::ffi::CStr,
    relative: &std::path::Path,
) -> seaglass_transform_registry::RegistryResult<std::fs::File> {
    debug_assert!(parent.as_raw_fd() >= 0);
    debug_assert!(!basename.to_bytes().is_empty());
    // O_NONBLOCK prevents an attacker-provided FIFO hanging before metadata.
    // SAFETY: parent/name are valid; a successful descriptor is owned below.
    let fd = unsafe {
        libc::openat(
            parent.as_raw_fd(),
            basename.as_ptr(),
            libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC,
        )
    };
    if fd < 0 {
        let error = std::io::Error::last_os_error();
        // `O_NOFOLLOW` turns a symlinked artifact into ELOOP; name the rule instead of
        // surfacing "Too many levels of symbolic links".
        if error.raw_os_error() == Some(libc::ELOOP) {
            return Err(crate::policy::local_file_denied(
                "source",
                "artifact path must not be a symbolic link inside --provider-root",
            ));
        }
        // A missing artifact surfaced the bare errno; name the path the pipeline asked for.
        if error.kind() == std::io::ErrorKind::NotFound {
            return Err(crate::policy::local_file_denied(
                "source",
                format!(
                    "artifact '{}' does not exist inside the provider root",
                    relative.display()
                ),
            ));
        }
        return Err(crate::policy::local_file_failed("source", error));
    }
    // SAFETY: successful openat returns a uniquely owned descriptor.
    Ok(unsafe { std::fs::File::from_raw_fd(fd) })
}

fn validate_source(
    file: &std::fs::File,
    max_bytes: u64,
) -> seaglass_transform_registry::RegistryResult<()> {
    let metadata = file
        .metadata()
        .map_err(|error| crate::policy::local_file_failed("source", error))?;
    if !metadata.is_file() {
        return Err(crate::policy::local_file_denied(
            "source",
            "artifact must be a regular file",
        ));
    }
    if metadata.len() > max_bytes {
        return Err(crate::policy::local_file_denied(
            "source",
            "artifact exceeds max_payload_bytes",
        ));
    }
    Ok(())
}

fn read_bounded(
    file: &mut std::fs::File,
    max_bytes: u64,
) -> seaglass_transform_registry::RegistryResult<Vec<u8>> {
    // Bound growth after metadata, including the u64::MAX limit case.
    let mut bytes = Vec::new();
    Read::by_ref(file)
        .take(max_bytes)
        .read_to_end(&mut bytes)
        .map_err(|error| crate::policy::local_file_failed("source", error))?;
    let mut extra = [0_u8; 1];
    if file
        .read(&mut extra)
        .map_err(|error| crate::policy::local_file_failed("source", error))?
        != 0
    {
        return Err(crate::policy::local_file_denied(
            "source",
            "artifact exceeds max_payload_bytes",
        ));
    }
    Ok(bytes)
}

pub(crate) fn write_local_artifact_bytes(
    root: &std::fs::File,
    relative: &std::path::Path,
    bytes: &[u8],
) -> seaglass_transform_registry::RegistryResult<()> {
    use std::io::Write;
    let (parent, basename) = directory::resolve(root, relative, "sink", true)?;
    let (mut file, staging) = staging::stage(&parent)?;
    file.write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(|error| crate::policy::local_file_failed("sink", error))?;
    publication::publish(&mut file, &staging, &basename, bytes)?;
    // Persist the published entry and attempted cleanup before acknowledging it.
    drop(staging);
    parent
        .sync_all()
        .map_err(|error| crate::policy::local_file_failed("sink", error))
}
