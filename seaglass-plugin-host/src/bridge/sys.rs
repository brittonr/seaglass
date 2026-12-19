//! Raw Linux `prctl`/`Landlock`/`memfd` and macOS Seatbelt FFI constants and bindings.

#[cfg(target_os = "linux")]
pub(crate) const PR_SET_NO_NEW_PRIVS: std::ffi::c_int = 38;

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub(crate) const SYS_MEMFD_CREATE: std::ffi::c_long = 319;
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
pub(crate) const SYS_MEMFD_CREATE: std::ffi::c_long = 279;

#[cfg(target_os = "linux")]
pub(crate) const MFD_CLOEXEC: u32 = 0x0001;
#[cfg(target_os = "linux")]
pub(crate) const MFD_ALLOW_SEALING: u32 = 0x0002;
#[cfg(target_os = "linux")]
pub(crate) const F_SETFD: std::ffi::c_int = 2;
#[cfg(target_os = "linux")]
pub(crate) const F_ADD_SEALS: std::ffi::c_int = 1033;
#[cfg(target_os = "linux")]
pub(crate) const F_GET_SEALS: std::ffi::c_int = 1034;
#[cfg(target_os = "linux")]
pub(crate) const F_SEAL_SEAL: std::ffi::c_int = 0x0001;
#[cfg(target_os = "linux")]
pub(crate) const F_SEAL_SHRINK: std::ffi::c_int = 0x0002;
#[cfg(target_os = "linux")]
pub(crate) const F_SEAL_GROW: std::ffi::c_int = 0x0004;
#[cfg(target_os = "linux")]
pub(crate) const F_SEAL_WRITE: std::ffi::c_int = 0x0008;
#[cfg(target_os = "linux")]
pub(crate) const REQUIRED_MEMFD_SEALS: std::ffi::c_int =
    F_SEAL_SEAL | F_SEAL_SHRINK | F_SEAL_GROW | F_SEAL_WRITE;

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
pub(crate) const SYS_LANDLOCK_CREATE_RULESET: std::ffi::c_long = 444;
#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
pub(crate) const SYS_LANDLOCK_ADD_RULE: std::ffi::c_long = 445;
#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
pub(crate) const SYS_LANDLOCK_RESTRICT_SELF: std::ffi::c_long = 446;

#[cfg(target_os = "linux")]
pub(crate) const LANDLOCK_CREATE_RULESET_VERSION: u32 = 1;
#[cfg(target_os = "linux")]
pub(crate) const LANDLOCK_RULE_PATH_BENEATH: u32 = 1;

#[cfg(target_os = "linux")]
pub(crate) const LANDLOCK_ACCESS_FS_WRITE_FILE: u64 = 1 << 1;
#[cfg(target_os = "linux")]
const LANDLOCK_ACCESS_FS_REMOVE_DIR: u64 = 1 << 4;
#[cfg(target_os = "linux")]
const LANDLOCK_ACCESS_FS_REMOVE_FILE: u64 = 1 << 5;
#[cfg(target_os = "linux")]
const LANDLOCK_ACCESS_FS_MAKE_CHAR: u64 = 1 << 6;
#[cfg(target_os = "linux")]
const LANDLOCK_ACCESS_FS_MAKE_DIR: u64 = 1 << 7;
#[cfg(target_os = "linux")]
const LANDLOCK_ACCESS_FS_MAKE_REG: u64 = 1 << 8;
#[cfg(target_os = "linux")]
const LANDLOCK_ACCESS_FS_MAKE_SOCK: u64 = 1 << 9;
#[cfg(target_os = "linux")]
const LANDLOCK_ACCESS_FS_MAKE_FIFO: u64 = 1 << 10;
#[cfg(target_os = "linux")]
const LANDLOCK_ACCESS_FS_MAKE_BLOCK: u64 = 1 << 11;
#[cfg(target_os = "linux")]
const LANDLOCK_ACCESS_FS_MAKE_SYM: u64 = 1 << 12;

#[cfg(target_os = "linux")]
pub(crate) const LANDLOCK_WRITE_RIGHTS: u64 = LANDLOCK_ACCESS_FS_WRITE_FILE
    | LANDLOCK_ACCESS_FS_REMOVE_DIR
    | LANDLOCK_ACCESS_FS_REMOVE_FILE
    | LANDLOCK_ACCESS_FS_MAKE_CHAR
    | LANDLOCK_ACCESS_FS_MAKE_DIR
    | LANDLOCK_ACCESS_FS_MAKE_REG
    | LANDLOCK_ACCESS_FS_MAKE_SOCK
    | LANDLOCK_ACCESS_FS_MAKE_FIFO
    | LANDLOCK_ACCESS_FS_MAKE_BLOCK
    | LANDLOCK_ACCESS_FS_MAKE_SYM;

#[cfg(target_os = "linux")]
pub(crate) const EINVAL: i32 = 22;
#[cfg(target_os = "linux")]
pub(crate) const ENOSYS: i32 = 38;
#[cfg(target_os = "linux")]
pub(crate) const EOPNOTSUPP: i32 = 95;

#[cfg(target_os = "linux")]
#[repr(C)]
pub(crate) struct LandlockRulesetAttr {
    pub(crate) handled_access_fs: u64,
}

#[cfg(target_os = "linux")]
#[repr(C, packed)]
pub(crate) struct LandlockPathBeneathAttr {
    pub(crate) allowed_access: u64,
    pub(crate) parent_fd: i32,
}

#[cfg(target_os = "linux")]
extern "C" {
    pub(crate) fn prctl(
        option: std::ffi::c_int,
        arg2: std::ffi::c_ulong,
        arg3: std::ffi::c_ulong,
        arg4: std::ffi::c_ulong,
        arg5: std::ffi::c_ulong,
    ) -> std::ffi::c_int;
    pub(crate) fn syscall(num: std::ffi::c_long, ...) -> std::ffi::c_long;
    pub(crate) fn fcntl(fd: std::ffi::c_int, cmd: std::ffi::c_int, ...) -> std::ffi::c_int;
    pub(crate) fn close(fd: std::ffi::c_int) -> std::ffi::c_int;
}

#[cfg(target_os = "macos")]
pub(crate) const EPERM: i32 = 1;

#[cfg(target_os = "macos")]
extern "C" {
    pub(crate) fn sandbox_init(
        profile: *const std::ffi::c_char,
        flags: u64,
        errorbuf: *mut *mut std::ffi::c_char,
    ) -> std::ffi::c_int;
    pub(crate) fn sandbox_free_error(errorbuf: *mut std::ffi::c_char);
}
