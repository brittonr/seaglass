const DEFAULT_TARGET_DIR: &str = "target/dogfood-ui-negative-fail-closed";
const SUCCESS_LINE: &str = "dogfood UI negative fail-closed passed: unsupported import malformed pipeline invalid transform validation prerequisite empty run redacted receipts";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Path(#[from] crate::paths::PathError),
    #[error(transparent)]
    Command(#[from] crate::command::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

pub fn success_line() -> &'static str {
    SUCCESS_LINE
}

pub fn run(repo_root: Option<std::path::PathBuf>) -> Result<()> {
    let repo_root = match repo_root {
        Some(root) => root,
        None => crate::paths::current_repo_root()?,
    };

    run_focused_tests(&repo_root)?;
    Ok(())
}

fn run_focused_tests(repo_root: &std::path::Path) -> Result<()> {
    let default_target_dir = repo_root.join(DEFAULT_TARGET_DIR).display().to_string();
    crate::command::Spec::new("cargo")
        .arg("test")
        .arg("-p")
        .arg("seaglass-test-harness")
        .arg("--test")
        .arg("dogfood_ui_parity")
        .arg("dogfood_ui_negative")
        .current_dir(repo_root)
        .env_default("CARGO_TARGET_DIR", default_target_dir)
        .env_default("RUSTC_WRAPPER", "")
        .env_default("CARGO_INCREMENTAL", "0")
        .run()?;
    Ok(())
}
