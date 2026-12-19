use std::io::{Read, Seek};
use std::os::fd::AsRawFd;
use std::os::unix::fs::MetadataExt;

// fstatat inspects live descriptor-relative filesystem state and is not const.
#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "fstatat reads live filesystem identity"
    )
)]
fn named_identity(
    parent: &std::fs::File,
    name: &std::ffi::CStr,
) -> seaglass_transform_registry::RegistryResult<libc::stat> {
    let mut metadata = std::mem::MaybeUninit::<libc::stat>::uninit();
    // SAFETY: descriptor/name are valid; fstatat initializes metadata on success
    // and AT_SYMLINK_NOFOLLOW inspects rather than follows a substituted link.
    let status = unsafe {
        libc::fstatat(
            parent.as_raw_fd(),
            name.as_ptr(),
            metadata.as_mut_ptr(),
            libc::AT_SYMLINK_NOFOLLOW,
        )
    };
    if status < 0 {
        return Err(crate::policy::local_file_failed(
            "sink",
            std::io::Error::last_os_error(),
        ));
    }
    // SAFETY: fstatat succeeded and initialized the struct.
    Ok(unsafe { metadata.assume_init() })
}

// `st_dev`/`st_ino` are `u64` on Linux but signed or narrower on other Unix targets.
#[allow(clippy::useless_conversion)]
fn same_inode(
    file: &std::fs::File,
    parent: &std::fs::File,
    name: &std::ffi::CStr,
) -> seaglass_transform_registry::RegistryResult<bool> {
    let held = file
        .metadata()
        .map_err(|error| crate::policy::local_file_failed("sink", error))?;
    let named = named_identity(parent, name)?;
    Ok(held.is_file()
        && u64::try_from(named.st_dev).ok() == Some(held.dev())
        && u64::try_from(named.st_ino).ok() == Some(held.ino())
        && named.st_mode & libc::S_IFMT == libc::S_IFREG)
}

pub(super) fn publish(
    file: &mut std::fs::File,
    staging: &super::staging::StagedFile<'_>,
    basename: &std::ffi::CStr,
    bytes: &[u8],
) -> seaglass_transform_registry::RegistryResult<()> {
    // Portable POSIX cannot link an unnamed fd. Directory ownership excludes
    // other UIDs; processes with the provider's own UID are not isolated here.
    if !same_inode(file, staging.parent, &staging.name)? {
        return Err(crate::policy::local_file_denied(
            "sink",
            "staging file changed before publication",
        ));
    }
    link_staged(staging, basename)?;
    verify(file, staging.parent, basename, bytes)
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "helper performs a libc syscall through an unsafe block, which cannot be const"
    )
)]
fn link_staged(
    staging: &super::staging::StagedFile<'_>,
    basename: &std::ffi::CStr,
) -> seaglass_transform_registry::RegistryResult<()> {
    // `linkat` with a zero flag argument reads both names as single components of the same
    // open directory, so a separator in either name would silently publish elsewhere.
    debug_assert!(
        !basename.to_bytes().is_empty(),
        "published artifact name must not be empty"
    );
    debug_assert!(
        !basename.to_bytes().contains(&b'/'),
        "published artifact name must be one path component"
    );
    debug_assert!(
        !staging.name.to_bytes().is_empty() && !staging.name.to_bytes().contains(&b'/'),
        "staged artifact name must be one nonempty path component"
    );
    // A hard link atomically exposes the synced inode without replacing a target.
    // SAFETY: parent is open and both names are NUL-terminated components.
    let status = unsafe {
        libc::linkat(
            staging.parent.as_raw_fd(),
            staging.name.as_ptr(),
            staging.parent.as_raw_fd(),
            basename.as_ptr(),
            0,
        )
    };
    if status < 0 {
        let error = std::io::Error::last_os_error();
        // A hard link cannot replace a target, so an existing artifact is a policy refusal, not a
        // bare OS error: the local provider publishes new files only.
        if error.kind() == std::io::ErrorKind::AlreadyExists {
            return Err(crate::policy::local_file_denied(
                "sink",
                "local provider sink refuses an existing artifact; it publishes new files only",
            ));
        }
        return Err(crate::policy::local_file_failed("sink", error));
    }
    Ok(())
}

fn verify(
    file: &mut std::fs::File,
    parent: &std::fs::File,
    basename: &std::ffi::CStr,
    bytes: &[u8],
) -> seaglass_transform_registry::RegistryResult<()> {
    if !same_inode(file, parent, basename)? {
        return Err(crate::policy::local_file_denied(
            "sink",
            "published artifact differs from staged inode",
        ));
    }
    verify_content(file, bytes)?;
    if !same_inode(file, parent, basename)? {
        return Err(crate::policy::local_file_denied(
            "sink",
            "published artifact identity changed",
        ));
    }
    Ok(())
}

fn verify_content(
    file: &mut std::fs::File,
    bytes: &[u8],
) -> seaglass_transform_registry::RegistryResult<()> {
    // Same-UID mutation is possible: attest the held inode's bytes after linking.
    file.seek(std::io::SeekFrom::Start(0))
        .map_err(|error| crate::policy::local_file_failed("sink", error))?;
    verify_chunks(file, bytes)?;
    let mut extra = [0_u8; 1];
    if file
        .read(&mut extra)
        .map_err(|error| crate::policy::local_file_failed("sink", error))?
        != 0
    {
        return Err(crate::policy::local_file_denied(
            "sink",
            "published artifact length changed",
        ));
    }
    Ok(())
}

fn verify_chunks(
    file: &mut std::fs::File,
    bytes: &[u8],
) -> seaglass_transform_registry::RegistryResult<()> {
    let mut chunk = [0_u8; 8192];
    for expected in bytes.chunks(chunk.len()) {
        file.read_exact(&mut chunk[..expected.len()])
            .map_err(|error| crate::policy::local_file_failed("sink", error))?;
        if chunk[..expected.len()] != *expected {
            return Err(crate::policy::local_file_denied(
                "sink",
                "published artifact content changed",
            ));
        }
    }
    Ok(())
}
