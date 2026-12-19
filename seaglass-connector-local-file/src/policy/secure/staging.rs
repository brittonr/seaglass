use std::os::fd::{AsRawFd, FromRawFd};

static STAGING_SEQUENCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub(super) struct StagedFile<'a> {
    pub(super) parent: &'a std::fs::File,
    pub(super) name: std::ffi::CString,
}

impl Drop for StagedFile<'_> {
    fn drop(&mut self) {
        // SAFETY: parent remains open until after this guard is dropped.
        let _ = unsafe { libc::unlinkat(self.parent.as_raw_fd(), self.name.as_ptr(), 0) };
    }
}

pub(super) fn stage(
    parent: &std::fs::File,
) -> seaglass_transform_registry::RegistryResult<(std::fs::File, StagedFile<'_>)> {
    for _ in 0..32 {
        let name = next_name()?;
        match create_stage(parent, &name) {
            Ok(file) => return Ok((file, StagedFile { parent, name })),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(crate::policy::local_file_failed("sink", error)),
        }
    }
    Err(crate::policy::local_file_failed(
        "sink",
        "could not create exclusive staging file",
    ))
}

fn next_name() -> seaglass_transform_registry::RegistryResult<std::ffi::CString> {
    let serial = STAGING_SEQUENCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    std::ffi::CString::new(format!(".seaglass-stage-{}-{serial}", std::process::id()))
        .map_err(|error| crate::policy::local_file_failed("sink", error))
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "helper performs a libc syscall through an unsafe block, which cannot be const"
    )
)]
fn create_stage(parent: &std::fs::File, name: &std::ffi::CStr) -> std::io::Result<std::fs::File> {
    // SAFETY: parent/name are valid; a successful descriptor is owned below.
    let fd = unsafe {
        libc::openat(
            parent.as_raw_fd(),
            name.as_ptr(),
            libc::O_RDWR | libc::O_CREAT | libc::O_EXCL | libc::O_NOFOLLOW | libc::O_CLOEXEC,
            0o600,
        )
    };
    if fd < 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: successful openat returns a uniquely owned descriptor.
    Ok(unsafe { std::fs::File::from_raw_fd(fd) })
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn substituted_stage_is_rejected_without_publishing_attacker_bytes() {
        let path = std::env::temp_dir().join(format!(
            "seaglass-stage-substitution-{}-{}",
            std::process::id(),
            super::STAGING_SEQUENCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        ));
        std::fs::create_dir(&path).expect("create isolated root");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700))
            .expect("secure isolated root");
        let root = super::super::open_root(&path).expect("pin isolated root");
        let (mut file, staging) = super::stage(&root).expect("create private staging inode");
        file.write_all(b"approved").expect("stage approved bytes");
        file.sync_all().expect("sync staged artifact");
        // Substitute the name while preserving the held approved inode.
        let name = path.join(std::ffi::OsStr::from_bytes(staging.name.to_bytes()));
        std::fs::remove_file(&name).expect("unlink approved staging entry");
        std::fs::write(&name, b"attacker").expect("install substituted stage");
        let basename = std::ffi::CString::new("published.parquet").unwrap();
        let error = super::super::publication::publish(&mut file, &staging, &basename, b"approved")
            .unwrap_err();
        assert!(matches!(
            error,
            crate::TransformRegistryError::LocalEndpointDenied { .. }
        ));
        assert!(!path.join("published.parquet").exists());
        drop(staging);
        drop(root);
        std::fs::remove_dir(&path).expect("remove isolated root");
    }
}
