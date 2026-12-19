//! Linux sealed `memfd` zero-copy out-of-band handoff transport for `seaglass.process-port.v1`.
//!
//! Creates `MFD_CLOEXEC | MFD_ALLOW_SEALING` descriptors, seals them immutably with
//! `F_SEAL_SEAL | F_SEAL_SHRINK | F_SEAL_GROW | F_SEAL_WRITE`, exposes them via
//! `/proc/self/fd/<fd>`, and verifies `F_GET_SEALS` fail-closed on inbound reads.

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
use std::io::{Read, Seek, Write};
#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
use std::os::unix::io::{AsRawFd, FromRawFd};

/// RAII guard owning a sealed Linux `memfd` descriptor for the duration of one RPC.
#[derive(Debug)]
pub(crate) struct OutboundSealedFd {
    #[cfg(all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    ))]
    file: std::fs::File,
    self_fd_path: String,
    #[cfg(test)]
    proc_path: String,
}

impl OutboundSealedFd {
    /// Allocate, write, and immutably seal a Linux `memfd` holding `bytes`.
    #[cfg(all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    ))]
    pub(crate) fn create(bytes: &[u8]) -> Result<Self, String> {
        debug_assert!(super::sys::REQUIRED_MEMFD_SEALS != 0);
        debug_assert!(super::sys::MFD_ALLOW_SEALING != 0);
        let name = c"seaglass-handoff";
        // SAFETY: `name` is a valid NUL-terminated static C string and flags are documented Linux constants.
        let raw_fd = unsafe {
            super::sys::syscall(
                super::sys::SYS_MEMFD_CREATE,
                name.as_ptr(),
                super::sys::MFD_CLOEXEC | super::sys::MFD_ALLOW_SEALING,
            )
        };
        if raw_fd < 0 {
            return Err("failed to create sealed memfd for process-port handoff".to_string());
        }
        let fd = std::ffi::c_int::try_from(raw_fd)
            .map_err(|_| "memfd_create returned out-of-range file descriptor".to_string())?;
        // SAFETY: `fd` is a newly created owned file descriptor returned by `memfd_create`.
        let mut file = unsafe { std::fs::File::from_raw_fd(fd) };
        file.write_all(bytes)
            .map_err(|_| "failed to write process-port memfd handoff payload".to_string())?;
        file.flush()
            .map_err(|_| "failed to flush process-port memfd handoff payload".to_string())?;
        file.seek(std::io::SeekFrom::Start(0))
            .map_err(|_| "failed to rewind process-port memfd handoff descriptor".to_string())?;

        seal_and_verify_fd(file.as_raw_fd())?;
        let self_fd_path = format!("/proc/self/fd/{}", file.as_raw_fd());
        #[cfg(test)]
        let proc_path = format!("/proc/{}/fd/{}", std::process::id(), file.as_raw_fd());
        debug_assert!(self_fd_path.starts_with("/proc/self/fd/"));
        Ok(Self {
            file,
            self_fd_path,
            #[cfg(test)]
            proc_path,
        })
    }

    #[cfg(not(all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    )))]
    pub(crate) fn create(_bytes: &[u8]) -> Result<Self, String> {
        Err("process-port memfd_sealed handoff transport requires Linux".to_string())
    }

    pub(crate) fn self_fd_path(&self) -> &str {
        &self.self_fd_path
    }

    #[cfg(test)]
    pub(crate) fn proc_path(&self) -> &str {
        &self.proc_path
    }

    #[cfg(all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    ))]
    pub(crate) fn raw_fd(&self) -> Option<std::ffi::c_int> {
        Some(self.file.as_raw_fd())
    }

    #[cfg(not(all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    )))]
    pub(crate) const fn raw_fd(&self) -> Option<std::ffi::c_int> {
        None
    }
}

/// Returns whether this build target supports sealed `memfd` handoff.
pub(crate) const fn is_supported_platform() -> bool {
    cfg!(all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    ))
}

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "invokes Linux fcntl sealing FFI syscalls at runtime"
    )
)]
fn seal_and_verify_fd(raw_fd: std::ffi::c_int) -> Result<(), String> {
    debug_assert!(raw_fd >= 0);
    // SAFETY: `raw_fd` is a valid owned memfd descriptor created with `MFD_ALLOW_SEALING`.
    let add_rc = unsafe {
        super::sys::fcntl(
            raw_fd,
            super::sys::F_ADD_SEALS,
            super::sys::REQUIRED_MEMFD_SEALS,
        )
    };
    if add_rc != 0 {
        return Err("failed to seal process-port memfd handoff descriptor".to_string());
    }
    verify_fd_seals(raw_fd)
}

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "invokes Linux fcntl F_GET_SEALS FFI syscall at runtime"
    )
)]
fn verify_fd_seals(raw_fd: std::ffi::c_int) -> Result<(), String> {
    debug_assert!(raw_fd >= 0);
    // SAFETY: `F_GET_SEALS` is a read-only `fcntl` query on an open descriptor.
    let seals = unsafe { super::sys::fcntl(raw_fd, super::sys::F_GET_SEALS) };
    if seals < 0 || (seals & super::sys::REQUIRED_MEMFD_SEALS) != super::sys::REQUIRED_MEMFD_SEALS {
        return Err(
            "process-port memfd_sealed artifact_ref is missing required immutable seals"
                .to_string(),
        );
    }
    Ok(())
}

