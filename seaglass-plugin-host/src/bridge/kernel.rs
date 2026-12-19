//! Linux `prctl` + Landlock ABI v1 syscall confinement primitives for `seaglass.process-port.v1`.

#[cfg(target_os = "linux")]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "calls Linux prctl and Landlock FFI syscalls which are runtime OS operations"
    )
)]
pub(crate) fn apply_linux_read_only_handoff(
    handoff_fd: Option<std::os::unix::io::RawFd>,
    dev_null_fd: Option<std::os::unix::io::RawFd>,
) -> std::io::Result<()> {
    // SAFETY: `prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0)` is async-signal-safe and takes no pointers.
    let rc = unsafe { super::sys::prctl(super::sys::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) };
    if rc != 0 {
        return Err(std::io::Error::last_os_error());
    }

    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    apply_landlock_rules(handoff_fd, dev_null_fd)?;

    Ok(())
}

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
struct LandlockPathRule {
    ruleset_fd: std::ffi::c_int,
    parent_fd: std::os::unix::io::RawFd,
    allowed_access: u64,
}

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
fn apply_landlock_rules(
    handoff_fd: Option<std::os::unix::io::RawFd>,
    dev_null_fd: Option<std::os::unix::io::RawFd>,
) -> std::io::Result<()> {
    debug_assert!(super::sys::LANDLOCK_WRITE_RIGHTS != 0);
    if !is_landlock_supported()? {
        return Ok(());
    }
    let ruleset_fd = create_landlock_ruleset()?;
    debug_assert!(ruleset_fd >= 0);
    if let Some(fd) = handoff_fd {
        let rule = LandlockPathRule {
            ruleset_fd,
            parent_fd: fd,
            allowed_access: super::sys::LANDLOCK_WRITE_RIGHTS,
        };
        if let Err(err) = add_landlock_path_rule(rule) {
            close_fd_best_effort(ruleset_fd);
            return Err(err);
        }
    }
    if let Some(fd) = dev_null_fd {
        let rule = LandlockPathRule {
            ruleset_fd,
            parent_fd: fd,
            allowed_access: super::sys::LANDLOCK_ACCESS_FS_WRITE_FILE,
        };
        if let Err(err) = add_landlock_path_rule(rule) {
            close_fd_best_effort(ruleset_fd);
            return Err(err);
        }
    }
    restrict_self_and_close(ruleset_fd)
}

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "calls Linux Landlock FFI syscalls which are runtime OS operations"
    )
)]
fn is_landlock_supported() -> std::io::Result<bool> {
    debug_assert_eq!(super::sys::LANDLOCK_CREATE_RULESET_VERSION, 1);
    // SAFETY: Probing Landlock ABI version with NULL attr and size 0 is documented Linux ABI.
    let abi_version = unsafe {
        super::sys::syscall(
            super::sys::SYS_LANDLOCK_CREATE_RULESET,
            std::ptr::null::<super::sys::LandlockRulesetAttr>(),
            0usize,
            super::sys::LANDLOCK_CREATE_RULESET_VERSION,
        )
    };
    if abi_version < 0 {
        let err = std::io::Error::last_os_error();
        if matches!(
            err.raw_os_error(),
            Some(super::sys::ENOSYS | super::sys::EOPNOTSUPP)
        ) {
            return Ok(false);
        }
        return Err(err);
    }
    debug_assert!(abi_version >= 0);
    Ok(true)
}

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "calls Linux Landlock FFI syscalls which are runtime OS operations"
    )
)]
fn create_landlock_ruleset() -> std::io::Result<std::ffi::c_int> {
    let attr = super::sys::LandlockRulesetAttr {
        handled_access_fs: super::sys::LANDLOCK_WRITE_RIGHTS,
    };
    // SAFETY: `attr` is a valid `repr(C)` `landlock_ruleset_attr` with exact size.
    let ruleset_fd = unsafe {
        super::sys::syscall(
            super::sys::SYS_LANDLOCK_CREATE_RULESET,
            std::ptr::addr_of!(attr),
            std::mem::size_of::<super::sys::LandlockRulesetAttr>(),
            0u32,
        )
    };
    if ruleset_fd < 0 {
        return Err(std::io::Error::last_os_error());
    }
    std::ffi::c_int::try_from(ruleset_fd)
        .map_err(|_| std::io::Error::from_raw_os_error(super::sys::EINVAL))
}

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "calls Linux Landlock FFI syscalls which are runtime OS operations"
    )
)]
fn add_landlock_path_rule(spec: LandlockPathRule) -> std::io::Result<()> {
    let rule = super::sys::LandlockPathBeneathAttr {
        allowed_access: spec.allowed_access,
        parent_fd: spec.parent_fd,
    };
    // SAFETY: `rule` is a valid `repr(C, packed)` `landlock_path_beneath_attr`
    // pointing at an open descriptor kept alive across `fork()`.
    let add_rc = unsafe {
        super::sys::syscall(
            super::sys::SYS_LANDLOCK_ADD_RULE,
            spec.ruleset_fd,
            super::sys::LANDLOCK_RULE_PATH_BENEATH,
            std::ptr::addr_of!(rule),
            0u32,
        )
    };
    if add_rc != 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "calls Linux Landlock FFI syscalls which are runtime OS operations"
    )
)]
fn restrict_self_and_close(ruleset_fd: std::ffi::c_int) -> std::io::Result<()> {
    // SAFETY: `PR_SET_NO_NEW_PRIVS` was already set and `ruleset_fd` is a valid ruleset FD.
    let restrict_rc =
        unsafe { super::sys::syscall(super::sys::SYS_LANDLOCK_RESTRICT_SELF, ruleset_fd, 0u32) };
    let restrict_err = if restrict_rc != 0 {
        Some(std::io::Error::last_os_error())
    } else {
        None
    };
    close_fd_best_effort(ruleset_fd);
    match restrict_err {
        Some(err) => Err(err),
        None => Ok(()),
    }
}

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
fn close_fd_best_effort(fd: std::ffi::c_int) {
    // SAFETY: `fd` is an owned ruleset descriptor returned by `landlock_create_ruleset`.
    unsafe {
        let _ = super::sys::close(fd);
    }
}

/// Probe whether the running Linux kernel supports Landlock ABI v1+.
#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
pub fn linux_landlock_abi_version() -> Option<i64> {
    // SAFETY: Probing Landlock ABI version with NULL attr and size 0 is read-only.
    let version = unsafe {
        super::sys::syscall(
            super::sys::SYS_LANDLOCK_CREATE_RULESET,
            std::ptr::null::<super::sys::LandlockRulesetAttr>(),
            0usize,
            super::sys::LANDLOCK_CREATE_RULESET_VERSION,
        )
    };
    (version >= 1).then_some(version)
}
