//! OS-level process confinement wiring for `seaglass.process-port.v1` children.
//!
//! When `ProcessPortSandboxPolicy::ReadOnlyHandoff` is enabled:
//! - On Linux, each spawned process-port child receives `PR_SET_NO_NEW_PRIVS` and a Landlock
//!   ABI v1 ruleset confining all filesystem write/create/delete operations strictly to the
//!   validated `handoff_dir` (when configured) and `/dev/null`, while keeping read/exec access
//!   for dynamically linked runtimes and read-only inputs intact.
//! - On macOS, each spawned process-port child receives a Seatbelt SBPL `(version 1)` profile
//!   with read-only filesystem access, write access strictly to the validated `handoff_dir`
//!   (when configured) and `/dev/null`, and `(deny network*)`.
//!
//! Normal `ProcessPortSandboxPolicy::None` mode installs no confinement hooks.

#[cfg(target_os = "linux")]
use std::os::unix::io::AsRawFd;
#[cfg(any(target_os = "linux", target_os = "macos"))]
use std::os::unix::process::CommandExt;

/// Holds open `O_CLOEXEC` directory/device descriptors alive across `Command::spawn()`.
#[derive(Debug, Default)]
pub(crate) struct PreparedSandbox {
    #[cfg(target_os = "linux")]
    _kept_fds: Vec<std::fs::File>,
}

/// Build the deterministic macOS Seatbelt SBPL profile mirroring `ReadOnlyHandoff`.
///
/// Compiled on all platforms so Linux CI validates SBPL profile generation and path escaping.
pub fn build_macos_seatbelt_profile(
    handoff_dir: Option<&std::path::Path>,
) -> Result<String, String> {
    let mut profile = String::from(
        "(version 1)\n\
         (deny default)\n\
         (allow process-exec)\n\
         (allow process-fork)\n\
         (allow signal (target self))\n\
         (allow sysctl-read)\n\
         (allow mach-lookup)\n\
         (allow file-read*)\n\
         (deny network*)\n\
         (allow file-write* (literal \"/dev/null\"))\n",
    );
    if let Some(dir) = handoff_dir {
        let dir_str = validate_seatbelt_handoff_dir(dir)?;
        profile.push_str("(allow file-write* (subpath \"");
        profile.push_str(dir_str);
        profile.push_str("\"))\n");
    }
    debug_assert!(profile.contains("(deny network*)"));
    debug_assert!(profile.contains("(allow file-write* (literal \"/dev/null\"))"));
    Ok(profile)
}

fn validate_seatbelt_handoff_dir(dir: &std::path::Path) -> Result<&str, String> {
    if !dir.is_absolute() {
        return Err("seatbelt handoff_dir must be an absolute path".to_string());
    }
    let dir_str = dir
        .to_str()
        .ok_or_else(|| "seatbelt handoff_dir must be valid UTF-8".to_string())?;
    if dir_str.trim() != dir_str || dir_str.is_empty() {
        return Err(
            "seatbelt handoff_dir must be non-empty without surrounding whitespace".to_string(),
        );
    }
    if dir_str
        .chars()
        .any(|ch| ch.is_control() || ch == '"' || ch == '\\')
    {
        return Err("seatbelt handoff_dir contains disallowed SBPL characters".to_string());
    }
    if dir_str.split('/').any(|segment| segment == "..") {
        return Err("seatbelt handoff_dir must not contain '..' path traversal".to_string());
    }
    debug_assert!(dir_str.starts_with('/'));
    debug_assert!(!dir_str.contains('"'));
    Ok(dir_str)
}

/// Prepare and attach any OS-level confinement configured by `policy` onto `command`.
///
/// The returned `PreparedSandbox` must be kept alive until `command.spawn()` returns so
/// any pre-opened file descriptors stay valid across `fork()` into `pre_exec`.
pub(crate) fn configure_command_sandbox(
    command: &mut std::process::Command,
    policy: seaglass_registry_model::ProcessPortSandboxPolicy,
    handoff_dir: Option<&std::path::Path>,
) -> Result<PreparedSandbox, String> {
    match policy {
        seaglass_registry_model::ProcessPortSandboxPolicy::None => Ok(PreparedSandbox::default()),
        seaglass_registry_model::ProcessPortSandboxPolicy::ReadOnlyHandoff => {
            configure_read_only_handoff(command, handoff_dir)
        }
    }
}

