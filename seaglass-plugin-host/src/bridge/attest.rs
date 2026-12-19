//! TOCTOU-safe executable BLAKE3 attestation and Linux `/proc/self/fd` command construction.

use std::io::Seek;
#[cfg(target_os = "linux")]
use std::os::unix::io::AsRawFd;
#[cfg(target_os = "linux")]
use std::os::unix::process::CommandExt;

const BLAKE3_HEX_LEN: usize = 64;

/// Keeps the verified read-only executable file descriptor open across `Command::spawn()`.
#[derive(Debug, Default)]
pub(crate) struct AttestedExecutable {
    _verified_file: Option<std::fs::File>,
}

/// Build a `std::process::Command` for `executable`, verifying `expected_blake3` on an open
/// read-only file descriptor when pinned and spawning via `/proc/self/fd/<fd>` on Linux.
pub(crate) fn build_verified_command(
    executable: &std::path::Path,
    expected_blake3: Option<&str>,
) -> Result<(std::process::Command, AttestedExecutable), String> {
    debug_assert!(!executable.as_os_str().is_empty());
    let Some(expected_digest) = expected_blake3 else {
        debug_assert!(expected_blake3.is_none());
        return Ok((
            std::process::Command::new(executable),
            AttestedExecutable::default(),
        ));
    };
    debug_assert_eq!(expected_digest.len(), BLAKE3_HEX_LEN);
    let mut file = open_and_verify_executable(executable, expected_digest)?;
    file.seek(std::io::SeekFrom::Start(0))
        .map_err(|_| "failed to rewind verified process-port executable".to_string())?;
    let command = command_for_verified_file(executable, &file);
    Ok((
        command,
        AttestedExecutable {
            _verified_file: Some(file),
        },
    ))
}

fn open_and_verify_executable(
    executable: &std::path::Path,
    expected_digest: &str,
) -> Result<std::fs::File, String> {
    debug_assert!(!executable.as_os_str().is_empty());
    debug_assert_eq!(expected_digest.len(), BLAKE3_HEX_LEN);
    let mut file = std::fs::File::open(executable).map_err(|_| {
        "failed to open process-port executable for BLAKE3 verification".to_string()
    })?;
    let metadata = file
        .metadata()
        .map_err(|_| "failed to inspect process-port executable metadata".to_string())?;
    if !metadata.is_file() {
        return Err("process-port executable must be a regular file".to_string());
    }
    let actual_digest = seaglass_registry_model::process_port_blake3_reader(&mut file)
        .map_err(|_| "failed to hash process-port executable".to_string())?;
    if actual_digest != expected_digest {
        return Err("process-port executable BLAKE3 digest mismatch".to_string());
    }
    Ok(file)
}

#[cfg(target_os = "linux")]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "constructs runtime OS Command bound to an open file descriptor"
    )
)]
fn command_for_verified_file(
    executable: &std::path::Path,
    file: &std::fs::File,
) -> std::process::Command {
    let raw_fd = file.as_raw_fd();
    debug_assert!(raw_fd >= 0);
    debug_assert!(!executable.as_os_str().is_empty());
    let fd_path = format!("/proc/self/fd/{raw_fd}");
    let mut command = std::process::Command::new(&fd_path);
    command.arg0(executable);
    // SAFETY: Clears `FD_CLOEXEC` only on the verified read-only executable descriptor in the
    // forked child immediately before `exec`; async-signal-safe with zero heap allocations.
    unsafe {
        command.pre_exec(move || {
            if super::sys::fcntl(raw_fd, super::sys::F_SETFD, 0) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    command
}

#[cfg(not(target_os = "linux"))]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(tigerstyle::missing_const_fn, reason = "constructs runtime OS Command")
)]
fn command_for_verified_file(
    executable: &std::path::Path,
    _file: &std::fs::File,
) -> std::process::Command {
    debug_assert!(!executable.as_os_str().is_empty());
    std::process::Command::new(executable)
}
