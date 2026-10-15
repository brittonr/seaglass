//! Ambient process-state adapter for the Nickel code-generation shell.

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambient_env,
        reason = "code-generation entry shell captures the process working directory before pure project-root discovery"
    )
)]
pub(super) fn current_directory() -> std::io::Result<std::path::PathBuf> {
    std::env::current_dir()
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambient_env,
        reason = "code-generation entry shell resolves explicit operator path overrides before planning output"
    )
)]
pub(super) fn environment_path_or(name: &str, fallback: &std::path::Path) -> std::path::PathBuf {
    match std::env::var_os(name) {
        Some(value) => std::path::PathBuf::from(value),
        None => fallback.to_path_buf(),
    }
}
