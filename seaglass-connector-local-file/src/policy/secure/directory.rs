use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;

pub(super) fn name(
    component: &std::ffi::OsStr,
    function: &str,
) -> seaglass_transform_registry::RegistryResult<std::ffi::CString> {
    std::ffi::CString::new(component.as_bytes())
        .map_err(|_| crate::policy::local_file_denied(function, "path contains a NUL byte"))
}

pub(super) fn owned(
    fd: libc::c_int,
    function: &str,
) -> seaglass_transform_registry::RegistryResult<std::fs::File> {
    if fd < 0 {
        return Err(crate::policy::local_file_failed(
            function,
            std::io::Error::last_os_error(),
        ));
    }
    // SAFETY: the successful open/openat descriptor is transferred exactly once.
    Ok(unsafe { std::fs::File::from_raw_fd(fd) })
}

pub(super) fn check(
    directory: &std::fs::File,
    function: &str,
) -> seaglass_transform_registry::RegistryResult<u64> {
    let metadata = directory
        .metadata()
        .map_err(|error| crate::policy::local_file_failed(function, error))?;
    // Exclusive directory ownership prevents another UID exchanging a staged name.
    // SAFETY: geteuid takes no pointers and has no preconditions.
    let owner = unsafe { libc::geteuid() };
    if metadata.uid() != owner || metadata.mode() & 0o022 != 0 {
        return Err(crate::policy::local_file_denied(
            function,
            "artifact directory must be owned by the provider user and not writable by others",
        ));
    }
    Ok(metadata.dev())
}

pub(super) fn resolve(
    root: &std::fs::File,
    relative: &std::path::Path,
    function: &str,
    create: bool,
) -> seaglass_transform_registry::RegistryResult<(std::fs::File, std::ffi::CString)> {
    let mut components = relative.components().peekable();
    let mut dir = root
        .try_clone()
        .map_err(|error| crate::policy::local_file_failed(function, error))?;
    let root_device = check(&dir, function)?;
    while let Some(component) = components.next() {
        let std::path::Component::Normal(segment) = component else {
            return Err(crate::policy::local_file_denied(
                function,
                "path must be relative to the provider root",
            ));
        };
        let segment = name(segment, function)?;
        if components.peek().is_none() {
            // Only a single non-empty basename may reach descriptor-relative I/O.
            debug_assert!(!segment.as_bytes().is_empty());
            debug_assert!(!segment.as_bytes().contains(&b'/'));
            return Ok((dir, segment));
        }
        if create {
            make(&dir, &segment, function)?;
        }
        dir = descend(&dir, &segment, function)?;
        // st_dev rejects cross-device mounts, but not same-device bind mounts.
        if check(&dir, function)? != root_device {
            return Err(crate::policy::local_file_denied(
                function,
                "artifact directory crosses a mount",
            ));
        }
    }
    Err(crate::policy::local_file_denied(
        function,
        "path must name an artifact",
    ))
}

fn make(
    parent: &std::fs::File,
    segment: &std::ffi::CStr,
    function: &str,
) -> seaglass_transform_registry::RegistryResult<()> {
    // SAFETY: parent is open and segment is a NUL-terminated component.
    let status = unsafe { libc::mkdirat(parent.as_raw_fd(), segment.as_ptr(), 0o700) };
    if status < 0 {
        let error = std::io::Error::last_os_error();
        if error.kind() != std::io::ErrorKind::AlreadyExists {
            return Err(crate::policy::local_file_failed(function, error));
        }
    }
    if status == 0 {
        // A later artifact-directory sync cannot persist an ancestor's name.
        parent
            .sync_all()
            .map_err(|error| crate::policy::local_file_failed(function, error))?;
    }
    Ok(())
}

fn descend(
    parent: &std::fs::File,
    segment: &std::ffi::CStr,
    function: &str,
) -> seaglass_transform_registry::RegistryResult<std::fs::File> {
    debug_assert!(!function.is_empty());
    debug_assert!(!segment.to_bytes().is_empty());
    // SAFETY: descriptor/name are valid; O_NOFOLLOW rejects intermediate links.
    let fd = unsafe {
        libc::openat(
            parent.as_raw_fd(),
            segment.as_ptr(),
            libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC,
        )
    };
    if fd < 0 {
        let error = std::io::Error::last_os_error();
        // A symlinked component fails as ELOOP or ENOTDIR depending on the flags; confirm
        // with a no-follow stat before claiming that is the cause (a regular file in a
        // directory position also gives ENOTDIR).
        if matches!(error.raw_os_error(), Some(libc::ELOOP | libc::ENOTDIR))
            && component_is_symlink(parent, segment)
        {
            return Err(crate::policy::local_file_denied(
                function,
                "path component is a symbolic link, which --provider-root does not follow",
            ));
        }
        return Err(crate::policy::local_file_denied(
            function,
            format!("unsafe or inaccessible directory: {error}"),
        ));
    }
    owned(fd, function)
}

/// Whether `segment` under `parent` is a symbolic link, without following it.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "helper performs a libc syscall through an unsafe block, which cannot be const"
    )
)]
fn component_is_symlink(parent: &std::fs::File, segment: &std::ffi::CStr) -> bool {
    let mut metadata = std::mem::MaybeUninit::<libc::stat>::uninit();
    // SAFETY: descriptor/name are valid; AT_SYMLINK_NOFOLLOW inspects the link itself.
    let status = unsafe {
        libc::fstatat(
            parent.as_raw_fd(),
            segment.as_ptr(),
            metadata.as_mut_ptr(),
            libc::AT_SYMLINK_NOFOLLOW,
        )
    };
    if status < 0 {
        return false;
    }
    // SAFETY: fstatat succeeded and initialized the struct.
    let metadata = unsafe { metadata.assume_init() };
    metadata.st_mode & libc::S_IFMT == libc::S_IFLNK
}