#[cfg(target_os = "linux")]
fn configure_read_only_handoff(
    command: &mut std::process::Command,
    handoff_dir: Option<&std::path::Path>,
) -> Result<PreparedSandbox, String> {
    debug_assert!(handoff_dir.is_none_or(|dir| !dir.as_os_str().is_empty()));
    let mut kept_fds = Vec::with_capacity(2);
    let handoff_fd = if let Some(dir) = handoff_dir {
        let canonical = super::staging::validate_handoff_dir(dir)?;
        let file = std::fs::File::open(&canonical).map_err(|_| {
            "failed to open validated process-port handoff_dir for sandbox".to_string()
        })?;
        let raw_fd = file.as_raw_fd();
        kept_fds.push(file);
        Some(raw_fd)
    } else {
        None
    };

    let dev_null_fd = std::fs::File::open("/dev/null").ok().map(|file| {
        let raw_fd = file.as_raw_fd();
        kept_fds.push(file);
        raw_fd
    });

    // SAFETY: The closure runs in the forked child before `exec` and performs only
    // async-signal-safe syscalls (`prctl`, `syscall`, `close`) using pre-opened raw FDs
    // with zero heap allocations, locks, or I/O formatting.
    unsafe {
        command.pre_exec(move || {
            super::kernel::apply_linux_read_only_handoff(handoff_fd, dev_null_fd)
        });
    }

    debug_assert!(kept_fds.len() <= 2);
    Ok(PreparedSandbox {
        _kept_fds: kept_fds,
    })
}

#[cfg(target_os = "macos")]
fn configure_read_only_handoff(
    command: &mut std::process::Command,
    handoff_dir: Option<&std::path::Path>,
) -> Result<PreparedSandbox, String> {
    let canonical = match handoff_dir {
        Some(dir) => Some(super::staging::validate_handoff_dir(dir)?),
        None => None,
    };
    let profile = build_macos_seatbelt_profile(canonical.as_deref())?;
    let profile_cstr = std::ffi::CString::new(profile)
        .map_err(|_| "seatbelt profile unexpectedly contained NUL byte".to_string())?;

    // SAFETY: `profile_cstr` is pre-allocated before `fork()` and kept alive by the moved closure;
    // the child executes only `sandbox_init` / `sandbox_free_error` before `exec`.
    unsafe {
        command.pre_exec(move || {
            let mut err_buf: *mut std::ffi::c_char = std::ptr::null_mut();
            let rc = super::sys::sandbox_init(profile_cstr.as_ptr(), 0, &mut err_buf);
            if !err_buf.is_null() {
                super::sys::sandbox_free_error(err_buf);
            }
            if rc != 0 {
                return Err(std::io::Error::from_raw_os_error(super::sys::EPERM));
            }
            Ok(())
        });
    }

    Ok(PreparedSandbox::default())
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn configure_read_only_handoff(
    _command: &mut std::process::Command,
    _handoff_dir: Option<&std::path::Path>,
) -> Result<PreparedSandbox, String> {
    Err("process-port read_only_handoff sandbox requires Linux or macOS".to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn macos_seatbelt_profile_enforces_read_only_handoff_and_denies_network() {
        let without_dir =
            super::build_macos_seatbelt_profile(None).expect("profile without handoff dir");
        assert!(without_dir.starts_with("(version 1)\n(deny default)\n"));
        assert!(without_dir.contains("(allow file-read*)\n"));
        assert!(without_dir.contains("(deny network*)\n"));
        assert!(without_dir.contains("(allow file-write* (literal \"/dev/null\"))\n"));
        assert!(!without_dir.contains("(subpath "));

        let with_dir = super::build_macos_seatbelt_profile(Some(std::path::Path::new(
            "/var/run/seaglass/handoff",
        )))
        .expect("profile with handoff dir");
        assert!(with_dir.contains("(allow file-write* (subpath \"/var/run/seaglass/handoff\"))\n"));
        assert!(with_dir.contains("(deny network*)\n"));
    }

    #[test]
    fn macos_seatbelt_profile_rejects_injection_and_relative_paths() {
        for bad in [
            "relative/handoff",
            "/tmp/bad\"quote",
            "/tmp/bad\\slash",
            "/tmp/bad\nnewline",
            "/tmp/bad/../escape",
            " /tmp/leading-space",
        ] {
            let err = super::build_macos_seatbelt_profile(Some(std::path::Path::new(bad)));
            assert!(err.is_err(), "expected {bad:?} to be rejected");
        }
    }
}
