use super::*;

pub(super) fn usage() -> &'static str {
    "Usage: scripts/check-postgres-nix-container-live-smoke.sh [--self-test] [--evidence-dir <path>]\n\nDefault-off rail. Set SEAGLASS_POSTGRES_NIX_CONTAINER_LIVE_SMOKE=1 to build a Nix Docker Postgres container and run psql/Rust-adapter live smokes."
}
pub(super) fn parse(args: &[String]) -> Result<RailConfig> {
    debug_assert!(ARG_VALUE_WINDOW_WIDTH > 1);
    debug_assert!(args.iter().all(|arg| !arg.is_empty()));

    let repo = find_root()?;
    let evidence_dir = arg_value(args, "--evidence-dir")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os(EVIDENCE_DIR_ENV).map(std::path::PathBuf::from))
        .ok_or_else(|| {
            RailError::Usage(format!(
                "usage: set {EVIDENCE_DIR_ENV}=<dir> or pass --evidence-dir <path>"
            ))
        })?;
    let evidence_dir = absolutize(&repo, evidence_dir);
    let cargo_target_dir = std::env::var_os("CARGO_TARGET_DIR")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .map(|home| std::path::PathBuf::from(home).join(CARGO_TARGET_BASENAME))
        })
        .ok_or_else(|| {
            RailError::Message("HOME is required when CARGO_TARGET_DIR is unset".to_string())
        })?;
    Ok(RailConfig {
        repo,
        evidence_dir,
        cargo_target_dir,
    })
}

fn arg_value(args: &[String], name: &str) -> Option<std::ffi::OsString> {
    args.windows(ARG_VALUE_WINDOW_WIDTH)
        .find(|window| window[0] == name)
        .map(|window| std::ffi::OsString::from(&window[1]))
}

fn find_root() -> Result<std::path::PathBuf> {
    let mut current = std::env::current_dir()?;
    for _ in 0..REPO_ROOT_SEARCH_DEPTH {
        if current.join("Cargo.toml").is_file() && current.join("scripts").is_dir() {
            return Ok(current);
        }
        if !current.pop() {
            return Err(RailError::Message(
                "could not find Seaglass repository root".to_string(),
            ));
        }
    }
    Err(RailError::Message(
        "could not find Seaglass repository root".to_string(),
    ))
}

fn absolutize(repo: &std::path::Path, path: std::path::PathBuf) -> std::path::PathBuf {
    if path.is_absolute() {
        path
    } else {
        repo.join(path)
    }
}