/// Fail-closed reader for an inbound child `memfd_sealed` `artifact_ref` (`/proc/<pid>/fd/<fd>`).
#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
pub(crate) fn read_inbound_sealed(
    spec: super::verify::InboundHandoffSpec<'_>,
    expected_child_pid: Option<u32>,
) -> Result<Vec<u8>, String> {
    debug_assert!(!spec.expected_data_hash.is_empty());
    seaglass_registry_model::validate_process_port_memfd_ref(spec.artifact_ref)
        .map_err(|error| error.message)?;
    if spec.expected_byte_count > spec.max_payload_bytes {
        return Err("process-port artifact_ref byte_count exceeds max_payload_bytes".to_string());
    }
    if let Some(child_pid) = expected_child_pid {
        verify_pid_matches_child(spec.artifact_ref, child_pid)?;
    }
    let file = std::fs::File::open(spec.artifact_ref)
        .map_err(|_| "process-port memfd_sealed artifact_ref could not be opened".to_string())?;
    verify_fd_seals(file.as_raw_fd())?;
    let meta = file
        .metadata()
        .map_err(|_| "process-port memfd_sealed metadata unavailable".to_string())?;
    if meta.len() != spec.expected_byte_count {
        return Err(
            "process-port memfd_sealed size does not match declared byte_count".to_string(),
        );
    }
    let max_read = spec.max_payload_bytes.saturating_add(1);
    let mut bytes = Vec::new();
    file.take(max_read)
        .read_to_end(&mut bytes)
        .map_err(|_| "failed to read process-port memfd_sealed payload".to_string())?;
    let Ok(actual_len) = u64::try_from(bytes.len()) else {
        return Err("process-port memfd_sealed payload exceeds max_payload_bytes".to_string());
    };
    if actual_len > spec.max_payload_bytes || actual_len != spec.expected_byte_count {
        return Err(
            "process-port memfd_sealed size does not match declared byte_count".to_string(),
        );
    }
    let actual_hash = seaglass_registry_model::process_port_blake3_hex(&bytes);
    if actual_hash != spec.expected_data_hash {
        return Err(
            "process-port memfd_sealed digest does not match declared data_hash".to_string(),
        );
    }
    debug_assert_eq!(actual_len, spec.expected_byte_count);
    Ok(bytes)
}

#[cfg(not(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
)))]
pub(crate) fn read_inbound_sealed(
    _spec: super::verify::InboundHandoffSpec<'_>,
    _expected_child_pid: Option<u32>,
) -> Result<Vec<u8>, String> {
    Err("process-port memfd_sealed handoff transport requires Linux".to_string())
}

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
fn verify_pid_matches_child(artifact_ref: &str, child_pid: u32) -> Result<(), String> {
    let expected_prefix = format!("/proc/{child_pid}/fd/");
    if !artifact_ref.starts_with(&expected_prefix) {
        return Err(
            "process-port memfd_sealed artifact_ref pid does not match child process".to_string(),
        );
    }
    Ok(())
}

#[cfg(all(
    test,
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
mod tests {
    use std::os::unix::io::AsRawFd;

    #[test]
    fn sealed_roundtrip_and_fail_closed_checks() -> Result<(), Box<dyn std::error::Error>> {
        let payload = b"ARROW1-memfd-zero-copy-fixture";
        let digest = seaglass_registry_model::process_port_blake3_hex(payload);
        let guard = super::OutboundSealedFd::create(payload)?;
        let proc_path = guard.proc_path().to_string();
        assert!(proc_path.starts_with("/proc/"));

        let spec = super::super::verify::InboundHandoffSpec {
            artifact_ref: &proc_path,
            expected_byte_count: u64::try_from(payload.len())?,
            max_payload_bytes: 1024,
            expected_data_hash: &digest,
        };
        let roundtripped = super::read_inbound_sealed(spec, Some(std::process::id()))?;
        assert_eq!(roundtripped, payload);

        let wrong_pid =
            super::read_inbound_sealed(spec, Some(std::process::id().wrapping_add(999)));
        assert!(wrong_pid.is_err());

        let self_spec = super::super::verify::InboundHandoffSpec {
            artifact_ref: "/proc/self/fd/0",
            expected_byte_count: 0,
            max_payload_bytes: 1024,
            expected_data_hash: &digest,
        };
        assert!(super::read_inbound_sealed(self_spec, Some(std::process::id())).is_err());

        let regular = std::fs::File::open("/dev/null")?;
        let regular_ref = format!("/proc/{}/fd/{}", std::process::id(), regular.as_raw_fd());
        let regular_spec = super::super::verify::InboundHandoffSpec {
            artifact_ref: &regular_ref,
            expected_byte_count: 0,
            max_payload_bytes: 1024,
            expected_data_hash: &seaglass_registry_model::process_port_blake3_hex(b""),
        };
        assert!(
            super::read_inbound_sealed(regular_spec, Some(std::process::id())).is_err(),
            "non-memfd descriptor must fail F_GET_SEALS check"
        );
        Ok(())
    }
}
